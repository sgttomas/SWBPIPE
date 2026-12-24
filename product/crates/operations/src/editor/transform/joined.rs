//! Keep a bend whole when it moves with the selection. Refuse a move that would put a kink between
//! the bend and a pipe left out, or that would leave an end or a terminal of the bend behind.
use super::{Motion, Run};
use crate::bend_authoring::sub;
use crate::editor::{creation, routing::same_position};
use open_pipe_stress_canonical_json::model::{Model, Record};
use open_pipe_stress_product_physics::{arc_geometry, kink, TANGENCY_TOLERANCE_RAD};
use open_pipe_stress_units::Dimension;
use std::collections::BTreeSet;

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
    let chosen = |id: &str| run.pipes.iter().any(|name| name == id);
    let rows = &before.records().records;
    let parts = || rows.iter().filter(|row| chosen(&row.id));
    let keys = ["from_node", "to_node", "centre", "tangent"];
    let moved: BTreeSet<_> = parts()
        .flat_map(|row| keys.iter().filter_map(|key| row.text(key)))
        .collect();
    for bend in parts().filter(|row| row.kind == "bend") {
        for pipe in rows.iter().filter(|r| r.kind == "pipe" && !chosen(&r.id)) {
            straight(motion, before, after, bend, pipe)?;
        }
        for end in rows.iter().filter(|row| row.kind == "end") {
            let own = end.text("element") == Some(&bend.id) || lists(bend, "ends", &end.id);
            if own && end.text("node").is_some_and(|node| !moved.contains(node)) {
                return Err(left(bend, end, "it names a node that stays"));
            }
        }
        for region in rows.iter().filter(|row| lists(row, "members", &bend.id)) {
            let members = region.list("members").unwrap_or_default();
            let staying: Vec<_> = members.iter().filter(|id| !chosen(id)).collect();
            for id in region.list("terminals").unwrap_or_default() {
                let end = before.get(id).unwrap();
                if staying.is_empty() || end.text("node").is_some() || after.get(id) != Some(end) {
                    continue;
                }
                let stays = staying.iter().any(|member| stands(before, end, member));
                if !stays {
                    let why = format!("only part of pressure region {} is selected", region.id);
                    return Err(left(bend, end, &why));
                }
            }
        }
    }
    Ok(())
}

fn lists(row: &Record, key: &str, id: &str) -> bool {
    row.list(key).unwrap_or_default().iter().any(|v| v == id)
}

fn left(bend: &Record, end: &Record, why: &str) -> String {
    format!(
        "This move could leave end {} of bend {} behind, because {why}",
        end.id, bend.id
    )
}

fn stands(model: &Model, end: &Record, member: &str) -> bool {
    let member = model.get(member).unwrap();
    ["from_node", "to_node", "branch_node", "run_node"]
        .iter()
        .filter_map(|key| model.get(member.text(key)?))
        .any(|node| same_position(end, node).unwrap_or(false))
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
        let turned = motion.direction(tangent, false, false);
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
    if bend.quantity("radius").is_none() {
        return Ok(None);
    }
    let radius =
        creation::normalized(bend, "radius", Dimension::Length, creation::Range::Positive)?;
    let [from, to] = ["from_node", "to_node"].map(|key| at(model, bend.text(key).unwrap()));
    let arc = arc_geometry(sub(to?, from?), radius, [x.value, y.value, z.value]);
    Ok(arc.ok().map(|arc| [arc.tangent_i, arc.tangent_j]))
}
