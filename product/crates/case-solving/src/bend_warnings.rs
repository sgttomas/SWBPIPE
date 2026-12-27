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
        // Why: A factor of zero would mean that bending causes no stress, so nobody can mean it, and it is not used.
        let reason = match entered {
            None => "has no stress intensification factor".to_string(),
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
            // Why: At a tee the bend can be the branch. The two other pipes are then in line with each other.
            let branch = others.iter().enumerate().any(|(i, (_, a))| {
                others[i + 1..].iter().any(|(_, b)| turn(*a, *b).is_some_and(|angle| angle <= TANGENCY_TOLERANCE_RAD))
            });
            if branch || others.iter().any(|(pipe, _)| slanted.contains(pipe)) {
                continue;
            }
            let nearest = others.iter().filter_map(|(pipe, out)| Some((turn(away, *out)?, *pipe))).min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((angle, pipe)) = nearest.filter(|(angle, _)| *angle > TANGENCY_TOLERANCE_RAD) else { continue };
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
