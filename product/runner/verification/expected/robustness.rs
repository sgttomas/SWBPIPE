use crate::cases::{Case, Target};
use open_pipe_stress_frame_kernel::{
    force_scaled_spring_action, load_ledger::LoadLedger, ForceScale,
};
use serde_json::{json, Value};

use open_pipe_stress_frame_kernel::restraint_basis::{RestraintBasis, SkewDirection, SkewSpring};

fn observe(case: &Case, model: &Model, mode: &str) -> Result<Value, String> {
    let ledger = mode == "ledger";
    let mut split;
    let mut skew = Vec::new();
    let m = if mode == "directional" {
        assert_eq!(
            binary64_model(model).err().as_deref(),
            Some("a directional spring has no binary64 form")
        );
        split = model.clone();
        split.springs.retain(|s| s.axis.is_some());
        skew.extend(model.springs.iter().filter(|s| s.axis.is_none()));
        assert!(!skew.is_empty());
        let m = binary64_model(&split)?;
        assert_eq!(m.springs.len() + skew.len(), model.springs.len());
        m
    } else {
        binary64_model(model)?
    };
    let n = m.node_count * 6;
    let mut loads = LoadLedger::new();
    for (node, axis, amount, source) in &model.loads {
        loads.push(source, *node as usize * 6 + axis, *amount);
    }
    let assembled = loads.finish(n).map_err(|e| format!("load {e:?}"))?;
    if matches!(mode, "scaled" | "dense") {
        use open_pipe_stress_nonlinear_integration::{
            structural_adapter::{
                solve_with_force_scaling, EvidenceRepresentation, ForceScalingCase,
            },
            LinearSolveMode,
        };
        assert_eq!(m.force, assembled.values());
        let dense = mode == "dense";
        assert!(!dense || m.frames.len() <= 100 && n <= 606);
        let result = solve_with_force_scaling(&ForceScalingCase {
            node_count: m.node_count,
            frames: &m.frames,
            frame_members: &[],
            connectors: &[],
            curved: &[],
            curved_sources: &[],
            springs: &m.springs,
            force: &assembled,
            prescribed: &m.prescribed,
            mode: if dense {
                LinearSolveMode::DenseScrutiny
            } else {
                LinearSolveMode::SparseInteractive
            },
            selected: true,
            representation: EvidenceRepresentation::Pattern,
        });
        let solved = match result {
            Ok(value) => value,
            Err(e) => return Ok(json!({"status":"refusal","detail":format!("{e:?}")})),
        };
        let scale = solved.solution.force_scale;
        let solution = solved.solution.solution;
        // Why: The kernel returns physical displacements, but actions still need the force exponent.
        let u = &solution.displacements;
        let output = json!({"quality":format!("{:?}",solution.report.quality),
            "mode":if dense {"dense_scrutiny"} else {"sparse_interactive"},
            "force_scale_exponent":scale.exponent()});
        return readout(
            case,
            model,
            &m,
            (&[], None),
            u,
            scale,
            |i| {
                solved
                    .stiffness
                    .force_scaled_reactions(u, &assembled, scale, &[i])
                    .map(|r| r[0].value)
                    .map_err(|e| format!("reaction {e:?}"))
            },
            output,
        );
    }
    let stiffness = match assemble_sparse_stiffness(
        m.node_count,
        &m.frames,
        &[],
        &[],
        &m.springs,
        &SparseAssemblyOptions::new(),
    ) {
        Ok(s) => s,
        Err(e) => return Ok(json!({"status":"formation","reason":format!("{e:?}")})),
    };
    for element in &m.frames {
        let t = element.orientation().unwrap().transformation_matrix();
        if let Err(e) = transform_roundoff(&element.local_stiffness().unwrap(), &t) {
            return Ok(json!({"status":"allowances","reason":format!("{e:?}")}));
        }
    }
    let mut c = contributions(&m);
    let axis_count = c.len();
    let mut directional = None;
    if !skew.is_empty() {
        let basis = RestraintBasis::build(
            m.node_count,
            &[],
            vec![],
            skew.iter()
                .map(|s| SkewSpring {
                    support_id: s.key.clone(),
                    node: s.node as usize,
                    stiffness: s.stiffness,
                    direction: SkewDirection::new(s.direction).unwrap(),
                })
                .collect(),
        )
        .unwrap();
        for (idx, s) in skew.iter().enumerate() {
            let block = basis.spring_block(idx);
            let offset = s.node as usize * 6 + if s.translation { 0 } else { 3 };
            for (i, r) in block.iter().enumerate() {
                for (j, &value) in r.iter().enumerate() {
                    let d = s.direction;
                    let norm = d.iter().map(|x| x * x).sum::<f64>();
                    assert_eq!(value, s.stiffness * ((d[i] * d[j]) / norm));
                    c.push(StiffnessContribution {
                        row: offset + i,
                        col: offset + j,
                        value,
                    });
                }
            }
        }
        directional = Some(basis);
    }
    let stiffness = if let Some(basis) = directional.as_ref() {
        let k = SparseStiffness::from_pattern_and_contributions(stiffness.pattern().clone(), &c)
            .unwrap();
        if skew.iter().all(|s| s.translation) {
            let blocks = skew
                .iter()
                .enumerate()
                .map(|(i, s)| (s.node as usize, basis.spring_block(i)))
                .collect();
            let check = assemble_sparse_stiffness(
                m.node_count,
                &m.frames,
                &[],
                &[],
                &m.springs,
                &SparseAssemblyOptions::new().with_node_blocks(blocks),
            )
            .unwrap();
            assert_eq!(k.values(), check.values());
        }
        k
    } else {
        stiffness
    };
    let mut allow = allowances(&m, &c);
    for x in &c[axis_count..] {
        let slot = allow.get_mut(&(x.row, x.col)).unwrap();
        slot.0 += (gamma(4) * x.value.abs()).next_up();
        slot.1 += 5;
    }
    let pattern = stiffness.pattern();
    let (mut s_round, mut s_count) = (Vec::new(), Vec::new());
    for row in 0..n {
        for e in pattern.row_range(row) {
            let (r, k) = allow
                .get(&(row, pattern.column(e)))
                .copied()
                .unwrap_or((0.0, 0));
            s_round.push(r);
            s_count.push(k);
        }
    }
    drop(allow);
    let force = if ledger { assembled.values() } else { &m.force };
    let system = SparseStructuralSystem::new(
        &stiffness,
        force,
        &m.free,
        &m.prescribed,
        Some(&c),
        Some(SparseSymmetryEvidence {
            absolute_roundoff: &s_round,
            operation_counts: &s_count,
            basis: BASIS,
        }),
    );
    let result = solve_sparse_structural(&system);
    let quality = class(&result);
    let mut output =
        json!({"quality":quality,"force_rounding_difference": m.force != assembled.values()});
    let solution = match result {
        Ok(s) => s,
        Err(e) => {
            output["status"] = json!("refusal");
            output["detail"] = json!(format!("{e:?}"));
            return Ok(output);
        }
    };
    let u = &solution.displacements;
    let reactions = stiffness
        .reactions(u, &assembled)
        .map_err(|e| format!("{e:?}"))?;
    readout(
        case,
        model,
        &m,
        (&skew, directional.as_ref()),
        u,
        ForceScale::UNSCALED,
        |i| {
            assert_eq!(
                assembled.values()[i],
                force[i],
                "reaction must use the solved external force"
            );
            Ok(reactions[i])
        },
        output,
    )
}

fn readout(
    case: &Case,
    model: &Model,
    m: &Binary64Model,
    (skew, directional): (&[&cases::SpringSpec], Option<&RestraintBasis>),
    u: &[f64],
    scale: ForceScale,
    reaction: impl Fn(usize) -> Result<f64, String>,
    mut output: Value,
) -> Result<Value, String> {
    let mut actions = BTreeMap::new();
    let mut observed = BTreeMap::new();
    let mut missing = BTreeMap::new();
    for row in &case.rows {
        let index = |d: cases::Dof| d.node as usize * 6 + d.component;
        let target = model.resolve(&row.key)?;
        let measured = (|| -> Result<f64, String> {
            Ok(match target {
                Target::Displacement(d) => u[index(d)],
                Target::Reaction(d) => reaction(index(d))?,
                Target::StructuralZero => 0.0,
                Target::Spring { id, component } => {
                    let spring = model.springs.iter().find(|s| s.id == id).unwrap();
                    force_scaled_spring_action(
                        (spring.node as usize * 6 + component, spring.stiffness),
                        0.0,
                        u,
                        scale,
                    )
                    .map_err(|e| format!("spring {e:?}"))?
                    .value
                }
                Target::DirectionalSpring { id, component } => {
                    let i = skew.iter().position(|s| s.id == id).unwrap();
                    let spring = skew[i];
                    let at = spring.node as usize * 6;
                    let mut arguments = u.to_vec();
                    if !spring.translation {
                        arguments[at..at + 3].copy_from_slice(&u[at + 3..at + 6]);
                    }
                    let reaction = directional
                        .as_ref()
                        .unwrap()
                        .spring_reaction(i, &arguments)
                        .unwrap();
                    reaction.global[component % 3]
                }
                Target::Twist(id) | Target::Extension(id) => {
                    let frame = &m.frames[id as usize - 1];
                    let offset = if matches!(target, Target::Twist(_)) {
                        3
                    } else {
                        0
                    };
                    let axis = frame.local_x_axis().map_err(|e| format!("axis {e:?}"))?;
                    (0..3)
                        .map(|q| {
                            (u[frame.node_j.index * 6 + q + offset]
                                - u[frame.node_i.index * 6 + q + offset])
                                * axis[q]
                        })
                        .sum()
                }
                Target::Axial(id)
                | Target::Torque(id)
                | Target::BendingStation(id)
                | Target::BendingEnd { member: id, .. } => {
                    let member = if matches!(target, Target::BendingStation(_)) {
                        model.stations.iter().find(|s| s.0 == id).unwrap().1
                    } else {
                        id
                    };
                    let a = actions
                        .entry(member)
                        .or_insert_with(|| {
                            m.frames[member as usize - 1].force_scaled_end_actions(u, scale)
                        })
                        .as_ref()
                        .map_err(|e| format!("end actions {e:?}"))?;
                    match target {
                        Target::Axial(_) => a[6].value,
                        Target::Torque(_) => a[9].value,
                        Target::BendingEnd { j_end, .. } => {
                            let idx = if j_end { 10 } else { 4 };
                            a[idx].value.hypot(a[idx + 1].value)
                        }
                        Target::BendingStation(_) => ((a[10].value - a[4].value) * 0.5)
                            .hypot((a[11].value - a[5].value) * 0.5),
                        _ => unreachable!(),
                    }
                }
            })
        })();
        match measured {
            Ok(v) if v.is_finite() => {
                assert!(observed
                    .insert(row.key.as_str(), format!("{:016x}", v.to_bits()))
                    .is_none());
            }
            failure => {
                missing.insert(row.key.as_str(), format!("{failure:?}"));
            }
        }
    }
    output["status"] = json!("solved");
    output["observed"] = json!(observed);
    output["missing"] = json!(missing);
    Ok(output)
}

pub fn drive() {
    let args: Vec<_> = std::env::args().collect();
    let line = std::io::read_to_string(std::io::stdin()).unwrap();
    let case = cases::parse_case(&line);
    let large;
    let model = if let Some(m) = case.model.as_ref() {
        m
    } else {
        let (m, hash) = cases::load_large_model(
            std::path::Path::new(&args[1])
                .join(format!("{}.json", case.id))
                .as_path(),
        );
        assert_eq!(Some(hash), case.model_sha256);
        large = m;
        &large
    };
    let mut result = match observe(&case, model, &args[2]) {
        Ok(v) => v,
        Err(e) => json!({"status":"input","reason":e}),
    };
    result["id"] = json!(case.id);
    if args[3] == "parity" {
        let p = parity(model, true).unwrap();
        assert_eq!(p.bitwise_k, Some(None));
        assert_eq!(p.dense.as_deref(), Some(p.sparse.as_str()));
        if p.both_passed {
            assert!(p.delta.unwrap().0);
        }
        if case.family == "RF-LARGE" {
            assert!(p.delta.is_some());
        }
        if case.refuse {
            assert!(!matches!(p.sparse.as_str(), "Passed" | "Sensitive"));
        }
        result["parity"] = json!({"sparse":p.sparse,"dense":p.dense,"delta":p.delta.map(|d|d.0),"both_passed":p.both_passed});
        assert_eq!(result["quality"], p.sparse);
    }
    println!("{result}");
}
