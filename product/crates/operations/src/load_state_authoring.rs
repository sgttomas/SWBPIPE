//! Changing the up direction affects gravity and wind with an elevation profile.
use open_pipe_stress_canonical_json::model::Model;

pub(crate) fn affected_by_up(before: &Model, after: &Model) -> Vec<String> {
    if before.records().project.text("up") == after.records().project.text("up") {
        return Vec::new();
    }
    after
        .records()
        .records
        .iter()
        .filter(|r| {
            r.kind == "weight_load" || (r.kind == "wind_load" && r.entered("profile").is_some())
        })
        .map(|row| row.id.clone())
        .collect()
}
