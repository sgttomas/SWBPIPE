use super::{Author, Call, Change};

impl Change {
    pub(in crate::editor) fn new(call: &Call, author: Author, request: &str) -> Self {
        Self {
            id: call.id.clone(),
            operation: call.operation.clone(),
            request: request.into(),
            author,
            target: call.arguments.target().into(),
            entries: Default::default(),
            records: Vec::new(),
            affected_loads: Vec::new(),
            expansion: None,
            corrected: Vec::new(),
            turned: Default::default(),
            relied: Vec::new(),
        }
    }
}

// Why: History captures one replay input per actual operation, even in a mixed batch.
pub(in crate::editor) fn resolved(changes: &[Change]) -> impl DoubleEndedIterator<Item = &Change> {
    changes.iter().flat_map(|change| {
        let expanded = change.expansion.as_deref();
        expanded.is_none().then_some(change).into_iter().chain(
            expanded
                .into_iter()
                .flat_map(|edit| edit.operations.iter().map(|part| &part.change)),
        )
    })
}
