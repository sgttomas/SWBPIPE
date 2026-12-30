//! Check each field against the model or the embedded hanger schema.

use super::{LibraryKind, Record, SourcedQuantity};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::LazyLock;
use swbpipe_model_records::model::definition::{Form, MODEL};
use swbpipe_units::{Dimension, unit_by_symbol};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HangerSchema {
    families: Vec<String>,
    fields: BTreeMap<String, String>,
}

static HANGER: LazyLock<HangerSchema> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../hanger.schema.yaml")).expect("embedded hanger schema")
});

pub(super) fn record(text: &str) -> Result<Record, String> {
    let row: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let kind = row["kind"]
        .as_str()
        .and_then(LibraryKind::from_token)
        .ok_or("Missing or unknown library kind")?;
    let family = match kind {
        LibraryKind::Material | LibraryKind::Section => None,
        LibraryKind::Component | LibraryKind::Hanger => {
            let name = row["family"].as_str().ok_or("Supply a family")?;
            let known = if kind == LibraryKind::Component {
                matches!(
                    name,
                    "bend"
                        | "branch"
                        | "tee"
                        | "valve"
                        | "flange"
                        | "reducer"
                        | "rigid"
                        | "expansion_joint"
                        | "intensification"
                        | "olet"
                        | "instrument"
                        | "cap"
                )
            } else {
                HANGER.families.iter().any(|family| family == name)
            };
            if !known {
                return Err(format!("Unknown {} family {name}", kind.token()));
            }
            Some(name.to_owned())
        }
    };
    let entries = row["values"]
        .as_object()
        .filter(|v| !v.is_empty())
        .ok_or("Supply named values")?;
    if row.as_object().unwrap().len() != 2 + usize::from(family.is_some()) {
        return Err("Unexpected record field".into());
    }
    let mut values = BTreeMap::new();
    for (field, raw) in entries {
        if !raw.is_object() {
            return Err(format!("{field} needs a quantity with its source"));
        }
        let quantity: SourcedQuantity =
            serde_json::from_value(raw.clone()).map_err(|error| format!("{field}: {error}"))?;
        if quantity.source.trim().is_empty() {
            return Err(format!("Missing source for {field}"));
        }
        if kind == LibraryKind::Hanger && field == "spring_stiffness" {
            let axis = &MODEL.records["support"].fields["stiffness_axis"];
            if !quantity
                .dof
                .as_ref()
                .is_some_and(|dof| MODEL.types[axis].of.contains(dof))
            {
                return Err("Supply a valid dof with spring_stiffness".into());
            }
        } else if raw.get("dof").is_some() {
            return Err(format!("Unexpected dof on {field}"));
        }
        let target = family.as_deref().unwrap_or(kind.token());
        if kind == LibraryKind::Hanger {
            check_hanger(field, &quantity)?;
        } else {
            let domain = MODEL.records[target]
                .fields
                .get(field)
                .map(|name| &MODEL.types[name])
                .filter(|domain| domain.form == Form::Quantity)
                .ok_or_else(|| format!("Unknown {target} quantity {field}"))?;
            if !domain.accepts_unit(&quantity.unit) {
                return Err(format!("Invalid unit {} for {field}", quantity.unit));
            }
        }
        values.insert(field.clone(), quantity);
    }
    if kind == LibraryKind::Hanger {
        check_range(&values)?;
    }
    Ok(Record {
        kind,
        family,
        values,
    })
}

fn check_hanger(field: &str, quantity: &SourcedQuantity) -> Result<(), String> {
    let dimension = HANGER
        .fields
        .get(field)
        .and_then(|name| Dimension::from_schema_value(name).ok())
        .ok_or_else(|| format!("Unknown hanger quantity {field}"))?;
    if unit_by_symbol(&quantity.unit, dimension).is_err() {
        return Err(format!("Invalid unit {} for {field}", quantity.unit));
    }
    if quantity.value < 0.0 || (field != "variation_limit" && quantity.value == 0.0) {
        return Err(format!("Invalid hanger value for {field}"));
    }
    Ok(())
}

fn check_range(values: &BTreeMap<String, SourcedQuantity>) -> Result<(), String> {
    match (
        values.get("working_load_minimum"),
        values.get("working_load_maximum"),
    ) {
        (None, None) => Ok(()),
        (Some(low), Some(high)) if low.unit == high.unit && low.value < high.value => Ok(()),
        _ => Err("Supply both working load limits in one unit with minimum below maximum".into()),
    }
}
