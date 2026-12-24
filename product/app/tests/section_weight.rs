//! Selecting a weight source must not generate a second copy of an applied action.
pub mod support;
use support::*;
use swbpipe_case_solving::{PreviewSolverMode, solve_straight_model};

fn study(list: &Capabilities, saved: Option<Value>) -> Model {
    let session = start(list, properties());
    command(&session, None, "apply_changes", &construction()).unwrap();
    let mut data = json!(session.current().1.records());
    let mut records = data["records"].take();
    let field =
        |value: Value| json!({"entered":{"value":value, "source":data["project"]["source"]}});
    for row in records.as_array_mut().unwrap() {
        if row["kind"] == "material" {
            row["fields"]["density"] = field(q(7850., "kg/m^3"));
        }
        if row["kind"] == "pipe" {
            if let Some(ref value) = saved {
                row["fields"]["section_weight"] = field(value.clone());
                row["fields"]["imported_weight"] = field(q(42., "kg/m"));
            } else {
                row["fields"]["bare_basis"] = field(json!("from_section"));
                row["fields"]["conversion_basis"] = field(json!("mass_per_length"));
                row["fields"]["conversion_gravity"] = field(q(9.80665, "m/s^2"));
            }
        }
    }
    data["records"] = records;
    Model::open(&data.to_string()).unwrap()
}

fn choose(list: &Capabilities, cached: Option<Value>, basis: &str) {
    let model = study(list, cached);
    let input = json!({"target":"pipe", "basis":"from_section", "gravity":q(9.8,"m/s^2")});
    for assistant in [false, true] {
        let session = start(list, model.clone());
        let client = session.begin("client", "R").unwrap();
        command(
            &session,
            assistant.then_some(&client),
            &operations().operation("choose_bare_weight").unwrap().name,
            &request(input.clone(), 1),
        )
        .unwrap();
        let opened = Model::open(session.current().1.stored()).unwrap();
        let member = opened.get("pipe").unwrap();
        for key in ["section_weight", "imported_weight"] {
            assert_eq!(
                member.fields.get(key),
                model.get("pipe").unwrap().fields.get(key)
            );
        }
        assert_eq!(member.text("bare_basis"), Some("from_section"));
        assert_eq!(member.text("conversion_basis"), Some(basis));
        assert_eq!(member.quantity("conversion_gravity").unwrap().value, 9.8);
        let request = opened.straight_static_input().unwrap();
        assert_eq!(
            request["model"]["load_cases"][0]["primitive_loads"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let reply = solve_straight_model(&opened, PreviewSolverMode::SparseInteractive).unwrap();
        assert_eq!(reply.status.mechanics, "MECHANICS_SOLVED");
        assert!(!reply.results.is_empty());
    }
}

#[test]
fn the_mass_basis_of_an_opened_section_does_not_need_a_duplicate_line_weight() {
    choose(&catalogue(), None, "mass_per_length");
}

#[test]
fn a_selected_section_weight_keeps_its_units_and_the_unused_import() {
    let list = catalogue();
    choose(&list, Some(q(46.8, "kg/m")), "mass_per_length");
    choose(&list, Some(q(459., "N/m")), "force_per_length");
}
