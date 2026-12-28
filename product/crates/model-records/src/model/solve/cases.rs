//! Resolve active actions and region references in the order entered for each case.
use super::{
    check_fields, check_inputs, identified, map, missing, required, value, Datum, Model,
    Projection, Record, Value,
};

fn region(row: &Record, model: &Model) -> Result<Value, String> {
    check_fields(row, &["pressure_basis", "pressure", "members", "terminals"])?;
    if row.text("pressure_basis") != Some("gauge") {
        return Err(format!(
            "pressure_region[{}].pressure_basis must be gauge",
            row.id
        ));
    }
    let members = row
        .list("members")
        .filter(|m| !m.is_empty())
        .ok_or_else(|| missing(row, "members"))?;
    let Some([first, last]) = row.list("terminals") else {
        return Err(format!(
            "pressure_region[{}].terminals needs two ends",
            row.id
        ));
    };
    let mut terminals = Vec::new();
    for id in [first, last] {
        let end = model.get(id).unwrap();
        check_fields(end, &["node", "kind", "element"])?;
        if end.text("kind") != Some("closed") {
            return Err(format!(
                "end[{id}].kind needs a closed pressure end transferring to the wall"
            ));
        }
        let node = end.text("node").ok_or_else(|| missing(end, "node"))?;
        if let Some(element) = end.text("element") {
            let pipe = model.get(element).unwrap();
            if !members.iter().any(|m| m == element)
                || ![pipe.text("from_node"), pipe.text("to_node")].contains(&Some(node))
            {
                return Err(format!(
                    "end[{id}].element must meet {node} in pressure_region[{}]",
                    row.id
                ));
            }
        }
        terminals.push(map([
            ("node_ref", value(node)),
            ("closure_transfer", value("transfers_to_wall")),
            ("provenance", value(id)),
        ]));
    }
    Ok(identified(
        row,
        map([
            (
                "pressure_basis",
                value("internal_differential_zero_external_v1"),
            ),
            ("pressure", required(row, "pressure")?),
            ("member_pipe_ids", value(members)),
            ("terminals", Value::Array(terminals)),
        ]),
    ))
}

fn action_id(row: &Record, case: &str, component: &str) -> Value {
    value(format!(
        "action:{}:{case}:{}:{}:{component}",
        case.len(),
        row.id.len(),
        row.id
    ))
}

fn mechanical(
    row: &Record,
    case: &str,
    loads: &mut Vec<Value>,
    projection: Projection,
) -> Result<(), String> {
    if row.entered("distance").is_some()
        || (row.kind == "point_load" && row.entered("element").is_some())
    {
        return Err(format!(
            "point_load[{}] requires a member-station mapping",
            row.id
        ));
    }
    if row.text("axes") != Some("model") {
        return Err(format!(
            "{}[{}].axes requires model coordinates",
            row.kind, row.id
        ));
    }
    let weight = matches!(row.entered("is_weight"), Some(Datum::Flag(true)));
    let common: &[&str] = match projection {
        Projection::WeightPlan if weight => &["axes", "occasional"],
        _ => &["axes", "occasional", "is_weight"],
    };
    let dimensions: &[(&str, &str, &str, &str)];
    let target;
    if row.kind == "distributed_load" {
        check_inputs(row, common, &["element", "x", "y", "z"])?;
        target = map([
            ("type", value("element")),
            ("pipe", required(row, "element")?),
        ]);
        dimensions = &[("", "force_per_length", "global", "distributed_force")];
    } else {
        check_inputs(
            row,
            common,
            &[
                "node", "force_x", "force_y", "force_z", "moment_x", "moment_y", "moment_z",
            ],
        )?;
        target = map([("type", value("node")), ("node", required(row, "node")?)]);
        dimensions = &[
            ("force_", "force", "global", "concentrated_force"),
            ("moment_", "moment", "rotation", "concentrated_moment"),
        ];
    }
    let before = loads.len();
    for &(prefix, dimension, axis, category) in dimensions {
        for component in ["x", "y", "z"] {
            let key = format!("{prefix}{component}");
            if let Some(quantity) = row.quantity(&key) {
                loads.push(map([
                    ("id", action_id(row, case, &key)),
                    ("provenance", value(&row.id)),
                    ("target", target.clone()),
                    ("category", value(if weight { "weight" } else { category })),
                    ("dimension", value(dimension)),
                    ("direction", value(format!("{axis}_{component}"))),
                    ("magnitude", value(quantity)),
                ]));
            }
        }
    }
    if before == loads.len() {
        return Err(missing(
            row,
            if row.kind == "point_load" {
                "force or moment"
            } else {
                "force per length"
            },
        ));
    }
    Ok(())
}

fn thermal(row: &Record, case: &str, loads: &mut Vec<Value>) -> Result<(), String> {
    check_fields(row, &["elements", "interval", "occasional"])?;
    let elements = row
        .list("elements")
        .filter(|e| !e.is_empty())
        .ok_or_else(|| missing(row, "elements"))?;
    for element in elements {
        // Why: A thermal interval is scalar. The original primitive requires its fixed direction token.
        loads.push(map([
            ("id", action_id(row, case, element)),
            ("provenance", value(&row.id)),
            (
                "target",
                map([("type", value("element")), ("pipe", value(element))]),
            ),
            ("category", value("thermal")),
            ("dimension", value("temperature_interval")),
            ("direction", value("global_x")),
            ("magnitude", required(row, "interval")?),
        ]));
    }
    Ok(())
}

// Why: Several loads can share a name, and the window lists each one by its id.
pub(super) fn unusable(row: &Record, projection: Projection) -> String {
    let kind = row.kind.replace('_', " ");
    let load = match row.text("name") {
        Some(name) if name != row.id => {
            format!("{kind} \"{name}\" ({})", row.id)
        }
        _ => format!("{kind} {}", row.id),
    };
    let blocked = match projection {
        Projection::Static => "This model cannot be solved",
        Projection::WeightPlan => "Self-weight cannot be planned for this model",
    };
    let reason = match (row.kind.as_str(), projection) {
        ("pressure_load", Projection::Static) => {
            "Pressure is read from pressure regions, not from pressure loads. \
             Before deleting the load, make sure a pressure region holds this pressure \
             and is listed in every case that should carry it."
        }
        ("pressure_load", Projection::WeightPlan) => {
            "The self-weight plan accepts no pressure, \
             neither as a pressure load nor in a pressure region."
        }
        (_, Projection::Static) => "The solver has no input for this kind of load.",
        (_, Projection::WeightPlan) => "The self-weight plan has no input for this kind of load.",
    };
    format!("{blocked} while it holds {load}. {reason}")
}

pub(super) fn case(
    row: &Record,
    model: &Model,
    projection: Projection,
    has_points: bool,
) -> Result<Value, String> {
    check_inputs(
        row,
        &["category", "pressure_regions", "loads"],
        match projection {
            Projection::Static if has_points => {
                &["modulus_basis_temperature", "pressure_elongation"]
            }
            Projection::Static => &["pressure_elongation"],
            Projection::WeightPlan => &[],
        },
    )?;
    let mut input = map([]);
    if let Some(ids) = row.list("pressure_regions") {
        if !ids.is_empty()
            && (matches!(projection, Projection::WeightPlan)
                || model.records().project.text("pressure_treatment").is_none()
                || ids
                    .iter()
                    .any(|id| model.get(id).unwrap().quantity("pressure").is_none()))
        {
            return Err(format!(
                "case[{}].pressure_regions requires pressure inputs",
                row.id
            ));
        }
        input["pressure_regions"] = Value::Array(
            ids.iter()
                .map(|id| region(model.get(id).unwrap(), model))
                .collect::<Result<_, _>>()?,
        );
    } else if matches!(projection, Projection::WeightPlan) {
        return Err(missing(row, "pressure_regions"));
    }
    let mut loads = Vec::new();
    for id in row.list("loads").ok_or_else(|| missing(row, "loads"))? {
        let load = model.get(id).unwrap();
        match (load.kind.as_str(), projection) {
            ("point_load", _) | ("distributed_load", Projection::Static) => {
                mechanical(load, &row.id, &mut loads, projection)?
            }
            ("temperature_load", Projection::Static) => thermal(load, &row.id, &mut loads)?,
            _ => return Err(unusable(load, projection)),
        }
    }
    input["primitive_loads"] = Value::Array(loads);
    if let Some(temperature) = row.quantity("modulus_basis_temperature") {
        input["modulus_basis_temperature"] = value(temperature);
    }
    Ok(identified(row, input))
}
