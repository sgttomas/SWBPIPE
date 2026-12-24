//! Evaluate the working rule pack on a held solve, for the person and the assistant alike.
use super::{Answer, Context, Implementation, Registration, Request};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use swbpipe_model_records::binary64::engineering::Canonical;
use swbpipe_rules::rule_check_runner::{Evaluation, Kind, PackEvaluation, RunInput, evaluate_rule_pack};

const MOST_ROWS: usize = 500;

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Read(evaluate),
        integers: &[&["query", "offset"], &["query", "limit"]],
    }
}

// Why: A page of the same evaluation must not evaluate the pack again.
#[derive(Default)]
struct Held(Option<(String, String, PackEvaluation, Vec<usize>)>);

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
    #[serde(flatten)]
    evaluation: &'a Evaluation,
    #[serde(skip_serializing_if = "Option::is_none")]
    without_a_ratio: Option<String>,
}

fn evaluate(context: Context<'_>, request: &Request) -> Answer {
    let args = &request.arguments;
    let job = args["solve"].as_str().ok_or("Name a solve")?;
    let revision = args["revision"].as_u64().ok_or("Name the solved revision")?;
    let query: Query = serde_json::from_value(args["query"].clone()).map_err(|error| error.to_string())?;
    if query.limit == 0 || query.limit > MOST_ROWS {
        return Err(format!("Ask for 1 to {MOST_ROWS} rows"));
    }
    let pack = (context.pack)();
    let content = &pack["content"];
    if !content.is_object() {
        return Err("No rule pack is open".into());
    }
    let identity = Canonical::parse(&content.to_string())?.sha256();
    let held = &mut context.state.get::<Held>().0;
    let (current, pack_revision) = (revision == context.revision, context.pack_revision);
    (context.source)(job, revision, &mut |source, result| {
        if !held.as_ref().is_some_and(|(solve, of, ..)| solve == job && *of == identity) {
            // Why: The earlier evaluation is let go before the next takes its place in memory.
            *held = None;
            let run = result.with_reader(context.catalogue.kinds.clone(), |results| {
                evaluate_rule_pack(RunInput { pack: content, model: source, results, library_values: &[] })
            })?;
            let order = run.worst_first();
            *held = Some((job.to_string(), identity.clone(), run, order));
        }
        let (_, _, run, order) = held.as_ref().unwrap();
        let shown = |at: &&usize| query.show.as_ref().is_none_or(|show| show.contains(&run.evaluations[**at].kind()));
        let rows = order.iter().filter(shown).skip(query.offset).take(query.limit).map(|&position| {
            let evaluation = &run.evaluations[position];
            Row { position, kind: evaluation.kind(), evaluation, without_a_ratio: evaluation.without_a_ratio() }
        });
        let summary = run.summary();
        Ok(json!({
            "solve": job,
            "revision": revision,
            "current": current,
            "model_state": run.model_state,
            "pack": {
                "name": run.rule_pack, "id": run.rule_pack_id, "revision": pack_revision,
                "sha256": identity, "status": "draft", "relations": run.relations,
            },
            "summary": {
                "within": summary.within,
                "exceeding": summary.exceeding,
                "without_an_outcome": summary.without_an_outcome,
                "governing": summary.governing,
                "statements": summary.statements(),
            },
            "total": order.iter().filter(shown).count(),
            "rows": rows.map(crate::wire::value).collect::<Vec<Value>>(),
        }))
    })
}
