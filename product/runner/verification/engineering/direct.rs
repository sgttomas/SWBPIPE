use open_pipe_stress_frame_kernel::{
    force_scaled_spring_action,
    load_ledger::LoadLedger,
    open_pipe_stress_linear_supports::*,
    open_pipe_stress_nonlinear_integration::{
        structural_adapter::AssemblyEvidence, LinearSolveMode,
    },
    open_pipe_stress_straight_pipe::*,
    shear::*,
    ForceScale, FrameDof, FrameNode,
};
use open_pipe_stress_load_case_algebra as alg;
use open_pipe_stress_stress_recovery as stress;
use serde_json::{json, Value};
use std::f64::consts::PI;

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn vec3(v: &Value) -> [f64; 3] {
    [f(&v[0]), f(&v[1]), f(&v[2])]
}

fn solve(v: &Value, mode: LinearSolveMode) -> Value {
    let [x, y, z] = vec3(&v["tip"]);
    let p = &v["section"];
    let r = f(&p["OD_m"]) / 2.;
    let b = f(&p["ID_m"]) / 2.;
    let e = f(&p["E_Pa"]);
    let nu = f(&p["nu"]);
    let g = e / (2. * (1. + nu));
    let area = PI * (r * r - b * b);
    let i = area * (r * r + b * b) / 4.;
    let section = if v["shear"] == true {
        let ka = annulus_energy_shear_factor(b, r, nu).unwrap();
        StraightPipeSectionProperties::timoshenko(
            e,
            g,
            area,
            i,
            i,
            2. * i,
            shear_area(ka, area).unwrap(),
            None,
        )
    } else {
        StraightPipeSectionProperties::new(e, g, area, i, i, 2. * i, None)
    }
    .unwrap();
    let pipe = StraightPipeElement::new(
        "AB",
        FrameNode::new(0, [0.; 3]).unwrap(),
        FrameNode::new(1, [x, y, z]).unwrap(),
        section,
        vec3(&v["y"]),
    )
    .unwrap();
    if !v["cancellation"].is_null() {
        let mut ledger = LoadLedger::new();
        let mut terms = vec![];
        let mut left = LoadLedger::new();
        let mut right = LoadLedger::new();
        for item in v["cancellation"].as_array().unwrap() {
            let id = item["id"].as_str().unwrap();
            let t = if item["type"] == "uniform" {
                let (eq, _) = pipe
                    .equivalent_global_nodal_loads_with_spans_formed(&[
                        SpannedGlobalUniformLoad::full([0., f(&item["q"]), 0.]).unwrap(),
                    ])
                    .unwrap();
                if item["pipe"] == "AB" {
                    left.push(id, 0, eq[11]);
                    eq[11]
                } else {
                    right.push(id, 0, eq[5]);
                    eq[5]
                }
            } else {
                f(&item["v"])
            };
            ledger.push(id, 0, t);
            terms.push(t);
        }
        return json!({"net":ledger.finish(1).unwrap().values()[0],"terms":terms,"AB":left.finish(1).unwrap().values()[0],"BC":right.finish(1).unwrap().values()[0]});
    }
    let h = f(&v["fraction"]);
    let mut pp = vec![];
    let mut ww = vec![];
    let mut lp = vec![];
    let mut lw = vec![];
    if !v["point"].is_null() {
        pp.push(GlobalPointForce::new(h, vec3(&v["point"])).unwrap());
        for (j, d) in [LocalLoadDirection::Y, LocalLoadDirection::Z]
            .iter()
            .enumerate()
        {
            lp.push(PointLocalForce::new(h, *d, f(&v["point_local"][j])).unwrap());
        }
    }
    if !v["uniform"].is_null() {
        ww.push(GlobalUniformLoad::new(vec3(&v["uniform"])).unwrap());
        for (j, d) in [LocalLoadDirection::Y, LocalLoadDirection::Z]
            .iter()
            .enumerate()
        {
            lw.push(UniformLocalLoad::new(*d, f(&v["uniform_local"][j])).unwrap());
        }
    }
    let mut ledger = LoadLedger::new();
    for (id, formed) in [
        ("point", pipe.equivalent_global_nodal_loads(&[], &pp)),
        ("uniform", pipe.equivalent_global_nodal_loads(&ww, &[])),
    ] {
        let a = match formed {
            Ok(a) => a,
            Err(err) => return json!({"refusal":format!("{err:?}")}),
        };
        for (j, x) in a.into_iter().enumerate() {
            if x != 0. {
                ledger.push(id, j, x);
            }
        }
    }
    let tip = vec3(&v["F"]);
    let m = vec3(&v["M"]);
    for j in 0..3 {
        ledger.push("tip", 6 + j, tip[j]);
        ledger.push("couple", 9 + j, m[j]);
    }
    let mut supports = vec![LinearSupport::anchor("A", 0)];
    let rate = f(&v["rate"]);
    let cold = f(&v["cold"]);
    if rate > 0. {
        supports.push(LinearSupport::spring(
            "B",
            1,
            FrameDof::Uy,
            Some(
                SupportQuantity::positive(rate, QuantityDimension::TranslationalStiffness).unwrap(),
            ),
        ));
    }
    ledger.push("cold", 7, cold);
    let assembled = ledger.finish(12).unwrap();
    let force = assembled.values().to_vec();
    let k = pipe
        .global_stiffness()
        .unwrap()
        .map(|row| row.to_vec())
        .to_vec();
    let app = apply_linear_supports(&k, &force, &supports).unwrap();
    let free = (0..12)
        .filter(|j| !app.prescribed_dofs.contains(j))
        .collect::<Vec<_>>();
    let fixed = app
        .prescribed_dofs
        .iter()
        .map(|&j| (j, 0.))
        .collect::<Vec<_>>();
    let springs = if rate > 0. { vec![(7, rate)] } else { vec![] };
    let evidence =
        AssemblyEvidence::new(2, &[pipe.frame_element().unwrap()], &[], &[], &springs).unwrap();
    let u = evidence
        .solve_assembled(&app.stiffness_with_springs, &assembled, &free, &fixed, mode)
        .unwrap()
        .displacements;
    let spring = force_scaled_spring_action((7, rate), 0., &u, ForceScale::UNSCALED)
        .unwrap()
        .value;
    let mut ret =
        json!({"u": u, "force": force, "seat_Fy": cold + spring, "spring": spring, "stations": {}});
    for (s, t) in v["stations"].as_object().unwrap() {
        let mut at = f(t);
        // Why: The kernel includes the point at equality. Sample the adjacent left side separately.
        if s == "before" {
            at = at.next_down();
        }
        let a = pipe.recover_station_resultants(&u, at, &lw, &lp).unwrap();
        let (n, vy, vz, tor, my, mz) = (
            -a.axial_force,
            -a.shear_force_y,
            -a.shear_force_z,
            -a.torsional_moment,
            -a.bending_moment_y,
            -a.bending_moment_z,
        );
        let mut row = json!({"cut":[n,vy,vz,tor,my,mz],"distance":a.distance_from_i});
        if !p["loss"].is_null() {
            for (basis, bi) in [("nominal", b), ("reduced", b + f(&p["loss"]))] {
                let a0 = PI * (r * r - bi * bi);
                let i0 = a0 * (r * r + bi * bi) / 4.;
                let sr = stress::recover_stresses(&stress::StressRecoveryInput {
                    resultants: stress::ForceResultants::from_element_end_resultants(
                        n, my, mz, tor,
                    )
                    .unwrap(),
                    section: stress::StressSectionProperties::new(
                        Some(a0),
                        Some(i0 / r),
                        Some(i0 / r),
                        Some(2. * i0),
                        Some(r),
                    ),
                    statuses: vec![stress::AnalysisStatus::MechanicsSolved],
                });
                assert!(!sr.is_blocked());
                let c = sr.components;
                let sy = c.bending_normal_y.unwrap();
                let sz = c.bending_normal_z.unwrap();
                use stress::section_stress_quantities::*;
                let tau = 1e6
                    * transverse_shear_maximum_mpa(
                        vy,
                        vz,
                        saint_venant_shear_factor(nu, r, bi, i0).unwrap(),
                    );
                row[basis] = json!([
                    c.axial_normal.unwrap(),
                    sy.hypot(sz),
                    c.torsional_shear.unwrap(),
                    tau,
                    directional_intensified_bending_pa(
                        f(&p["factor_z"]),
                        f(&p["factor_y"]),
                        sy / 1e6,
                        sz / 1e6
                    )
                ]);
            }
        }
        ret["stations"][s] = row;
    }
    ret
}

fn main() {
    let mode = match std::env::args().nth(1).unwrap().as_str() {
        "sparse_interactive" => LinearSolveMode::SparseInteractive,
        "dense_scrutiny" => LinearSolveMode::DenseScrutiny,
        _ => panic!("unexpected mode"),
    };
    let a: Value = serde_json::from_reader(std::io::stdin()).unwrap();
    let mut results = json!({});
    for (name, v) in a.as_object().unwrap() {
        if let Some(op) = v["generation"].as_str() {
            use open_pipe_stress_primitive_loads::*;
            let (loads, errors) = if op == "wind" {
                generate_wind_equivalent_static_loads(
                    &WindEquivalentStaticBasis {
                        load_case_ref: name.clone(),
                        pressure: f(&v["pressure"]),
                        shape_factor: f(&v["shape"]),
                        direction: LoadDirection::GlobalZ,
                    },
                    &[ElementExposedDiameter {
                        element_index: v["index"].as_u64().unwrap() as usize,
                        exposed_diameter: f(&v["diameter"]),
                        exposed_extent: None,
                    }],
                )
            } else {
                generate_seismic_equivalent_static_loads(
                    &SeismicEquivalentStaticBasis {
                        load_case_ref: name.clone(),
                        gravity_acceleration: f(&v["g"]),
                        axis_factors: vec![EquivalentStaticAxisFactor {
                            direction: LoadDirection::GlobalZ,
                            g_factor: f(&v["factor"]),
                        }],
                    },
                    &[ElementMassPerLength {
                        element_index: 0,
                        mass_per_length: f(&v["mass"]),
                    }],
                )
            };
            assert!(errors.is_empty());
            assert_eq!(loads.len(), 1);
            results[name] = json!(loads[0].magnitude.unwrap().value);
            continue;
        }
        if v["operands"].is_null() {
            results[name] = solve(v, mode);
            continue;
        }
        let dim = match v["unit"].as_str().unwrap() {
            "N" => alg::AlgebraDimension::Force,
            "Nm" => alg::AlgebraDimension::Moment,
            _ => unreachable!(),
        };
        let mut operands = vec![];
        let mut terms = vec![];
        for (j, x) in v["operands"].as_array().unwrap().iter().enumerate() {
            let id = j.to_string();
            operands.push(alg::AlgebraOperand::new(
                &id,
                &id,
                alg::AlgebraQuantity::new(f(x), dim).unwrap(),
                vec![alg::AnalysisStatus::MechanicsSolved],
            ));
            terms.push(alg::CombinationTerm::new(id, f(&v["factors"][j])).unwrap());
        }
        let map = operands
            .iter()
            .map(|o| (o.operand_id.as_str(), o))
            .collect();
        let qty = match v["method"].as_str().unwrap() {
            "algebraic" => alg::evaluate_linear_combination(&map, &terms),
            "absolute" => alg::evaluate_absolute_sum(&map, &terms),
            "rss" => alg::evaluate_srss(&map, &terms),
            _ => unreachable!(),
        };
        assert!(!qty.is_blocked());
        results[name] = json!(qty.quantity.unwrap().value);
    }
    println!("{results}");
}
