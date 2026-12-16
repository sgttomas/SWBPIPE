//! The held records and every staged result must pass the records validator.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn a_duplicate_or_padded_identity_cannot_persist_even_in_the_last_step() {
    trial(|t| {
        for id in ["node", "outlet ", " outlet", " ", "raw-pipe", "project"] {
            let mut bad = t.example("create_node");
            bad["arguments"]["target"] = json!(id);
            t.reject(json!([t.example("rename_line"), bad]));
        }
        assert!(t.row("line").text("name").is_none());
    });
}

#[test]
fn the_model_and_original_file_attributes_cannot_be_provided_by_the_operation() {
    trial(|t| {
        let before = t.row("support").kept.clone();
        let edit = t.example("update_support");
        for key in [
            "kept", "model", "document", "source", "approval", "accepted",
        ] {
            let mut bad = edit.clone();
            bad["arguments"][key] = serde_json::from_str(t.model().stored()).unwrap();
            t.reject(bad);
        }
        t.apply(edit);
        assert_eq!(t.row("support").kept, before);
        assert_eq!(t.row("support").text("node"), Some("end"));
    });
}
