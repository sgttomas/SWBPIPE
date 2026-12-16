//! Insert the tangent bend in an L and verify the two joins and the retained physical inputs.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn a_right_angle_corner_has_one_radius_of_setback_on_each_leg() {
    trial(|t| {
        let insert = t.example("insert_bend_at_corner");
        for invalid in [q(5., "m"), q(0., "mm"), q(100., "Pa")] {
            let mut bad = insert.clone();
            bad["arguments"]["corner"]["radius"] = invalid;
            t.reject(bad);
        }
        t.apply(insert);
        assert!(t.model().get("turn").is_none());
        assert_eq!(t.row("leg-in").text("to_node"), Some("tangent-in"));
        assert_eq!(t.row("sweep").text("from_node"), Some("tangent-in"));
        assert_eq!(t.row("sweep").text("to_node"), Some("tangent-out"));
        assert_eq!(t.row("leg-out").text("from_node"), Some("tangent-out"));
        t.quantity("sweep", "radius", 500., "mm");
        t.quantity("sweep", "flexibility_in_plane", 1.3, "1");
        t.quantity("sweep", "flexibility_out_of_plane", 1.1, "1");
        let a = t.row("tangent-in").quantity("x").unwrap();
        let b = t.row("tangent-out").quantity("y").unwrap();
        assert_eq!(a.unit, "mm");
        assert_eq!(b.unit, "m");
        assert!((a.value - 4500.).abs() < 1e-10);
        assert!((b.value - 0.5).abs() < 1e-13);
    });
}
