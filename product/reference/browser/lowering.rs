//! Observe condition application in a disposable build of the actual admission and solve entries.
use crate::{
    run_linear_static_preview_value_with_mode, LinearStaticPreviewRequest, LoadTargetInput,
    PreviewModel, PreviewSolverMode,
};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::io::{BufRead, Write};

thread_local! {
    static OBSERVED: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

pub(super) struct Before {
    case: String,
    length: usize,
    resolved: bool,
    wind: bool,
}

pub(super) fn before(model: &PreviewModel) -> Vec<Before> {
    model
        .load_cases
        .iter()
        .map(|case| Before {
            case: case.id.clone(),
            length: case.primitive_loads.len(),
            resolved: model.pressure_contract.is_none() && case.condition_use.is_some(),
            wind: case
                .condition_use
                .as_ref()
                .and_then(|use_| use_.wind_exposure)
                == Some(true),
        })
        .collect()
}

pub(super) fn after(model: &PreviewModel, start: Vec<Before>) {
    assert_eq!(model.load_cases.len(), start.len());
    let mut applied = Vec::new();
    for (case, prior) in model.load_cases.iter().zip(start) {
        assert_eq!(case.id, prior.case);
        let added = &case.primitive_loads[prior.length..];
        if !prior.resolved {
            assert!(added.is_empty());
            continue;
        }
        let records: Vec<_> = added.iter().map(|load| {
            let LoadTargetInput::Element { pipe } = &load.target else {
                panic!("generated action was not applied to an element");
            };
            json!({"id":load.id, "category":load.category,"target":{"type":"element","pipe":pipe},
                   "direction":load.direction,"magnitude":{"unit":load.magnitude.unit,"value":load.magnitude.value},
                   "dimension":load.dimension,"provenance":load.provenance})
        }).collect();
        let exposure = if prior.wind {
            case.equivalent_static
                .as_ref()
                .and_then(|item| item.wind.as_ref())
                .map(|wind| &wind.exposed_pipe_refs)
        } else {
            None
        };
        applied.push(json!({"case_id":case.id,"generated_primitive_loads":records,"wind_exposed_pipe_refs":exposure}));
    }
    OBSERVED.with(|held| held.borrow_mut().push(Value::Array(applied)));
}

fn observations() -> Vec<Value> {
    OBSERVED.with(|held| held.take())
}

#[test]
fn actual_case_inputs() {
    let mut output = std::io::stdout().lock();
    writeln!(output, "\nSWBPIPE-ADMISSION").unwrap();
    output.flush().unwrap();
    let mut inputs = 0;
    for frame in std::io::stdin().lock().lines() {
        let model: Value = serde_json::from_str(&frame.unwrap()).unwrap();
        let request = json!({"model":model,"materials":[]});
        let checks = LinearStaticPreviewRequest::solve_input_checks_value(request.clone())
            .map(|result| result.before_formation);
        let before = observations();
        let outcomes = [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ]
        .map(|mode| {
            let solved = run_linear_static_preview_value_with_mode(request.clone(), mode).map(
                |result| json!({"status":result.status.mechanics,"diagnostics":result.diagnostics}),
            );
            (solved, observations())
        });
        serde_json::to_writer(&mut output, &(checks, before, outcomes)).unwrap();
        writeln!(output).unwrap();
        output.flush().unwrap();
        inputs += 1;
    }
    assert!(inputs > 0);
}
