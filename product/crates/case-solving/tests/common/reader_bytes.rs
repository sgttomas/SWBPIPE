//! The frozen readers include the Debug rendering of the structural residuals.
//! D-4 reproduces every byte. In the ordinary build, check changes in residuals
//! against their reported equations and preserve the surrounding bytes.

const ROW: &str = "ResidualRow { ";

pub fn compare(frozen: &str, current: &str) {
    if cfg!(swbpipe_replay) || frozen == current {
        assert!(frozen == current, "historical reader bytes changed");
        return;
    }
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
