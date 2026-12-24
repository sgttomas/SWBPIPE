//! Save the outcomes a person sees as a CSV file, in the words and the order of the table.
use super::{Context, Dialog, Implementation, Registration, Request, Save, evaluate_rules, prepare_result_table::save_new};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use swbpipe_rules::rule_check_runner::Kind;

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::ChooseSave(Dialog {
            title: "Save rule outcomes as CSV",
            file: "rule-outcomes.csv",
            filter: "CSV",
            extension: "csv",
            unavailable: "Save rule outcomes from the native window",
        }, prepare),
        integers: &[],
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    #[serde(default)]
    show: Option<BTreeSet<Kind>>,
}

fn prepare(mut context: Context<'_>, request: &Request) -> Result<Save, String> {
    let args = &request.arguments;
    let query: Query = serde_json::from_value(args["query"].clone()).map_err(|error| error.to_string())?;
    let admission = context.state.tables().admission.clone();
    let mut found = None;
    evaluate_rules::evaluated(&mut context, args, &mut |_, held| {
        found = Some(held.clone());
        Ok(Value::Null)
    })?;
    let held = found.ok_or("Evaluate the rule pack before saving")?;
    if args["pack"].as_str() != Some(&held.sha256) {
        return Err("The rule pack has changed. Look at its outcomes before saving.".into());
    }
    Ok(Box::new(move |choose| {
        let (run, order) = (&held.run, held.shown(query.show.as_ref()));
        let about = [
            ("Rule pack", run.rule_pack.clone()),
            ("Rule pack status", "draft".into()),
            ("Rule pack SHA-256", held.sha256.clone()),
            ("Solve", held.solve.clone()),
            ("State", run.model_state.clone()),
            ("Revision", held.revision.to_string()),
            ("Rounding", "6 significant digits, except inputs".into()),
        ];
        let saved = save_new(&admission, choose, order.len(), |mut file| run.write_csv(&about, &order, &mut file))?;
        let Some((file_name, byte_count)) = saved else { return Ok(Value::Null) };
        Ok(json!({
            "outcome": "saved", "solve": held.solve, "pack": held.sha256,
            "file_name": file_name, "rows": order.len(), "byte_count": byte_count,
        }))
    }))
}
