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
        let _ = fs::remove_file(self.0.join("solve.swbpipe"));
        let _ = fs::remove_dir(&self.0);
    }
}

fn append(
    output: &mut Vec<u8>,
    page: Page<'_>,
    identity: &Identity,
    offset: usize,
    total: usize,
) -> Result<(), String> {
    if page.identity != identity
        || page.total != total
        || page.offset != offset
        || page.rows.len() != LIMIT.min(total - offset)
    {
        return Err("Wrong recorded project page or solve".into());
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
) -> String {
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).unwrap();
    let folder =
        std::env::temp_dir().join(format!("swbpipe-bound-{:032x}", u128::from_be_bytes(nonce)));
    fs::create_dir(&folder).unwrap();
    let folder = Folder(folder);
    let path = folder.0.join("solve.swbpipe");
    let observed = saved
        .with_reader(kinds.clone(), |held| {
            let cases = saved.translated_outcomes(&request["model"], held)?;
            let mut loads = cases.iter().filter(|case| case.basis == "load_case");
            assert_eq!(
                loads.clone().count(),
                request["model"]["load_cases"].as_array().unwrap().len()
            );
            assert!(loads.all(|case| !matches!(case.result, CaseEnd::NotSolved { .. })));
            // Why: A withheld combination beside a solved load case has a warning
            // and no rows. The recorded history must retain both outcomes.
            let messages: Value = serde_json::from_str(saved.context()).unwrap();
            for issue in messages["diagnostics"].as_array().unwrap() {
                if issue["id"]
                    .as_str()
                    .unwrap()
                    .starts_with("diagnostic:exact-combination:gate:")
                {
                    let id = &issue["affected_refs"][0];
                    assert!(cases.iter().any(|case| case.basis == "combination"
                        && id == &case.id
                        && matches!(case.result, CaseEnd::NotSolved { .. })));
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
            let mut bytes = vec![b'['];
            let identity = held.identity();
            for offset in (0..recorded.len()).step_by(LIMIT) {
                recorded
                    .read(
                        kinds.clone(),
                        identity.revision,
                        Need::Rows(LIMIT),
                        memory,
                        |reader| {
                            let page = reader.page(&Query {
                                filter: Filter::default(),
                                sort: None,
                                offset,
                                limit: LIMIT,
                                locate: None,
                            })?;
                            append(&mut bytes, page, identity, offset, held.len())
                        },
                    )
                    .map_err(|e| e.to_string())?;
            }
            bytes.push(b']');
            Ok(bytes)
        })
        .unwrap();
    published::with_rows(publication, std::str::from_utf8(&observed).unwrap())
}

#[test]
fn an_absent_or_misbound_page_cannot_supply_a_recorded_case() {
    let id = Identity {
        solve: "job".into(),
        state: "state".into(),
        revision: 3,
    };
    let other = Identity {
        revision: 4,
        ..id.clone()
    };
    let page = || Page {
        identity: &id,
        offset: 0,
        total: 1,
        located: None,
        rows: vec![],
    };
    assert!(append(&mut vec![], page(), &id, 0, 1).is_err());
    let empty = || Page { total: 0, ..page() };
    assert!(append(&mut vec![], empty(), &id, 0, 0).is_ok());
    assert!(append(&mut vec![], empty(), &other, 0, 0).is_err());
}

#[test]
fn the_observer_rejects_an_altered_value_or_support_code_before_comparison() {
    let rows = r#"[{"kind":"global_nodal_displacement_y","value":-0.0},{"kind":"nonlinear_support_active_set_state_code","value":1.0}]"#;
    let publication =
        format!(r#"{{"model_ref":"test","diagnostics":[],"status":{{}},"results":{rows}}}"#);
    assert_eq!(published::with_rows(&publication, rows), publication);
    for wrong in [rows.replace("-0.0", "0.0"), rows.replace("1.0", "0.0")] {
        assert!(std::panic::catch_unwind(|| published::with_rows(&publication, &wrong)).is_err());
    }
}
