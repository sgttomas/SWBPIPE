//! DEL-03-13 negatives whose own inputs are kernel facts, outside the JSON solve domain.
use open_pipe_stress_frame_kernel::restraint_basis::{
    judge, BasisError, PublishedValue, RestraintBasis, SkewCode, SkewDirection, SkewRecordFacts,
    SkewStop,
};
use open_pipe_stress_product_physics::document_members::skew_code;

fn main() {
    let (overflow, direction, rows): (String, [f64; 3], [f64; 3]) =
        serde_json::from_reader(std::io::stdin()).unwrap();
    let x = overflow.parse::<f64>().unwrap();
    assert_eq!(x, f64::INFINITY);
    let refusal = judge(&SkewRecordFacts {
        authored: [x, 0., 0.],
        nonlinear_model: false,
    })
    .unwrap_err();

    let stop = SkewStop {
        node: 0,
        support_id: "stop".into(),
        direction: SkewDirection::new(direction).unwrap(),
    };
    let basis = RestraintBasis::build(1, &[], vec![stop], vec![]).unwrap();
    assert_eq!(
        basis.attribute(0, rows).unwrap_err(),
        BasisError::ReactionRange {
            node: 0,
            value: PublishedValue::AlongDirection
        }
    );
    serde_json::to_writer(
        std::io::stdout(),
        &[skew_code(refusal.code), skew_code(SkewCode::ReactionRange)],
    )
    .unwrap();
}
