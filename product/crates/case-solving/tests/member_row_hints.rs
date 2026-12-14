use open_pipe_stress_frame_kernel::structural::{
    exact_boundary::{
        exact_operation_count::{take_row_paths, RowPath},
        functionals::{
            AffineTerm, AttemptBudget, FunctionalConvention, FunctionalDescriptor, FunctionalKey,
            FunctionalPlan, FunctionalQuantity, FunctionalUnit, HintRule, MemberEnd,
        },
        Context, ForceBasis, Limits, Quantity,
    },
    StiffnessContribution, StructuralSystem,
};

const STATIONS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

fn member_rows() -> Vec<FunctionalDescriptor> {
    let mut rows = Vec::new();
    for name in ["first", "second"] {
        for end in [MemberEnd::I, MemberEnd::J] {
            for row in 0..6 {
                rows.push(FunctionalDescriptor {
                    key: FunctionalKey {
                        case_id: "load".into(),
                        quantity: FunctionalQuantity::MemberEnd {
                            member: name.into(),
                            end,
                            row,
                        },
                        unit: if row < 3 {
                            FunctionalUnit::Newton
                        } else {
                            FunctionalUnit::NewtonMetre
                        },
                        convention: FunctionalConvention::NodeOnElement,
                    },
                    offset: Vec::new(),
                    terms: vec![AffineTerm {
                        dof: 0,
                        products: vec![vec![2.0 + f64::from(row)]],
                    }],
                });
            }
        }
        let ends = rows[rows.len() - 12..].to_vec();
        for station in STATIONS {
            for (component, source) in ends[..6].iter().enumerate() {
                let mut section = source.clone();
                section.key.quantity = FunctionalQuantity::MemberSection {
                    member: name.into(),
                    station_bits: station.to_bits(),
                    component: component as u8,
                };
                section.key.convention = FunctionalConvention::SectionLocal;
                section.terms[0].products[0].push(-1.0);
                rows.push(section);
            }
        }
    }
    rows
}

fn check(rows: &[FunctionalDescriptor], boundary: usize, expected: &[usize]) {
    let system = StructuralSystem {
        stiffness: &[vec![2.0]],
        force: &[6.0],
        free_dofs: &[0],
        prescribed: &[],
        contributions: Some(&[StiffnessContribution {
            row: 0,
            col: 0,
            value: 2.0,
        }]),
        contribution_groups: None,
        symmetry: None,
    };
    let mut budget = AttemptBudget::new(Limits::default());
    let basis = ForceBasis::DeclaredVector;
    let context = Context::prepare_with_budget(&system, "rows", basis, &[], &mut budget)
        .result
        .unwrap();
    let response = context.solve_with_budget(&mut budget).result.unwrap();
    let rule = HintRule::MemberRows {
        nodal_start: boundary,
        stations: &STATIONS,
    };
    let initial = budget.report().charged;
    FunctionalPlan::new(&context, rows, &mut budget)
        .result
        .unwrap();
    let after_plain = budget.report().charged;
    let plan = FunctionalPlan::new_with_hints(&context, rows, rule, &mut budget)
        .result
        .unwrap();
    assert_eq!(
        budget.report().charged - after_plain,
        after_plain - initial + 2 * rows.len()
    );
    let _ = take_row_paths();
    let values = response
        .evaluate_functionals(&plan, &mut budget)
        .result
        .unwrap();
    let projections: Vec<_> = (0..rows.len())
        .map(|i| values.project(i, 1e-9, &mut budget).result.unwrap())
        .collect();
    let leaves = [Quantity::Displacement, Quantity::Reaction].map(|quantity| {
        response
            .project_with_budget(quantity, 0, 1e-9, &mut budget)
            .result
            .unwrap()
    });
    let retained = values
        .retain(&[], &leaves, &projections, &mut budget)
        .result
        .unwrap();
    retained
        .replay_against(
            &system,
            "rows",
            basis,
            &[],
            rows,
            Some(rule),
            &[],
            1e-9,
            &mut budget,
        )
        .result
        .unwrap();
    let paths = take_row_paths();
    assert_eq!(paths.len(), 2);
    for pass in paths {
        assert_eq!(pass.len(), rows.len());
        let shortcuts: Vec<_> = pass
            .iter()
            .enumerate()
            .filter_map(|(i, path)| (*path == RowPath::Negated).then_some(i))
            .collect();
        assert_eq!(shortcuts, expected);
    }
    let plain = response
        .evaluate_functionals_long(&plan, &mut budget)
        .result
        .unwrap();
    for (i, projection) in projections.iter().enumerate() {
        let full = plain.project(i, 1e-9, &mut budget).result.unwrap();
        assert_eq!(projection.value().to_bits(), full.value().to_bits());
    }
}

#[test]
fn planning_and_replay_follow_each_members_end_components() {
    let mut rows = member_rows();
    let expected: Vec<_> = (12..42).chain(54..84).collect();
    check(&rows, 84, &expected);
    check(&rows, 83, &expected[..59]);
    rows[12].terms[0].products[0][0] += 0.5;
    check(&rows, 84, &expected[1..]);
}

#[test]
fn a_candidate_needs_a_section_slot_before_the_nodal_boundary() {
    let mut rows = member_rows();
    check(&rows[..13], 12, &[]);
    check(&rows[..13], 13, &[12]);
    rows.swap(6, 12);
    check(&rows[..12], 12, &[]);
}
