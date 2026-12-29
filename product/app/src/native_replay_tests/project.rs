//! The bound comparison reads the recorded solve after closing the writer.
use super::{SolveBytes, SolveJobRegistry, published};
use serde_json::Value;
use std::{fs, path::PathBuf, sync::Arc};
use swbpipe_project_store::{CaseEnd, Need, comparison};
use swbpipe_results::reader::{Filter, Identity, Kinds, Page, Query};

const LIMIT: usize = 127;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let file = fs::remove_file(self.0.join("solve.swbpipe"));
        let folder = fs::remove_dir(&self.0);
        if file.is_err() || folder.is_err() {
            let message = format!(
                "Could not clean up {}. File {file:?}, folder {folder:?}",
                self.0.display()
            );
            if std::thread::panicking() {
                eprintln!("{message}");
            } else {
                panic!("{message}");
            }
        }
    }
}

fn append(
    output: &mut Vec<u8>,
    page: Page<'_>,
    identity: &Identity,
    offset: usize,
    total: usize,
) -> Result<(), String> {
    if page.identity != identity {
        return Err("Wrong recorded project identity".into());
    }
    if page.total != total || page.offset != offset || page.rows.len() != LIMIT.min(total - offset)
    {
        return Err("Missing or misplaced recorded project page".into());
    }
    for (index, entry) in page.rows.into_iter().enumerate() {
        if entry.ordinal != offset + index {
            return Err("Wrong recorded project row position".into());
        }
        if entry.ordinal != 0 {
            output.push(b',');
        }
        serde_json::to_writer(&mut *output, &entry.row).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(super) fn compare(
    request: &Value,
    saved: &SolveBytes,
    memory: &SolveJobRegistry,
    kinds: Arc<Kinds>,
    publication: &str,
    controls: bool,
) -> String {
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).unwrap();
    let folder =
        std::env::temp_dir().join(format!("swbpipe-bound-{:032x}", u128::from_be_bytes(nonce)));
    fs::create_dir(&folder).unwrap();
    let folder = Folder(folder);
    let path = folder.0.join("solve.swbpipe");
    saved
        .with_reader(kinds.clone(), |held| {
            let cases = saved.translated_outcomes(&request["model"], held)?;
            let mut loads = cases.iter().filter(|case| case.basis == "load_case");
            assert_eq!(
                loads.clone().count(),
                request["model"]["load_cases"].as_array().unwrap().len()
            );
            assert!(loads.all(|case| !matches!(case.result, CaseEnd::NotSolved { .. })));
            // Why: A gated combination may have basis rows. A row-level warning can leave a published combination.
            let messages: Value = serde_json::from_str(saved.context()).unwrap();
            let diagnostics = messages["diagnostics"].as_array().unwrap();
            let combinations = cases.iter().filter(|case| case.basis == "combination");
            for case in combinations {
                let named = |issue: &&Value| issue["affected_refs"][0] == case.id;
                let mut issues = diagnostics.iter().filter(named);
                // Why: List the solver's own forms here, so this check does not share the application's rule.
                if let Some(gate) = issues.clone().find(|issue| {
                    issue["severity"] == "warning"
                        && [
                            "diagnostic:exact-combination:gate:",
                            "diagnostic:preview-physics:combination-gate:",
                            "diagnostic:combination:",
                        ]
                        .iter()
                        .any(|form| issue["id"].as_str().unwrap().starts_with(form))
                }) {
                    let CaseEnd::NotSolved { reason, places } = &case.result else {
                        panic!("Withheld combination {} appeared solved", case.id);
                    };
                    assert_eq!(&gate["message"], reason);
                    assert_eq!(gate["affected_refs"], serde_json::json!(places));
                } else {
                    assert!(
                        !matches!(case.result, CaseEnd::NotSolved { .. }),
                        "{}",
                        case.id
                    );
                    if issues.any(|d| d["code"] == "LOAD_COMBINATION_ROW_WITHHELD") {
                        assert!(
                            matches!(&case.result, CaseEnd::SolvedWithWarning { warnings }
                            if warnings.iter().any(|w| w == "LOAD_COMBINATION_ROW_WITHHELD"))
                        );
                    }
                }
            }
            let (recorded, context) = comparison::reopen_solve(&path, request, held, cases, memory)
                .map_err(|e| e.to_string())?;
            // Why: Enabling the comparison codec must not admit its input to the editor.
            assert!(matches!(
                swbpipe_project_store::Project::open(&path, memory),
                Err(swbpipe_project_store::ProjectError::Invalid(_))
            ));
            assert_eq!(context, saved.context());
            assert!(!recorded.is_empty());
            let identity = held.identity();
            let read =
                |revision, change: &mut dyn FnMut(&mut Page<'_>)| -> Result<String, String> {
                    let mut bytes = vec![b'['];
                    for offset in (0..recorded.len()).step_by(LIMIT) {
                        recorded
                            .read(
                                kinds.clone(),
                                revision,
                                Need::Rows(LIMIT),
                                memory,
                                |reader| {
                                    let mut page = reader.page(&Query {
                                        filter: Filter::default(),
                                        sort: None,
                                        offset,
                                        limit: LIMIT,
                                        locate: None,
                                    })?;
                                    change(&mut page);
                                    append(&mut bytes, page, identity, offset, held.len())
                                },
                            )
                            .map_err(|e| e.to_string())?;
                    }
                    bytes.push(b']');
                    published::with_rows(publication, std::str::from_utf8(&bytes).unwrap())
                };
            let answer = read(identity.revision, &mut |_| {})?;
            if controls {
                assert!(held.len() > LIMIT);
                assert_eq!(
                    read(identity.revision + 1, &mut |_| {}).unwrap_err(),
                    "Wrong recorded project identity"
                );
                assert_eq!(
                    read(identity.revision, &mut |page| {
                        if page.offset == LIMIT {
                            page.rows.clear();
                        }
                    })
                    .unwrap_err(),
                    "Missing or misplaced recorded project page"
                );
                // Why: Mutate only the disposable page returned by a new query on the same reopened solve.
                for kind in [
                    "global_nodal_displacement_x",
                    "global_nodal_displacement_y",
                    "nonlinear_support_active_set_state_code",
                ] {
                    let mut changed = false;
                    let result = read(identity.revision, &mut |page| {
                        if changed {
                            return;
                        }
                        for entry in &mut page.rows {
                            if entry.row.kind == kind && entry.row.value == Some(0.0) {
                                let value = entry.row.value.unwrap();
                                entry.row.value = Some(if kind == "global_nodal_displacement_y" {
                                    -value
                                } else {
                                    1.0
                                });
                                changed = true;
                                break;
                            }
                        }
                    });
                    assert!(changed, "No control row for {kind}");
                    assert_eq!(result.unwrap_err(), published::DIFFERENT_ROWS);
                }
            }
            Ok(answer)
        })
        .unwrap()
}
