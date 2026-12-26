//! Evaluate the working rule pack on a held solve, for the person and the assistant alike.
use super::{Answer, Context, Implementation, Registration, Request};
use crate::names::Names;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;
use swbpipe_model_records::binary64::engineering::Canonical;
use swbpipe_model_records::model::Model;
use swbpipe_results::reader::Identity;
use swbpipe_rules::rule_check_runner::{COLUMNS, Evaluation, Kind, PackEvaluation, RunInput, evaluate_rule_pack};

const MOST_ROWS: usize = 500;
pub(super) const ROUNDING: &str = "6 significant digits, except inputs";

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Read(evaluate),
        integers: &[&["query", "offset"], &["query", "limit"]],
    }
}

pub(super) struct Evaluated {
    pub solve: String,
    pub revision: u64,
    pub sha256: String,
    pub run: PackEvaluation,
    order: Vec<usize>,
}

impl Evaluated {
    pub fn new(solve: String, revision: u64, sha256: String, run: PackEvaluation) -> Self {
        let order = run.worst_first();
        Self { solve, revision, sha256, run, order }
    }

    pub fn identity(&self) -> Identity {
        Identity { solve: self.solve.clone(), state: self.run.model_state.clone(), revision: self.revision }
    }

    /// The place in the list of each evaluation of these kinds, worst first.
    pub fn shown(&self, show: Option<&BTreeSet<Kind>>) -> Vec<usize> {
        let asked = |at: &usize| show.is_none_or(|show| show.contains(&self.run.evaluations[*at].kind()));
        self.order.iter().copied().filter(asked).collect()
    }
}

// Why: A page or a file of the same evaluation must not evaluate the pack again.
#[derive(Default)]
struct Held(Option<Arc<Evaluated>>);

pub(super) fn evaluated(
    context: &mut Context<'_>,
    args: &Value,
    then: &mut dyn FnMut(&Model, &Arc<Evaluated>) -> Answer,
) -> Answer {
    let job = args["solve"].as_str().ok_or("Name a solve")?;
    let revision = args["revision"].as_u64().ok_or("Name the solved revision")?;
    let pack = (context.pack)();
    let content = &pack["content"];
    if !content.is_object() {
        return Err("No rule pack is open".into());
    }
    let sha256 = Canonical::parse(&content.to_string())?.sha256();
    let held = &mut context.state.get::<Held>().0;
    (context.source)(job, revision, &mut |source, result| {
        if !held.as_ref().is_some_and(|held| held.solve == job && held.sha256 == sha256) {
            // Why: The earlier evaluation is let go before the next takes its place in memory.
            *held = None;
            let run = result.with_reader(context.catalogue.kinds.clone(), |results| {
                evaluate_rule_pack(RunInput { pack: content, model: source, results, library_values: &[] })
            })?;
            *held = Some(Arc::new(Evaluated::new(job.into(), revision, sha256.clone(), run)));
        }
        then(source, held.as_ref().unwrap())
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    #[serde(default)]
    offset: usize,
    limit: usize,
    #[serde(default)]
    show: Option<BTreeSet<Kind>>,
}

#[derive(Serialize)]
struct Row<'a> {
    position: usize,
    kind: Kind,
    cells: [String; COLUMNS.len()],
    #[serde(flatten)]
    evaluation: &'a Evaluation,
}

fn evaluate(mut context: Context<'_>, request: &Request) -> Answer {
    let query: Query = serde_json::from_value(request.arguments["query"].clone()).map_err(|error| error.to_string())?;
    if query.limit == 0 || query.limit > MOST_ROWS {
        return Err(format!("Ask for 1 to {MOST_ROWS} rows"));
    }
    let (now, pack_revision) = (context.revision, context.pack_revision);
    evaluated(&mut context, &request.arguments, &mut |source, held| {
        let run = &held.run;
        let shown = held.shown(query.show.as_ref());
        let page = || shown.iter().skip(query.offset).take(query.limit).map(|&position| (position, &run.evaluations[position]));
        let rows = page().map(|(position, evaluation)| {
            crate::wire::value(Row { position, kind: evaluation.kind(), cells: run.cells(position), evaluation })
        });
        let places = page().flat_map(|(_, one)| &one.places).map(|place| place.entity_ref.as_str());
        let summary = run.summary();
        Ok(json!({
            "identity": held.identity(),
            "current": held.revision == now,
            "pack": {
                "name": run.rule_pack, "id": run.rule_pack_id, "revision": pack_revision,
                "sha256": held.sha256, "status": "draft", "rules": run.rules,
            },
            "summary": {
                "within": summary.within,
                "exceeding": summary.exceeding,
                "without_an_outcome": summary.without_an_outcome,
                "governing": summary.governing,
                "statements": summary.statements(),
            },
            "offset": query.offset,
            "total": shown.len(),
            "rounding": ROUNDING,
            "columns": COLUMNS,
            "rows": rows.collect::<Vec<Value>>(),
            "names": Names::places(source, places),
        }))
    })
}
