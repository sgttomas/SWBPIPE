//! Signs are those of the named model translation. A rest specifies a
//! reaction sign and a gap specifies a closing displacement sign.
use super::{map, missing, required, value, Model, Record, Value};

fn translation(row: &Record) -> Result<&str, String> {
    match row.list("restraints") {
        Some([axis]) if matches!(axis.as_str(), "UX" | "UY" | "UZ") => Ok(axis),
        _ => Err(format!(
            "support[{}].restraints needs exactly one translation",
            row.id
        )),
    }
}

pub(super) fn contact(
    row: &Record,
    model: &Model,
    family: &str,
    input: &mut Value,
    active: &mut Vec<&'static str>,
) -> Result<(), String> {
    let axis = translation(row)?;
    let mut law = map([("dof", value(axis))]);
    // Why: The active set needs a starting iterate. It does not assign the converged contact state.
    match family {
        "rest" | "gap" => {
            active.push("sense");
            let sense = row.text("sense").ok_or_else(|| missing(row, "sense"))?;
            if family == "rest" && sense == "both" {
                // Why: The kernel admits only UZ for vertical_support. A guide fixes the same single translation.
                input["family"] = value(if axis == "UZ" {
                    "vertical_support"
                } else {
                    "guide"
                });
                return Ok(());
            }
            if family == "rest" {
                law["behavior"] = value("lift_off");
                law["initial_state"] = value("active");
                law["contact_when"] = value(format!("{sense}_reaction"));
            } else {
                if sense == "both" {
                    return Err(format!(
                        "support[{}].sense must specify one gap direction",
                        row.id
                    ));
                }
                active.push("gap");
                law["behavior"] = value("gap");
                law["initial_state"] = value("inactive");
                law["closes_when"] = value(format!("{sense}_displacement"));
                law["gap"] = required(row, "gap")?;
            }
        }
        "friction" => {
            active.extend(["friction_coefficient", "normal_support"]);
            let id = row
                .text("normal_support")
                .ok_or_else(|| missing(row, "normal_support"))?;
            let normal = model.get(id).unwrap();
            let normal_axis = translation(normal)?;
            if axis == normal_axis
                || normal.text("node") != row.text("node")
                || !matches!(
                    normal.text("family"),
                    Some("rest" | "guide" | "line_stop" | "anchor")
                )
            {
                return Err(format!(
                    "support[{}].normal_support needs one orthogonal bearing direction at the same node",
                    row.id
                ));
            }
            law["behavior"] = value("friction");
            law["initial_state"] = value("sticking");
            law["friction_coefficient"] = required(row, "friction_coefficient")?;
            law["normal_reaction_source"] =
                map([("dof", value(normal_axis)), ("support_ref", value(id))]);
        }
        _ => unreachable!(),
    }
    // Why: An additional rigid restraint would prevent lift-off, gap motion or sliding.
    input["family"] = value("nonlinear");
    input["restraints"] = Value::Array(Vec::new());
    input["nonlinear"] = law;
    Ok(())
}
