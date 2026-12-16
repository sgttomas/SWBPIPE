//! Deleting an expression removes its own terms in a reversible change and respects incoming references.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn delete_a_nested_sum_top_down_and_restore_each_term_at_its_position() {
    trial(|t| {
        let outer = t.example("create_combination");
        let nested = create(
            "create_combination_term",
            "inner",
            json!({"combination":"difference","operand":"total","factor":q(-1.,"1")}),
        );
        let term = t.example("create_combination_term");
        t.apply(json!([outer, nested, term]));
        let remove = t.example("delete_combination");
        let first = call("delete_combination", "difference");
        t.reject(json!([remove, first]));
        let receipt = t.apply(json!([first, remove]));
        assert_eq!(receipt[0].records.len(), 2);
        assert_eq!(receipt[1].records.len(), 3);
        for id in ["difference", "inner", "total", "first-term", "second-term"] {
            assert!(t.model().get(id).is_none());
        }
        for id in ["case", "base-case"] {
            assert_eq!(t.row(id).kind, "case");
        }
    });
}

#[test]
fn removal_of_one_term_keeps_the_parent_and_the_other_factor() {
    trial(|t| {
        let mut change = t.example("create_combination_term");
        change["arguments"]["values"]["factor"] = q(-1e80, "1");
        t.apply(change);
        t.apply(t.example("delete_combination_term"));
        assert_eq!(t.row("total").text("method"), Some("algebraic"));
        t.quantity("second-term", "factor", -1e80, "1");
        t.reject(t.example("delete_combination_term"));
    });
}
