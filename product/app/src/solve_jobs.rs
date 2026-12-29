//! The application owns each job's input revision, progress and result reservation.
//! A worker is reaped before its grant can be released.
use swbpipe_solve_process as solve_worker;
use swbpipe_case_solving::PreviewSolverMode;
use crate::ingress;
use crate::memory_pool::{
    JobCounts, Lease, LeasePurpose, MemoryPool, PoolStatus, ResampleStop, ResourceRefusal, WaitOutcome, MAX_QUEUED_JOBS,
    MAX_RETAINED_RESULTS, MAX_TERMINAL_RECORDS,
};

use swbpipe_solve_process::{
    CurrentExeLauncher, SupervisorHooks, WorkerControl, WorkerLauncher, WorkerOutcome, WorkerTask, WorkerTerms, PROCESS_RESERVE_BYTES,
};

use serde::Serialize;

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const SOLVE_JOB_CANCELLATION_SCOPE: &str = "worker_process_terminated";
const CANCEL_REQUESTED_RUNNING: &str = "cancellation_requested_worker_terminating";
const CANCEL_REQUESTED_QUEUED: &str = "cancellation_requested_awaiting_cooperative_checkpoint";

const ROUTE_PRICING: &str = "ordinary_worker_capped";
const CANCELLED_BEFORE_START: &str = "cancelled_before_solver_start";
const CANCELLED_AT_PUBLICATION: &str = "cancelled_before_result_publication_result_discarded";
const ABANDONED_AWAITING: &str = "abandoned_by_session_reset_worker_terminating";
const ABANDONED_BEFORE_START: &str = "abandoned_by_session_reset_before_solver_start";
const ABANDONED_AT_PUBLICATION: &str = "abandoned_by_session_reset_result_discarded";

#[derive(Clone, Copy)]
enum CancelPoint {
    BeforeStart,
    AtPublication,
}

pub(crate) type SpawnFn = Arc<dyn Fn(Box<dyn FnOnce() + Send + 'static>) -> std::io::Result<()> + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JobState {
    Queued,
    Running,
    Completed,
    Cancelled,
    Failed,
    Refused,
}

impl JobState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
            Self::Refused => "refused",
        }
    }

    fn terminal(self) -> bool {
        !matches!(self, Self::Queued | Self::Running)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct JobResource {
    pub worker_pid: Option<i32>,
    pub received: bool,
    pub invocation_budget_bytes: u64,
    pub pool_bytes: u64,
    pub route_pricing: &'static str,
    pub ingress_reserved_bytes: u64,
    pub worker_grant_bytes: Option<u64>,
    pub worker_peak_grant_bytes: Option<u64>,
    pub worker_peak_footprint_bytes: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SolveJobStartReceipt {
    pub job_id: String,
    pub revision: u64,
    pub backend_cancellation_token: String,
    pub state: &'static str,
    pub cancellation_scope: &'static str,
    pub resource: JobResource,
}

#[derive(Clone, Debug, Serialize)]
pub struct SolveJobStatusReport {
    pub job_id: String,
    pub revision: u64,
    pub state: &'static str,
    pub queue_reason: Option<ResourceRefusal>,
    pub cancellation_requested: bool,
    pub cancellation_status: String,
    pub cancellation_scope: &'static str,
    pub result_available: bool,
    pub result_bytes: Option<u64>,
    pub error_message: Option<String>,
    pub resource_refusal: Option<ResourceRefusal>,
    pub resource: JobResource,
}

#[derive(Clone, Debug, Serialize)]
pub struct SolveJobCancellationReceipt {
    pub job_id: String,
    pub revision: u64,
    pub accepted: bool,
    pub cancellation_status: String,
    pub job_state: &'static str,
    pub cancellation_scope: &'static str,
    pub cancellation_success_claimed: bool,
}


#[derive(Clone, Debug, Serialize)]
#[serde(tag = "code")]
pub(crate) enum SolveJobError {
    #[serde(rename = "RESOURCE_UNAVAILABLE")]
    ResourceUnavailable { refusal: ResourceRefusal, pool: Box<PoolStatus> },
    #[serde(rename = "INVALID_REQUEST")]
    InvalidRequest { message: String },
}

impl SolveJobError {
    pub(crate) fn message(&self) -> String {
        match self {
            Self::InvalidRequest{message}=>message.clone(),
            Self::ResourceUnavailable{refusal,..}=>format!("Memory unavailable: {refusal:?}"),
        }
    }

    fn invalid(message: impl Into<String>) -> Self {
        Self::InvalidRequest { message: message.into() }
    }

    #[cfg(test)]
    pub(crate) fn refusal(&self) -> Option<&ResourceRefusal> {
        match self {
            Self::ResourceUnavailable { refusal, .. } => Some(refusal),
            Self::InvalidRequest { .. } => None,
        }
    }
}

#[derive(Debug)]
struct SolveJobRecord {
    number: u64,
    revision: u64,
    source_state: String,
    cancellation_token: String,
    state: JobState,
    cancellation_requested: bool,
    abandoned: bool,
    cancellation_status: String,
    queue_reason: Option<ResourceRefusal>,
    error_message: Option<String>,
    resource_refusal: Option<ResourceRefusal>,
    result: Option<Arc<SolveBytes>>,
    resource: JobResource,
    worker: Option<Arc<WorkerControl>>,
}

impl SolveJobRecord {
    fn held_for(&self, job_id: &str) -> Option<&Arc<SolveBytes>> {
        self.result.as_ref().filter(|held| held.job == job_id && held.revision == self.revision)
    }
}

#[derive(Debug)]
pub struct SolveBytes {
    pub revision:u64,
    pub state: String,
    pub(crate) job: String,
    pub(crate) frame: Arc<swbpipe_results::reader::Frame>,
    reservation: Lease,
}

impl SolveBytes {
    pub fn reserved(&self)->u64 {self.reservation.bytes()}
}
pub(crate) const SOLVE_JOB_ISSUE_TAG_UNAVAILABLE: &str = "SOLVE-JOB-ISSUE-TAG-UNAVAILABLE";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IssueTagUnavailable(String);

impl std::fmt::Display for IssueTagUnavailable {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{SOLVE_JOB_ISSUE_TAG_UNAVAILABLE}: the system random source failed ({}); the solve-job registry was not constructed, so no handle is issued", self.0)
    }
}

fn issue_tag_from<E: std::fmt::Display>(fill: impl FnOnce(&mut [u8]) -> Result<(), E>) -> Result<String, IssueTagUnavailable> {
    let mut bytes = [0u8; 8];
    fill(&mut bytes).map_err(|e| IssueTagUnavailable(e.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[derive(Debug, Default)]
struct SolveJobTable {
    next_job_number: u64,
    records: HashMap<String, SolveJobRecord>,

}

impl SolveJobTable {
    fn counts(&self) -> JobCounts {
        let mut counts = JobCounts::default();
        for record in self.records.values() {
            match record.state {
                JobState::Queued => counts.queued += 1,
                JobState::Running => counts.running += 1,
                _ => {}
            }
            if record.result.is_some() {
                counts.retained += 1;
            }

        }
        counts
    }

    fn prune(&mut self) {
        let terminal = self.records.values().filter(|r| r.state.terminal()).count();
        if terminal <= MAX_TERMINAL_RECORDS {
            return;
        }
        let mut candidates: Vec<(u64, String)> = self
            .records
            .iter()
            .filter(|(_, r)| r.state.terminal() && r.result.is_none())
            .map(|(id, r)| (r.number, id.clone()))
            .collect();
        candidates.sort_unstable();
        for (_, id) in candidates.into_iter().take(terminal - MAX_TERMINAL_RECORDS) {
            self.records.remove(&id);
        }
    }
}

struct AdmittedInput {
    revision:u64,
    raw: Vec<u8>,
    lease: Lease,
    mode: PreviewSolverMode,
    start_grant: u64,
    max_grant: u64,
}

type RecordSolve = Arc<dyn Fn(&SolveBytes, &mut dyn FnMut() -> Result<(), String>) -> Result<(), String> + Send + Sync>;

#[derive(Clone)]
pub struct SolveJobRegistry {
    record: Option<RecordSolve>,
    jobs: Arc<Mutex<SolveJobTable>>,
    pool: Arc<MemoryPool>,
    launcher: Arc<dyn WorkerLauncher>,
    spawn: SpawnFn,
    reserve: u64,

    issue_tag: Arc<str>,
    input_received:Arc<dyn Fn(u64) + Send + Sync>,
    delivered:Arc<dyn Fn(SolveJobStatusReport)+Send+Sync>,
    #[cfg(test)]
    pub(crate) reference_output: bool,
    #[cfg(test)]
    pub(crate) after_disposal: Option<Arc<dyn Fn() + Send + Sync>>,
    #[cfg(test)]
    pub(crate) before_record_commit: Option<Arc<dyn Fn() + Send + Sync>>,
}

fn thread_spawn(job: Box<dyn FnOnce() + Send + 'static>) -> std::io::Result<()> {
    std::thread::Builder::new().name("swbpipe-solve-job".into()).spawn(job).map(drop)
}

struct JobHooks<'a> {
    registry: &'a SolveJobRegistry,
    job_id: &'a str,
}

impl SupervisorHooks for JobHooks<'_> {
    fn attach(&mut self, control: Arc<WorkerControl>) -> bool {
        let mut table = self.registry.table();
        match table.records.get_mut(self.job_id) {
            Some(record) => {
                record.resource.worker_pid=Some(control.pid());
                record.worker = Some(control);
                !record.cancellation_requested
            }
            None => false,
        }
    }

    fn cancelled(&self) -> bool {
        self.registry.cancellation_requested(self.job_id)
    }

    fn grant_changed(&mut self, grant_bytes: u64) {
        if let Some(record) = self.registry.table().records.get_mut(self.job_id) {
            record.resource.worker_grant_bytes = Some(grant_bytes);
            record.resource.worker_peak_grant_bytes =
                Some(record.resource.worker_peak_grant_bytes.unwrap_or(0).max(grant_bytes));
        }
    }

    fn footprint_observed(&mut self, footprint_bytes: u64) {
        if let Some(record) = self.registry.table().records.get_mut(self.job_id) {
            record.resource.worker_peak_footprint_bytes =
                Some(record.resource.worker_peak_footprint_bytes.unwrap_or(0).max(footprint_bytes));
        }
    }


    fn input_received(&mut self, revision:u64){
        let mut table = self.registry.table();
        let Some(record) = table.records.get_mut(self.job_id) else { return };
        record.resource.received = true;
        drop(table);
        (self.registry.input_received)(revision);
    }
}
struct WorkerExit {
    registry: SolveJobRegistry,
    job_id: String,
}

impl Drop for WorkerExit {
    fn drop(&mut self) {
        let mut table = self.registry.table();
        if let Some(record) = table.records.get_mut(&self.job_id) {
            if !record.state.terminal() {
                record.state = JobState::Failed;

                record.queue_reason = None;
                record.error_message =
                    Some("PREVIEW-SOLVE-WORKER-EXITED: the solve worker ended without publishing an outcome.".into());
                table.prune();
            }
        }
        drop(table);
        if let Ok(report)=self.registry.status(&self.job_id){
            (self.registry.delivered)(report);
        }
    }
}

impl SolveJobRegistry {
    #[cfg(any(test, feature = "native-smoke"))]
    pub(crate) fn supply_table(
        &self,
        revision: u64,
        state: String,
        result: Vec<u8>,
    ) -> Result<SolveJobStatusReport, String> {
        let lease = self.pool.acquire_resampling(result.capacity() as u64, LeasePurpose::Result, &|| false)
            .map_err(|_| "No reservation for the supplied result")?;
        // Why: Use the session's handles, limits and publication path but never schedule a solver for supplied rows.
        let mut intake = self.clone();
        intake.spawn = Arc::new(|_| Ok(()));
        let receipt = intake.start(b"{}", revision, state, PreviewSolverMode::SparseInteractive)
            .map_err(|error| error.message())?;
        let id = receipt.job_id;
        self.complete(id.clone(), revision, Ok(WorkerOutcome::Completed { revision, result, lease }));
        self.supplied_report(&id)
    }

    #[cfg(any(test, feature = "native-smoke"))]
    fn supplied_report(&self, id: &str) -> Result<SolveJobStatusReport, String> {
        let report = self.status(id).map_err(|error| error.message())?;
        if !report.result_available {
            return Err("The supplied result could not be published".into());
        }
        Ok(report)
    }

    #[cfg(any(test, feature = "native-smoke"))]
    pub(crate) fn notify_supplied(&self, report: SolveJobStatusReport) {
        (self.delivered)(report);
    }

    pub fn receive(mut self,ready:impl Fn(u64)+Send+Sync+'static)->Self{
        self.input_received=Arc::new(ready);
        self
    }

    pub fn process(mut self,launcher:Arc<dyn WorkerLauncher>)->Self{
        self.launcher=launcher;
        self
    }

    pub(crate) fn recording(&self, record: RecordSolve) -> Self {
        Self { record: Some(record), ..self.clone() }
    }

    pub(crate) fn notify(&mut self,delivered:impl Fn(SolveJobStatusReport)+Send+Sync+'static) {
        self.delivered=Arc::new(delivered);
    }

    pub fn native()->Result<Self,String>{
        Self::new(MemoryPool::new(Arc::new(crate::host_memory::MacHostMemory)))
    }

    pub(crate) fn new(pool: Arc<MemoryPool>) -> Result<Self, String> {
        Self::new_with_tag_source(pool, getrandom::fill)
    }

    fn new_with_tag_source<E: std::fmt::Display>(pool: Arc<MemoryPool>, fill: impl FnOnce(&mut [u8]) -> Result<(), E>) -> Result<Self, String> {
        let tag = issue_tag_from(fill).map_err(|error| error.to_string())?;
        let mut registry = Self::with_hooks(pool, Arc::new(CurrentExeLauncher), Arc::new(thread_spawn));
        registry.issue_tag = tag.into();
        Ok(registry)
    }

    fn handle(&self, prefix: &str, number: u64) -> String {
        if self.issue_tag.is_empty() { format!("{prefix}{number}") } else { format!("{prefix}{}-{number}", self.issue_tag) }
    }

    pub(crate) fn with_hooks(pool: Arc<MemoryPool>, launcher: Arc<dyn WorkerLauncher>, spawn: SpawnFn) -> Self {
        Self {
            record: None,
            jobs: Arc::default(),
            pool,
            launcher,
            spawn,
            reserve: PROCESS_RESERVE_BYTES,

            issue_tag: "".into(),
            input_received:Arc::new(|_|{}),
            delivered:Arc::new(|_|{}),
            #[cfg(test)]
            reference_output: false,
            #[cfg(test)]
            after_disposal: None,
            #[cfg(test)]
            before_record_commit: None,
        }
    }

    pub(crate) fn pool(&self) -> &Arc<MemoryPool> {
        &self.pool
    }

    fn table(&self) -> MutexGuard<'_, SolveJobTable> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn unavailable_locked(&self, table: &SolveJobTable, refusal: ResourceRefusal) -> SolveJobError {
        self.pool.record_refusal(&refusal);
        SolveJobError::ResourceUnavailable { refusal, pool: Box::new(self.pool.status(table.counts())) }
    }

    fn unavailable(&self, refusal: ResourceRefusal) -> SolveJobError {
        let table = self.table();
        self.unavailable_locked(&table, refusal)
    }

    pub(crate) fn refuse(&self, refusal: ResourceRefusal) -> SolveJobError {
        self.unavailable(refusal)
    }

    pub(crate) fn acquire_interactive_ingress_capped(&self, bytes: u64) -> Result<Lease, SolveJobError> {
        self.pool.acquire_interactive_capped(bytes).map_err(|refusal| self.unavailable(refusal))
    }

    pub(crate) fn pool_status(&self) -> PoolStatus {
        let counts = self.table().counts();
        self.pool.status(counts)
    }

    pub(crate) fn configure_pool(
        &self,
        pool_bytes: u64,
        invocation_budget_bytes: u64,
        acknowledge_above_recommended: bool,
    ) -> Result<PoolStatus, SolveJobError> {
        match self.pool.configure(pool_bytes, invocation_budget_bytes, acknowledge_above_recommended) {
            Ok(()) => Ok(self.pool_status()),
            Err(refusal) => Err(self.unavailable(refusal)),
        }
    }

    pub(crate) fn start(
        &self, body:&[u8], revision:u64, source_state: String, mode:PreviewSolverMode,
    ) -> Result<SolveJobStartReceipt, SolveJobError> {
        let bound = ingress::prescan(body).map_err(|invalid| {
            self.unavailable(ResourceRefusal::IngressInvalid {
                reason: format!("{} at byte {}", invalid.reason, invalid.offset),
            })
        })?;
        let (pool_bytes, budget) = self.pool.settings();
        let start_grant = bound
            .lease_bytes()
            .and_then(|ingress| solve_worker::initial_grant(self.reserve, ingress))
            .unwrap_or(u64::MAX);
        if start_grant > budget {
            return Err(self.unavailable(ResourceRefusal::IngressExceedsBudget { required_bytes: start_grant, budget_bytes: budget }));
        }
        {
            let table = self.table();
            let counts = table.counts();
            if counts.queued >= MAX_QUEUED_JOBS {
                return Err(self.unavailable_locked(&table, ResourceRefusal::QueueFull { queued: counts.queued, limit: MAX_QUEUED_JOBS }));
            }
            if counts.retained >= MAX_RETAINED_RESULTS {
                return Err(self.unavailable_locked(
                    &table,
                    ResourceRefusal::RetentionFull { retained: counts.retained, limit: MAX_RETAINED_RESULTS },
                ));
            }
        }

        let ingress_bytes = ingress::allocation_envelope(bound.raw_len).unwrap_or(u64::MAX);
        let lease = match self.pool.acquire_resampling(ingress_bytes, LeasePurpose::Ingress, &|| false) {
            Ok(lease) => lease,
            Err(ResampleStop::Refused(refusal)) => return Err(self.unavailable(refusal)),
            Err(ResampleStop::Cancelled) => unreachable!("the intake wait is never cancelled"),
        };
        let input = AdmittedInput { revision, raw: body.to_vec(), lease, mode, start_grant, max_grant: budget };
        let resource = JobResource {
            worker_pid: None, received:false,
            invocation_budget_bytes: budget,
            pool_bytes,
            route_pricing: ROUTE_PRICING,
            ingress_reserved_bytes: ingress_bytes,
            worker_grant_bytes: None,
            worker_peak_grant_bytes: None,
            worker_peak_footprint_bytes: None,
        };

        let (job_id, token) = {
            let mut table = self.table();
            let queued = table.counts().queued;
            if queued >= MAX_QUEUED_JOBS {
                let error = self.unavailable_locked(&table, ResourceRefusal::QueueFull { queued, limit: MAX_QUEUED_JOBS });
                drop(table);
                drop(input);
                return Err(error);
            }
            table.next_job_number += 1;
            let number = table.next_job_number;
            let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
            let job_id = self.handle("backend-solve-job-", number);
            let token = format!("solve-cancel-token-{number}-{nanos:x}");
            table.records.insert(
                job_id.clone(),
                SolveJobRecord {
                    number,revision,source_state,
                    cancellation_token: token.clone(),
                    state: JobState::Queued,
                    cancellation_requested: false,
                    abandoned: false,
                    cancellation_status: "not_requested".into(),
                    queue_reason: None,
                    error_message: None,
                    resource_refusal: None,

                    result: None,

                    resource: resource.clone(),
                    worker: None,

                },
            );
            (job_id, token)
        };

        let worker = {
            let registry = self.clone();
            let job_id = job_id.clone();
            move || registry.run_job(job_id, input)
        };
        let mut state = JobState::Queued;
        if let Err(error) = (self.spawn)(Box::new(worker)) {
            let mut table = self.table();
            if let Some(record) = table.records.get_mut(&job_id) {
                record.state = JobState::Failed;

                record.error_message = Some(format!("PREVIEW-SOLVE-WORKER-START-FAILED: {error}"));
            }
            table.prune();
            state = JobState::Failed;
        }
        Ok(SolveJobStartReceipt {
            revision,
            job_id,
            backend_cancellation_token: token,
            state: state.as_str(),
            cancellation_scope: SOLVE_JOB_CANCELLATION_SCOPE,
            resource,
        })
    }
    fn cancellation_requested(&self, job_id: &str) -> bool {
        self.table().records.get(job_id).is_none_or(|r| r.cancellation_requested)
    }

    fn set_queue_reason(&self, job_id: &str, reason: &ResourceRefusal) {
        if let Some(record) = self.table().records.get_mut(job_id) {
            if record.queue_reason.as_ref() != Some(reason) {
                record.queue_reason = Some(reason.clone());
            }
        }
    }

    fn mark_running(&self, job_id: &str, grant_bytes: u64) -> bool {
        let mut table = self.table();
        match table.records.get_mut(job_id) {
            Some(record) if !record.cancellation_requested => {
                record.state = JobState::Running;
                record.queue_reason = None;
                record.resource.worker_grant_bytes = Some(grant_bytes);
                record.resource.worker_peak_grant_bytes = Some(grant_bytes);
                true
            }
            _ => false,
        }
    }

    fn finish(&self, job_id: &str, edit: impl FnOnce(&mut SolveJobRecord)) {
        let mut table = self.table();
        if let Some(record) = table.records.get_mut(job_id) {
            record.queue_reason = None;
            record.worker = None;
            record.resource.worker_grant_bytes = None;
            edit(record);

        }
        table.prune();
    }

    fn finish_cancelled(&self, job_id: &str, point: CancelPoint, error: Option<String>) {
        self.finish(job_id, |record| {
            let status = match (point, record.abandoned) {
                (CancelPoint::BeforeStart, false) => CANCELLED_BEFORE_START,
                (CancelPoint::AtPublication, false) => CANCELLED_AT_PUBLICATION,
                (CancelPoint::BeforeStart, true) => ABANDONED_BEFORE_START,
                (CancelPoint::AtPublication, true) => ABANDONED_AT_PUBLICATION,
            };
            record.state = JobState::Cancelled;
            record.cancellation_status = status.to_string();
            record.error_message = error;
        });
    }

    fn run_job(self, job_id: String, input: AdmittedInput) {
        let _exit = WorkerExit { registry: self.clone(), job_id: job_id.clone() };
        let AdmittedInput { raw, lease, mode,revision, start_grant, max_grant } = input;
        let mut input = Some((raw, lease));
        let grant = self.pool.wait_acquire(
            start_grant,
            LeasePurpose::Worker,
            Some(max_grant),
            &|| self.cancellation_requested(&job_id),
            &mut |reason| self.set_queue_reason(&job_id, reason),
        );
        let mut grant = match grant {
            Ok(grant) => grant,
            Err(WaitOutcome::Cancelled) => {
                drop(input.take());
                self.finish_cancelled(&job_id, CancelPoint::BeforeStart, None);
                return;
            }
        };
        if !self.mark_running(&job_id, grant.bytes()) {
            drop(input.take());
            drop(grant);
            self.finish_cancelled(&job_id, CancelPoint::BeforeStart, None);
            return;
        }
        let Some(input) = input.take() else { return };
        let terms = WorkerTerms { revision, launcher: &*self.launcher, task: WorkerTask::Solve(mode), max_grant, reserve: self.reserve };
        let outcome = catch_unwind(AssertUnwindSafe(|| {

            let mut hooks = JobHooks { registry: &self, job_id: &job_id };
            solve_worker::supervise(&terms, &mut grant, input, &mut hooks)
        }));
        drop(grant);
        self.complete(job_id, revision, outcome);
    }

    fn decode(&self, bytes: Vec<u8>) -> Result<swbpipe_results::reader::Frame, String> {
        #[cfg(test)]
        if self.reference_output {
            let text = String::from_utf8(bytes).map_err(|error| error.to_string())?;
            let frame = swbpipe_results::reader::Builder::with_context(0, usize::MAX, text)?;
            return swbpipe_results::reader::Frame::open(frame.finish()?);
        }
        crate::publication::receive(bytes)
    }

    fn complete(&self, job_id: String, revision: u64, outcome: std::thread::Result<WorkerOutcome<Lease>>) {
        match outcome {
            Err(payload) => {
                let message = solve_worker::panic_message(payload.as_ref());
                drop(payload);
                self.finish(&job_id, |record| {
                    record.state = JobState::Failed;
                    record.error_message = Some(format!("PREVIEW-SOLVE-PANICKED: {message}"));
                });
            }

            Ok(WorkerOutcome::Completed { result, lease, revision:solved }) => match self.decode(result) {
                Ok(result) if solved==revision => self.publish(&job_id, result, lease),
                Ok(_) => self.finish(&job_id, |record| {
                    record.state=JobState::Failed;
                    record.error_message=Some("The solve revision changed in transit".into());
                }),
                Err(reason) => {
                    drop(lease);
                    self.finish(&job_id, |record| {
                        record.state = JobState::Failed;
                        record.error_message = Some(format!("SOLVE_WORKER_PROTOCOL: {reason}"));
                    });
                }
            },
            Ok(WorkerOutcome::Failed(error)) => {
                if self.cancellation_requested(&job_id) {
                    self.finish_cancelled(&job_id, CancelPoint::AtPublication, Some(error));
                } else {
                    self.finish(&job_id, |record| {
                        record.state = JobState::Failed;
                        record.error_message = Some(error);
                    });
                }
            }
            Ok(WorkerOutcome::Refused(refusal)) => {
                self.pool.record_refusal(&refusal);
                self.finish(&job_id, |record| {
                    record.state = JobState::Refused;
                    record.resource_refusal = Some(refusal);
                });
            }

            Ok(WorkerOutcome::ResultTooLarge{result_bytes,limit_bytes})=>{
                self.finish(&job_id,|record|{
                    record.state=JobState::Refused;
                    record.error_message=Some(format!("Result needs {result_bytes} bytes, limit {limit_bytes}"));
                });
            }
            Ok(WorkerOutcome::Terminated) => self.finish_cancelled(&job_id, CancelPoint::AtPublication, None),
        }
    }

    fn publish(
        &self,
        job_id: &str,
        result: swbpipe_results::reader::Frame,
        lease: Lease,

    ) {
        let solved = {
            let mut table = self.table();
            let Some(record) = table.records.get_mut(job_id) else { return };
            if record.cancellation_requested {
                drop(table);
                self.finish_cancelled(job_id, CancelPoint::AtPublication, None);
                return;
            }
            record.queue_reason = None;
            record.worker = None;
            record.resource.worker_grant_bytes = None;
            SolveBytes {
                revision: record.revision, state: std::mem::take(&mut record.source_state),
                job: job_id.to_owned(), frame: Arc::new(result), reservation: lease,
            }
        };
        // Why: Leave the job running and cancellable until the last row has been written.
        let mut admitted = None;
        let mut full = None;
        let mut admit = || {
            let table = self.table();
            if table.records.get(job_id).is_none_or(|r| r.cancellation_requested) {
                return Err("The solve was cancelled.".into());
            }
            let retained = table.counts().retained;
            if retained >= MAX_RETAINED_RESULTS {
                full = Some(ResourceRefusal::RetentionFull { retained, limit: MAX_RETAINED_RESULTS });
                return Err("The preview limit has been reached.".into());
            }
            // Why: Keep the slot from final admission through commit, guard stamp and publication.
            admitted = Some(table);
            Ok(())
        };
        let outcome = match &self.record {
            Some(keep) => keep(&solved, &mut admit),
            None => admit(),
        };
        let mut table = admitted.unwrap_or_else(|| self.table());
        let Some(record) = table.records.get_mut(job_id) else { return };
        if record.cancellation_requested {
            drop(table);
            self.finish_cancelled(job_id, CancelPoint::AtPublication, None);
            return;
        }
        if let Some(refusal) = full {
            self.pool.record_refusal(&refusal);
            record.state = JobState::Refused;
            record.resource_refusal = Some(refusal);
        } else if let Err(reason) = outcome {
            record.state = JobState::Refused;
            record.error_message = Some(format!("Could not record this solve. {reason}"));
        } else {
            record.state = JobState::Completed;
            record.error_message = None;
            record.result = Some(Arc::new(solved));
        }
        table.prune();
    }

    pub(crate) fn result(&self, job_id: &str) -> Result<Arc<SolveBytes>, SolveJobError> {
        let table = self.table();
        let record = table.records.get(job_id)
            .filter(|record| record.result.is_some())
            .ok_or_else(|| SolveJobError::invalid(format!("No results held for {job_id}")))?;
        record.held_for(job_id).cloned()
            .ok_or_else(|| SolveJobError::invalid("Result belongs to a different solve"))
    }

    pub(crate) fn dispose_result(&self,job_id:&str)->Result<bool,SolveJobError>{
        let mut table=self.table();
        let record=table.records.get_mut(job_id).ok_or_else(||SolveJobError::invalid(format!("unknown solve job: {job_id}")))?;
        let held=record.result.take();
        drop(table);
        Ok(held.is_some())
    }

    pub(crate) fn dispose_all_results(&self) {
        let mut table=self.table();
        for row in table.records.values_mut(){
            row.result=None;
            if !row.state.terminal(){
                row.abandoned=true;
                row.cancellation_requested=true;
                row.cancellation_status=ABANDONED_AWAITING.into();
                if let Some(worker)=&row.worker{worker.kill();}
            }
        }
        // Why: Closing changes no job to a terminal state and must not repeat an interrupted trim.
        drop(table);
        self.pool.wake_waiters();
        #[cfg(test)]
        if let Some(observe) = &self.after_disposal {
            observe();
        }
    }

    // Why: A solve the person has stopped is no loss, even while its worker is still ending.
    pub(crate) fn unfinished(&self) -> std::collections::BTreeSet<String> {
        self.table().records.iter()
            .filter(|(_, row)| !row.state.terminal() && !row.cancellation_requested)
            .map(|(id, _)| id.clone()).collect()
    }

    pub(crate) fn known(&self, job_id: &str) -> bool {
        self.table().records.contains_key(job_id)
    }

    pub(crate) fn status(&self, job_id: &str) -> Result<SolveJobStatusReport, SolveJobError> {
        let table = self.table();
        let record = table.records.get(job_id).ok_or_else(|| SolveJobError::invalid(format!("unknown solve job: {job_id}")))?;
        let held = record.held_for(job_id);
        Ok(SolveJobStatusReport {
            job_id: job_id.to_string(),
            revision:record.revision,
            state: record.state.as_str(),
            queue_reason: record.queue_reason.clone(),
            cancellation_requested: record.cancellation_requested,
            cancellation_status: record.cancellation_status.clone(),
            cancellation_scope: SOLVE_JOB_CANCELLATION_SCOPE,
            result_available: held.is_some(),
            result_bytes: held.map(|result| result.bytes() as u64),

            error_message: record.error_message.clone(),
            resource_refusal: record.resource_refusal.clone(),

            resource: record.resource.clone(),
        })
    }

    pub fn cancel(&self, job_id: &str, cancellation_token: &str) -> Result<SolveJobCancellationReceipt, String> {
        let mut table = self.table();
        let record = table.records.get_mut(job_id).ok_or_else(|| format!("unknown solve job: {job_id}"))?;
        let receipt = |record: &SolveJobRecord, accepted: bool| SolveJobCancellationReceipt {
            job_id: job_id.to_string(),
            revision:record.revision,
            accepted,
            cancellation_status: record.cancellation_status.clone(),
            job_state: record.state.as_str(),
            cancellation_scope: SOLVE_JOB_CANCELLATION_SCOPE,
            cancellation_success_claimed: false,
        };
        if record.cancellation_token != cancellation_token {
            let mut out = receipt(record, false);
            out.cancellation_status = "rejected_invalid_cancellation_token".into();
            return Ok(out);
        }
        if record.state.terminal() {
            let mut out = receipt(record, false);
            out.cancellation_status =
                format!("request_after_terminal_state_{}_no_cancellation_performed", record.state.as_str());
            return Ok(out);
        }
        record.cancellation_requested = true;
        if !record.abandoned {
            let status = if record.state == JobState::Running { CANCEL_REQUESTED_RUNNING } else { CANCEL_REQUESTED_QUEUED };
            record.cancellation_status = status.into();
        }
        if let Some(worker) = &record.worker {
            worker.kill();
        }
        let out = receipt(record, true);
        self.pool.wake_waiters();
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
