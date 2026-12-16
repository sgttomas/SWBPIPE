//! Reconstruct the previous record order using only an IF-08 change and its result.
use open_pipe_stress_canonical_json::model::Model;
use open_pipe_stress_operation_applier::editor::Change;

pub fn restore(current: &Model, change: &Change) -> Model {
    let mut data = current.records().clone();
    for pair in &change.records {
        if let Some(after) = &pair.after {
            assert_eq!(current.get(&after.record.id), Some(&after.record));
            data.records.retain(|r| r.id != after.record.id);
        }
    }
    let mut previous: Vec<_> = change
        .records
        .iter()
        .filter_map(|pair| pair.before.as_ref())
        .collect();
    previous.sort_by_key(|item| item.position);
    for snapshot in previous {
        if let Some(position) = snapshot.position {
            data.records.insert(position, snapshot.record.clone());
        } else {
            assert_eq!(data.project.id, snapshot.record.id);
            data.project = snapshot.record.clone();
        }
    }
    Model::from_records(data).unwrap()
}
