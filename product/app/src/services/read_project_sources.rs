//! Inspect recorded sources without consulting a working document or an external file.
use super::{Answer, Implementation, ProjectRead, Registration, Request};
use serde::{Deserialize, Serialize};
use serde_json::json;
use swbpipe_model_records::{
    document_validator::is_file_name,
    model::{Origin, Quantity},
};
use swbpipe_project_store::{
    Evaluation, LibraryInput, Memory, Need, Project, RunHead, Source,
    references::{library_uses, stored_pack_version},
};

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::ReadProject(read),
        integers: &[&["query", "offset"], &["query", "limit"], &["query", "revision"]],
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Query<'a> {
    Library {
        offset: usize,
        limit: usize,
    },
    Runs {
        solve: &'a str,
        revision: u64,
        offset: usize,
        limit: usize,
    },
    Evaluations {
        solve: &'a str,
        revision: u64,
        run: &'a str,
        offset: usize,
        limit: usize,
    },
}

const UNAVAILABLE: &str = "Cannot verify these sources in the selected project record.";
const TOO_LARGE: &str = "The recorded sources exceed the page size. Request fewer rows.";
const PAGE_BYTES: usize = 48 * 1024;

// Why: A single name or set of inputs can be large, even on a one-row page.
fn bounded(data: &impl Serialize) -> Answer {
    let mut bytes = vec![0; PAGE_BYTES];
    let mut space = bytes.as_mut_slice();
    serde_json::to_writer(&mut space, data).map_err(|_| TOO_LARGE)?;
    let used = PAGE_BYTES - space.len();
    serde_json::from_slice(&bytes[..used]).map_err(|_| UNAVAILABLE.into())
}

fn digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn text(value: &str) -> bool {
    !value.trim().is_empty() && !value.contains('\0')
}

fn leaf(file: &str) -> bool {
    is_file_name(file) && !file.contains('\0')
}

fn checked(source: &Source) -> Result<&Source, String> {
    let valid = stored_pack_version(source.version_label()).is_ok()
        && match source {
            Source::Saved {
                name,
                file,
                content_sha256,
                ..
            } => text(name) && leaf(file) && digest(content_sha256),
            Source::Draft {
                name,
                opened_from,
                content_sha256,
                ..
            } => {
                text(name)
                    && digest(content_sha256)
                    && opened_from
                        .as_ref()
                        .is_none_or(|(file, hash)| leaf(file) && digest(hash))
            }
        };
    valid.then_some(source).ok_or_else(|| UNAVAILABLE.into())
}

fn checked_head(head: &RunHead) -> Result<&Source, String> {
    if !text(&head.recorded)
        || head.run.rules.iter().any(|r| !text(&r.id))
        || head
            .run
            .cases
            .iter()
            .any(|c| !text(&c.id) || !matches!(c.basis.as_str(), "load_case" | "combination"))
        || head
            .run
            .library
            .iter()
            .any(|input| !text(&input.input_id) || checked(&input.source).is_err())
    {
        return Err(UNAVAILABLE.into());
    }
    checked(&head.run.source)
}

#[derive(Serialize)]
struct LibraryRow<'a> {
    record: &'a str,
    record_kind: &'a str,
    field: Option<&'a str>,
    origin: &'a Origin,
}

#[derive(Serialize)]
struct RunRow<'a> {
    run: &'a str,
    recorded: &'a str,
    count: u64,
    source: &'a Source,
}

#[derive(Serialize)]
struct Row<'a> {
    ordinal: usize,
    rule: &'a str,
    case: Option<&'a str>,
    basis: Option<&'a str>,
    outcome: &'static str,
    value: Option<&'a Quantity>,
    limit: Option<&'a Quantity>,
    inputs: Vec<&'a LibraryInput>,
}

fn row<'a>(
    head: &'a RunHead,
    evaluation: &'a Evaluation,
    ordinal: usize,
) -> Result<Row<'a>, String> {
    let mut inputs: Vec<&LibraryInput> = Vec::new();
    for read in &evaluation.entered {
        let mut found = head
            .run
            .library
            .iter()
            .filter(|i| i.input_id == read.input_id);
        if let Some(input) = found.next() {
            if found.next().is_some()
                || !text(&input.value.unit)
                || read.read.unit != input.value.unit
                || read.read.value.to_bits() != input.value.value.to_bits()
            {
                return Err(UNAVAILABLE.into());
            }
            // Why: A rule may read one input repeatedly. Check each reading, show the binding once.
            if inputs.iter().any(|i| i.input_id == input.input_id) {
                continue;
            }
            if inputs.len() >= 128 {
                return Err(TOO_LARGE.into());
            }
            inputs.push(input);
        }
    }
    let (outcome, value, limit) = match &evaluation.result {
        Ok(o) => (
            if o.exceeds { "exceeding" } else { "within" },
            o.value.as_ref(),
            o.limit.as_ref(),
        ),
        Err(_) => ("no_outcome", None, None),
    };
    let case = evaluation
        .case
        .map(|i| head.run.cases.get(i).ok_or(UNAVAILABLE))
        .transpose()?;
    Ok(Row {
        ordinal,
        rule: &head.run.rules.get(evaluation.rule).ok_or(UNAVAILABLE)?.id,
        case: case.map(|c| c.id.as_str()),
        basis: case.map(|c| c.basis.as_str()),
        outcome,
        value,
        limit,
        inputs,
    })
}

fn read(context: ProjectRead<'_>, request: &Request) -> Answer {
    let args = &request.arguments;
    let state = args["state"]
        .as_str()
        .filter(|s| digest(s))
        .ok_or(UNAVAILABLE)?;
    let query: Query =
        Query::deserialize(&args["query"]).map_err(|_| "Invalid recorded source query.")?;
    let (offset, limit) = match query {
        Query::Library { offset, limit }
        | Query::Runs { offset, limit, .. }
        | Query::Evaluations { offset, limit, .. } => (offset, limit),
    };
    if !(1..=8).contains(&limit) || offset.checked_add(limit).is_none() {
        return Err("Request one to eight rows at a valid offset.".into());
    }
    let memory = context.memory;
    let _reply = memory.reserve("recorded source page", 2 * 1024 * 1024)?;
    let project = context.project.ok_or(UNAVAILABLE)?;
    let mut reply = match query {
        Query::Library { .. } => project
            .with_model(state, memory, |model| -> Answer {
                if model.state_id() != state {
                    return Err(UNAVAILABLE.into());
                }
                let mut uses = library_uses(model).skip(offset);
                let rows: Vec<_> = uses
                    .by_ref()
                    .take(limit)
                    .map(|u| {
                        let Origin::Library {
                            file,
                            version,
                            content_sha256,
                            record,
                        } = &u.source.origin
                        else {
                            return Err(UNAVAILABLE);
                        };
                        if !leaf(file)
                            || !text(version)
                            || !text(record)
                            || !digest(content_sha256)
                            || !text(&u.record.id)
                            || !text(&u.record.kind)
                            || !u.field.is_none_or(text)
                        {
                            return Err(UNAVAILABLE);
                        }
                        Ok(LibraryRow {
                            record: &u.record.id,
                            record_kind: &u.record.kind,
                            field: u.field,
                            origin: &u.source.origin,
                        })
                    })
                    .collect::<Result<_, _>>()?;
                Ok(json!({"rows":bounded(&rows)?,"more":uses.next().is_some()}))
            })
            .map_err(|_| UNAVAILABLE)??,
        Query::Runs {
            solve, revision, ..
        }
        | Query::Evaluations {
            solve, revision, ..
        } => {
            let target = json!({"state":state,"solve":solve,"revision":revision});
            let (_, table, identity) = context.recorded(&target).map_err(|_| UNAVAILABLE)?;
            let selected = match query {
                Query::Evaluations { run, .. } => Some(run),
                _ => None,
            };
            table
                .read(
                    context.catalogue.kinds.clone(),
                    identity.revision,
                    Need::Rows(0),
                    memory,
                    // Why: Only the inner result can expose a page size refusal without revealing storage errors.
                    |_| Ok(runs(project, memory, state, solve, selected, offset, limit)),
                )
                .map_err(|_| UNAVAILABLE)??
        }
    };
    reply["state"] = args["state"].clone();
    reply["project_revision"] = context.revision.into();
    reply["current"] = false.into();
    reply["query"] = args["query"].clone();
    let answer = bounded(&reply);
    #[cfg(test)]
    if let Some(pause) = stop::PAUSE.take() {
        pause();
    }
    answer
}

#[cfg(test)]
mod stop;

fn runs(
    project: &Project,
    memory: &dyn Memory,
    state: &str,
    solve: &str,
    selected: Option<&str>,
    offset: usize,
    limit: usize,
) -> Answer {
    let (names, more) = match selected {
        Some(name) if digest(name) => (vec![name.to_owned()], false),
        Some(_) => return Err(UNAVAILABLE.into()),
        None => project
            .run_names(solve, offset, limit, memory)
            .map_err(|_| UNAVAILABLE)?,
    };
    let mut rows = Vec::new();
    for name in names {
        let data = project
            .with_run(&name, memory, |head| -> Answer {
                if head.state != state || head.solve != solve || head.name != name {
                    return Err(UNAVAILABLE.into());
                }
                let source = checked_head(&head)?;
                if selected.is_none() {
                    return bounded(&RunRow {
                        run: &name,
                        recorded: &head.recorded,
                        source,
                        count: head.count(),
                    });
                }
                let page = project
                    .run_page(&name, offset as u64, limit as u64, memory)
                    .map_err(|_| UNAVAILABLE)?;
                let rows = page
                    .evaluations
                    .iter()
                    .enumerate()
                    .map(|(i, e)| row(&head, e, offset + i))
                    .collect::<Result<Vec<_>, _>>()?;
                let more = ((offset + rows.len()) as u64) < head.count();
                Ok(json!({"rows":bounded(&rows)?, "more":more, "source":bounded(source)?}))
            })
            .map_err(|_| UNAVAILABLE)??;
        if selected.is_some() {
            return Ok(data);
        }
        rows.push(data);
    }
    Ok(json!({"rows":rows,"more":more}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use swbpipe_project_store::Lease;

    struct Refuse;

    impl Memory for Refuse {
        fn reserve(&self, what: &str, _: u64) -> Result<Box<dyn Lease>, String> {
            Err(format!("No grant for {what}"))
        }
    }

    #[test]
    fn refuse_before_reading_or_returning_an_oversized_page() {
        let project = Project::new().unwrap();
        let context = ProjectRead {
            project: Some(&project),
            memory: &Refuse,
            catalogue: &crate::Capabilities::installed().unwrap(),
            revision: 1,
        };
        let request =
            serde_json::from_value(json!({"request":"trial","id":"read","expected":{"model":1},
            "arguments":{"state":"a".repeat(64),"query":{"kind":"library","offset":0,"limit":1}}}))
            .unwrap();
        assert_eq!(
            read(context, &request).unwrap_err(),
            "No grant for recorded source page"
        );
        assert_eq!(bounded(&"a".repeat(PAGE_BYTES)).unwrap_err(), TOO_LARGE);
    }
}
