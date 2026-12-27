//! Provide the reader trial with one fixed result for one particular model.
use super::Session;
use serde::Deserialize;
use swbpipe_results::reader::{Builder, Row};

const SAMPLE: &str = include_str!("../../tests/fixtures/supplied-cantilever.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cantilever {
    state: String,
    rows: Vec<Row>,
}

impl<D: super::Document + super::Serialize> Session<'_, D> {
    pub(crate) fn supply_cantilever(&self) -> Result<String, String> {
        self.install_sample(SAMPLE, SAMPLE.len())
    }

    fn install_sample(&self, data: &str, limit: usize) -> Result<String, String> {
        self.install_table(data, limit, r#"{"source":"supplied"}"#)
    }

    fn install_table(&self, data: &str, limit: usize, context: &str) -> Result<String, String> {
        let sample: Cantilever = serde_json::from_str(data).map_err(|error| error.to_string())?;
        let mut open = self.state();
        if open.revision != 1
            || !open.solved.is_empty()
            || open.document.records()?.model().state_id() != sample.state
        {
            return Err(
                "The supplied table requires the opening cantilever and no previous solve".into(),
            );
        }
        let mut frame =
            Builder::with_context(sample.rows.len(), limit, context.into())?;
        for row in sample.rows {
            frame.push(row)?;
        }
        let report = self
            .0
            .jobs
            .supply_table(open.revision, sample.state, frame.finish()?)?;
        let id = report.job_id.clone();
        let revision = open.revision;
        open.solved.insert(id.clone(), revision);
        self.0
            .events
            .lock()
            .unwrap()
            .sources
            .insert(id.clone(), open.document.snapshot());
        drop(open);
        self.0.jobs.notify_supplied(report);
        Ok(id)
    }
}

impl crate::Desktop {
    /// A vector length cannot be negative. Only the isolated rule trial gets this
    /// inconsistent row, on the same fixed model as the reader trial.
    pub fn native_smoke_impossible_magnitude() -> Result<(Self, String), String> {
        use serde_json::{Value, json};
        static LIST: std::sync::OnceLock<Result<crate::Capabilities, String>> = std::sync::OnceLock::new();
        let list = LIST.get_or_init(crate::Capabilities::installed).as_ref().map_err(Clone::clone)?;
        let model = crate::Model::open(include_str!("../../tests/fixtures/supplied-model.json"))
            .map_err(|errors| format!("{errors:?}"))?;
        let session = Self::open(list, model, Default::default(), Default::default(),
            crate::SolveJobRegistry::native()?, Default::default())?;
        let mut sample: Value = serde_json::from_str(SAMPLE).map_err(|e| e.to_string())?;
        sample["rows"] = json!([{
            "id":"impossible-length", "entity_ref":"b", "kind":"displacement_magnitude",
            "value":-5., "unit":"mm", "basis_ref":{"ref_type":"load_case","ref_id":"tip-load"}
        }]);
        let table = sample.to_string();
        let job = session.install_table(&table, SAMPLE.len(), r#"{"source":"impossible magnitude trial","diagnostics":[]}"#)?;
        Ok((session, job))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bindings, Capabilities, SolveJobRegistry};
    use serde_json::{Value, json};

    fn start(list: &Capabilities, jobs: SolveJobRegistry) -> Session<'_, ()> {
        Session::open(
            list,
            crate::Model::open(include_str!("../../tests/fixtures/supplied-model.json")).unwrap(),
            (),
            Default::default(),
            jobs,
            Bindings::new(),
        )
        .unwrap()
    }

    #[test]
    fn malformed_and_partial_tables_do_not_publish_or_consume_the_session() {
        let list = Capabilities::installed().unwrap();
        let measure = start(&list, SolveJobRegistry::native().unwrap());
        let job = measure.supply_cantilever().unwrap();
        let size = measure.solved(&job, 1).unwrap().bytes();
        let session = start(&list, SolveJobRegistry::native().unwrap());
        let notices = session.subscribe();
        assert!(
            session
                .install_sample("{}", size)
                .unwrap_err()
                .contains("missing field")
        );
        for budget in [1, 1024, size - 1] {
            assert_eq!(
                session.install_sample(SAMPLE, budget).unwrap_err(),
                "Solved table exceeds the result allowance"
            );
            assert!(session.state().solved.is_empty());
            assert!(notices.try_recv().is_err());
        }
        session.install_sample(SAMPLE, size).unwrap();
        assert_eq!(session.state().solved.len(), 1);
    }

    #[test]
    fn a_refused_reservation_cannot_announce_a_supplied_table() {
        use crate::memory_pool::{MemoryPool, test_host::ScriptedHost};
        let list = Capabilities::installed().unwrap();
        let host = ScriptedHost::normal();
        let jobs = SolveJobRegistry::new(MemoryPool::new(host.clone())).unwrap();
        let session = start(&list, jobs);
        let notices = session.subscribe();
        host.set(|status| status.capacity_bytes = None);
        assert_eq!(
            session.supply_cantilever().unwrap_err(),
            "No reservation for the supplied result"
        );
        assert!(session.state().solved.is_empty());
        assert!(notices.try_recv().is_err());
    }

    #[test]
    fn returning_to_the_original_values_does_not_restore_the_opening_revision() {
        let list = Capabilities::installed().unwrap();
        let session = start(&list, SolveJobRegistry::native().unwrap());
        let before = session.current().1.state_id();
        let edit = json!({"id":"name","request":"edit","expected":{"model":1},
            "arguments":{"target":"b","values":{"name":"Tip"}}});
        let rename = list.operations.operation("rename_node").unwrap();
        session.window(&rename.name, &edit.to_string()).unwrap();
        let undo =
            json!({"id":"take-back","request":"restore","expected":{"model":2},"arguments":{}});
        session.window("undo", &undo.to_string()).unwrap();
        assert_eq!(session.current().1.state_id(), before);
        assert!(session.supply_cantilever().is_err());
        assert!(session.state().solved.is_empty());
    }

    #[test]
    fn publishing_a_valid_sample_never_schedules_a_worker() {
        use crate::memory_pool::{MemoryPool, test_host::ScriptedHost};
        use std::sync::Arc;
        use swbpipe_solve_process::CurrentExeLauncher;

        // Why: A missing PID in the outcome cannot rule out a worker that has yet to start.
        let jobs = SolveJobRegistry::with_hooks(
            MemoryPool::new(ScriptedHost::normal()),
            Arc::new(CurrentExeLauncher),
            Arc::new(|_| panic!("Scheduled a worker for supplied results")),
        );
        let list = Capabilities::installed().unwrap();
        let session = start(&list, jobs);
        let job = session.supply_cantilever().unwrap();
        assert!(session.solved(&job, 1).is_ok());
    }

    #[test]
    fn the_supplied_table_has_custody_but_no_worker_or_solve_request() {
        let list = Capabilities::installed().unwrap();
        let session = start(&list, SolveJobRegistry::native().unwrap());
        let events = session.subscribe();
        let job = session.supply_cantilever().unwrap();
        let (revision, model) = session.current();
        let sample: Cantilever = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(model.state_id(), sample.state);
        assert_eq!(revision, 1);
        let notices = events.try_iter().collect::<Vec<_>>();
        assert_eq!(
            notices.iter().filter(|e| e["event"] == "progress").count(),
            0
        );
        let outcome = notices.last().unwrap();
        assert_eq!(outcome["event"], "outcome");
        assert_eq!(outcome["report"]["job_id"], job);
        assert_eq!(outcome["report"]["resource"]["worker_pid"], Value::Null);
        assert_eq!(outcome["report"]["result_available"], true);
        let bytes = session.solved(&job, 1).unwrap();
        assert!(bytes.reserved() >= bytes.frame.bytes().len() as u64);
        let query = json!({"id":"page","request":"observe","expected":{"model":1},
              "arguments":{"solve":job,"revision":revision,"query":{"offset":0,"limit":10}}});
        let page = session
            .window("read_result_page", &query.to_string())
            .unwrap();
        assert_eq!(
            page["identity"],
            json!({"solve":job,"revision":revision,"state":sample.state})
        );
        assert_eq!(page["total"], 9);
        for (index, row) in sample.rows.iter().enumerate() {
            assert_eq!(page["rows"][index], json!({"ordinal":index,"row":row}));
        }
        assert!(session.supply_cantilever().is_err());
        assert_eq!(session.current().0, 1);
        assert!(events.try_recv().is_err());
    }
}
