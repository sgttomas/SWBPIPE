//! A component and its member share one editable identity. The solver needs
//! a separate component record that names the member supplying its section.
use super::{
    check_fields, component, map, missing, required, unit_by_symbol, value, Datum, Dimension,
    Model, Record, UnitId, Value,
};

pub(super) const BEND: &[&str] = &[
    "geometry_source",
    "modifier_source",
    "radius",
    "angle",
    "flexibility_in_plane",
    "flexibility_out_of_plane",
];
pub(super) const BODY: &[&str] = &[
    "geometry_source",
    "modifier_source",
    "use_pipe_section",
    "rigid_body_length",
    "end_a_size",
    "end_b_size",
    "centre_of_gravity_x",
    "centre_of_gravity_y",
    "centre_of_gravity_z",
    "stiffness_scale",
    "stiffness_behaviour_reference",
    "component_weight",
];

fn bend(row: &Record, factors: Option<&Record>) -> Result<(Value, Value), String> {
    let mut geometry = map([
        ("bend_pipe_ref", value(&row.id)),
        ("bend_radius", required(row, "radius")?),
        (
            "bend_geometry_source_reference",
            required(row, "geometry_source")?,
        ),
    ]);
    if let Some(angle) = row.quantity("angle") {
        geometry["bend_angle"] = value(angle);
    }
    let mut modifiers = map([
        ("source_reference", required(row, "modifier_source")?),
        (
            "flexibility_in_plane",
            required(row, "flexibility_in_plane")?,
        ),
        (
            "flexibility_out_of_plane",
            required(row, "flexibility_out_of_plane")?,
        ),
    ]);
    if let Some(factors) = factors {
        check_fields(factors, &["element", "place", "in_plane", "out_of_plane"])?;
        modifiers["sif_in_plane_user_value"] = required(factors, "in_plane")?;
        modifiers["sif_out_of_plane_user_value"] = required(factors, "out_of_plane")?;
    }
    Ok((geometry, modifiers))
}

fn body(row: &Record) -> Result<(Value, Value), String> {
    if row.entered("use_pipe_section") != Some(&Datum::Flag(true)) {
        return Err(format!(
            "{}[{}].use_pipe_section must be explicitly true",
            row.kind, row.id
        ));
    }
    let positive = |key| {
        let q = row.quantity(key).ok_or_else(|| missing(row, key))?;
        if q.value <= 0. {
            return Err(format!("{}[{}].{key} must be positive", row.kind, row.id));
        }
        Ok(q)
    };
    let weight = positive("component_weight")?;
    if unit_by_symbol(&weight.unit, Dimension::Force).is_err() {
        return Err(format!(
            "{}[{}].component_weight requires a force",
            row.kind, row.id
        ));
    }
    let scale = positive("stiffness_scale")?;
    let centre = map([
        ("x", component(row, "centre_of_gravity_x", UnitId::Meter)?),
        ("y", component(row, "centre_of_gravity_y", UnitId::Meter)?),
        ("z", component(row, "centre_of_gravity_z", UnitId::Meter)?),
        ("unit", value("m")),
    ]);
    let geometry = map([
        ("rigid_pipe_ref", value(&row.id)),
        ("rigid_body_length", value(positive("rigid_body_length")?)),
        ("end_a_size", value(positive("end_a_size")?)),
        ("end_b_size", value(positive("end_b_size")?)),
        ("connection_end_a_reference", required(row, "from_node")?),
        ("connection_end_b_reference", required(row, "to_node")?),
        ("weight", value(weight)),
        ("center_of_gravity", centre),
        (
            "rigid_component_source_reference",
            required(row, "geometry_source")?,
        ),
        (
            "stiffness_behavior_reference",
            required(row, "stiffness_behaviour_reference")?,
        ),
    ]);
    let modifiers = map([
        ("stiffness_scaling_user_value", value(scale)),
        ("source_reference", required(row, "modifier_source")?),
    ]);
    Ok((geometry, modifiers))
}

fn component_id(member: &str) -> String {
    format!("component:{}:{}", member.len(), member)
}

impl Model {
    /// Resolve a published component to its original editable member on this solved state.
    /// Editing still requires the actual record id.
    pub fn solved_record(&self, id: &str) -> Option<&Record> {
        self.get(id).or_else(|| {
            let (_, member) = id.strip_prefix("component:")?.split_once(':')?;
            let row = self.get(member)?;
            (matches!(row.kind.as_str(), "bend" | "valve" | "flange") && component_id(member) == id)
                .then_some(row)
        })
    }
}

pub(super) fn fitting(
    row: &Record,
    model: &Model,
    factors: Option<&Record>,
) -> Result<Value, String> {
    let id = component_id(&row.id);
    if model.get(&id).is_some() {
        return Err(format!(
            "{}[{}] conflicts with solver component id {id}",
            row.kind, row.id
        ));
    }
    let (node, mode, (geometry, modifiers)) = if row.kind == "bend" {
        (
            "from_node",
            "curved_bend_macro_element",
            bend(row, factors)?,
        )
    } else {
        ("to_node", "mechanics_geometry_only", body(row)?)
    };
    Ok(map([
        ("id", value(id)),
        ("provenance", value(&row.id)),
        ("kind", value(&row.kind)),
        ("node", required(row, node)?),
        (
            "mechanics_interface",
            map([("solver_consumption", value(mode))]),
        ),
        ("geometry", geometry),
        ("modifiers", modifiers),
    ]))
}
