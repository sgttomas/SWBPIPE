//! Changing display units never converts a stored quantity.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn display_choice_does_not_rescale_the_force_or_change_its_authorship() {
    trial(|t| {
        let original = t.row("load").clone();
        for bad in ["mm", "kN ", "KN", ""] {
            t.reject(enter(
                "set_project_unit",
                "project",
                json!({"display_force":bad}),
            ));
        }
        t.apply(t.example("set_project_unit"));
        assert_eq!(t.row("project").text("display_force"), Some("kN"));
        assert_eq!(t.row("load"), &original);
        t.quantity("load", "force_y", 1000., "N");
    });
}
