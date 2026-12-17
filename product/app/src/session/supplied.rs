//! Provide the reader trial with one fixed result for one particular model.
use super::Session;
use serde::Deserialize;
use serde_json::{Value, json};
use swbpipe_results::reader::{Builder, Row};

const SAMPLE: &str = include_str!("../../tests/fixtures/supplied-cantilever.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cantilever {
    changes: Vec<Value>,
    state: String,
    rows: Vec<Row>,
}

impl Session<'_, ()> {
    pub(crate) fn supply_cantilever(&self) -> Result<String, String> {
        let sample: Cantilever = serde_json::from_str(SAMPLE).map_err(|error| error.to_string())?;
        let (initial, model) = self.current();
        if initial != 1 || model.state_id() != crate::blank().state_id() {
            return Err("Supply results only in a new empty test session".into());
        }
        let edit = json!({"id":"input","request":"cantilever","expected":{"model":1},
                          "arguments":{"changes":sample.changes}});
        self.window("apply_changes", &edit.to_string())?;
        let mut open = self.state();
        if open.revision != 2
            || !open.solved.is_empty()
            || open.editor.model().state_id() != sample.state
        {
            return Err(
                "The supplied table requires the unmodified cantilever at revision two".into(),
            );
        }
        let mut frame = Builder::with_context(
            sample.rows.len(),
            SAMPLE.len(),
            r#"{"source":"supplied"}"#.into(),
        )?;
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
            .insert(id.clone(), open.editor.model().clone());
        drop(open);
        self.0.jobs.notify_supplied(report);
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bindings, Capabilities, SolveJobRegistry};

    #[test]
    fn the_supplied_table_has_custody_but_no_worker_or_solve_request() {
        let list = Capabilities::installed().unwrap();
        let session = Session::open(
            &list,
            crate::blank(),
            (),
            Default::default(),
            SolveJobRegistry::native().unwrap(),
            Bindings::new(),
        )
        .unwrap();
        let events = session.subscribe();
        let job = session.supply_cantilever().unwrap();
        let (revision, model) = session.current();
        let sample: Cantilever = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(model.state_id(), sample.state);
        assert_eq!(revision, 2);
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
        let bytes = session.solved(&job, 2).unwrap();
        assert!(bytes.reserved() >= bytes.frame.bytes().len() as u64);
        let query = json!({"id":"page","request":"observe","expected":{"model":2},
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
        assert_eq!(session.current().0, 2);
        assert!(events.try_recv().is_err());
    }
}
