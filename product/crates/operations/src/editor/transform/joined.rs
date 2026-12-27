//! Keep a bend whole when it moves with the selection. Refuse a move that would put a kink between
//! the bend and a pipe left out, or that would leave an end or a terminal of the bend behind.
use super::beside::unclaimed;
use super::{terminals, Motion, Run};
use crate::bend_authoring::sub;
use crate::editor::component::included_angle;
use crate::editor::{creation, routing::same_position};
use crate::pipe_reconnect::kernel_axes;
use open_pipe_stress_canonical_json::model::{Model, Record};
use open_pipe_stress_product_physics::{arc_geometry, kink, TANGENCY_TOLERANCE_RAD};
use open_pipe_stress_units::Dimension;
use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};

type Point = [f64; 3];

pub(super) fn check(
    run: &Run,
    motion: &Motion,
    before: &Model,
    after: &Model,
) -> Result<(), String> {
    if motion.still() {
        return Ok(());
    }
    let selected = run.members(before);
    let chosen = |id: &str| selected.iter().any(|row| row.id == id);
    let rows = &before.records().records;

    let keys = [
        "from_node",
        "to_node",
        "centre",
        "tangent",
        "branch_node",
        "run_node",
    ];
    let moved: BTreeSet<_> = selected
        .iter()
        .flat_map(|row| keys.iter().filter_map(|key| row.text(key)))
        .collect();

    let Some(component) = selected.iter().copied().find(|row| row.kind != "pipe") else {
        return Ok(());
    };
    for part in selected.iter().filter(|row| row.kind == "bend") {
        for pipe in rows.iter().filter(|r| r.kind == "pipe" && !chosen(&r.id)) {
            straight(motion, before, after, part, pipe)?;
        }
    }
    // Why: Two selected parts can share a terminal, so ask only what the parts left out claim.
    let alone = unclaimed(before, &selected);
    let links = terminals::links(before);
    for end in rows.iter().filter(|row| row.kind == "end") {
        let id = end.id.as_str();
        let linked = alone.contains(&id);
        let owns = |part: &&&Record| {
            end.text("element") == Some(&part.id)
                || lists(part, "ends", id)
                || part.text("closed_end") == Some(id)
        };
        let owner = selected.iter().find(owns).copied();
        let Some(part) = owner.or(linked.then_some(component)) else {
            continue;
        };
        if let Some(node) = end.text("node") {
            // Why: A mirror in the plane of the line moves neither the node nor the terminal.
            if !moved.contains(node) && !followed(motion, before.get(node).unwrap(), after)? {
                return Err(left(part, end, "it names a node that stays"));
            }
        } else if linked && !followed(motion, end, after)? {
            // Why: Turning an attached end separately in its own units can round differently.
            let matches = links[id].matches(before, end)?;
            if !matches.is_empty()
                && matches.iter().all(|node| {
                    moved.contains(node)
                        && same_position(after.get(id).unwrap(), after.get(node).unwrap())
                            .unwrap_or(false)
                })
            {
                continue;
            }
            let partial = rows.iter().find(|region| {
                let members = region.list("members").unwrap_or_default();
                lists(region, "terminals", id) && !members.iter().all(|id| chosen(id))
            });
            let why = partial.map_or("it would not move along".into(), |region| {
                format!("only part of pressure region {} is selected", region.id)
            });
            return Err(left(part, end, &why));
        }
    }
    Ok(())
}

// Why: Several rules decide which terminals move, so compare where this one is with where it belongs.
fn followed(motion: &Motion, row: &Record, after: &Model) -> Result<bool, String> {
    let place = |row: &Record| {
        let [x, y, z] = ["x", "y", "z"].map(|key| row.quantity(key).cloned());
        Some([x?, y?, z?])
    };
    let Some(old) = place(row) else {
        return Ok(true);
    };
    Ok(after.get(&row.id).and_then(place) == Some(motion.landed(&old)?))
}

fn lists(row: &Record, key: &str, id: &str) -> bool {
    row.list(key).unwrap_or_default().iter().any(|v| v == id)
}

fn left(part: &Record, end: &Record, why: &str) -> String {
    format!(
        "This move could leave end {} of {} {} behind, because {why}",
        end.id, part.kind, part.id
    )
}

fn straight(
    motion: &Motion,
    before: &Model,
    after: &Model,
    bend: &Record,
    pipe: &Record,
) -> Result<(), String> {
    for start in [true, false] {
        let node = bend.text(if start { "from_node" } else { "to_node" });
        let ends = [pipe.text("from_node"), pipe.text("to_node")];
        let far = match ends {
            [Some(a), Some(b)] if Some(b) == node => a,
            [Some(a), Some(b)] if Some(a) == node => b,
            _ => continue,
        };
        let node = node.unwrap();
        // Why: Both legs point along the line in the direction from the start of the bend to its end.
        let leg = |model: &Model| -> Result<Point, String> {
            let (at, far) = (at(model, node)?, at(model, far)?);
            Ok(if start { sub(at, far) } else { sub(far, at) })
        };
        let angle = |a, b| kink(a, b).map_err(|e| e.to_string());
        let old = leg(before)?;
        // Why: Without an arc the pipe itself is the only record of the direction in which it met the bend.
        let tangent = tangents(before, bend)?.map_or(old, |[i, j]| if start { i } else { j });
        if angle(old, tangent)? > TANGENCY_TOLERANCE_RAD {
            continue;
        }
        // Why: The solver reads the arc from the stored nodes, which can round.
        let turned = match tangents(after, after.get(&bend.id).unwrap())? {
            Some([i, j]) => {
                if start {
                    i
                } else {
                    j
                }
            }
            None => motion.direction(tangent, false, false),
        };
        if angle(leg(after)?, turned)? > TANGENCY_TOLERANCE_RAD {
            return Err(format!(
                "This move would put a kink at {node} between bend {} and pipe {}, which are in \
                 line now. Select {} too",
                bend.id, pipe.id, pipe.id
            ));
        }
    }
    Ok(())
}

fn at(model: &Model, node: &str) -> Result<Point, String> {
    creation::position(model.get(node).unwrap())
}

fn tangents(model: &Model, bend: &Record) -> Result<Option<[Point; 2]>, String> {
    let y = ["local_y_x", "local_y_y", "local_y_z"].map(|key| bend.quantity(key));
    let [Some(x), Some(y), Some(z)] = y else {
        return Ok(None);
    };
    let y = [x.value, y.value, z.value];
    let [from, to] = ["from_node", "to_node"].map(|key| at(model, bend.text(key).unwrap()));
    let chord = sub(to?, from?);
    let positive = |key, dimension| {
        let given = bend.quantity(key).is_some();
        given
            .then(|| creation::normalized(bend, key, dimension, creation::Range::Positive))
            .transpose()
    };
    let radius = positive("radius", Dimension::Length)?;
    let stated = positive("angle", Dimension::Angle)?;
    // Why: The solver takes a minor arc from the chord and the radius, not from the angle stated beside them.
    if let Some(radius) = radius.filter(|_| stated.is_none_or(|angle| angle < PI)) {
        if let Ok(arc) = arc_geometry(chord, radius, y) {
            return Ok(Some([arc.tangent_i, arc.tangent_j]));
        }
    }
    // Why: An imported bend can turn through a half circle or more, where the kernel defines no arc.
    let (Some(stated), Some([along, bow, _])) = (stated, kernel_axes(chord, y)) else {
        return Ok(None);
    };
    let angle = match radius {
        Some(_) if stated > PI => TAU - included_angle(bend, creation::span(model, bend, true)?)?,
        _ => stated,
    };
    let (s, c) = (angle / 2.).sin_cos();
    Ok(Some(
        [s, -s].map(|s| [0, 1, 2].map(|i| c * along[i] + s * bow[i])),
    ))
}
