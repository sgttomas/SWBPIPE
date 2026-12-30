mod common;

use common::{case, model, outcome, reasons, record};
use open_pipe_stress_canonical_json::model::Model;
use swbpipe_results::reader::{Basis, Builder, Frame, Held, Identity, Kinds, Metadata, Row};
use swbpipe_rules::expression_evaluator::{BinaryOperator, Expression};
use swbpipe_rules::pack_file;
use swbpipe_rules::rule_check_runner::Standing::{Exceeding, Within};
use swbpipe_rules::rule_pack_document::decode_expression;

fn example() -> pack_file::Pack {
    pack_file::decode(
        "invented_demo.json",
        include_bytes!("../examples/invented_demo.json"),
    )
    .unwrap()
}

#[test]
fn the_example_takes_the_square_root_of_a_sum_of_squares() {
    let pack = example();
    let formula = &pack.document()["formula_declarations"][0];
    let ast = &formula["declaration_payload"]["expression_ast"];
    let Expression::Root { degree: 2, operand } = decode_expression(ast).unwrap() else {
        panic!("expected a square root");
    };
    let Expression::Binary {
        operator: BinaryOperator::Add,
        left,
        right,
    } = *operand
    else {
        panic!("expected a sum");
    };
    for (term, input) in [(left, "dx"), (right, "dy")] {
        let Expression::Power { base, exponent } = *term else {
            panic!("expected a power");
        };
        assert_eq!(*base, Expression::VariableRef(input.into()));
        assert!(matches!(*exponent, Expression::Literal(number) if number.value == 2.0));
    }
}

fn displacements(model: &Model, readings: &[(&str, &str, &str, f64)]) -> Held {
    let kinds = Kinds::from_resources([
        include_str!("../../results/kinds/global_nodal_displacement_x.json").into(),
        include_str!("../../results/kinds/global_nodal_displacement_y.json").into(),
    ])
    .unwrap();
    let context = r#"{"diagnostics":[]}"#.to_owned();
    let mut rows = Builder::with_context(readings.len(), usize::MAX, context).unwrap();
    for &(case, node, axis, value) in readings {
        rows.push(Row {
            id: format!("{case}-{node}-{axis}"),
            kind: format!("global_nodal_displacement_{axis}"),
            value: Some(value),
            unit: "mm".into(),
            entity_ref: node.into(),
            basis_ref: Some(Basis::new("load_case", case)),
            source_result_refs: Vec::new(),
            metadata: Some(Metadata {
                component: format!("nodal_displacement_{axis}"),
                coordinate_system: "global".into(),
                location: "node".into(),
                basis: "solved_from_global_linear_system".into(),
                sign_convention: format!("Positive along {axis}"),
            }),
            component_body: None,
        })
        .unwrap();
    }
    let identity = Identity {
        solve: "invented".into(),
        state: model.state_id(),
        revision: 1,
    };
    let frame = Frame::open(rows.finish().unwrap()).unwrap();
    Held::new(identity, frame, kinds.into()).unwrap()
}

#[test]
fn the_same_example_checks_every_node_of_only_the_blue_cases_in_two_models() {
    let pack = example();
    for (blue, other, x, y) in [("A", "B", 3.0, 4.0), ("C", "D", 6.0, -8.0)] {
        let model = model(vec![
            case("case", other, "Blue sky"),
            case("case", blue, "Blue"),
            record("node", "first", &[]),
            record("node", "second", &[]),
            record("node", "third", &[]),
        ]);
        let held = displacements(
            &model,
            &[
                (other, "first", "x", 12.0),
                (other, "first", "y", 5.0),
                (blue, "first", "x", x),
                (blue, "first", "y", y),
                (blue, "second", "x", -4.0),
                (blue, "second", "y", 0.0),
                (blue, "third", "x", 1.0),
            ],
        );
        let run = pack.evaluate(&model, &held, &[]).unwrap().evaluation;
        assert_eq!(run.rule_pack, "Invented planar movement");
        assert_eq!(run.rules.len(), 1);
        assert_eq!(run.evaluations.len(), 3);
        for (evaluation, node) in run.evaluations.iter().zip(["first", "second", "third"]) {
            let basis = evaluation.basis.as_ref().unwrap();
            assert_eq!(basis.ref_type, "load_case");
            assert_eq!(basis.ref_id, blue);
            assert_eq!(evaluation.places[0].entity_ref, node);
        }
        for (evaluation, mm) in run.evaluations.iter().zip([x.hypot(y), 4.0]) {
            let result = outcome(evaluation);
            let value = result.value.as_ref().unwrap();
            let limit = result.limit.as_ref().unwrap();
            assert_eq!((value.value, value.unit.as_str()), (mm, "mm"));
            assert_eq!((limit.value, limit.unit.as_str()), (5.0, "mm"));
            assert_eq!(result.standing, if mm <= 5.0 { Within } else { Exceeding });
        }
        assert_eq!(
            reasons(&run.evaluations[2]),
            [("RULE_SOLVER_RESULT_ROW_MISSING", "dy")]
        );
    }
}
