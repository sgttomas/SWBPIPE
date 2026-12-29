//! Compute each division from the original leg, without accumulating rounded steps.
use super::*;
use crate::editor::transform::{pipe_properties, Run};
use crate::editor::{component, write_fields};
use crate::geometry_operations::vector;
use open_pipe_stress_canonical_json::{
    model::{Quantity, Record},
    records::VectorQuantity,
};
use open_pipe_stress_units::Dimension;
use serde_json::Value;

inventory::submit! { Binding {
    module: module_path!(),
    declaration: include_str!("../../../declarations/generate_run.json"),
    resolve: generate,
} }

fn endpoint<S: serde::Serializer>(q: &VectorQuantity, serializer: S) -> Result<S::Ok, S::Error> {
    serde_json::json!({"x":q.x,"y":q.y,"z":q.z,"unit":q.unit}).serialize(serializer)
}
#[derive(Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Geometry {
    To {
        #[serde(serialize_with = "endpoint")]
        to: VectorQuantity,
    },
    Along {
        length: Quantity,
        direction: Value,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    node: String,
    pipe: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Leg {
    parts: Vec<Part>,
    geometry: Geometry,
    #[serde(skip_serializing_if = "Option::is_none")]
    copy_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    section: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    material: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    local_y: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    properties: Option<Values>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Generate {
    legs: Vec<Leg>,
}

fn q(n: f64, u: &str) -> Datum {
    Datum::Quantity(Quantity {
        value: n,
        unit: u.into(),
    })
}
fn convert(n: f64, from: &str, to: &str) -> Result<f64, String> {
    if from == to {
        return Ok(n);
    }
    let a = crate::geometry_operations::convert(n, from, to, Dimension::Length)
        .map_err(|e| e.message)?;
    if !a.is_finite() || a == 0. && n != 0. {
        return Err("Length cannot be represented in the selected unit".into());
    }
    Ok(a)
}

impl Leg {
    fn inputs(
        &self,
        model: &Model,
        number: usize,
        chosen: &mut Vec<String>,
    ) -> Result<Values, String> {
        let mut missing = Vec::new();
        if self.section.is_none() {
            missing.push("section")
        }
        if self.material.is_none() {
            missing.push("material")
        }
        if self.local_y.is_none() {
            missing.push("local Y")
        }
        if let Some(source) = &self.copy_from {
            if !chosen.contains(source) {
                chosen.push(source.clone());
            }
            if !model.get(source).is_some_and(|r| r.kind == "pipe") {
                return Err(format!("Unknown source pipe {source}"));
            }
        } else if !missing.is_empty() {
            return Err(format!("Leg {} needs {}", number, missing.join(", ")));
        }
        let mut pipe = self.properties.clone().unwrap_or_default();
        for key in pipe.keys() {
            if !pipe_properties(key) {
                return Err(format!("Cannot supply pipe property {key}"));
            }
        }
        for (key, v) in [("section", &self.section), ("material", &self.material)] {
            if let Some(text) = v {
                pipe.insert(key.into(), Datum::Text(text.clone()));
            }
        }
        if let Some(y) = &self.local_y {
            for (k, n) in ["local_y_x", "local_y_y", "local_y_z"]
                .into_iter()
                .zip(vector(y).map_err(|e| e.message)?)
            {
                pipe.insert(k.into(), q(n, "1"));
            }
        }

        // Why: A partial replacement cannot borrow the missing coordinates from the source.
        let mut input = Record {
            id: format!("leg {number}"),
            kind: "pipe".into(),
            source: model.records().project.source.clone(),
            fields: Default::default(),
            kept: Vec::new(),
        };
        write_fields(&mut input, &pipe, model.records().project.source.author);
        component::vector(&input, "offset", false)?;
        if self.copy_from.is_some() {
            component::vector(&input, "centre_of_gravity", false)?;
        } else {
            component::weight(&input)?;
        }
        Ok(pipe)
    }
}

impl Geometry {
    fn positions(
        &self,
        start: &open_pipe_stress_canonical_json::model::Record,
        previous: Option<([f64; 3], &str)>,
    ) -> Result<([f64; 3], [f64; 3], &str), String> {
        let unit = match self {
            Geometry::To { to } => &to.unit,
            Geometry::Along { length, .. } => &length.unit,
        };
        let mut p = [0.; 3];
        for (axis, key) in ["x", "y", "z"].into_iter().enumerate() {
            let (value, from) = if let Some((point, last)) = previous {
                (point[axis], last)
            } else {
                let q = start
                    .quantity(key)
                    .ok_or_else(|| format!("Missing {}.{key}", start.id))?;
                (q.value, q.unit.as_str())
            };
            p[axis] = convert(value, from, unit)?;
        }
        let end = match self {
            Geometry::To { to } => [to.x, to.y, to.z],
            Geometry::Along { length, direction } => {
                if length.value <= 0. {
                    return Err("Nonpositive length".into());
                }
                let v = vector(direction).map_err(|e| e.message)?;
                let dir = crate::editor::transform::unit(v).ok_or("A direction cannot be zero")?;
                std::array::from_fn(|a| p[a] + length.value * dir[a])
            }
        };
        if end.iter().any(|x| !x.is_finite()) {
            return Err("Nonfinite endpoint".into());
        }

        Ok((p, end, unit))
    }
}

fn generate(
    list: &Catalogue,
    model: &Model,
    input: ExpansionInput<'_>,
) -> Result<Expansion, String> {
    let Generate { legs } = input.decode()?;
    let start = model
        .get(input.target)
        .filter(|n| n.kind == "node")
        .ok_or("Expected a starting node")?;
    if legs.is_empty() {
        return Err("Give at least one leg".into());
    }
    let mut previous: Option<([f64; 3], &str)> = None;
    let mut from = start.id.clone();
    let mut chosen = vec![start.id.clone()];
    let mut used = model.records().identities();
    let mut calls = Vec::new();
    for (i, leg) in legs.iter().enumerate() {
        let properties = leg.inputs(model, i + 1, &mut chosen)?;
        if leg.parts.is_empty() {
            return Err("Each leg needs identities".into());
        }
        let (p, end, unit) = leg.geometry.positions(start, previous)?;
        for (j, part) in leg.parts.iter().enumerate() {
            let point = if j + 1 == leg.parts.len() {
                end
            } else {
                let t = (j + 1) as f64 / leg.parts.len() as f64;
                std::array::from_fn(|a| p[a] + t * (end[a] - p[a]))
            };
            if point.iter().any(|v| !v.is_finite()) {
                return Err("Nonfinite division point".into());
            }
            let node = ["x", "y", "z"]
                .into_iter()
                .zip(point)
                .map(|(k, n)| (k.into(), q(n, unit)))
                .collect();
            let mut pipe = properties.clone();
            if j != 0 {
                pipe.retain(|key, _| !crate::editor::transform::lumped(key));
            }
            for target in [&part.node, &part.pipe] {
                if !used.insert(target.clone()) {
                    return Err(format!("Identity {target} already in use"));
                }
            }
            let create = |target: &str, values, position| Arguments::Create {
                target: target.into(),
                position,
                values,
                record: None,
                case: None,
                unanswered: None,
                carried: None,
            };
            let position = model.records().records.len() + calls.len();
            calls.push(Call {
                id: format!("{}-{}", input.id, calls.len()),
                operation: list.operation("create_node")?.name.clone(),
                arguments: create(&part.node, node, position),
            });
            let (definition, arguments) = if let Some(source) = &leg.copy_from {
                let run = Run::leg(source, &part.pipe, &from, &part.node, pipe, j == 0);
                (
                    list.operation("transform_pipe_run")?,
                    Arguments::Transform {
                        target: source.clone(),
                        run,
                    },
                )
            } else {
                pipe.insert("from_node".into(), Datum::Text(from.clone()));
                pipe.insert("to_node".into(), Datum::Text(part.node.clone()));
                (
                    list.operation("connect_pipe_run")?,
                    create(&part.pipe, pipe, position + 1),
                )
            };
            calls.push(Call {
                id: format!("{}-{}", input.id, calls.len()),
                operation: definition.name.clone(),
                arguments,
            });
            from = part.node.clone();
        }
        previous = Some((end, unit));
    }
    Ok(Expansion {
        calls,
        selection: chosen
            .into_iter()
            .map(|record| Selection::Record { record })
            .collect(),
        retain: &["legs"],
    })
}
