use open_pipe_stress_load_case_algebra::{
    evaluate_expression, AlgebraDimension, AlgebraExpression, AlgebraOperand, AlgebraOperation,
    AlgebraQuantity, AnalysisStatus, CombinationTerm, FindingCode,
};
use std::io::{self, BufRead};
fn main() {
    for (n, line) in io::stdin().lock().lines().enumerate() {
        let raw: Vec<_> = line
            .unwrap()
            .split_whitespace()
            .map(|word| {
                f64::from_bits(u64::from_str_radix(word.trim_start_matches("0x"), 16).unwrap())
            })
            .collect();
        if std::env::args().nth(1).as_deref() == Some("factors") {
            let pass = open_pipe_stress_load_case_algebra::factor_sum_within_unit_tolerance(
                raw.into_iter(),
            )
            .unwrap();
            println!("{n} {pass}");
            continue;
        }
        assert!(raw.len() % 2 == 0 && !raw.is_empty());
        let mut operands = Vec::new();
        let mut terms = Vec::new();
        for (i, pair) in raw.chunks_exact(2).enumerate() {
            let id = format!("t{i}");
            operands.push(AlgebraOperand::new(
                id.clone(),
                format!("s{i}"),
                AlgebraQuantity {
                    value: pair[1],
                    dimension: AlgebraDimension::Force,
                },
                vec![AnalysisStatus::MechanicsSolved],
            ));
            terms.push(CombinationTerm {
                operand_id: id,
                factor: pair[0],
            });
        }
        print!("{n}");
        for (expression, expected) in [
            (
                AlgebraExpression::AbsoluteSum {
                    terms: terms.clone(),
                },
                AlgebraOperation::AbsoluteSum,
            ),
            (AlgebraExpression::Srss { terms }, AlgebraOperation::Srss),
        ] {
            let result = evaluate_expression(&operands, &expression);
            assert_eq!(result.operation, expected);
            if let Some(value) = result.quantity {
                assert!(result.findings.is_empty() && value.value.is_finite());
                assert_eq!(value.dimension, AlgebraDimension::Force);
                print!(" 0x{:016x}", value.value.to_bits());
            } else {
                assert_eq!(result.findings.len(), 1);
                assert_eq!(result.findings[0].code, FindingCode::NonRepresentable);
                print!(" non_representable");
            }
        }
        println!();
    }
}
