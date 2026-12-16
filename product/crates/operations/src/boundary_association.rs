//! A spring hanger can take its acting direction from its stated stiffness.
use serde_json::Value;

pub(crate) fn variable_spring_hanger_admits_empty_restraints(support: &Value) -> bool {
    support.get("family").and_then(Value::as_str) == Some("variable_spring_hanger")
        && support
            .pointer("/hanger/stiffness/dof")
            .and_then(Value::as_str)
            .is_some_and(|dof| ["UX", "UY", "UZ"].contains(&dof))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_an_explicit_spring_translation_can_stand_in_for_a_restraint() {
        for direction in ["UX", "UY", "UZ", "UY ", "RX", "", "uy"] {
            let record =
                json!({"family":"variable_spring_hanger","hanger":{"stiffness":{"dof":direction}}});
            assert_eq!(
                variable_spring_hanger_admits_empty_restraints(&record),
                ["UX", "UY", "UZ"].contains(&direction)
            );
        }
        for record in [
            json!({}),
            json!({"family":"variable_spring_hanger"}),
            json!({"family":"rest","hanger":{"stiffness":{"dof":"UZ"}}}),
        ] {
            assert!(!variable_spring_hanger_admits_empty_restraints(&record));
        }
    }
}
