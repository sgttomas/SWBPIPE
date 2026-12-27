//! Read the steps that a refusal names when it found no shorter order.
use super::{Document, History, Travel};

pub fn sure<D: Document>(reason: &str, history: &History<D>) -> Option<Vec<Travel>> {
    let (_, way) = reason.split_once(". To be sure, ")?;
    let mut acts = Vec::new();
    for part in way.split(", then ") {
        if let Some(step) = part.strip_prefix("undo each step from the newest back to step ") {
            let last: u64 = step.parse().unwrap();
            let live = history.steps().zip(1..).filter(|(step, _)| step.applied);
            let mut live: Vec<_> = live.map(|(_, n)| n).filter(|n| *n >= last).collect();
            live.reverse();
            acts.extend(live.into_iter().map(Travel::UndoStep));
            continue;
        }
        let named = part.strip_prefix("redo step").unwrap();
        let named = named.strip_suffix(" in order").unwrap();
        let named = named.trim_start_matches('s').replace(" and ", ", ");
        for span in named.split(", ") {
            let (a, b) = span.split_once(" to ").unwrap_or((span, span));
            let [a, b]: [u64; 2] = [a, b].map(|n| n.trim().parse().unwrap());
            acts.extend((a..=b).map(Travel::RedoStep));
        }
    }
    Some(acts)
}
