//! Changes to shared properties, explicit local copies and existing engineering fields.
use super::{creation, record, same_stored_value, source, support, write_fields, Values};
use open_pipe_stress_canonical_json::model::{Author, Datum, Draft, Entry, Model, Record};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn invalidate_weight(row: &mut Record) -> bool {
    if row.fields.remove("section_weight").is_none() {
        return false;
    }
    if row.text("bare_basis") == Some("from_section") {
        row.fields.remove("conversion_basis");
    }
    true
}

fn changed(row: &Record, values: &Values, remove: &[String], key: &str) -> bool {
    if let Some(next) = values.get(key) {
        return !row
            .entered(key)
            .is_some_and(|old| same_stored_value(old, next));
    }
    remove.iter().any(|k| k == key)
}

pub(super) fn modify(
    data: &mut Draft,
    id: &str,
    kind: &str,
    values: &Values,
    remove: &[String],
    author: Author,
    related: &mut Vec<String>,
) -> Result<BTreeMap<String, Entry>, String> {
    let row = super::choices::target(data, id, kind)?;
    let edits = |key: &str| changed(row, values, remove, key);
    let weight_inputs: &[&str] = match kind {
        "section" => &["outside_diameter", "wall_thickness", "area"],
        "material" => &["density"],
        "pipe" => &["material", "section"],
        name if super::component::is_component(name) => &[
            "material",
            "section",
            "outlet_section",
            "branch_section",
            "outlet_outside_diameter",
            "outlet_wall_thickness",
            "run_size",
            "header_size",
        ],
        _ => &[],
    };
    let affects_weight = weight_inputs.iter().any(|key| edits(key));
    let leaving_friction =
        kind == "support" && row.text("family") == Some("friction") && edits("family");
    let changes_entered = row.text("bare_basis") == Some("entered") && edits("entered_weight");
    if ["condition", "operating_values", "test_values"].contains(&kind)
        && !values.keys().chain(remove).any(|key| edits(key))
    {
        return Err(format!("Unchanged {kind} {id}"));
    }
    for key in remove {
        if !super::authoring::clear_entry(row, key) {
            return Err(format!("No entered value at {id}.{key}"));
        }
    }
    let entries = write_fields(row, values, author);
    if changes_entered {
        let new_basis = if row.entered("entered_weight").is_some() {
            Some(creation::weight_dimension(row, "entered_weight")?.as_str())
        } else {
            None
        };
        if row.text("conversion_basis") != new_basis {
            row.fields.remove("conversion_basis");
        }
    }
    if affects_weight {
        if kind != "section" && kind != "material" {
            invalidate_weight(row);
        } else {
            let links: &[&str] = if kind == "section" {
                &["section", "outlet_section", "branch_section"]
            } else {
                &["material"]
            };
            for member in &mut data.records {
                if links.iter().any(|link| member.text(link) == Some(id))
                    && invalidate_weight(member)
                {
                    related.push(member.id.clone());
                }
            }
        }
    }
    if leaving_friction {
        if let Some(choice) = data.records.iter().find(|item| {
            item.kind == "support_choice"
                && item.text("support") == Some(id)
                && item.entered("friction_override").is_some()
        }) {
            return Err(format!(
                "Clear the friction override on choice {} in case {} before changing support {id} to another family",
                choice.id, choice.text("case").unwrap_or("(not entered)")
            ));
        }
    }
    Ok(entries)
}

pub(super) fn section(
    data: &mut Draft,
    target: &str,
    section: &str,
    copy: Option<(&str, usize)>,
    author: Author,
    related: &mut Vec<String>,
) -> Result<BTreeMap<String, Entry>, String> {
    let current = super::choices::target(data, target, "pipe")?;
    let selected = if let Some((local, index)) = copy {
        crate::section_bindings::detach_source(current.text("section"), section)?;
        if index > data.records.len() {
            return Err(format!("Invalid section position {index}"));
        }
        // Why: The validated pipe already refers to this section. Its quantities keep their original attributions.
        let mut private = record(data, section).unwrap().clone();
        private.id = local.into();
        private.source = source(author);
        private.kept.clear();
        data.records.insert(index, private);
        related.push(local.to_string());
        local
    } else {
        if current.text("section") != Some(section) {
            invalidate_weight(current);
        }
        section
    };
    let values = Values::from([("section".into(), Datum::Text(selected.into()))]);
    Ok(write_fields(record(data, target).unwrap(), &values, author))
}

pub(super) fn check_section(model: &Model, row: &Record) -> Result<(), String> {
    let id = row.text("section").unwrap();
    creation::section(model.get(id).unwrap())
}

fn measurable_incident(model: &Model, member: &Record, node: &Record) -> bool {
    let ends = [member.text("from_node"), member.text("to_node")];
    if ![
        "from_node",
        "to_node",
        "branch_node",
        "run_node",
        "centre",
        "tangent",
    ]
    .iter()
    .any(|key| member.text(key) == Some(&node.id))
    {
        return false;
    }
    // Why: The first endpoint of an unfinished run must be editable before the second is known.
    ends.into_iter().all(|id| {
        id.and_then(|id| model.get(id))
            .is_some_and(|end| ["x", "y", "z"].iter().all(|key| end.entered(key).is_some()))
    })
}

fn check_branch(model: &Model, member: &Record) -> Result<(), String> {
    let Some(side) = member.text("branch_node") else {
        return Ok(());
    };
    let branch = model.get(side).unwrap();
    let complete = |row: &Record| ["x", "y", "z"].iter().all(|key| row.entered(key).is_some());
    if complete(branch) {
        for key in ["from_node", "to_node", "run_node"] {
            if let Some(id) = member.text(key) {
                let other = model.get(id).unwrap();
                if complete(other) && super::routing::same_position(branch, other)? {
                    return Err(format!(
                        "{} has coincident branch and run connections at {side} and {id}",
                        member.id
                    ));
                }
            }
        }
    }
    Ok(())
}

pub(super) fn check_incident_spans(model: &Model, node: &Record) -> Result<(), String> {
    creation::position(node)?;
    let mut incident = BTreeSet::new();
    for member in &model.records().records {
        if measurable_incident(model, member, node) {
            super::component::check_span(model, member)?;
            check_branch(model, member)?;
            if ["pipe", "bend"].contains(&member.kind.as_str()) {
                incident.insert(member.id.as_str());
            } else if member.text("replaces_span").is_some() {
                super::joint::check(model, member)?;
            }
        }
    }
    check_stations(model, &incident)
}

pub(super) fn check_stations(model: &Model, incident: &BTreeSet<&str>) -> Result<(), String> {
    for action in &model.records().records {
        if let Some(id) = action.text("element").filter(|id| incident.contains(id)) {
            let limits: &[&str] = match action.kind.as_str() {
                "point_load" | "occasional_load" | "intensification" => &["distance"],
                "distributed_load" => &["start", "end"],
                _ => &[],
            };
            for key in limits {
                if action.entered(key).is_some() {
                    creation::station(model, model.get(id).unwrap(), action, key)?;
                }
            }
        }
    }
    Ok(())
}

fn check_restraints(model: &Model, row: &Record) -> Result<(), String> {
    support::check(model, row)?;
    for dependent in &model.records().records {
        if dependent.text("normal_support") == Some(&row.id) {
            support::check(model, dependent).map_err(|reason| {
                format!("Support {} depends on {}: {reason}", dependent.id, row.id)
            })?;
        }
    }
    Ok(())
}

pub(super) fn clears_override(values: &Values, remove: &[String]) -> bool {
    values.is_empty() && remove == ["friction_override"]
}

pub(super) fn check(
    model: &Model,
    row: &Record,
    values: &Values,
    remove: &[String],
) -> Result<(), String> {
    let labels_only = || {
        let labels = ["name", "number", "notes", "tags"];
        values
            .keys()
            .chain(remove)
            .all(|key| labels.contains(&key.as_str()))
    };
    match row.kind.as_str() {
        "support_choice" if remove.iter().any(|key| key == "behaviour") => {
            return Err(creation::missing(row, "behaviour"));
        }
        // Why: A reopened choice can retain an override after its support changed family.
        // Removing just that answer or editing labels needs the links, not a new engineering answer.
        "support_choice" if labels_only() || clears_override(values, remove) => {
            return super::inputs::choice_support(row).map(drop);
        }
        "support_choice" => {
            if values.contains_key("friction_override")
                || remove.iter().any(|key| key == "friction_override")
            {
                return super::inputs::friction_override(model, row);
            }
            return super::inputs::support_choice(row);
        }
        "condition" | "material_basis" | "material_point" | "pressure_region" | "end"
        | "combination" | "term" | "envelope" => return creation::check(model, row),
        "case" => {
            if values.contains_key("modulus_basis_temperature") {
                super::inputs::basis_temperature(row)?;
            }
            if values.contains_key("pressure_regions") {
                super::inputs::case_regions(model, row)?;
            }
            return Ok(());
        }
        _ => {}
    }
    if labels_only() {
        return Ok(());
    }
    match row.kind.as_str() {
        "operating_values" | "test_values" => creation::assignment(row),
        "section" => creation::section(row),
        "material" => creation::material(row),
        "node" => check_incident_spans(model, row),
        "pipe" => creation::pipe(model, row),
        "support" => check_restraints(model, row),
        "joint_axes" | "tie_rod" => super::joint::input(model, row),
        "intensification" => super::component::intensification(model, row),
        kind if super::component::is_component(kind) => {
            if kind == "bend"
                && values.len() == 1
                && values.contains_key("radius")
                && remove.is_empty()
                && row.entered("flexibility_in_plane").is_none()
                && row.entered("flexibility_out_of_plane").is_none()
            {
                super::component::marker_radius(model, row)?;
            } else {
                super::component::check(model, row)?;
            }
            if kind == "bend" {
                check_stations(model, &BTreeSet::from([row.id.as_str()]))?;
            }
            Ok(())
        }
        _ => super::load::check(model, row),
    }
}
