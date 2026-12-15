#![cfg(test)]

//! A section's allowance is an explicit input and remains separate from pressure treatment.
use crate::editor::{Catalogue, Editor};
use open_pipe_stress_canonical_json::model::{Author, Model};
use serde_json::json;
use std::path::Path;

#[path = "../tests/support/editor.rs"]
mod fixture;

fn declarations() -> Catalogue {
    Catalogue::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations")).unwrap()
}

#[test]
fn pressure_selection_writes_no_allowance_on_an_unanswered_section() {
    let list = declarations();
    for actor in [Author::Person, Author::Assistant] {
        let model = fixture::document();
        assert!(model
            .get("section")
            .unwrap()
            .entered("corrosion_allowance")
            .is_none());
        for shear in ["euler_bernoulli", "timoshenko_annulus_energy_v1"] {
            let mut editor = Editor::new(&list, model.clone(), ()).unwrap();
            let request=json!([
                {"id":"pressure","operation":"set_model_setting","arguments":{"target":"project","values":{"pressure_treatment":"exact_pressure_v3"}}},
                {"id":"shear","operation":"set_model_setting","arguments":{"target":"project","values":{"shear_model":shear}}}
            ]).to_string();
            let receipt = editor.apply(actor, "treatment", &request).unwrap();
            assert!(receipt.iter().all(|change| change.target == "project"));
            let reopened = Model::open(editor.model().stored()).unwrap();
            assert_eq!(reopened.records().project.text("shear_model"), Some(shear));
            assert_eq!(reopened.get("section"), model.get("section"));
            assert_eq!(reopened.records().records, model.records().records);
        }
    }
}

#[test]
fn wall_and_allowance_must_still_leave_material_after_every_step() {
    let list = declarations();
    let enter = |value: f64, unit: &str| {
        json!({"id":"corrosion","operation":"set_field",
        "arguments":{"record":"section","target":"section","values":{"corrosion_allowance":{"value":value,"unit":unit}}}})
    };
    for actor in [Author::Person, Author::Assistant] {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        for (value, unit) in [(0., "mm"), (0.1, "in"), (9.99, "mm")] {
            editor
                .apply(actor, "allowance", &enter(value, unit).to_string())
                .unwrap();
            let answer = editor
                .model()
                .get("section")
                .unwrap()
                .quantity("corrosion_allowance")
                .unwrap();
            assert_eq!((answer.value, answer.unit.as_str()), (value, unit));
        }
        let before = editor.model().stored().to_owned();
        for bad in [
            enter(10., "mm"),
            enter(0.01, "m"),
            enter(-0.1, "mm"),
            enter(1., "MPa"),
        ] {
            let request=json!([{"id":"label","operation":"rename_node","arguments":{"target":"node","values":{"name":"A"}}},bad]).to_string();
            assert!(editor.check(actor, "invalid", &request).is_err());
            assert!(editor.apply(actor, "invalid", &request).is_err());
            assert_eq!(editor.model().stored(), before);
        }
    }
}
