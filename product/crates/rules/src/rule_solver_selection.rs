//! Which of a case's rows an input of a pack names.
//!
//! Equality is exact on every member. An absent optional member matches only a row
//! without it.

use open_pipe_stress_canonical_json::model::Model;
use swbpipe_results::reader::Row;
use swbpipe_results::section_basis;

use crate::rule_pack_document::{BasisRef, SolverResultSelector};

// Why: A rod's row names it only in the row id, as the solve writes it.
const TIE_ROD_KIND: &str = "connector_tie_rod_force_v1";
const TIE_ROD_LOCATION: &str = "tie_rod";

fn stable_suffix(id: &str) -> String {
    id.replace(':', "-")
}

fn tie_rod_row_tail(component: &str, rod: &str) -> String {
    format!(
        "connector:{}:tie-rod-force:{TIE_ROD_LOCATION}:{}:t_r",
        stable_suffix(component),
        stable_suffix(rod)
    )
}

fn is_tie_rod_row_id(id: &str, case: &str, tail: &str) -> bool {
    id.strip_prefix("result:") == Some(tail)
        || id.strip_prefix(&format!("result:loadcase:{}:", stable_suffix(case))) == Some(tail)
}

// Why: A row's id can spell two rods alike. The model's own list decides, or no rod matches.
pub(crate) fn tie_rod_of(model: &Model, row: &Row, basis: &BasisRef) -> Option<String> {
    if row.kind != TIE_ROD_KIND {
        return None;
    }
    let rods = model.get(&row.entity_ref)?.list("rods")?;
    let spelled = |rod: &&String| is_tie_rod_row_id(&row.id, &basis.ref_id, &tie_rod_row_tail(&row.entity_ref, rod));
    let mut spelled = rods.iter().filter(spelled);
    spelled.next().filter(|_| spelled.next().is_none()).cloned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowSectionBasis {
    Absent,
    Named(&'static str),
    Malformed,
}

fn row_section_basis(row: &Row) -> RowSectionBasis {
    let Some(token) = row.metadata.as_ref().map(|metadata| metadata.basis.as_str()) else {
        return RowSectionBasis::Absent;
    };
    if !token.contains("section_basis=") {
        return RowSectionBasis::Absent;
    }
    match section_basis::split_token(token) {
        Some((_, basis)) => RowSectionBasis::Named(basis),
        None => RowSectionBasis::Malformed,
    }
}

// Why: A selector that reads each place names no entity or location.
pub(crate) fn row_matches(selector: &SolverResultSelector, row: &Row, row_rod: Option<&str>) -> bool {
    let metadata = row.metadata.as_ref();
    if let Some(entity) = &selector.entity_ref {
        let location = metadata.map(|metadata| metadata.location.as_str());
        if *entity != row.entity_ref || location != selector.location.as_deref() {
            return false;
        }
    }
    if metadata.map(|metadata| metadata.component.as_str()) != selector.component.as_deref() {
        return false;
    }
    let section_matches = match row_section_basis(row) {
        RowSectionBasis::Malformed => false,
        RowSectionBasis::Absent => selector.section_basis.is_none(),
        RowSectionBasis::Named(named) => selector.section_basis.as_deref() == Some(named),
    };
    section_matches && row_rod == selector.tie_rod.as_deref() && (row_rod.is_some() || row.kind != TIE_ROD_KIND)
}

const HELD_STATUS_OPERAND_BASIS: &str = "held_status_operand";

// Why: A held operand is a step towards a combination and never its result.
pub(crate) fn held_operand(row: &Row) -> bool {
    row.metadata.as_ref().is_some_and(|metadata| metadata.basis == HELD_STATUS_OPERAND_BASIS)
}
