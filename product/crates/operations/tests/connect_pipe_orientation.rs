//! A new member needs an orientation the frame kernel can use.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn only_a_resolvable_direction_and_two_located_endpoints_can_form_a_member() {
    trial(|t| {
        for y in [0., 1e-16] {
            let mut parallel = t.example("connect_pipe_run");
            let fields = &mut parallel["arguments"]["values"];
            fields["local_y_x"] = q(1., "1");
            fields["local_y_y"] = q(y, "1");
            t.reject(json!([t.example("create_node"), parallel]));
            assert!(t.model().get("outlet").is_none());
        }
        let mut broken = t.example("connect_pipe_run");
        broken["arguments"]["values"]["from_node"] = json!("unused-node");
        t.reject(broken);
        let mut oblique = t.example("connect_pipe_run");
        oblique["arguments"]["values"]["local_y_x"] = q(3., "1");
        oblique["arguments"]["values"]["local_y_y"] = q(4., "1");
        t.apply(oblique);
        t.quantity("span", "local_y_x", 3., "1");
        t.quantity("span", "local_y_y", 4., "1");
    });
}
