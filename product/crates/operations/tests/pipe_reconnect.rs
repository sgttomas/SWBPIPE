//! The moved pipe end is checked against the held topology. The opposite end and identity stay in place.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn stale_endpoints_cannot_displace_a_connection_made_in_the_same_batch() {
    trial(|t| {
        let change = t.example("reconnect_pipe_run");
        let mut stale = change.clone();
        stale["id"] = json!("stale");
        stale["arguments"]["connection"]["node"] = json!("turn-far");
        t.reject(json!([change, stale]));
        let prior = t.row("leg-in").clone();
        let other = t.row("leg-out").clone();
        let receipt = t.apply(change.clone());
        assert_eq!(receipt[0].records.len(), 1);
        assert_eq!(t.row("leg-in").text("to_node"), Some("bend-end"));
        assert_eq!(
            t.row("leg-in").fields["from_node"],
            prior.fields["from_node"]
        );
        assert_eq!(t.row("leg-out"), &other);
        t.reject(change);
        let mut restore = t.example("reconnect_pipe_run");
        restore["arguments"]["connection"]["previous"] = json!("bend-end");
        restore["arguments"]["connection"]["node"] = json!("turn");
        t.apply(restore);
        assert_eq!(t.row("leg-in").text("to_node"), Some("turn"));
    });
}

#[test]
fn a_reconnection_cannot_collapse_or_leave_an_unresolved_span() {
    trial(|t| {
        for target in ["origin", "unused-node", "unknown", "turn"] {
            let mut bad = t.example("reconnect_pipe_run");
            bad["arguments"]["connection"]["node"] = json!(target);
            t.reject(bad);
        }
    });
}
