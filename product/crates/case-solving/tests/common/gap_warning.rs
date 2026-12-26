//! The short warning that a recorded reply's whole gap report must become, derived without the solver.

const LEAD: &str = " retains source-bound ordinary binary64 mechanics for inspection only: strict-gap proof is unavailable (";

fn field<'a>(text: &'a str, name: &str) -> &'a str {
    text.split_once(name).unwrap_or_else(|| panic!("no {name}")).1.split([',', ' ']).next().unwrap()
}

// Why: Each equation has its own allowance, so the largest ratio need not be the nearest to failing.
fn nearest(report: &str, nodes: &[&str]) -> String {
    let rows = report.split("ResidualRow { ").skip(1).map(|row| {
        let number = |name: &str| field(row, name).parse::<f64>().unwrap();
        (field(row, "global_dof: ").parse::<usize>().unwrap(), number("guarded_ratio: "), number(" target: "))
    });
    let (dof, ratio, target) = rows.reduce(|a, b| if b.1 / b.2 > a.1 / a.2 { b } else { a }).expect("a free equation");
    let axis = ["UX", "UY", "UZ", "RX", "RY", "RZ"][dof % 6];
    format!("residual ratio {ratio:.2e} of {target:.2e} allowed, at {}:{axis}", nodes[dof / 6])
}

/// `raw` with each whole report replaced, and how many there were.
pub fn shortened(raw: &str, nodes: &[&str]) -> (String, usize) {
    let (mut text, mut count) = (raw.to_string(), 0);
    while let Some(at) = text.find(LEAD) {
        let body = &text[at + LEAD.len()..];
        let (reason, _) = body.split_once("). Ordinary original-system").unwrap();
        let (solve, balance) = body.split_once("; ordinary selected-state equilibrium: ProductEquilibriumReport { ").unwrap();
        // Why: The report ends the message, and its own quotes are escaped.
        let (balance, _) = balance.split_once(" }\"").unwrap();
        let end = at + LEAD.len() + solve.len() + "; ordinary selected-state equilibrium: ProductEquilibriumReport { ".len() + balance.len() + 2;
        let short = format!(
            " has a gap support whose open or closed state could not be confirmed by an exact comparison ({reason}). The ordinary checks of equilibrium, support states, contact and sliding passed. Use the results of this case for inspection only. Structural solve quality: {}. Reciprocal condition estimate: {}, sensitive below 1.49e-8. Equation nearest its allowance: {}. Refinement steps: {}. Equilibrium in the final support states, equation nearest its allowance: {}.",
            field(solve, " quality: "), field(solve, "reciprocal_condition_estimate: "), nearest(solve, nodes),
            field(solve, "refinement_attempts: "), nearest(balance, nodes),
        );
        text.replace_range(at..end, &short);
        count += 1;
    }
    (text, count)
}
