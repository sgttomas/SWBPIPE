use open_pipe_stress_units::{canonical_unit, catalog, convert};
use serde_json::json;
use std::io;

fn main() {
    let inputs: Vec<u64> = serde_json::from_reader(io::stdin()).unwrap();
    for &unit in catalog() {
        let dimension = unit.definition().dimension;
        let si = canonical_unit(dimension).unwrap();
        assert!(catalog().contains(&si));
        let conversions: Vec<_> = inputs
            .iter()
            .map(|bits| {
                let value = f64::from_bits(*bits);
                let to_si = convert(value, unit, si).unwrap();
                let from_si = convert(value, si, unit).unwrap();
                assert!(to_si.is_finite() && from_si.is_finite());
                [to_si.to_bits(), from_si.to_bits()]
            })
            .collect();
        println!(
            "{}",
            json!([
                unit.catalog_id(),
                format!("{dimension:?}"),
                si.catalog_id(),
                conversions
            ])
        );
    }
}
