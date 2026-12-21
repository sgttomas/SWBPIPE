//! Native messages have a fixed shape. Only the document projection and operation inputs vary.
use crate::{RequestKey, SolveJobStatusReport};
use open_pipe_stress_operation_applier::editor::{Change, Movement, StepInfo};
use serde::Serialize;
use serde_json::Value;

pub(crate) fn value(message: impl Serialize) -> Value {
    serde_json::to_value(message).unwrap()
}

#[derive(Serialize)]
pub(crate) struct Step<'a> {
    pub id: &'a str,
    pub operation: &'a str,
    pub arguments: &'a Value,
}

#[derive(Serialize)]
pub(crate) struct Changes<'a> {
    pub changes: &'a [Change],
    pub model: u64,
    pub pack: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<u64>,
}

#[derive(Serialize)]
pub(crate) struct HistoryView<'a> {
    pub steps: Vec<StepInfo<'a>>,
    pub model: u64,
    pub pack: u64,
}

#[derive(Serialize)]
pub(crate) struct Pack<'a, D> {
    pub revision: u64,
    pub document: &'a D,
}

#[derive(Serialize)]
pub(crate) struct Outcome<'a> {
    pub solve: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    pub revision: u64,
    pub current: bool,
    pub report: &'a SolveJobStatusReport,
}

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub(crate) enum Event<'a> {
    Started {
        key: &'a RequestKey,
    },
    Ended {
        key: &'a RequestKey,
        reason: &'a str,
    },
    Change {
        change: &'a Change,
        model: u64,
        pack: u64,
    },
    History {
        movement: &'a Movement,
        model: u64,
        pack: u64,
    },
    View {
        view: Value,
        #[serde(skip_serializing_if = "Option::is_none")]
        opened_at: Option<u64>,
    },
    Pack {
        revision: u64,
        document: Value,
    },
    Progress {
        revision: u64,
        solve: &'a str,
        state: &'a str,
    },
    Outcome {
        revision: u64,
        current: bool,
        report: &'a SolveJobStatusReport,
    },
    PreviewDiscarded {
        solve: &'a str,
        revision: u64,
        current: bool,
    },
}
