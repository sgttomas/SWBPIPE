//! Save the outcomes a person sees as a CSV file, in the words and the order of the table.
use super::evaluate_rules::{Evaluated, evaluated};
use super::prepare_result_table::{SaveAdmission, save_new};
use super::{Answer, Choice, Context, Dialog, Implementation, Registration, Request, Save};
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

fn chosen(held: &Evaluated, args: &Value) -> Result<Vec<usize>, String> {
    let query: Query = serde_json::from_value(args["query"].clone()).map_err(|error| error.to_string())?;
    if args["evaluated_pack"].as_str() != Some(&held.sha256) {
        return Err("The rule pack has changed. Look at its outcomes before saving.".into());
    }
    Ok(held.shown(query.show.as_ref()))
}

fn save(held: &Evaluated, order: &[usize], admission: &SaveAdmission, choose: &dyn Fn() -> Choice) -> Answer {
    let run = &held.run;
    let about = [
        ("Rule pack", run.rule_pack.clone()),
        ("Rule pack status", "draft".into()),
        ("Rule pack SHA-256", held.sha256.clone()),
        ("Solve", held.solve.clone()),
        ("State", run.model_state.clone()),
        ("Revision", held.revision.to_string()),
        ("Rounding", "6 significant digits, except inputs".into()),
    ];
    let saved = save_new(admission, choose, order.len(), |mut file| run.write_csv(&about, order, &mut file))?;
    Ok(saved.map_or(Value::Null, |(file_name, byte_count)| json!({
        "outcome": "saved", "identity": held.identity(), "pack": held.sha256,
        "file_name": file_name, "rows": order.len(), "byte_count": byte_count,
    })))
}

fn prepare(mut context: Context<'_>, request: &Request) -> Result<Save, String> {
    let admission = context.state.tables().admission.clone();
    let mut found = None;
    evaluated(&mut context, &request.arguments, &mut |_, held| {
        found = Some((held.clone(), chosen(held, &request.arguments)?));
        Ok(Value::Null)
    })?;
    let (held, order) = found.ok_or("Evaluate the rule pack before saving")?;
    Ok(Box::new(move |choose| save(&held, &order, &admission, choose)))
}

#[cfg(feature = "native-smoke")]
impl<D: open_pipe_stress_operation_applier::editor::Document + serde::Serialize> crate::Session<'_, D> {
    /// Supply the native file choice for an isolated export trial.
    pub fn native_smoke_save_outcomes(
        &self,
        raw: &str,
        choose: &dyn Fn() -> Choice,
    ) -> Answer {
        self.window_with_chooser(module_path!().rsplit("::").next().unwrap(), raw, choose)
    }
}
