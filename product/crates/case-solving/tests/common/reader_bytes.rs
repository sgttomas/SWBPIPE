//! The frozen readers include the Debug rendering of the structural residuals.
//! D-4 reproduces every byte. The ordinary build states the same checks in a
//! short message. Compare its case, quality and gap finding with the frozen
//! report, and every other byte. Where a residual is still printed, check it
//! against its reported equation.

const ROW: &str = "ResidualRow { ";

pub fn compare(frozen: &str, current: &str) {
    if cfg!(swbpipe_replay) || frozen == current {
        assert!(frozen == current, "historical reader bytes changed");
        return;
    }
    let (frozen, current) = (&stated(frozen), &stated(current));
    let mut old = frozen.split(ROW);
    let mut new = current.split(ROW);
    assert!(old.next() == new.next(), "change before the first residual");
    for part in old {
        let (before, rest) = part.split_once(" }").unwrap();
        let (after, tail) = new.next().unwrap().split_once(" }").unwrap();
        assert!(rest == tail, "change outside a residual");
        if before != after {
            let old = check(before);
            let new = check(after);
            assert_eq!(old.identity, new.identity);
            // Why: The original guard must also accept the new residual on the same normalized scale.
            assert!(new.ratio <= old.target && old.ratio <= new.target);
            assert!((new.denominator - old.denominator).abs() <= old.target * old.denominator);
            if old.identity.2.contains("radix mantissas") || old.denominator == 0.0 {
                assert_eq!(old.operations, new.operations);
            }
        }
    }
    assert!(new.next().is_none(), "unexpected additional residual");
}

struct Checked<'a> {
    identity: (&'a str, &'a str, &'a str),
    denominator: f64,
    operations: usize,
    target: f64,
    ratio: f64,
}

fn check(row: &str) -> Checked<'_> {
    let mut fields = row.split(", ");
    let mut read = |name: &str| {
        let (key, value) = fields.next().unwrap().split_once(": ").unwrap();
        assert_eq!(key, name);
        value
    };
    let number = |value: &str| {
        let x = value.parse::<f64>().unwrap();
        assert!(x.is_finite());
        x
    };
    let dof = read("global_dof");
    let residual = number(read("residual"));
    let denominator = number(read("denominator"));
    let exponent = read("row_scale_exponent");
    let r = number(read("normalized_residual"));
    let d = number(read("normalized_denominator"));
    let allowance = number(read("normalized_evaluation_allowance"));
    let basis = read("normalization_basis");
    let operations = read("operation_count").parse::<usize>().unwrap();
    let physical = number(read("evaluation_allowance"));
    let ratio = number(read("guarded_ratio"));
    let target = number(read("target"));
    assert_eq!(read("passed"), "true");
    assert!(fields.next().is_none());

    // Why: Both structural checks use the same guarded residual with a row-specific operation count.
    let scale = 2.0_f64.powi(exponent.parse().unwrap());
    assert_eq!([residual, denominator, physical], [r * scale, d * scale, allowance * scale]);
    let x = operations as f64 * (f64::EPSILON / 2.0);
    assert!(operations >= 2 && x < 1.0 && d >= 0.0);
    let g = x / (1.0 - x);
    assert_eq!(allowance, g * d / (1.0 - g));
    assert_eq!(target, 64.0 * g);
    if d == 0.0 {
        assert_eq!((r, ratio), (0.0, 0.0));
    } else {
        assert_eq!(ratio, (r.abs() / d + g / (1.0 - g)) * (1.0 + g) * (1.0 + 4.0 * f64::EPSILON));
    }
    assert!(ratio <= target);
    Checked { identity: (dof, exponent, basis), denominator: d, operations, target, ratio }
}

const CHECKED: [(&str, &str); 2] = [
    ("M03-INTEGRITY-v1 represented original-equation structural evidence for load case ", "engineering qualification is claimed."),
    ("M03-INTEGRITY-v1 numerical checks of load case ", "component or stress is acceptable."),
];
const GAP: [(&str, &str); 4] = [
    (" selected represented-exact-ratio global displacement", "exact gap"),
    (" has a gap support whose open or closed state was decided by an exact comparison", "exact gap"),
    (" retains source-bound ordinary binary64 mechanics for inspection only: strict-gap proof is unavailable (", "unproven gap "),
    (" has a gap support whose open or closed state could not be confirmed by an exact comparison (", "unproven gap "),
];

/// Reduce both forms of a case's numerical report to what they must agree on.
pub fn stated(raw: &str) -> String {
    let mut text = raw.to_string();
    let quality = |part: &str| {
        let rest = part.split_once("quality: ").expect("a stated quality").1;
        rest.split(|c: char| !c.is_alphanumeric()).next().unwrap().to_string()
    };
    for (form, (start, end)) in CHECKED.into_iter().enumerate() {
        while let Some(at) = text.find(start) {
            let body = at + start.len();
            let stop = body + text[body..].find(end).expect("the end of the report") + end.len();
            let part = &text[body..stop];
            assert!(form == 0 || part.len() < 1_000, "long message: {part}");
            let case = part.split([':', '.']).next().unwrap();
            let kept = if form == 0 { part.split_once(": StructuralReport {").unwrap().0 } else { part.split_once(". Structural solve ").unwrap().0 };
            assert!(kept.starts_with(case));
            let token = format!("<checked {kept}, {}>", quality(part));
            text.replace_range(at..stop, &token);
        }
    }
    for (form, (start, name)) in GAP.into_iter().enumerate() {
        while let Some(at) = text.find(start) {
            let body = at + start.len();
            let mut stop = body;
            // Why: The report ends its JSON string, and its own quotes are escaped.
            while text.as_bytes()[stop] != b'"' {
                stop += if text.as_bytes()[stop] == b'\\' { 2 } else { 1 };
            }
            let part = &text[body..stop];
            assert!(form % 2 == 0 || part.len() < 2_000, "long message: {part}");
            let reason = if form < 2 { "" } else { part.split_once("). ").unwrap().0 };
            let token = format!(" <{name}{reason}, {}>", quality(part));
            text.replace_range(at..stop, &token);
        }
    }
    text
}
