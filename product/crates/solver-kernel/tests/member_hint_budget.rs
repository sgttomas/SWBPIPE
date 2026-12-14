use open_pipe_stress_frame_kernel::structural::{
    exact_boundary::{
        functionals::{
            AffineTerm, AttemptBudget, FunctionalConvention, FunctionalDescriptor, FunctionalKey,
            FunctionalPlan, FunctionalQuantity, FunctionalUnit, HintRule, MemberEnd,
        },
        Context, ForceBasis, Limits,
    },
    StiffnessContribution, StructuralSystem,
};

fn descriptors(end: usize, section: usize) -> Vec<FunctionalDescriptor> {
    let mut rows: Vec<_> = (0..=section)
        .map(|i| FunctionalDescriptor {
            key: FunctionalKey {
                case_id: "load".into(),
                quantity: FunctionalQuantity::DeclaredAffine {
                    label: i.to_string(),
                },
                unit: FunctionalUnit::Newton,
                convention: FunctionalConvention::DeclaredAffine,
            },
            offset: vec![],
            terms: vec![],
        })
        .collect();
    rows[end].key.quantity = FunctionalQuantity::MemberEnd {
        member: "pipe".into(),
        end: MemberEnd::I,
        row: 1,
    };
    rows[end].key.convention = FunctionalConvention::NodeOnElement;
    rows[end].terms.push(AffineTerm {
        dof: 0,
        products: vec![vec![2.0]; 8],
    });
    rows[section].key.quantity = FunctionalQuantity::MemberSection {
        member: "pipe".into(),
        station_bits: 0.0_f64.to_bits(),
        component: 1,
    };
    rows[section].key.convention = FunctionalConvention::SectionLocal;
    rows[section].terms.push(AffineTerm {
        dof: 0,
        products: vec![vec![2.0, -1.0]; 8],
    });
    rows
}

fn work(end: usize, section: usize, nodal_start: usize) -> usize {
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
    let context = Context::prepare_with_budget(
        &system,
        "load",
        ForceBasis::DeclaredVector,
        &[],
        &mut budget,
    )
    .result
    .unwrap();
    let response = context.solve_with_budget(&mut budget).result.unwrap();
    let rows = descriptors(end, section);
    let initial = budget.report().charged;
    FunctionalPlan::new(&context, &rows, &mut budget)
        .result
        .unwrap();
    let after_plain = budget.report().charged;
    let rule = HintRule::MemberRows {
        nodal_start,
        stations: &[0.0, 0.25, 0.5, 0.75, 1.0],
    };
    let plan = FunctionalPlan::new_with_hints(&context, &rows, rule, &mut budget)
        .result
        .unwrap();
    let start = budget.report().charged;
    assert_eq!(start - after_plain, after_plain - initial + 2 * rows.len());
    let values = response
        .evaluate_functionals(&plan, &mut budget)
        .result
        .unwrap();
    let charged = budget.report().charged - start;
    let projected = values.project(section, 1e-9, &mut budget).result.unwrap();
    assert_eq!(projected.value(), -48.0);
    charged
}

#[test]
fn section_saves_work_only_with_the_right_end_row_before_the_boundary() {
    for (source, section) in [(1, 13), (43, 55)] {
        let available = work(source, section, section + 1);
        let excluded = work(source, section, section);
        let other = work(source - 1, section, section + 1);
        assert!(available < excluded);
        assert!(available < other);
    }
}

#[test]
fn an_end_slot_cannot_claim_a_section_shortcut() {
    assert_eq!(work(1, 7, 8), work(1, 7, 7));
}
