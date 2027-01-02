//! Exercise preparation, author permissions and the native destination on an actual child solve.
pub mod support;
#[cfg(feature = "native-smoke")]
use std::cell::Cell;
#[cfg(feature = "native-smoke")]
use std::fs;
#[cfg(feature = "native-smoke")]
use std::path::PathBuf;
use std::time::Duration;
use support::*;

#[cfg(feature = "native-smoke")]
struct Folder(PathBuf);

#[cfg(feature = "native-smoke")]
impl Folder {
    fn new() -> Self {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let path = std::env::temp_dir().join(format!("table-{:x?}", nonce));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

#[cfg(feature = "native-smoke")]
impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn solve(session: &Session<'_, ()>, revision: u64) -> String {
    let events = session.subscribe();
    let start = request(json!({"mode":"sparse_interactive"}), revision);
    let id = command(session, None, "solve", &start).unwrap()["job_id"]
        .as_str()
        .unwrap()
        .to_owned();
    for name in ["progress", "outcome"] {
        let event = wait_for_job(session, &id, &events, Duration::from_secs(15));
        assert_eq!(event["event"], name);
        assert_eq!(event["revision"], revision);
        if name == "outcome" {
            assert_eq!(event["report"]["state"], "completed", "{event}");
            assert_eq!(event["report"]["job_id"], id);
        }
    }
    id
}

#[test]
fn a_session_holder_cannot_choose_a_file_on_behalf_of_the_window() {
    let list = catalogue();
    let s = start(&list, properties());
    command(&s, None, "apply_changes", &construction()).unwrap();
    let id = solve(&s, 2);
    let table = request(json!({"solve":id,"revision":2,"units":"stored",
        "query":{"offset":0,"limit":3}}), 2);
    let page = command(&s, None, "prepare_result_table", &table).unwrap();
    let save = request(json!({"solve":id,"revision":2,"selection":page["selection"]}), 2);
    assert!(page["selection"].is_u64());
    assert_eq!(
        command(&s, None, "save_result_table", &save).unwrap_err(),
        "Save results from the native window"
    );
    let host = s.begin("demo", "R").unwrap();
    assert!(command(&s, Some(&host), "save_result_table", &save).is_err());
}

#[cfg(feature = "native-smoke")]
#[test]
fn the_window_saves_the_pinned_selection_without_trusting_any_bytes_or_path_from_a_caller() {
    let list = catalogue();
    let s = start(&list, properties());
    command(&s, None, "apply_changes", &construction()).unwrap();
    let (_, original) = s.current();
    let first = solve(&s, 2);
    let other = solve(&s, 2);
    let host = s.begin("demo", "R").unwrap();
    let folder = Folder::new();
    let path = folder.0.join("Results Δ.csv");
    let reads = Cell::new(0);
    let choose = || {
        reads.set(reads.get() + 1);
        Ok(Some(path.clone()))
    };
    let prepare = |id: &str, at: u64, who: Option<&Assistant<'_, ()>>| {
        let args = json!({"solve":id,"revision":at,"units":"stored",
             "query":{"filter":{"family":"displacement"},"offset":0,"limit":1,
             "sort":{"column":"value","direction":"descending"}}});
        command(
            &s,
            who,
            "prepare_result_table",
            &request(args, s.current().0),
        )
        .unwrap()
    };
    let save_args = |id: &str, number: Value| json!({"solve":id,"revision":2,"selection":number});
    let save = |args: Value| {
        s.native_smoke_save_table(
            &request(args, s.current().0).to_string(),
            &choose,
        )
    };
    assert_eq!(
        save(save_args(&first, json!(1))).unwrap_err(),
        "Open a table before saving"
    );
    let obsolete = prepare(&first, 2, None);
    let page = prepare(&first, 2, None);
    assert_eq!(page["rows"].as_array().unwrap().len(), 1);
    assert!(page["total"].as_u64().unwrap() > 1);
    assert!(save(save_args(&first, obsolete["selection"].clone())).is_err());
    let number = page["selection"].clone();
    let chosen = save_args(&first, number.clone());
    let mut wrong = chosen.clone();
    wrong["revision"] = json!(3);
    assert!(save(wrong).is_err());
    assert!(save(save_args(&other, number)).is_err());
    let mut extra = chosen.clone();
    extra["path"] = json!(path);
    assert!(save(extra).is_err());
    let mut text = chosen.clone();
    text["csv"] = json!("forged file");
    assert!(save(text).is_err());
    assert_eq!(
        command(&s, None, "save_result_table", &request(chosen.clone(), 2)).unwrap_err(),
        "Save results from the native window"
    );
    let assistant = prepare(&other, 2, Some(&host));
    assert!(assistant["selection"].is_null());
    assert_eq!(assistant["rows"], page["rows"]);
    assert!(
        command(
            &s,
            Some(&host),
            "save_result_table",
            &request(chosen.clone(), 2)
        )
        .is_err()
    );
    assert!(fs::read_dir(&folder.0).unwrap().next().is_none());
    assert_eq!(reads.get(), 0);
    let wire = request(chosen.clone(), 2).to_string();
    let absent = folder.0.join("absent/results.csv");
    assert_eq!(
        s.native_smoke_save_table(&wire, &|| Ok(Some(absent.clone())))
            .unwrap_err(),
        "Local result save did not complete. CREATE_NEW_FAILED (cleanup not_needed)"
    );
    assert!(!absent.exists());
    assert_eq!(
        s.native_smoke_save_table(&wire, &|| Ok(None))
            .unwrap(),
        Value::Null
    );
    assert_eq!(
        s.native_smoke_save_table(&wire, &|| Err("chooser failed".into()))
            .unwrap_err(),
        "chooser failed"
    );
    let saved = s
        .native_smoke_save_table(&wire, &|| {
            assert!(save(chosen.clone()).unwrap_err().contains("in progress"));
            assert_eq!(s.current().0, 2);
            choose()
        })
        .unwrap();
    assert_eq!(reads.get(), 1);
    assert!(matches!(
        saved["durability"].as_str(),
        Some("synced" | "uncertain")
    ));
    assert_eq!(saved["rows"], page["total"]);
    assert_eq!(saved["identity"], page["identity"]);
    assert_eq!(saved["identity"]["state"], original.state_id());
    let bytes = fs::read(&path).unwrap();
    assert_eq!(saved["byte_count"], bytes.len());
    let text = std::str::from_utf8(&bytes).unwrap();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), saved["rows"].as_u64().unwrap() as usize + 4);
    assert!(lines[0].contains(&first));
    assert!(lines[1].contains(&original.state_id()));
    assert!(lines[2].ends_with("\"2\""));
    assert!(lines[4].contains(page["rows"][0]["cells"][6].as_str().unwrap()));
    assert!(save(chosen.clone()).unwrap_err().contains("existing file"));
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(reads.get(), 2);
    let claimed = folder.0.join("claimed.csv");
    let state = || {
        (
            s.current().0,
            s.current().1.stored().to_owned(),
            s.unsaved(),
        )
    };
    let before = state();
    let refusal = s
        .native_smoke_save_table(&wire, &|| {
            fs::write(&claimed, b"other application").unwrap();
            Ok(Some(claimed.clone()))
        })
        .unwrap_err();
    assert!(refusal.contains("new file name"), "{refusal}");
    assert_eq!(fs::read(&claimed).unwrap(), b"other application");
    assert_eq!(state(), before);
    let retry = folder.0.join("retry.csv");
    let again = s
        .native_smoke_save_table(&wire, &|| Ok(Some(retry.clone())))
        .unwrap();
    assert_eq!(again["identity"], saved["identity"]);
    assert_eq!(again["rows"], saved["rows"]);
    assert_eq!(fs::read(&retry).unwrap(), bytes);
    assert_eq!(fs::read(&claimed).unwrap(), b"other application");
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(state(), before);
    let inputs = request(json!({"solve":first,"revision":2}), 2);
    command(&s, None, "discard_solve_preview", &inputs).unwrap();
    assert!(save(chosen).is_err());
    assert_eq!(reads.get(), 2);
    assert_eq!(fs::read(&path).unwrap(), bytes);
}
