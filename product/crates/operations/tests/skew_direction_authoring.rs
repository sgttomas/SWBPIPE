//! Retain the original scale of a support direction while changing its orientation.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn a_skew_guide_keeps_the_dimensionless_vector_as_given() {
    trial(|t| {
        let mut edit = t.example("update_support");
        let values = &mut edit["arguments"]["values"];
        values["direction_x"] = q(0., "1");
        values["direction_y"] = q(3., "1");
        values["direction_z"] = q(-4., "1");
        let mut bad = edit.clone();
        bad["arguments"]["values"]["direction_z"] = q(-4., "mm");
        t.reject(bad);
        t.apply(edit.clone());
        t.quantity("support", "direction_y", 3., "1");
        t.quantity("support", "direction_z", -4., "1");
        let existing = t.row("support").fields["direction_z"].clone();
        edit["arguments"]["values"]["direction_y"] = q(-3., "1");
        t.apply(edit);
        t.quantity("support", "direction_y", -3., "1");
        assert_eq!(t.row("support").fields["direction_z"], existing);
    });
}
