//! Only native expanders can narrow a copy. Keep resolved inputs on the call that history replays.
use super::pattern::Pattern;
use super::{
    duplicate, selection::Join, write_part, Author, Datum, Draft, Model, Names, Run, RunMode,
    Value, Values,
};
use crate::editor::{authoring::Transfers, Selection};

#[derive(Clone, Debug)]
pub(super) enum Request {
    Leg(Values),
    Repeat,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Resolved {
    Leg(Values),
    Repeat(Pattern),
}

pub(in crate::editor) fn pipe_properties(key: &str) -> bool {
    matches!(
        key,
        "installation_temperature"
            | "insulation_thickness"
            | "insulation_density"
            | "lining_thickness"
            | "lining_density"
            | "coating_thickness"
            | "coating_density"
            | "exposed_to_wind"
            | "entered_weight"
            | "added_weight"
            | "added_weight_axis"
            | "offset_x"
            | "offset_y"
            | "offset_z"
            | "component_weight"
            | "centre_of_gravity_x"
            | "centre_of_gravity_y"
            | "centre_of_gravity_z"
            | "name"
            | "tags"
            | "notes"
    )
}

impl Run {
    pub(in crate::editor) fn leg(
        source: &str,
        id: &str,
        from: &str,
        to: &str,
        mut values: Values,
    ) -> Self {
        values.insert("from_node".into(), Datum::Text(from.into()));
        values.insert("to_node".into(), Datum::Text(to.into()));
        Self {
            mode: RunMode::Copy,
            pipes: vec![source.into()],
            transform: serde_json::json!({"kind":"translate","translation":{"x":0,"y":0,"z":0,"unit":"m"}}),
            identities: Some(Names::from([(source.into(), id.into())])),
            join: None,
            request: Some(Request::Leg(values)),
            resolved: None,
        }
    }

    pub(in crate::editor) fn repeat(
        pipes: Vec<String>,
        transform: Value,
        names: Names,
        join: Option<(String, String)>,
        first: bool,
    ) -> Self {
        Self {
            mode: RunMode::Copy,
            pipes,
            transform,
            identities: Some(names),
            // Why: Even apart, a later copy can coincide with an earlier position-only terminal.
            request: (join.is_some() || !first).then_some(Request::Repeat),
            join: join.map(|(source, target)| Join { source, target }),
            resolved: None,
        }
    }

    pub(in crate::editor) fn resolve_copy(
        &mut self,
        generated: &Self,
        opening: &Model,
        current: &Model,
        author: Author,
        shown: &mut Vec<Selection>,
    ) -> Result<(), String> {
        self.resolved = match &generated.request {
            None => None,
            Some(Request::Leg(values)) => Some(Resolved::Leg(values.clone())),
            Some(Request::Repeat) => Some(Resolved::Repeat(Pattern::capture(
                self, opening, current, author, shown,
            )?)),
        };
        Ok(())
    }

    pub(super) fn pattern(&self) -> Option<&Pattern> {
        match &self.resolved {
            Some(Resolved::Repeat(plan)) => Some(plan),
            _ => None,
        }
    }
}

pub(super) fn project(
    model: &Model,
    data: &mut Draft,
    target: &str,
    id: &str,
    author: Author,
    values: &Values,
    transfers: &mut Transfers,
) -> Result<(), String> {
    let source = model
        .get(target)
        .filter(|r| r.kind == "pipe")
        .ok_or_else(|| format!("Unknown source pipe {target}"))?;
    if data.identities().contains(id) {
        return Err(format!("Copy identity {id} is already in use"));
    }
    let mut next = duplicate(source, id, author);
    // Why: A new leg takes pipe properties, never the old connections, label number or line membership.
    next.fields.retain(|key, _| {
        !matches!(key.as_str(), "from_node" | "to_node" | "line" | "ends")
            && !values.contains_key(key)
    });
    write_part(&mut next, values.clone(), author);
    let mut missing = Vec::new();
    for key in ["section", "material"] {
        if next.text(key).is_none() {
            missing.push(key)
        }
    }
    if ["local_y_x", "local_y_y", "local_y_z"]
        .iter()
        .any(|key| next.quantity(key).is_none())
    {
        missing.push("local Y");
    }
    if !missing.is_empty() {
        return Err(format!(
            "Pipe {id} using {target} needs {}",
            missing.join(", ")
        ));
    }
    transfers.copies.insert(target.into(), id.into());
    // Why: An explicit input can equal a pending source value without inheriting its confirmation.
    for key in super::MODEL.records["pipe"].fields.keys() {
        if values.contains_key(key) {
            transfers.replaced.push((id.into(), key.as_str()));
        }
    }
    data.records.push(next);
    Ok(())
}
