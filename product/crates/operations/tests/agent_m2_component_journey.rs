//! Direct authoring of modifiers now includes the assistant on the same terms as the person.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn an_elbow_and_its_factors_can_be_entered_together_then_revised_by_identity() {
    trial(|t| {
        let bend = t.example("insert_component_symbol");
        let mut factors = t.example("create_intensification");
        factors["arguments"]["values"]["element"] = json!("elbow");
        t.apply(json!([bend, factors]));
        t.quantity("elbow", "flexibility_in_plane", 1.2, "1");
        t.quantity("factors", "out_of_plane", 1.5, "1");
        let adjust = fields(
            "bend",
            "elbow",
            json!({"flexibility_in_plane":q(1.78,"1"),"modifier_source":"Invented comparison"}),
        );
        let sif = fields(
            "intensification",
            "factors",
            json!({"in_plane":q(1.82,"1"),"out_of_plane":q(1.61,"1")}),
        );
        let receipt = t.apply(json!([adjust, sif]));
        for (i, id, key, value) in [
            (0, "elbow", "flexibility_in_plane", 1.78),
            (1, "factors", "in_plane", 1.82),
            (1, "factors", "out_of_plane", 1.61),
        ] {
            t.quantity(id, key, value, "1");
            let entry = &receipt[i].entries[key];
            assert_eq!(entry.source.author, t.actor);
            assert_eq!(entry.source.pending, t.actor == Author::Assistant);
            assert_eq!(t.row(id).fields[key].entered.as_ref(), Some(entry));
        }
        assert_eq!(
            t.row("elbow").text("modifier_source"),
            Some("Invented comparison")
        );
        let mut remove = t.example("delete_component");
        remove["arguments"]["target"] = json!("elbow");
        t.apply(remove);
        for id in ["elbow", "factors"] {
            assert!(t.model().get(id).is_none());
        }
        assert!(t.model().get("fitting").is_some());
    });
}
