//! Keep original reader inputs, row identities and publications bound to the
//! frozen bytes. Compare the separately measured changes in the ordinary build.
use serde_json::Value;

#[path = "reader_bytes.rs"]
mod reader_bytes;

pub fn compare(
    frozen: &str,
    mut current: Value,
    residual_cases: &[usize],
    zero_rows: &[(usize, &str, &str, usize)],
) {
    let bytes = |v: &Value| serde_json::to_string_pretty(v).unwrap() + "\n";
    if cfg!(swbpipe_replay) {
        assert!(frozen == bytes(&current), "historical reader corpus changed");
        return;
    }
    let mut original: Value = serde_json::from_str(frozen).unwrap();
    assert!(frozen == bytes(&original));
    let mut counts = vec![0; zero_rows.len()];
    let old = original["cases"].as_array_mut().unwrap();
    let new = current["cases"].as_array_mut().unwrap();
    assert_eq!(old.len(), new.len());
    for (index, (a, b)) in old.iter_mut().zip(new).enumerate() {
        if !residual_cases.contains(&index) {
            assert!(bytes(a) == bytes(b), "unaffected publication {index} changed");
            continue;
        }
        let rows = a["envelope"]["results"].as_array_mut().unwrap();
        let live = b["envelope"]["results"].as_array_mut().unwrap();
        assert_eq!(rows.len(), live.len());
        for (before, after) in rows.iter_mut().zip(live) {
            if before["value"] == after["value"] {
                continue;
            }
            let slot = zero_rows.iter().position(|&(i, case, member, _)| {
                index == i && before["basis_ref"]["ref_id"] == case && before["entity_ref"] == member
            }).unwrap_or_else(|| panic!("unexpected change in {index} to {}", before["id"]));
            // Why: Both readings and their difference must fit the absolute part of CON-01 alone.
            let (factor, floor) = match before["unit"].as_str().unwrap() {
                "N" | "N*m" => (1.0, 1e-4),
                "m" | "rad" => (1.0, 1e-12),
                "MPa" => (1e6, 0.1),
                other => panic!("unexpected unit {other}"),
            };
            let x = before["value"].take().as_f64().unwrap();
            let y = after["value"].take().as_f64().unwrap();
            assert!((x.abs() + y.abs()) * factor <= floor, "{}: {x} to {y}", before["id"]);
            assert_eq!(before, after);
            counts[slot] += 1;
        }
    }
    for (observed, expected) in counts.into_iter().zip(zero_rows) {
        assert_eq!(observed, expected.3, "{expected:?}");
    }
    reader_bytes::compare(&bytes(&original), &bytes(&current));
}
