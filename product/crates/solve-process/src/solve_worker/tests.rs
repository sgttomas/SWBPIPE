//! Exercise the live control channel and compare against the child's measured peak.
#![cfg(test)]
use super::test_support::TestLauncher;
use super::*;
use std::time::Duration;

pub(super) const CHILD_ENV: &str = "SWBPIPE_TEST_SOLVE_WORKER";
pub(super) const OUT_FD_ENV: &str = "SWBPIPE_TEST_WORKER_OUT_FD";
pub(super) const WORKLOAD_ENV: &str = "SWBPIPE_TEST_WORKER_WORKLOAD";
const MIB: u64 = 1 << 20;
const PUBLICATION: &str = "SWBPIPE_TEST_WORKER_PUBLICATION";

fn publish(
    output: swbpipe_case_solving::MechanicsEnvelope,
    limit: usize,
) -> Result<Vec<u8>, String> {
    match std::env::var(PUBLICATION).as_deref() {
        Ok("bytes") => {
            assert!(!output.results.is_empty());
            let mut bytes = vec![0xff, 0, 0x80];
            bytes.extend_from_slice(&(limit as u64).to_le_bytes());
            bytes.extend_from_slice(&std::process::id().to_le_bytes());
            Ok(bytes)
        }
        Ok("refuse") => Err("publication refused".to_string()),
        Ok("panic") => panic!("publication panicked"),
        Ok("too large") => Ok(vec![0; std::hint::black_box(32 * MIB as usize)]),
        Ok(other) => panic!("Unexpected publication trial {other}"),
        Err(_) => crate::mechanics::encode(&output).map(String::into_bytes),
    }
}

#[test]
fn worker_child_entry() {
    if std::env::var_os(CHILD_ENV).is_some() {
        std::process::exit(run_solve_worker(publish));
    }
}

pub(super) fn trial(workload: &str, raw: &[u8], mode: PreviewSolverMode) -> Result<String, String> {
    if workload == "original" {
        let request = serde_json::from_slice(raw).map_err(|error| error.to_string())?;
        return crate::mechanics::solve_preview_mechanics_with_mode(request, mode);
    }
    // Why: The independent typed benchmarks include inputs that the earlier JSON entry refuses.
    if workload == "typed" {
        let request = serde_json::from_slice(raw).map_err(|error| error.to_string())?;
        let answer = swbpipe_case_solving::run_linear_static_preview_with_mode(request, mode);
        return serde_json::to_string(&answer).map_err(|error| error.to_string());
    }
    if workload == "large" {
        return Ok("r".repeat(4 * 1024 * 1024));
    }
    if workload == "fail" {
        return Err("invented refusal".into());
    }
    let count = workload.parse::<usize>().unwrap();
    let mut block = vec![0u8; count];
    for page in block.chunks_mut(4096) {
        page[0] = 1;
    }
    std::hint::black_box(&block);
    std::thread::sleep(Duration::from_millis(125));
    // Why: Formatting the measurement while the allocation fills the grant can itself request growth.
    drop(block);
    Ok(format!(
        "{count}:{}:{}",
        crate::worker_alloc::peak_counted(),
        crate::worker_alloc::current_grant()
    ))
}

#[derive(Debug)]
struct Lease {
    bytes: u64,
    capacity: u64,
    active: bool,
    received: bool,
    publication: Publication,
}

impl Lease {
    fn new(bytes: u64, capacity: u64) -> Self {
        Self {
            bytes,
            capacity,
            active: false,
            received: false,
            publication: Publication::Hold,
        }
    }
}

impl Grant for Lease {
    fn bytes(&self) -> u64 {
        self.bytes
    }
    fn set_residency_probe(&mut self, probe: Option<Arc<dyn ResidencyProbe>>) {
        self.active = probe.is_some();
    }
    fn grow_resampling_with(
        &mut self,
        targets: &mut dyn FnMut() -> Vec<u64>,
        waiting: &mut dyn FnMut(),
        stop: &mut dyn FnMut() -> bool,
    ) -> Result<u64, ResampleStop> {
        let options = targets();
        if stop() {
            return Err(ResampleStop::Cancelled);
        }
        if let Some(bytes) = options.iter().find(|&&n| n <= self.capacity) {
            assert!(*bytes > self.bytes);
            self.bytes = *bytes;
            return Ok(self.bytes);
        }
        waiting();
        Err(ResampleStop::Refused(
            ResourceRefusal::HeadroomInsufficient {
                required_bytes: *options.last().unwrap(),
                available_bytes: self.capacity,
            },
        ))
    }
    fn reserve_result(
        &self,
        bytes: u64,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Self, ResampleStop> {
        assert!(self.active);
        if cancelled() {
            return Err(ResampleStop::Cancelled);
        }
        match self.publication {
            Publication::Hold => Ok(Self::new(bytes, bytes)),
            Publication::Cancel => Err(ResampleStop::Cancelled),
            Publication::Refuse => Err(ResampleStop::Refused(ResourceRefusal::PressureUnknown)),
        }
    }
    fn received(&mut self) {
        self.received = true;
    }
}

#[derive(Default)]
struct Observation {
    pid: Option<i32>,
    parent: u32,
    revision: Option<u64>,
    growth: Vec<u64>,
    peak: u64,
    cancel_on_read: bool,
    limit: Option<u64>,
}

impl SupervisorHooks for Observation {
    fn attach(&mut self, control: Arc<WorkerControl>) -> bool {
        self.pid = Some(control.pid());
        self.parent = std::process::id();
        assert_ne!(self.pid, Some(self.parent as i32));
        true
    }
    fn cancelled(&self) -> bool {
        self.cancel_on_read && self.revision.is_some()
    }
    fn grant_changed(&mut self, bytes: u64) {
        self.growth.push(bytes)
    }
    fn footprint_observed(&mut self, bytes: u64) {
        self.peak = self.peak.max(bytes)
    }
    fn result_limit(&self) -> Option<u64> {
        self.limit
    }
    fn input_received(&mut self, revision: u64) {
        assert!(self.revision.replace(revision).is_none());
        assert!(self.pid.is_some());
    }
}

fn launch(
    launcher: &dyn WorkerLauncher,
    raw: &[u8],
    maximum: u64,
    capacity: u64,
    obs: &mut Observation,
) -> WorkerOutcome<Lease> {
    let size = initial_grant(PROCESS_RESERVE_BYTES, resident_envelope(raw.len() as u64)).unwrap();
    let mut grant = Lease::new(size, capacity);
    let terms = WorkerTerms {
        revision: 9007199254740993,
        launcher,
        task: WorkerTask::Solve(PreviewSolverMode::SparseInteractive),
        max_grant: maximum,
        reserve: PROCESS_RESERVE_BYTES,
    };
    let input = Lease::new(raw.len() as u64, capacity);
    let out = supervise(&terms, &mut grant, (raw.to_vec(), input), obs);
    assert!(!grant.active);
    if let WorkerOutcome::Completed {
        revision,
        ref result,
        ref lease,
    } = out
    {
        assert_eq!(obs.revision, Some(terms.revision));
        assert_eq!(revision, terms.revision);
        assert!(lease.received);
        assert_eq!(lease.bytes, resident_envelope(result.len() as u64));
    }
    out
}

#[test]
fn the_process_refuses_an_unaffordable_start_and_growth_without_publishing() {
    let launcher = TestLauncher::scripted((64 * MIB).to_string());
    let mut obs = Observation::default();
    assert!(matches!(
        launch(&*launcher, b"{}", 63 * MIB, 256 * MIB, &mut obs),
        WorkerOutcome::Refused(ResourceRefusal::WorkerCapExceeded { .. })
    ));
    assert!(obs.pid.is_none());
    for (header, grant) in [(80 * MIB, 256 * MIB), (256 * MIB, 72 * MIB)] {
        let mut obs = Observation::default();
        let answer = launch(&*launcher, b"{}", header, grant, &mut obs);
        assert!(obs.pid.is_some());
        assert_eq!(obs.revision, Some(9007199254740993));
        if header < grant {
            assert!(
                matches!(
                    answer,
                    WorkerOutcome::Refused(ResourceRefusal::WorkerCapExceeded { .. })
                ),
                "{answer:?}"
            );
        } else {
            assert!(
                matches!(
                    answer,
                    WorkerOutcome::Refused(ResourceRefusal::WorkerGrowthRefused { .. })
                ),
                "{answer:?}"
            );
        }
    }
}

#[test]
fn equal_budgets_and_distinct_allocations_give_distinct_physical_peaks() {
    let mut peaks = Vec::new();
    for amount in [16 * MIB, 96 * MIB] {
        let launcher = TestLauncher::scripted(amount.to_string());
        let mut obs = Observation::default();
        let answer = launch(&*launcher, b"{}", 256 * MIB, 256 * MIB, &mut obs);
        let WorkerOutcome::Completed { result, .. } = answer else {
            panic!("{answer:?}")
        };
        let values: Vec<u64> = std::str::from_utf8(&result)
            .unwrap()
            .split(':')
            .map(|v| v.parse().unwrap())
            .collect();
        assert_eq!(values[0], amount);
        assert!(values[1] >= amount);
        assert!(values[1] + PROCESS_RESERVE_BYTES <= values[2]);
        assert_eq!(obs.growth.last(), Some(&values[2]));
        assert!(obs.peak <= values[2]);
        peaks.push(obs.peak);
    }
    #[cfg(target_os = "macos")]
    {
        assert!(peaks[0] >= 16 * MIB && peaks[0] < 96 * MIB, "{peaks:?}");
        assert!(peaks[1] >= 96 * MIB, "{peaks:?}");
    }
}

#[test]
fn cancellation_invalid_input_and_result_limits_publish_no_result() {
    let trial = TestLauncher::scripted("4096");
    let mut cancelled = Observation {
        cancel_on_read: true,
        ..Default::default()
    };
    assert!(matches!(
        launch(&*trial, b"{}", 256 * MIB, 256 * MIB, &mut cancelled),
        WorkerOutcome::Terminated
    ));
    let mut limited = Observation {
        limit: Some(1),
        ..Default::default()
    };
    assert!(matches!(
        launch(&*trial, b"{}", 256 * MIB, 256 * MIB, &mut limited),
        WorkerOutcome::ResultTooLarge { .. }
    ));
    for (launcher, context) in [
        (TestLauncher::solve(), "expected"),
        (TestLauncher::scripted("fail"), "invented refusal"),
    ] {
        let mut obs = Observation::default();
        let out = launch(&*launcher, b"no", 256 * MIB, 256 * MIB, &mut obs);
        assert!(
            matches!(out,WorkerOutcome::Failed(ref error) if error.contains(context)),
            "{out:?}"
        );
    }
}

#[test]
fn exact_headers_check_the_mode_revision_and_increasing_grants() {
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        let request = Request {
            task: WorkerTask::Solve(mode),
            revision: u64::MAX,
            initial_grant: 128 * MIB,
            max_grant: 192 * MIB,
            reserve: 64 * MIB,
            raw_len: 1 << 35,
        };
        let good = encode_request(&request);
        assert_eq!(decode_request(&good), Some(request));
        for i in [0, 4] {
            let mut bad = good;
            bad[i] = 99;
            assert_eq!(decode_request(&bad), None);
        }
        for bad in [
            Request {
                reserve: 256 * MIB,
                ..request
            },
            Request {
                max_grant: 65 * MIB,
                ..request
            },
        ] {
            assert_eq!(decode_request(&encode_request(&bad)), None);
        }
    }
    assert_eq!(initial_grant(64 * MIB, 1), Some(65 * MIB));
    assert_eq!(initial_grant(u64::MAX, 1), None);
    assert_eq!(
        poll_growth(u64::MAX - 1, u64::MAX - 1, 128, u64::MAX),
        (u64::MAX, u64::MAX)
    );
}

#[derive(Debug, Copy, Clone)]
enum Publication {
    Hold,
    Refuse,
    Cancel,
}

struct Peer(&'static str);
impl WorkerLauncher for Peer {
    fn command(&self) -> std::io::Result<Command> {
        let script = r#"
import os,struct,sys,time
request = sys.stdin.buffer
tag,mode,initial,budget,reserve,length,revision=struct.unpack('<4s6Q',request.read(52))
assert tag==b'SWRQ' and mode==0 and revision==9007199254740993
assert request.read(length)==b'{}'
def send(tag,size=0,rev=revision):
    os.write(1,struct.pack('<4s3Q',tag,size,0,rev))
action=sys.argv[1]
if action=='early':
    send(b'RSLT',0)
elif action=='other_input':
    send(b'RDY!',0,revision-1)
elif action=='closed':
    os.close(0)
    send(b'RDY!')
    time.sleep(1)
else:
    send(b'RDY!')
    assert struct.unpack('<4s3Q',request.read(28))==(b'STRT',0,0,revision)
    if action=='twice': send(b'RDY!')
    elif action=='other_result': send(b'RSLT',0,revision-1)
    elif action=='above_grant': send(b'RSLT',initial+1)
    elif action=='trailing':
        send(b'RSLT',2)
        os.write(1,b'{}!')
    else:
        send(b'RSLT',2)
        os.write(1,b'{' if action=='short' else b'{}')
        sys.exit(2 if action=='failed' else 0)
"#;
        let mut cmd = Command::new("/usr/bin/python3");
        cmd.env_clear().args(["-I", "-S", "-c", script, self.0]);
        Ok(cmd)
    }
}

#[test]
fn an_acknowledged_revision_and_a_clean_exit_are_both_required() {
    for (peer, reason) in [
        ("other_input", "did not acknowledge"),
        ("other_result", "another revision"),
        ("early", "did not acknowledge"),
        ("twice", "unexpected frame"),
        ("closed", "closed before solving"),
        ("short", "truncated"),
        ("above_grant", "exceeds the worker's grant"),
        ("trailing", "output after the result"),
        ("failed", "after its result"),
    ] {
        let mut obs = Observation::default();
        let out = launch(&Peer(peer), b"{}", 256 * MIB, 256 * MIB, &mut obs);
        assert!(
            matches!(out,WorkerOutcome::Failed(ref s) if s.contains(reason)),
            "{peer} {out:?}"
        );
        assert_eq!(
            obs.revision.is_some(),
            !["other_input", "early"].contains(&peer)
        );
    }
    let out = launch(
        &Peer("good"),
        b"{}",
        256 * MIB,
        256 * MIB,
        &mut Observation::default(),
    );
    assert!(
        matches!(out,WorkerOutcome::Completed{result,revision:9007199254740993,..} if result==b"{}")
    );
}

#[test]
fn the_result_must_be_admitted_even_if_the_worker_finished() {
    let launcher = Peer("good");
    let terms = WorkerTerms {
        revision: 9007199254740993,
        launcher: &launcher,
        task: WorkerTask::Solve(PreviewSolverMode::SparseInteractive),
        max_grant: 256 * MIB,
        reserve: PROCESS_RESERVE_BYTES,
    };
    for condition in [Publication::Cancel, Publication::Refuse] {
        let mut lease = Lease::new(128 * MIB, 256 * MIB);
        lease.publication = condition;
        let mut observation = Observation::default();
        let out = supervise(
            &terms,
            &mut lease,
            (b"{}".to_vec(), Lease::new(100, 100)),
            &mut observation,
        );
        match condition {
            Publication::Cancel => assert!(matches!(out, WorkerOutcome::Terminated)),
            Publication::Refuse => assert!(matches!(
                out,
                WorkerOutcome::Refused(ResourceRefusal::PressureUnknown)
            )),
            _ => unreachable!(),
        }
        assert_eq!(observation.revision, Some(terms.revision));
        assert!(!lease.active);
    }
    let mut before = Observation::default();
    let mut insufficient = Lease::new(PROCESS_RESERVE_BYTES, 256 * MIB);
    let out = supervise(
        &terms,
        &mut insufficient,
        (b"{}".to_vec(), Lease::new(100, 100)),
        &mut before,
    );
    assert!(
        matches!(out,WorkerOutcome::Refused(ResourceRefusal::WorkerCapExceeded{cap_bytes,requested_bytes})
        if cap_bytes==PROCESS_RESERVE_BYTES && requested_bytes==cap_bytes+16)
    );
    assert!(before.pid.is_none());
}

#[test]
fn the_real_child_stops_on_a_broken_channel_or_wrong_start_revision() {
    for step in ["no-reader", "no-start", "other", "no-body"] {
        let launcher = TestLauncher::scripted("large");
        let mut child = launcher
            .command()
            .unwrap()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut output = child.stdout.take();
        if step == "no-reader" {
            drop(output.take());
        }
        let header = Request {
            task: WorkerTask::Solve(PreviewSolverMode::SparseInteractive),
            initial_grant: 128 * MIB,
            max_grant: 256 * MIB,
            reserve: 64 * MIB,
            raw_len: 2,
            revision: 7,
        };
        input.write_all(&encode_request(&header)).unwrap();
        input.write_all(b"{}").unwrap();
        if let Some(mut reader) = output {
            let mut frame = [0_u8; FRAME_BYTES];
            reader.read_exact(&mut frame).unwrap();
            assert_eq!(decode_frame(&frame), (READY, 0, 0, 7));
            if step != "no-start" {
                input
                    .write_all(&encode_frame(
                        START,
                        0,
                        0,
                        if step == "other" { 8 } else { 7 },
                    ))
                    .unwrap();
            }
            if step == "other" {
                let mut unexpected = Vec::new();
                reader.read_to_end(&mut unexpected).unwrap();
                assert!(
                    unexpected.is_empty(),
                    "solved despite a different start revision"
                );
            }
            if step == "no-body" {
                reader.read_exact(&mut frame).unwrap();
                assert_eq!(decode_frame(&frame).0, TAG_RESULT);
            }
        }
        drop(input);
        assert_eq!(
            child.wait().unwrap().code(),
            Some(WORKER_PROTOCOL_EXIT),
            "{step}"
        );
    }
}

#[test]
fn child_failures_and_allocation_observations_are_kept_separate_from_answers() {
    crate::allocation_trial::run(
        "solve_worker::tests::child_failures_and_allocation_observations_are_kept_separate_from_answers",
        trial_child_failures_and_allocation_observations_are_kept_separate_from_answers,
    );
}

#[cfg(test)]
fn trial_child_failures_and_allocation_observations_are_kept_separate_from_answers() {
    assert_eq!(panic_message(&"borrowed"), "borrowed");
    assert_eq!(panic_message(&"owned".to_string()), "owned");
    assert_eq!(panic_message(&1u8), "non-string panic payload");
    let (live, measured) = crate::counting::measure(|| {
        let bytes = std::hint::black_box(vec![0_u8; 6035]);
        let held = crate::counting::live_priced();
        drop(bytes);
        held
    });
    assert_eq!(live, 8192);
    assert_eq!(measured.peak_priced, 8192);
    assert_eq!(measured.live_requested, 0);
    assert_eq!(crate::counting::live_priced(), 0);
    let mut obs = Observation::default();
    let failed = launch(
        &*TestLauncher::solve(),
        b"{}",
        256 * MIB,
        256 * MIB,
        &mut obs,
    );
    assert!(matches!(failed, WorkerOutcome::Failed(_)), "{failed:?}");
}

#[test]
fn the_exact_minimum_and_maximum_grants_are_inclusive() {
    let launcher = Peer("good");
    let need = PROCESS_RESERVE_BYTES + 16;
    let terms = WorkerTerms {
        revision: 9007199254740993,
        launcher: &launcher,
        task: WorkerTask::Solve(PreviewSolverMode::SparseInteractive),
        max_grant: need,
        reserve: PROCESS_RESERVE_BYTES,
    };
    let mut lease = Lease::new(need, need);
    let mut observation = Observation::default();
    let out = supervise(
        &terms,
        &mut lease,
        (b"{}".to_vec(), Lease::new(16, 16)),
        &mut observation,
    );
    assert!(matches!(out, WorkerOutcome::Completed { .. }), "{out:?}");
    assert!(!lease.active);
}

#[test]
fn dropping_a_live_process_reaps_it_even_before_the_handshake() {
    let process = WorkerProcess::spawn(&*TestLauncher::solve()).unwrap();
    let control = process.control.clone();
    assert!(!control.state.lock().unwrap().reaped);
    drop(process);
    assert!(control.state.lock().unwrap().reaped);
}

#[test]
fn an_error_frame_has_no_footprint_or_revision_payload() {
    let mut process = WorkerProcess::spawn(&*TestLauncher::scripted("fail")).unwrap();
    let header = Request {
        task: WorkerTask::Solve(PreviewSolverMode::DenseScrutiny),
        initial_grant: 128 * MIB,
        max_grant: 256 * MIB,
        reserve: 64 * MIB,
        raw_len: 2,
        revision: 19,
    };
    let input = process.stdin.as_mut().unwrap();
    input.write_all(&encode_request(&header)).unwrap();
    input.write_all(b"{}").unwrap();
    let mut frame = [0u8; FRAME_BYTES];
    process.stdout.read_exact(&mut frame).unwrap();
    assert_eq!(decode_frame(&frame), (READY, 0, 0, 19));
    input.write_all(&encode_frame(START, 0, 0, 19)).unwrap();
    process.stdout.read_exact(&mut frame).unwrap();
    let body = "invented refusal";
    assert_eq!(decode_frame(&frame), (TAG_ERROR, body.len() as u64, 0, 0));
    let mut text = String::new();
    process.stdout.read_to_string(&mut text).unwrap();
    assert_eq!(text, body);
    assert!(process.reap().as_ref().unwrap().success());
}

fn milestone() -> serde_json::Value {
    let model: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/product_preview/rf_skew_t_cant_off_122_r1e-04.desktop_model.json"
    ))
    .unwrap();
    serde_json::json!({"model": model, "materials":[]})
}

#[test]
fn publication_in_the_child_receives_the_limit_and_can_refuse_or_return_binary_bytes() {
    let input = serde_json::to_vec(&milestone()).unwrap();
    let maximum = 80 * MIB;
    let run = |action: &str| {
        let launcher = (*TestLauncher::solve())
            .clone()
            .with_env(PUBLICATION, action);
        let mut observed = Observation::default();
        let outcome = launch(&launcher, &input, maximum, maximum, &mut observed);
        assert_eq!(observed.revision, Some(9007199254740993));
        (outcome, observed.pid.unwrap() as u32)
    };
    let (answer, pid) = run("bytes");
    let WorkerOutcome::Completed { result, .. } = answer else {
        panic!("{answer:?}")
    };
    let mut expected = vec![0xff, 0, 0x80];
    expected.extend_from_slice(&maximum.to_le_bytes());
    expected.extend_from_slice(&pid.to_le_bytes());
    assert_eq!(result, expected);
    for (action, reason) in [
        ("refuse", "publication refused"),
        ("panic", "PREVIEW-SOLVE-PANICKED: publication panicked"),
    ] {
        let (out, _) = run(action);
        assert!(
            matches!(&out, WorkerOutcome::Failed(message) if message == reason),
            "{out:?}"
        );
    }
    let (out, _) = run("too large");
    assert!(
        matches!(out, WorkerOutcome::Refused(ResourceRefusal::WorkerCapExceeded { cap_bytes, requested_bytes })
            if cap_bytes == maximum && requested_bytes > maximum),
        "{out:?}"
    );
}

#[test]
fn both_modes_deliver_the_exact_milestone_bytes_through_the_capped_child() {
    use swbpipe_case_solving::run_linear_static_preview_value_with_mode;
    let request = milestone();
    let input = serde_json::to_vec(&request).unwrap();
    for launcher in [TestLauncher::solve(), TestLauncher::scripted("original")] {
        for mode in [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ] {
            let expected = serde_json::to_vec(
                &run_linear_static_preview_value_with_mode(request.clone(), mode).unwrap(),
            )
            .unwrap();
            let terms = WorkerTerms {
                task: WorkerTask::Solve(mode),
                launcher: &*launcher,
                revision: 9007199254740993,
                reserve: PROCESS_RESERVE_BYTES,
                max_grant: 512 * MIB,
            };
            let mut grant = Lease::new(128 * MIB, 512 * MIB);
            let mut observation = Observation::default();
            let outcome = supervise(
                &terms,
                &mut grant,
                (input.clone(), Lease::new(input.len() as u64, 512 * MIB)),
                &mut observation,
            );
            let WorkerOutcome::Completed {
                result,
                revision,
                lease,
            } = outcome
            else {
                panic!("milestone failed in {mode:?}: {outcome:?}")
            };
            assert_eq!(revision, terms.revision);
            assert_eq!(observation.revision, Some(revision));
            assert!(observation.peak > 0);
            assert!(lease.received);
            assert_eq!(result.len(), expected.len());
            assert!(
                result == expected,
                "the worker changed the milestone bytes in {mode:?}"
            );
        }
    }
}
