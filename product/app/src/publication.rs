//! The worker moves each typed result into the table before sending it to the session.
use crate::Handler;
use crate::SolveBytes;
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;
use swbpipe_case_solving::{Diagnostic, MechanicsEnvelope, ResultItem};
use swbpipe_model_records::records::StatusEnvelope;
use swbpipe_results::reader::{
    Basis, Builder, ComponentBody, Frame, Held, Identity, Kinds, Metadata, Row,
};

#[derive(Serialize)]
struct Context {
    model_ref: String,
    status: StatusEnvelope,
    diagnostics: Vec<Diagnostic>,
}

fn record(item: ResultItem) -> Row {
    Row {
        id: item.id,
        kind: item.kind,
        value: Some(item.value),
        unit: item.unit,
        entity_ref: item.entity_ref,
        basis_ref: item.basis_ref.map(|r| Basis::new(r.ref_type, r.ref_id)),
        metadata: item.metadata.map(|m| Metadata {
            component: m.component,
            coordinate_system: m.coordinate_system,
            location: m.location,
            basis: m.basis,
            sign_convention: m.sign_convention,
        }),
        source_result_refs: item.source_result_refs,
        component_body: item.component_body.map(|b| ComponentBody {
            component_ref: b.component_ref,
            stiffness_scale: b.stiffness_scale,
            section_role: b.section_role.into(),
        }),
    }
}

pub(crate) fn encode(output: MechanicsEnvelope, limit: usize) -> Result<Vec<u8>, String> {
    let MechanicsEnvelope {
        model_ref,
        status,
        diagnostics,
        results,
        ..
    } = output;
    let context = Context {
        model_ref,
        status,
        diagnostics,
    };
    // Why: The context contains only text and lists, with no fallible custom serializer or map keys.
    let labels = serde_json::to_string(&context).unwrap();
    let mut table = match Builder::with_context(results.len(), limit, labels) {
        Ok(table) => table,
        Err(error) => return Err(error),
    };
    for item in results {
        table.push(record(item))?;
    }
    table.finish()
}

pub(crate) fn receive(bytes: Vec<u8>) -> Result<Frame, String> {
    let frame = Frame::open(bytes)?;
    frame.context()?;
    Ok(frame)
}

#[derive(Serialize)]
struct Reading<T> {
    current: bool,
    #[serde(flatten)]
    data: T,
}

pub(crate) fn read(
    saved: &SolveBytes,
    state: &str,
    current: bool,
    kinds: &Arc<Kinds>,
    handler: Handler,
    arguments: &Value,
) -> Result<Value, String> {
    if saved.state != state {
        return Err("Result belongs to a different model state".into());
    }
    saved.with_reader(kinds.clone(), |table| {
        if handler == Handler::ResultPage {
            let query =
                serde_json::from_value(arguments["query"].clone()).map_err(|e| e.to_string())?;
            let data = table.page(&query)?;
            return Ok(crate::wire::value(Reading { current, data }));
        }
        let basis: Basis =
            serde_json::from_value(arguments["basis"].clone()).map_err(|e| e.to_string())?;
        if basis.ref_id.trim().is_empty() || basis.ref_type.trim().is_empty() {
            return Err("Name the case or combination".into());
        }
        let kind = arguments["kind"].as_str().ok_or("Name a result kind")?;
        let data = table.array(&basis, kind)?;
        Ok(crate::wire::value(Reading { current, data }))
    })
}

impl SolveBytes {
    pub fn context(&self) -> &str {
        self.frame.context().unwrap()
    }

    pub fn bytes(&self) -> usize {
        self.frame.bytes().len()
    }

    /// Keep the reservation live while the caller reads from the shared frame.
    pub fn with_reader<T>(
        &self,
        kinds: Arc<Kinds>,
        read: impl FnOnce(&Held) -> Result<T, String>,
    ) -> Result<T, String> {
        let identity = Identity {
            solve: self.job.clone(),
            state: self.state.clone(),
            revision: self.revision,
        };
        let table = Held::new(identity, self.frame.clone(), kinds)?;
        read(&table)
    }
}
