//! Map the Phase 2 static path to the original exact solver vocabulary.
//! A result must never depend on an offered value or omit an active load.
use super::{map, value, Model, Quantity, Record};
use open_pipe_stress_units::{convert, unit_by_symbol, Dimension, UnitId};
use serde_json::Value;
use std::collections::BTreeMap;

fn missing(row: &Record, field: &str) -> String {
    format!("{}[{}].{field} is missing", row.kind, row.id)
}

fn required(row: &Record, field: &str) -> Result<Value, String> {
    row.entered(field)
        .map(value)
        .ok_or_else(|| missing(row, field))
}

fn component(row: &Record, field: &str, unit: UnitId) -> Result<Value, String> {
    let q = row.quantity(field).ok_or_else(|| missing(row, field))?;
    // Why: The validator checks the dimension and finiteness of each of these fields.
    let source = unit_by_symbol(&q.unit, unit.definition().dimension).unwrap();
    let result = convert(q.value, source, unit).unwrap();
    if result == 0.0 && q.value != 0.0 {
        return Err(format!(
            "{}[{}].{field} underflows in the solver basis",
            row.kind, row.id
        ));
    }
    Ok(value(result))
}

fn check_fields(row: &Record, active: &[&str]) -> Result<(), String> {
    check_inputs(row, active, &[])
}

fn check_inputs(row: &Record, active: &[&str], additional: &[&str]) -> Result<(), String> {
    for (name, field) in &row.fields {
        if field.entered.is_some()
            && !active.contains(&name.as_str())
            && !additional.contains(&name.as_str())
            && !["name", "number", "notes", "tags"].contains(&name.as_str())
        {
            return Err(format!(
                "{}[{}].{name} has no static mapping yet",
                row.kind, row.id
            ));
        }
    }
    Ok(())
}

fn identified(row: &Record, mut fields: Value) -> Value {
    fields["id"] = value(&row.id);
    fields["provenance"] = value(&row.id);
    fields
}

fn node(row: &Record) -> Result<Value, String> {
    let position = map([
        ("x", component(row, "x", UnitId::Meter)?),
        ("y", component(row, "y", UnitId::Meter)?),
        ("z", component(row, "z", UnitId::Meter)?),
    ]);
    Ok(identified(row, map([("position", position)])))
}

#[derive(Clone, Copy)]
enum Projection {
    Static,
    WeightPlan,
}

impl Projection {
    // Why: Only the static entry rules out pressure regions and all loads except point actions.
    fn optional_for_static(self, row: &Record, field: &str) -> Result<Option<Value>, String> {
        match self {
            Self::Static => Ok(row.entered(field).map(value)),
            Self::WeightPlan => required(row, field).map(Some),
        }
    }
}

fn material(row: &Record, projection: Projection) -> Result<Value, String> {
    let extra: &[&str] = match projection {
        Projection::Static => &["shear_modulus"],
        Projection::WeightPlan => &["density"],
    };
    check_inputs(
        row,
        &["constitutive_basis", "elastic_modulus", "poisson_ratio"],
        extra,
    )?;
    let basis = projection.optional_for_static(row, "constitutive_basis")?;
    let mut input = map([("elastic_modulus", required(row, "elastic_modulus")?)]);
    if let Some(basis) = basis {
        input["constitutive_basis"] = basis;
    }
    if let Some(shear) = row.entered("shear_modulus") {
        input["shear_modulus"] = value(shear);
    }
    // Why: Only a material without an explicit E/nu basis can supply E and G alone.
    if let Some(ratio) = row.entered("poisson_ratio") {
        input["poisson_ratio"] = value(ratio);
    } else if row.entered("constitutive_basis").is_some() || row.entered("shear_modulus").is_none()
    {
        return Err(missing(row, "poisson_ratio"));
    }
    Ok(identified(row, input))
}

fn member(row: &Record, model: &Model, projection: Projection) -> Result<Value, String> {
    let insulation: &[&str] = match projection {
        Projection::Static => &[],
        Projection::WeightPlan => &["insulation_thickness", "insulation_density"],
    };
    check_inputs(
        row,
        &[
            "from_node",
            "to_node",
            "line",
            "material",
            "section",
            "local_y_x",
            "local_y_y",
            "local_y_z",
        ],
        insulation,
    )?;
    let section = model
        .get(row.text("section").ok_or_else(|| missing(row, "section"))?)
        .unwrap();
    let mut shape = map([
        ("outside_diameter", required(section, "outside_diameter")?),
        ("wall_thickness", required(section, "wall_thickness")?),
    ]);
    if let Some(allowance) = projection.optional_for_static(section, "corrosion_allowance")? {
        shape["corrosion_allowance"] = allowance;
    }
    if let Projection::Static = projection {
        if let Some(tolerance) = section.quantity("mill_tolerance") {
            // Why: A mill deduction affects the reduced section and bore, even when the allowance is absent.
            shape["mechanical_wall"] = value("nominal");
            shape["mill_tolerance"] = value(tolerance);
        }
    }
    let direction = map([
        ("x", component(row, "local_y_x", UnitId::One)?),
        ("y", component(row, "local_y_y", UnitId::One)?),
        ("z", component(row, "local_y_z", UnitId::One)?),
    ]);
    let material = row
        .text("material")
        .ok_or_else(|| missing(row, "material"))?;
    // Why: The native weight plan reads density from each resolved pipe section.
    if let Projection::WeightPlan = projection {
        if let Some(density) = model.get(material).unwrap().quantity("density") {
            shape["material_density"] = value(density);
        }
        for &field in insulation {
            if let Some(answer) = row.quantity(field) {
                shape[field] = value(answer);
            }
        }
    }
    Ok(identified(
        row,
        map([
            ("from", required(row, "from_node")?),
            ("to", required(row, "to_node")?),
            ("material", value(material)),
            ("section", shape),
            ("y_reference", direction),
        ]),
    ))
}

fn check_hanger_choices(
    cases: &[&str],
    hangers: &[&str],
    choices: Vec<&Record>,
) -> Result<(), String> {
    let mut assigned = BTreeMap::new();
    for row in choices {
        check_fields(row, &["case", "support", "behaviour"])?;
        let case = row.text("case").ok_or_else(|| missing(row, "case"))?;
        let support = row.text("support").ok_or_else(|| missing(row, "support"))?;
        assigned.insert((case, support), row);
    }
    // Why: The earlier solver applies one hanger law to every case. Each use must be explicit.
    for &case in cases {
        for &hanger in hangers {
            let setting = assigned.remove(&(case, hanger));
            match setting.and_then(|row| row.text("behaviour")) {
                Some("as_designed") => {}
                Some(other) => return Err(format!(
                    "case[{case}].support[{hanger}].behaviour {other} has no straight static mapping"
                )),
                None => return Err(format!("case[{case}].support[{hanger}].behaviour is missing")),
            }
        }
    }
    if let Some(row) = assigned.values().next() {
        return Err(format!(
            "support_choice[{}] is not a hanger setting",
            row.id
        ));
    }
    Ok(())
}

impl Record {
    /// The straight solver applies a constant force along one declared translation.
    /// A draft can still be saved while the acting axis or the force is unanswered.
    pub fn constant_effort_load(&self) -> Result<&Quantity, String> {
        let axes = self.list("restraints").unwrap_or_default();
        if axes.len() != 1 || !["UX", "UY", "UZ"].contains(&axes[0].as_str()) {
            return Err(format!(
                "support[{}].restraints needs exactly one translation for constant effort",
                self.id
            ));
        }
        let load = self
            .quantity("constant_load")
            .ok_or_else(|| missing(self, "constant_load"))?;
        let force = unit_by_symbol(&load.unit, Dimension::Force)
            .and_then(|source| convert(load.value, source, UnitId::Newton));
        if !force.is_ok_and(|n| n > 0.0 && n.is_finite()) {
            return Err(format!(
                "support[{}].constant_load must be positive and finite in N",
                self.id
            ));
        }
        Ok(load)
    }

    /// A variable spring contributes only the stiffness on its specified axis.
    pub fn spring_hanger_axis(&self) -> Result<&str, String> {
        let axis = self
            .text("stiffness_axis")
            .ok_or_else(|| missing(self, "stiffness_axis"))?;
        if self
            .list("restraints")
            .unwrap_or_default()
            .iter()
            .any(|dof| dof != axis)
        {
            return Err(format!(
                "support[{}].restraints includes a direction outside the spring axis {axis}",
                self.id
            ));
        }
        Ok(axis)
    }
}

fn support(row: &Record) -> Result<Value, String> {
    let family = row.text("family").ok_or_else(|| missing(row, "family"))?;
    let mut active = vec![
        "node",
        "family",
        "restraints",
        "source_name",
        "source_symbol",
        "source_frame",
    ];
    let mut input = map([
        ("node", required(row, "node")?),
        ("family", value(family)),
        ("restraints", required(row, "restraints")?),
    ]);
    match family {
        "anchor" | "guide" | "line_stop" => {}
        "variable_spring_hanger" | "spring_hanger" | "constant_effort_support" => {
            active.extend([
                "hanger_type",
                "travel",
                "movement_limit",
                "source_reference",
                "load_side_review_reference",
                "hardware",
            ]);
            let mut hanger = map([
                ("hanger_type", required(row, "hanger_type")?),
                ("source_reference", required(row, "source_reference")?),
            ]);
            if family == "constant_effort_support" {
                active.push("constant_load");
                hanger["constant_load"] = value(row.constant_effort_load()?);
            } else {
                active.extend([
                    "installed_load",
                    "cold_load",
                    "hot_load",
                    "spring_stiffness",
                    "stiffness_axis",
                ]);
                for key in ["installed_load", "cold_load", "hot_load"] {
                    hanger[key] = required(row, key)?;
                }
                hanger["stiffness"] = map([
                    ("dof", value(row.spring_hanger_axis()?)),
                    ("value", required(row, "spring_stiffness")?),
                ]);
            }
            for (source, member) in [
                ("travel", "travel_range"),
                ("movement_limit", "movement_limit"),
                ("load_side_review_reference", "load_side_review_reference"),
                ("hardware", "manufacturer_reference"),
            ] {
                if let Some(data) = row.entered(source) {
                    hanger[member] = value(data);
                }
            }
            input["hanger"] = hanger;
        }
        _ => {
            return Err(format!(
                "support[{}].family {family} has no straight static mapping",
                row.id
            ))
        }
    }
    check_fields(row, &active)?;
    Ok(identified(row, input))
}

fn point(row: &Record, case: &str, loads: &mut Vec<Value>) -> Result<(), String> {
    if row.kind != "point_load" {
        return Err(format!("{}[{}] is not a point action", row.kind, row.id));
    }
    if row.entered("element").is_some() || row.entered("distance").is_some() {
        return Err(format!(
            "point_load[{}] requires a member-station mapping",
            row.id
        ));
    }
    if row.text("axes") != Some("model") {
        return Err(format!(
            "point_load[{}].axes requires model coordinates",
            row.id
        ));
    }
    check_fields(
        row,
        &[
            "node",
            "axes",
            "occasional",
            "force_x",
            "force_y",
            "force_z",
            "moment_x",
            "moment_y",
            "moment_z",
        ],
    )?;
    let target = map([("type", value("node")), ("node", required(row, "node")?)]);
    let before = loads.len();
    for (dimension, axis) in [("force", "global"), ("moment", "rotation")] {
        for component in ["x", "y", "z"] {
            let key = format!("{dimension}_{component}");
            if let Some(quantity) = row.quantity(&key) {
                let id = format!(
                    "action:{}:{case}:{}:{}:{key}",
                    case.len(),
                    row.id.len(),
                    row.id
                );
                loads.push(map([
                    ("id", value(id)),
                    ("provenance", value(&row.id)),
                    ("target", target.clone()),
                    ("category", value(format!("concentrated_{dimension}"))),
                    ("dimension", value(dimension)),
                    ("direction", value(format!("{axis}_{component}"))),
                    ("magnitude", value(quantity)),
                ]));
            }
        }
    }
    if before == loads.len() {
        return Err(missing(row, "force or moment"));
    }
    Ok(())
}

fn case(row: &Record, model: &Model, projection: Projection) -> Result<Value, String> {
    check_fields(row, &["category", "pressure_regions", "loads"])?;
    let regions = projection.optional_for_static(row, "pressure_regions")?;
    if row
        .list("pressure_regions")
        .is_some_and(|regions| !regions.is_empty())
    {
        return Err(format!(
            "case[{}].pressure_regions requires pressure inputs",
            row.id
        ));
    }
    let mut loads = Vec::new();
    for load in row.list("loads").ok_or_else(|| missing(row, "loads"))? {
        point(model.get(load).unwrap(), &row.id, &mut loads)?;
    }
    let mut input = map([("primitive_loads", Value::Array(loads))]);
    if let Some(regions) = regions {
        input["pressure_regions"] = regions;
    }
    Ok(identified(row, input))
}

impl Model {
    /// Input for the existing exact solver on straight pipes, restraints, hangers
    /// and explicit point actions. The returned data is a transient projection.
    pub fn straight_static_input(&self) -> Result<Value, String> {
        self.straight_input(Projection::Static)
    }

    /// The carried planner consumes mass inputs that a straight static solve cannot yet apply.
    pub fn weight_plan_model(&self) -> Result<Value, String> {
        Ok(self.straight_input(Projection::WeightPlan)?["model"].take())
    }

    fn straight_input(&self, projection: Projection) -> Result<Value, String> {
        let project = &self.records().project;
        if project.text("up").is_none() {
            return Err(missing(project, "up"));
        }
        let treatment = projection.optional_for_static(project, "pressure_treatment")?;
        let shear = required(project, "shear_model")?;
        let mut nodes = Vec::new();
        let mut pipes = Vec::new();
        let mut materials = Vec::new();
        let mut supports = Vec::new();
        let mut cases = Vec::new();
        let mut hangers = Vec::new();
        let mut case_ids = Vec::new();
        let mut choices = Vec::new();
        for row in &self.records().records {
            match row.kind.as_str() {
                "node" => nodes.push(node(row)?),
                "pipe" => pipes.push(member(row, self, projection)?),
                "material" => materials.push(material(row, projection)?),
                "support" => {
                    let mapped = support(row)?;
                    if mapped.get("hanger").is_some() {
                        hangers.push(row.id.as_str());
                    }
                    supports.push(mapped);
                }
                "support_choice" => choices.push(row),
                "case" => {
                    cases.push(case(row, self, projection)?);
                    case_ids.push(row.id.as_str());
                }
                "section" => {
                    // Why: The solver reads mill tolerance as an absolute reduction in wall thickness.
                    let mill = matches!(projection, Projection::Static)
                        && row
                            .quantity("mill_tolerance")
                            .is_some_and(|q| unit_by_symbol(&q.unit, Dimension::Length).is_ok());
                    check_inputs(
                        row,
                        &[
                            "outside_diameter",
                            "wall_thickness",
                            "corrosion_allowance",
                            "nominal_size",
                            "nominal_system",
                        ],
                        if mill { &["mill_tolerance"] } else { &[] },
                    )?;
                }
                "combination" | "term" | "envelope" => {}
                "point_load" | "spectrum" | "spectrum_point" | "intended_finding"
                | "import_frame" | "line" | "rule_pack_ref" => {}
                _ => {
                    return Err(format!(
                        "{}[{}] requires a separate solver mapping",
                        row.kind, row.id
                    ))
                }
            }
        }
        if cases.is_empty() {
            return Err(missing(project, "load_cases"));
        }
        check_hanger_choices(&case_ids, &hangers, choices)?;
        let units = map([
            ("length", value("m")),
            ("force", value("N")),
            ("angle", value("rad")),
            ("temperature", value("degC")),
            ("pressure", value("Pa")),
            ("stress", value("Pa")),
        ]);
        let status = map([
            ("mechanics", value("ready_for_preview_diagnostics")),
            ("professional_acceptance", value("not_provided")),
            (
                "rule_check",
                value("not_performed_user_rule_inputs_missing"),
            ),
        ]);
        let mut model = map([
            ("schema_version", value("0.9.0")),
            (
                "document_kind",
                value("openpipestress.product_preview.model"),
            ),
            (
                "project",
                map([("id", value(&project.id)), ("units", units)]),
            ),
            ("analysis_status", status),
            ("nodes", Value::Array(nodes)),
            ("supports", Value::Array(supports)),
            ("materials", Value::Array(materials)),
            ("pipe_segments", Value::Array(pipes)),
            ("load_cases", Value::Array(cases)),
        ]);
        if let Some(mode) = treatment {
            model["pressure_contract"] = map([
                ("version", value("3.0.0")),
                ("mode", mode),
                ("shear_model", shear),
            ]);
        } else {
            model["model_settings"] = map([("shear_model", shear)]);
        }
        Ok(map([
            ("model", model),
            ("materials", Value::Array(Vec::new())),
        ]))
    }
}
