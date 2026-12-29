use super::*;
use swbpipe_results::reader::ComponentBody;

fn component(scale: f64) -> ComponentBody {
    ComponentBody {
        component_ref: "elbow-E".into(),
        section_role: "reference_pipe_section".into(),
        stiffness_scale: scale,
    }
}

fn reading(kind: &str, unit: &str, value: Option<f64>) -> Row {
    let mut row = example(kind);
    row.unit = unit.into();
    row.value = value;
    row
}

fn report_rows() -> Vec<Row> {
    let mut stress = reading("element_local_axial_normal_stress", "MPa", Some(-2.5));
    stress.component_body = Some(component(0.25));
    stress.metadata = Some(Metadata {
        component: "AX".into(),
        coordinate_system: "local".into(),
        location: "end_i".into(),
        basis: "recovery; section_basis=nominal_section".into(),
        sign_convention: "positive in tension".into(),
    });
    let mut rows = vec![
        reading("support_reaction_component_v2", "N*m", Some(1.)),
        reading("spring_hanger_user_input_review", "N/m", Some(1.)),
        reading("spring_hanger_user_input_review", "N*m/rad", Some(1.)),
        reading("global_nodal_rotation_x", "rad", Some(1.)),
        reading("nonlinear_support_free_dof_work_residual", "N*m", Some(1.)),
        reading("global_nodal_displacement_x", "mm", None),
        reading(
            "nonlinear_support_active_set_state_code",
            "state_code",
            Some(2.),
        ),
        stress,
        combination("C_ENV", "explicit_user_range_envelope", ENVELOPE),
    ];
    for (n, row) in rows.iter_mut().enumerate() {
        row.id = format!("R{}", n + 1);
    }
    rows
}

fn body(pdf: &[u8], id: &Identity, footer: &str) -> String {
    extracted(pdf, id)
        .iter()
        .map(|page| {
            let (_, values) = page.split_once("Value Unit ").unwrap();
            let (data, _) = values.split_once(footer).unwrap();
            data.trim().to_string()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn expected(reader: &Held, values: [&str; 9]) -> String {
    let raw = reader
        .page(&Query {
            offset: 0,
            limit: 100,
            filter: Default::default(),
            sort: None,
            locate: None,
        })
        .unwrap();
    let signs = table_signs(reader);
    assert_eq!(raw.rows.len(), values.len());
    let mut lines = Vec::new();
    for (item, value) in raw.rows.iter().zip(values) {
        let row = &item.row;
        let kind = reader.kinds().get(&row.kind).unwrap();
        let basis = row.basis_ref.as_ref().unwrap();
        let meta = row.metadata.as_ref();
        if row.id != "R3" {
            lines.push(format!(
                "{} {} {} | Kind {} | Axes {} | Frame {}",
                basis.ref_type,
                basis.ref_id,
                kind.label,
                row.kind,
                kind.axes,
                meta.map_or("-", |m| &m.coordinate_system)
            ));
            match row.id.as_str() {
                "R8" => lines.push(
                    "Basis recovery; section_basis=nominal_section Section basis nominal_section"
                        .into(),
                ),
                "R9" => lines.push("Basis explicit_user_range_envelope".into()),
                _ => {}
            }
            lines.push(format!("Sign {}", signs[item.ordinal]));
            if row.id == "R9" {
                lines.push("Governing source unavailable. References do not identify the selected operand.".into());
            }
        }
        lines.push(format!(
            "{} {:?} {} {} {} {value} ID {}",
            item.ordinal,
            kind.place,
            row.entity_ref,
            meta.map_or("-", |m| &m.component),
            meta.map_or("-", |m| &m.location),
            row.id
        ));
        if row.id == "R8" {
            lines.push(
                "Body elbow-E | Section reference_pipe_section | Stiffness scale 0.25".into(),
            );
        }
        for (i, source) in row.source_result_refs.iter().enumerate() {
            lines.push(format!("Source {i} {source}"));
        }
    }
    lines.join(" ")
}

#[test]
fn final_si_and_customary_rows_match_in_both_directions_including_states_sections_and_sources() {
    let id = identity("converted", "readings");
    let reader = held(&id, report_rows());
    for (units, footer, values, mutation) in [
        (
            Units::Si,
            " SI units",
            [
                "1.00000 N*m",
                "1.00000 N/m",
                "1.00000 N*m/rad",
                "1.00000 rad",
                "1.00000 N*m",
                "No value m",
                "2.00000 state_code",
                "-2.50000e6 Pa",
                "767.373 N",
            ],
            ("767.373", "767.372"),
        ),
        (
            Units::UsCustomary,
            " US customary",
            [
                "8.85075 lbf*in",
                "0.00571015 lbf/in",
                "1.00000 N*m/rad",
                "1.00000 rad",
                "1.00000 N*m",
                "No value in",
                "2.00000 state_code",
                "-362.594 psi",
                "172.512 lbf",
            ],
            ("8.85075", "8.85076"),
        ),
    ] {
        let pdf = results_pdf(&id, &reader, units).unwrap();
        let reference = expected(&reader, values);
        assert_eq!(body(&pdf, &id, footer), reference);
        for (source, wrong) in [
            mutation,
            ("2.00000) Tj", "3.00000) Tj"),
            ("nominal_section", "reduced_section"),
            ("skew:Fx", "skew:Fy"),
            ("Source 1 ", "Source 0 "),
            ("ID R7", "ID R6"),
            ("Frame local", "Frame other"),
            ("Maximum", "Minimum"),
            ("end_i", "end_j"),
            ("0.25) Tj", "0.75) Tj"),
        ] {
            assert_ne!(
                body(&changed(&pdf, source, wrong), &id, footer),
                reference,
                "{source}"
            );
        }
        let mut rows = report_rows();
        rows.pop();
        let missing = results_pdf(&id, &held(&id, rows), units).unwrap();
        assert_ne!(body(&missing, &id, footer), reference);
        let mut rows = report_rows();
        rows.push(rows[0].clone());
        let extra = results_pdf(&id, &held(&id, rows), units).unwrap();
        assert_ne!(body(&extra, &id, footer), reference);
    }
}

#[test]
fn explicit_section_declarations_and_an_absent_basis_remain_distinct() {
    let id = identity("stress", "sections");
    let source = include_str!("../../../results/kinds/element_local_axial_normal_stress.json");
    for (token, expected) in [
        ("nominal", "Section nominal"),
        ("reduced", "Section reduced"),
        ("published_basis", "Section basis unstated"),
    ] {
        let kinds =
            Arc::new(Kinds::from_resources([source.replace("published_basis", token)]).unwrap());
        let mut frame = Builder::new(1).unwrap();
        frame
            .push(example("element_local_axial_normal_stress"))
            .unwrap();
        let reader = Held::new(
            id.clone(),
            Frame::open(frame.finish().unwrap()).unwrap(),
            kinds,
        )
        .unwrap();
        let pdf = results_pdf(&id, &reader, Units::Stored).unwrap();
        assert!(extracted(&pdf, &id)[0].contains(expected));
    }
}

#[test]
fn stored_nonfinite_readings_and_body_scales_are_refused() {
    for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut row = example("element_local_axial_force");
        row.component_body = Some(component(number));
        assert!(stored(row.clone(), row, false).is_err());
        let row = reading("element_local_axial_force", "N", Some(number));
        assert!(stored(row.clone(), row, false).is_err());
    }
}

#[test]
fn rejects_ambiguous_cases_and_marks_only_applicable_factors() {
    let id = identity("cases", "case-Δ~");
    for (ty, key) in [
        ("Model", ""),
        ("", ""),
        ("case split", "A"),
        ("case:b", "A"),
    ] {
        let mut row = example("element_local_axial_force");
        row.basis_ref = Some(Basis::new(ty, key));
        assert!(results_pdf(&id, &held(&id, vec![row]), Units::Stored).is_err());
    }
    let mut separate = example("nonlinear_support_free_dof_work_residual");
    separate.basis_ref = Some(Basis::new("combination", "trial"));
    let operand = combination("trial", "held_status_operand", "held-status operand of A");
    let reader = held(&id, vec![operand, separate]);
    let pdf = results_pdf(&id, &reader, Units::Stored).unwrap();
    let text = extracted(&pdf, &id).join(" ");
    assert!(text.contains("Held operand.") && text.contains("Solve case-~{0394}~~"));
    assert!(!text.contains("Operand factors unavailable"));
}
