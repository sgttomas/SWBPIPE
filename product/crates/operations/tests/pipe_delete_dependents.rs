//! An existing dependent holds its pipe until it is explicitly removed.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn releasing_a_wind_span_or_condition_assignment_is_an_explicit_edit() {
    trial(|t| {
        let delete = call("delete_pipe_run", "bound-pipe");
        t.reject(delete.clone());
        let mut assign = t.example("assign_condition_set");
        assign["arguments"]["values"]["element"] = json!("bound-pipe");
        t.apply(assign);
        let wind = t.example("delete_wind_span");
        t.reject(json!([wind, delete]));
        assert!(t.model().get("wind-extent").is_some());
        let clear = call("assign_condition_set", "hot-pipe");
        t.apply(json!([wind, clear, delete]));
        for id in ["bound-pipe", "wind-extent", "hot-pipe"] {
            assert!(t.model().get(id).is_none());
        }
        assert!(t.model().get("bound-size").is_some());
    });
}
