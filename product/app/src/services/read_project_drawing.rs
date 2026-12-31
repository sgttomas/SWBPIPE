//! Draw the model or one published quantity of a recorded solve, even after its preview is gone.
use super::{Answer, Implementation, ProjectRead, Registration, Request};
use crate::{ingress, memory_pool::Lease, names::Names, views::projected_model};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{Memory, Need};
use swbpipe_results::reader::{Basis, Held, Identity, ViewArray, ViewQuantity};

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::ReadProject(read),
        integers: &[&["query", "page", "offset"], &["query", "page", "limit"]],
    }
}

#[derive(Deserialize)]
#[serde(tag = "view", rename_all = "snake_case", deny_unknown_fields)]
enum Drawing {
    Geometry {},
    Group {
        kind: String,
        basis: Value,
        page: Option<Range>,
    },
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Range {
    offset: usize,
    limit: usize,
}

impl Drawing {
    fn need(self) -> Result<(Need, Option<Range>), String> {
        let Self::Group { kind, basis, page } = self else {
            return Ok((Need::Quantities, None));
        };
        let basis = if basis == serde_json::json!({"model":true}) {
            None
        } else {
            if !basis.is_object() {
                return Err("Supply a basis object.".into());
            }
            let reference: Basis = serde_json::from_value(basis).map_err(|e| e.to_string())?;
            if reference.ref_id.trim().is_empty() || reference.ref_type.trim().is_empty() {
                return Err("Name the recorded case or combination.".into());
            }
            Some(reference)
        };
        Ok((Need::Group { kind, basis }, page))
    }
}

#[derive(Serialize)]
struct Selection<'a> {
    project_revision: u64,
    current: bool,
    ordinal: usize,
    id: &'a str,
}

#[derive(Serialize)]
struct Geometry<'a, T> {
    #[serde(flatten)]
    selection: Selection<'a>,
    // Why: Project continuations identify the record separately from a live solved view.
    identity: &'a Identity,
    solve: &'a str,
    quantities: Vec<ViewQuantity<'a>>,
    #[serde(flatten)]
    view: T,
}

#[derive(Serialize)]
struct Group<'a> {
    #[serde(flatten)]
    selection: Selection<'a>,
    names: Names<'a>,
    #[serde(flatten)]
    array: ViewArray<'a>,
}

// Why: A partial group must never look like a complete IF-04 array to an older client.
#[derive(Serialize)]
struct Part<'a> {
    #[serde(flatten)]
    selection: Selection<'a>,
    identity: &'a Identity,
    page: GroupPage<'a>,
}

#[derive(Serialize)]
struct GroupPage<'a> {
    kind: &'a str,
    basis: &'a Value,
    offset: usize,
    limit: usize,
    total: usize,
    next: Option<usize>,
    names: Names<'a>,
    array: ViewArray<'a>,
}

// Why: Leave room for discovery and selection in a turn of 1,024 calls with 8 KiB fragments.
const MAX_BYTES: usize = 8_000_000;

fn bounded(memory: &dyn Memory, lease: &mut Lease, reply: impl Serialize) -> Answer {
    let _buffer = memory
        .reserve(
            "the drawing buffer",
            ingress::allocation_envelope(MAX_BYTES as u64).unwrap(),
        )
        .map_err(|e| format!("Not enough memory for the drawing buffer. {e}"))?;
    let mut bytes = vec![0; MAX_BYTES];
    let mut free = bytes.as_mut_slice();
    serde_json::to_writer(&mut free, &reply)
        .map_err(|_| "The recorded drawing exceeds the reply size limit.")?;
    let used = MAX_BYTES - free.len();
    let text = &bytes[..used];
    let bound = ingress::prescan(text).map_err(|error| error.reason)?;
    // Why: The decoded value stays with the caller through encoding and transfer.
    let bytes = lease
        .bytes()
        .checked_add(bound.materialization_bytes)
        .ok_or("The drawing reply is too large.")?;
    lease
        .grow_to(bytes)
        .map_err(|e| format!("Not enough memory for the drawing reply. {e:?}"))?;
    serde_json::from_slice(text).map_err(|e| e.to_string())
}

fn read(context: ProjectRead<'_>, request: &Request) -> Answer {
    let args = &request.arguments;
    let drawing: Drawing = Drawing::deserialize(&args["query"]).map_err(|e| e.to_string())?;
    if args["query"]
        .get("page")
        .is_some_and(|page| !page.is_object())
    {
        return Err("Supply a group page with offset and limit.".into());
    }
    let (need, page) = drawing.need()?;
    let ordinal = args["ordinal"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("Name a result ordinal.")?;
    let id = args["id"].as_str().ok_or("Name a result ID.")?;
    let (_, table, identity) = context.recorded(args)?;
    let memory = context.memory;
    let kinds = &context.catalogue.kinds;
    table
        .check_row_id(ordinal, id, memory)
        .map_err(|e| e.to_string())?;
    let selection = Selection {
        project_revision: context.revision,
        current: false,
        ordinal,
        id,
    };
    if let (Need::Group { kind, basis }, Some(range)) = (&need, page) {
        return table
            .read_group_page(
                kinds.clone(),
                identity.revision,
                basis.as_ref(),
                kind,
                (range.offset, range.limit),
                memory,
                |total, array, model| {
                    selection.group(
                        memory,
                        context.reply,
                        model,
                        array,
                        Some((range, total, &args["query"])),
                    )
                },
            )
            .map_err(|e| e.to_string());
    }
    table
        .read_with_model(
            kinds.clone(),
            identity.revision,
            need.clone(),
            memory,
            |held, model| selection.project(memory, context.reply, model, held, &need),
        )
        .map_err(|e| e.to_string())
}

impl Selection<'_> {
    fn group(
        self,
        memory: &dyn Memory,
        lease: &mut Lease,
        model: &Model,
        array: ViewArray<'_>,
        part: Option<(Range, usize, &Value)>,
    ) -> Answer {
        if array.entries.is_empty() {
            return Err("The recorded solve has no such result group.".into());
        }
        // Why: Each row can insert three labels. A component alias can own its key.
        let bytes = array.entries.iter().fold(4096u64, |total, item| {
            let row = &item.source.row;
            let ids = row.entity_ref.len()
                + row.basis_ref.as_ref().map_or(0, |b| b.ref_id.len())
                + row
                    .component_body
                    .as_ref()
                    .map_or(0, |b| b.component_ref.len());
            total
                .saturating_add(4096)
                .saturating_add((ids as u64).saturating_mul(2))
        });
        let _labels = memory
            .reserve("drawing labels", bytes)
            .map_err(|e| format!("Not enough memory for the drawing labels. {e}"))?;
        let names = Names::rows(model, array.entries.iter().map(|e| &e.source.row));
        if let Some((Range { offset, limit }, total, query)) = part {
            let end = offset + array.entries.len();
            bounded(
                memory,
                lease,
                Part {
                    identity: array.identity,
                    selection: self,
                    page: GroupPage {
                        kind: query["kind"].as_str().unwrap(),
                        basis: &query["basis"],
                        offset,
                        limit,
                        total,
                        next: (end < total).then_some(end),
                        names,
                        array,
                    },
                },
            )
        } else {
            bounded(
                memory,
                lease,
                Group {
                    selection: self,
                    names,
                    array,
                },
            )
        }
    }

    fn project(
        self,
        memory: &dyn Memory,
        lease: &mut Lease,
        model: &Model,
        held: &Held,
        need: &Need,
    ) -> Answer {
        if let Need::Group { kind, basis } = need {
            let array = match basis {
                Some(reference) => held.view_array(reference, kind)?,
                None => held.model_view_array(kind)?,
            };
            self.group(memory, lease, model, array, None)
        } else {
            // Why: Each borrowed record can grow the point and connection vectors and add a node map.
            let records = model.records().records.len() as u64;
            let _projection = memory
                .reserve(
                    "drawing geometry",
                    records.saturating_add(1).saturating_mul(4096),
                )
                .map_err(|e| format!("Not enough memory for the drawing geometry. {e}"))?;
            let identity = held.identity();
            bounded(
                memory,
                lease,
                Geometry {
                    selection: self,
                    identity,
                    solve: &identity.solve,
                    quantities: held.quantities()?,
                    view: projected_model(model, identity.revision),
                },
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        SolveJobRegistry,
        memory_pool::{MemoryPool, test_host::ScriptedHost},
    };

    #[test]
    fn recorded_drawing_bounds_the_encoded_reply_and_releases_both_grants() {
        let pool = MemoryPool::new(ScriptedHost::normal());
        let jobs = SolveJobRegistry::new(pool.clone()).unwrap();
        let before = pool.reserved_total();
        let encode = |value: &str| bounded(&jobs, &mut pool.acquire_interactive(0).unwrap(), value);
        // Why: Escaping doubles each backslash and the surrounding quotes need two bytes.
        let mut text = "\\".repeat(MAX_BYTES / 2 - 1);
        assert_eq!(encode(&text).unwrap(), text);
        assert_eq!(pool.reserved_total(), before);
        text.push('x');
        assert!(encode(&text).unwrap_err().contains("size limit"));
        assert_eq!(pool.reserved_total(), before);
        text.pop();
        let encoded = serde_json::to_vec(&text).unwrap();
        let total = before
            + ingress::allocation_envelope(MAX_BYTES as u64).unwrap()
            + ingress::prescan(&encoded).unwrap().materialization_bytes;
        pool.configure(total - 1, total - 1, false).unwrap();
        let refused = encode(&text).unwrap_err();
        assert!(
            refused.contains("drawing reply") && refused.contains("PoolExhausted"),
            "{refused}"
        );
        assert_eq!(pool.reserved_total(), before);
        pool.configure(total, total, false).unwrap();
        assert_eq!(encode(&text).unwrap(), text);
        assert_eq!(pool.reserved_total(), before);
    }
}
