//! What a person should know about a bend that solves: a kink where it meets its pipe, and a missing stress factor.
use super::*;

const NOT_IN_LINE: &str = "CURVED_BEND_TANGENT_DISCONTINUITY";

pub(crate) fn append(model: &PreviewModel, built: &BuiltModel, diagnostics: &mut Vec<Diagnostic>) {
    name_kinks(model, built, diagnostics);
    name_missing_factors(model, diagnostics);
}

fn name_missing_factors(model: &PreviewModel, diagnostics: &mut Vec<Diagnostic>) {
    use super::component_associations::{solver_consumption, user_sif};
    for bend in model.components.iter().filter(|c| is_bend_component(c) && solver_consumption(c) == "mechanics_geometry_only") {
        let entered = bend.modifiers.as_ref().and_then(|m| m.sif_user_value.as_ref());
        if user_sif(entered).is_some() {
            continue;
        }
        // Why: The calculation uses only a positive finite factor. Distinguish a rejected entry from an absent one.
        let reason = match entered {
            None => "has no stress intensification factor".to_string(),
            Some(factor) if !factor.value.is_finite() => "has a non-finite stress intensification factor, which is not used".to_string(),
            Some(factor) => format!("has a stress intensification factor of {}, which is not above zero and is not used", scalar_string(factor.value)),
        };
        diagnostics.push(diag(
            &format!("diagnostic:bend-factor:{}", exact_source_identity(&[&bend.id])),
            "COMPONENT_INTENSIFICATION_SIF_NOT_SUPPLIED",
            "info",
            format!("bend {} {reason}. The bending stresses beside it are given without intensification, and no factor is assumed", bend.id),
            vec![bend.id.clone()],
        ));
    }
}

fn name_kinks(model: &PreviewModel, built: &BuiltModel, diagnostics: &mut Vec<Diagnostic>) {
    // Why: An eccentric reducer is drawn at a slant between two parallel centre lines, so its own direction says nothing.
    let slanted: HashSet<&str> = model.components.iter()
        .filter(|c| c.kind == "reducer" && rigid_component::offset_is_read(c))
        .filter(|c| rigid_component::eccentric_offset(c).is_some_and(|o| [o.x, o.y, o.z] != [0.0; 3]))
        .filter_map(rigid_component::mapped_pipe_ref).collect();
    let arcs: HashMap<&str, [[f64; 3]; 2]> = built.curved_bend_elements.iter()
        .filter_map(|bend| Some((bend.pipe_id.as_str(), bend.macro_element.end_tangents().ok()?))).collect();
    let mut named = HashSet::new();
    for bend in &built.curved_bend_elements {
        let Some(tangents) = arcs.get(bend.pipe_id.as_str()) else { continue };
        for (index, away) in [(bend.node_i, tangents[0]), (bend.node_j, tangents[1].map(|c| -c))] {
            let node = &model.nodes[index];
            let others: Vec<(&str, [f64; 3])> = model.pipe_segments.iter()
                .filter(|pipe| pipe.id != bend.pipe_id && (pipe.from == node.id || pipe.to == node.id))
                .filter_map(|pipe| Some((pipe.id.as_str(), leaving(pipe, &node.id, model, built, &arcs)?))).collect();
            let Some((pipe, direction)) = continuation(model, &node.id, &bend.pipe_id, away, &others) else { continue };
            if slanted.contains(pipe) {
                continue;
            }
            let Some(angle) = turn(away, direction).filter(|angle| *angle > TANGENCY_TOLERANCE_RAD) else { continue };
            let mut pair = [bend.pipe_id.as_str(), pipe];
            pair.sort_unstable();
            if !named.insert((node.id.as_str(), pair)) {
                continue;
            }
            diagnostics.push(diag(
                &format!("diagnostic:bend-alignment:{}", exact_source_identity(&[&bend.component_id, &bend.pipe_id, &node.id, pipe])),
                NOT_IN_LINE,
                "warning",
                format!("bend {} does not meet {pipe} in line at {}: their directions differ by {} rad ({} degrees), above the {TANGENCY_TOLERANCE_RAD} rad allowed when a bend is drawn. The case is solved for the shape as entered. The bend's flexibility and stress factors are for a bend that meets its pipes in line, and nothing accounts for the kink",
                    bend.component_id, node.id, scalar_string(angle), scalar_string(angle.to_degrees())),
                vec![bend.component_id.clone(), bend.pipe_id.clone(), node.id.clone(), pipe.to_string()],
            ));
        }
    }
}

type Leg<'a> = (&'a str, [f64; 3]);

fn continuation<'a>(model: &PreviewModel, node: &str, bend: &str, away: [f64; 3], others: &[Leg<'a>]) -> Option<Leg<'a>> {
    let [first, second] = others else {
        return if let [only] = others { Some(*only) } else { None };
    };
    let incident = [bend, first.0, second.0];
    let mut sides = model.components.iter()
        .filter(|c| c.node == node && is_branch_component(c) && component_associations::solver_consumption(c) == "mechanics_geometry_only")
        .filter_map(|c| {
            let g = c.geometry.as_ref()?;
            let (header, side) = (g.branch_header_pipe_ref.as_deref()?, g.branch_branch_pipe_ref.as_deref()?);
            (side != header && incident.contains(&header) && incident.contains(&side)).then_some(side)
        });
    if let Some(side) = sides.next() {
        if bend == side || sides.any(|other| other != side) {
            return None;
        }
        return others.iter().copied().find(|leg| leg.0 != side);
    }
    // Why: With no declared roles, only a uniquely straighter pair identifies a run.
    let other_run = turn(first.1, second.1)?;
    let a = turn(away, first.1)?;
    let b = turn(away, second.1)?;
    if a + TANGENCY_TOLERANCE_RAD < b.min(other_run) {
        Some(*first)
    } else if b + TANGENCY_TOLERANCE_RAD < a.min(other_run) {
        Some(*second)
    } else {
        None
    }
}

fn leaving(pipe: &PreviewPipe, node: &str, model: &PreviewModel, built: &BuiltModel, arcs: &HashMap<&str, [[f64; 3]; 2]>) -> Option<[f64; 3]> {
    let start = pipe.from == node;
    if let Some([first, last]) = arcs.get(pipe.id.as_str()) {
        return Some(if start { *first } else { last.map(|c| -c) });
    }
    let place = |id: &str| Some(built.nodes[node_index(model, id)?].coordinates);
    let (here, far) = (place(node)?, place(if start { &pipe.to } else { &pipe.from })?);
    Some(std::array::from_fn(|k| far[k] - here[k]))
}

fn turn(a: [f64; 3], b: [f64; 3]) -> Option<f64> {
    kink(a.map(|c| -c), b).ok()
}
