use loads::{
    generate_seismic_equivalent_static_loads_beside_components,
    generate_wind_equivalent_static_loads, ElementExposedDiameter, ElementMassPerLength,
    EquivalentStaticAxisFactor, LoadDimension, LoadDirection, LoadTarget,
    SeismicEquivalentStaticBasis, WindEquivalentStaticBasis,
};
use open_pipe_stress_primitive_loads as loads;
use serde_json::{json, Value};

fn main() {
    let input: Value = serde_json::from_reader(std::io::stdin()).unwrap();
    let case = input["case"].as_str().unwrap();
    let entries = input["entries"].as_array().unwrap();
    let direction = match input["axis"].as_str().unwrap() {
        "x" => LoadDirection::GlobalX,
        "y" => LoadDirection::GlobalY,
        "z" => LoadDirection::GlobalZ,
        other => panic!("{other}"),
    };
    let factors = input["parameters"].as_array().unwrap();
    let (generated, findings) = if case == "load:RS-WIN" {
        let basis = WindEquivalentStaticBasis {
            load_case_ref: case.into(),
            pressure: factors[0].as_f64().unwrap(),
            shape_factor: factors[1].as_f64().unwrap(),
            direction,
        };
        let exposed: Vec<_> = entries
            .iter()
            .map(|e| ElementExposedDiameter {
                element_index: e[0].as_u64().unwrap() as usize,
                exposed_diameter: e[1].as_f64().unwrap(),
                exposed_extent: None,
            })
            .collect();
        generate_wind_equivalent_static_loads(&basis, &exposed)
    } else {
        let basis = SeismicEquivalentStaticBasis {
            load_case_ref: case.into(),
            gravity_acceleration: factors[0].as_f64().unwrap(),
            axis_factors: vec![EquivalentStaticAxisFactor {
                direction,
                g_factor: factors[1].as_f64().unwrap(),
            }],
        };
        let masses: Vec<_> = entries
            .iter()
            .map(|e| ElementMassPerLength {
                element_index: e[0].as_u64().unwrap() as usize,
                mass_per_length: e[1].as_f64().unwrap(),
            })
            .collect();
        generate_seismic_equivalent_static_loads_beside_components(&basis, &masses, Vec::new())
    };
    assert!(findings.is_empty());
    let rows: Vec<_> = generated
        .iter()
        .map(|g| {
            let Some(LoadTarget::Element(index)) = g.target else {
                panic!("not an element load")
            };
            assert_eq!(g.direction, direction);
            assert!(g.extent.is_none());
            let quantity = g.magnitude.unwrap();
            assert_eq!(quantity.dimension, LoadDimension::ForcePerLength);
            json!([g.load_id, index, quantity.value])
        })
        .collect();
    serde_json::to_writer(std::io::stdout(), &rows).unwrap();
}
