//! Real worker, native chooser boundary, close guard and IF-04 readings after reopening.
#![cfg(feature = "native-smoke")]
pub mod support;
use std::{
    fs,
    sync::{Mutex, mpsc},
    time::Duration,
};
use support::*;
use swbpipe_app::DocumentChoice;

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        let mut token = [0; 16];
        getrandom::fill(&mut token).unwrap();
        let path = std::env::temp_dir().join(format!("project-{:x}", u128::from_ne_bytes(token)));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const WAIT: Duration = Duration::from_secs(45);
const OPEN: &str = "open_project";
const SAVE: &str = "save_project";
const HISTORY: &str = "read_project_history";
const PAGE: &str = "read_project_page";

fn file(s: &Session<'_, ()>, action: &str, chosen: &Path) -> Result<Value, String> {
    let packet = request(json!({}), s.current().0);
    s.native_smoke_document(action, &packet.to_string(), &|choice| {
        assert_eq!(
            matches!(choice, DocumentChoice::Save),
            matches!(action, SAVE | "save_model")
        );
        Ok(Some(chosen.to_owned()))
    })
}

fn history(s: &Session<'_, ()>) -> Value {
    command(s, None, HISTORY, &request(json!({}), s.current().0)).unwrap()["states"].take()
}

fn submit(
    s: &Session<'_, ()>,
    actor: Option<&Assistant<'_, ()>>,
) -> (String, mpsc::Receiver<Value>) {
    let events = s.subscribe();
    let input = request(json!({"mode":"sparse_interactive"}), s.current().0);
    let receipt = command(s, actor, "solve", &input).unwrap();
    let id = receipt["job_id"].as_str().unwrap().to_owned();
    assert_eq!(wait_for_job(s, &id, &events, WAIT)["event"], "progress");
    (id, events)
}

fn completed(s: &Session<'_, ()>, id: &str, events: &mpsc::Receiver<Value>) -> Value {
    let event = wait_for_job(s, id, events, WAIT);
    assert_eq!(event["event"], "outcome", "{event}");
    assert_eq!(event["report"]["job_id"], id);
    assert_eq!(event["report"]["state"], "completed", "{event}");
    assert!(s.unsaved().contains_key(&Work::Solve(id.into())));
    event
}

fn held(list: &Capabilities) -> (Session<'_, ()>, mpsc::Receiver<u64>, mpsc::Sender<()>) {
    let (started, wait) = mpsc::channel();
    let (resume, signal) = mpsc::channel();
    let signal = Mutex::new(signal);
    let jobs = jobs().receive(move |revision| {
        started.send(revision).unwrap();
        signal.lock().unwrap().recv_timeout(WAIT).unwrap();
    });
    let s = Session::open(
        list,
        properties(),
        (),
        Default::default(),
        jobs,
        Bindings::new(),
    )
    .unwrap();
    command(&s, None, "apply_changes", &construction()).unwrap();
    (s, wait, resume)
}

// Why: A parallel save can occupy the process's only directory sync worker even in another folder.
fn with_own_sync_worker(name: &str, check: fn()) {
    const CHILD: &str = "SWBPIPE_PROJECT_SYNC_TEST";
    if let Some(selected) = std::env::var_os(CHILD) {
        assert_eq!(selected, name);
        check();
        println!("checked {name}");
        return;
    }

    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env(CHILD, name)
        .stderr(std::process::Stdio::inherit())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    // Why: An exact filter matching zero tests also exits successfully.
    assert!(output.status.success() && text.contains(&format!("checked {name}")), "{text}");
}

#[test]
fn a_solve_before_the_first_save_keeps_its_actor_rows_and_labels_after_an_edit_and_move() {
    with_own_sync_worker(
        "a_solve_before_the_first_save_keeps_its_actor_rows_and_labels_after_an_edit_and_move",
        first_save_after_edit,
    );
}

fn first_save_after_edit() {
    let folder = Folder::new();
    let path = folder.0.join("First.swbpipe");
    let list = catalogue();
    let (s, wait, resume) = held(&list);
    apply(&s, None, change_force(50_000.), 2).unwrap();
    let (rev, original) = s.current();
    let actor = s.begin("study", "R").unwrap();
    let (id, events) = submit(&s, Some(&actor));
    assert_eq!(wait.recv_timeout(WAIT).unwrap(), rev);
    let rename = operations().operation("rename_node").unwrap();
    command(
        &s,
        None,
        &rename.name,
        &request(json!({"target":"tip","values":{"name":"Outlet"}}), rev),
    )
    .unwrap();
    assert_eq!(wait_for_job(&s, &id, &events, WAIT)["event"], "change");
    assert_eq!(wait_for_job(&s, &id, &events, WAIT)["event"], "view");
    resume.send(()).unwrap();
    assert_eq!(completed(&s, &id, &events)["current"], false);
    let (at, edited) = s.current();
    let query = json!({"offset":0,"limit":30,"filter":{"entities":["tip"]}});
    let live = command(
        &s,
        None,
        "read_result_page",
        &request(json!({"solve":id,"revision":rev,"query":query}), at),
    )
    .unwrap();
    assert!(!live["rows"].as_array().unwrap().is_empty());
    // Why: The worker names the displacement result but gives no references for missing rule inputs.
    let context: Value = serde_json::from_str(s.solved(&id,rev).unwrap().context()).unwrap();
    let unassigned: Vec<_> = context["diagnostics"].as_array().unwrap().iter()
        .filter(|d| d["severity"] == "warning" && d.get("affected_refs").is_none())
        .map(|d| d["code"].as_str().unwrap())
        .collect();
    assert_eq!(unassigned, ["RULE_CHECK_INPUTS_MISSING"]);
    let recorded = &history(&s)[0]["solves"][0];
    assert_eq!(recorded["state"], original.state_id());
    assert_eq!(recorded["solver"], "assistant");
    assert_eq!(recorded["saved"], false);
    assert_eq!(recorded["cases"][0]["id"], "case");
    assert_eq!(
        recorded["cases"][0]["result"]["end"], "solved_with_warning",
        "{recorded}"
    );
    assert!(
        recorded["cases"][0]["result"]["warnings"]
            .as_array()
            .unwrap()
            .contains(&json!("HIGH_DISPLACEMENT_REVIEW"))
    );
    for action in [OPEN, SAVE] {
        assert!(!actor.tools().unwrap().contains_key(action));
        assert!(command(&s, Some(&actor), action, &request(json!({}), at)).is_err());
        assert!(command(&s, None, action, &request(json!({"path":path}), at)).is_err());
    }
    assert!(!path.exists());
    let dirty = s.unsaved();
    assert!(file(&s, SAVE, &folder.0).is_err());
    assert_eq!(s.unsaved(), dirty);
    let saved = file(&s, SAVE, &path).unwrap();
    assert_eq!(saved["file"]["state"], edited.state_id());
    assert_eq!(saved["durability"], "synced");
    assert!(s.unsaved().is_empty());
    drop((actor, s));
    let moved = folder.0.join("Moved.swbpipe");
    fs::rename(path, &moved).unwrap();

    let s = start(&list, properties());
    let open = file(&s, OPEN, &moved).unwrap();
    assert_eq!(open["missing"], json!([]));
    assert_eq!(s.current().1.stored(), edited.stored());
    assert!(s.solved(&id, rev).is_err());
    let actor = s.begin("after", "R").unwrap();
    let states = history(&s);
    assert_eq!(states.as_array().unwrap().len(), 2);
    assert_eq!(states[0]["saves"], json!([]));
    assert_eq!(states[1]["state"], edited.state_id());
    assert_eq!(states[1]["solves"], json!([]));
    let mut expected = recorded.clone();
    expected["saved"] = true.into();
    assert_eq!(states[0]["solves"], json!([expected]));
    let mut args = live["identity"].clone();
    args["query"] = query;
    let page = request(args.clone(), 2);
    for who in [None, Some(&actor)] {
        let warnings = command(&s, who, "read_project_warnings", &request(live["identity"].clone(), 2)).unwrap();
        assert_eq!(warnings, json!({"current":false,"project_revision":2,
            "identity":live["identity"],"warnings_of_no_case":unassigned}));
        let read = command(&s, who, PAGE, &page).unwrap();
        assert_eq!(read["current"], false);
        assert_eq!(read["identity"], live["identity"]);
        assert_eq!(read["rows"], live["rows"]);
        assert_eq!(read["names"], live["names"]);
        assert!(read["names"]["tip"]["name"].is_null());
        assert_eq!(
            command(&s, who, HISTORY, &request(json!({}), 2)).unwrap()["states"],
            states
        );
    }
    for field in ["state", "revision"] {
        let mut wrong = args.clone();
        wrong[field] = if field == "state" {
            json!(edited.state_id())
        } else {
            json!(rev + 1)
        };
        assert!(command(&s, None, PAGE, &request(wrong, 2)).is_err());
    }
    let before = fs::read(&moved).unwrap();
    let (other, events) = submit(&s, Some(&actor));
    completed(&s, &other, &events);
    assert_eq!(s.unsaved().len(), 1);
    let unpaid = s.unsaved();
    assert!(unpaid.contains_key(&Work::Solve(other.clone())));
    for kind in [CloseKind::Window, CloseKind::Quit] {
        let CloseDecision::Ask { request_id, attempt, .. } = s.request_close(kind) else {
            panic!("unguarded solve")
        };
        assert_eq!(s.resolve_close(request_id, attempt, false), None);
        assert_eq!(s.unsaved(), unpaid);
    }
    let pending = history(&s);
    assert_eq!(pending[1]["solves"][0]["solve"], other);
    assert!(
        s.native_smoke_document(OPEN, &request(json!({}), 2).to_string(), &|choice| {
            assert_eq!(choice, DocumentChoice::Open { unsaved: true });
            Ok(None)
        })
        .unwrap()
        .is_null()
    );
    assert!(file(&s, OPEN, &folder.0.join("missing.swbpipe")).is_err());
    assert_eq!(s.unsaved(), unpaid);
    assert_eq!(history(&s), pending);
    assert_eq!(fs::read(&moved).unwrap(), before);
    file(&s, OPEN, &moved).unwrap();
    assert!(actor.tools().is_err());
    assert_eq!(history(&s), states);
    assert!(command(&s, None, PAGE, &page).is_err());
    assert!(s.unsaved().is_empty());
}

#[test]
fn an_incomplete_solve_is_recorded_and_a_late_job_cannot_enter_a_replacement_project() {
    let list = catalogue();
    let folder = Folder::new();
    let path = folder.0.join("Unrestrained.swbpipe");
    let source = start(&list, properties());
    let mut steps = construction();
    steps["arguments"]["changes"]
        .as_array_mut()
        .unwrap()
        .retain(|step| step["id"] != "anchor");
    // Why: The empty case has its own warning as well as the model's blocking diagnosis.
    let changes = steps["arguments"]["changes"].as_array_mut().unwrap();
    let mut extra = changes
        .iter()
        .find(|step| step["id"] == "case")
        .unwrap()
        .clone();
    extra["id"] = json!("empty");
    extra["arguments"]["target"] = json!("empty");
    changes.push(extra);
    command(&source, None, "apply_changes", &steps).unwrap();
    let (job, events) = submit(&source, None);
    completed(&source, &job, &events);
    let solved = source.solved(&job, 2).unwrap();
    let context: Value = serde_json::from_str(solved.context()).unwrap();
    assert_eq!(context["status"]["mechanics"], "MODEL_INCOMPLETE");
    let diagnostics = context["diagnostics"].as_array().unwrap();
    assert!(
        diagnostics
            .iter()
            .any(|d| d["code"] == "LOAD_CASE_APPLIES_NO_ACTION"
                && d["affected_refs"] == json!(["empty"])),
        "{diagnostics:?}"
    );
    file(&source, SAVE, &path).unwrap();
    let (s, wait, resume) = held(&list);
    let (abandoned, events) = submit(&s, None);
    assert_eq!(wait.recv_timeout(WAIT).unwrap(), 2);
    let opened = file(&s, OPEN, &path).unwrap();
    assert_eq!(opened["revision"], 3);
    resume.send(()).unwrap();
    assert_eq!(
        events.recv_timeout(WAIT).unwrap()["event"],
        "preview_discarded"
    );
    assert_eq!(events.recv_timeout(WAIT).unwrap()["event"], "view");
    assert!(s.solved(&abandoned, 2).is_err());
    let states = history(&s);
    let kept = &states[0]["solves"][0];
    assert_eq!(kept["solve"], job);
    assert_eq!(kept["solver"], "person");
    for case in ["case", "empty"] {
        let result = &kept["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == case)
            .unwrap()["result"];
        assert_eq!(result["end"], "not_solved");
        assert!(
            diagnostics.iter().any(|d| d["severity"] == "blocking"
                && d["message"] == result["reason"]
                && d["affected_refs"] == result["places"]),
            "{result} {diagnostics:?}"
        );
    }
    assert!(events.recv_timeout(Duration::from_millis(250)).is_err());
    assert_eq!(history(&s), states);
    assert!(s.unsaved().is_empty());
}

#[test]
fn a_checkpoint_separates_later_solves_and_their_unsaved_markers() {
    let list = catalogue();
    let s = start(&list, properties());
    command(&s, None, "apply_changes", &construction()).unwrap();
    let (first, events) = submit(&s, None);
    completed(&s, &first, &events);
    let before = history(&s);
    let dirty = s.unsaved();
    let copy = s.checkpoint();
    let (second, events) = submit(&s, None);
    completed(&s, &second, &events);
    let after = history(&s);
    let resumed = Session::resume(copy, jobs(), Bindings::new()).unwrap();
    assert_eq!(history(&resumed), before);
    assert_eq!(resumed.unsaved(), dirty);
    assert!(resumed.solved(&first, 2).is_err());
    let (third, events) = submit(&resumed, None);
    completed(&resumed, &third, &events);
    assert_eq!(history(&s), after);
    assert_eq!(history(&resumed)[0]["solves"][1]["solve"], third);
    assert_eq!(after[0]["solves"][1]["solve"], second);
    assert!(!s.unsaved().contains_key(&Work::Solve(third)));
    assert!(!resumed.unsaved().contains_key(&Work::Solve(second)));
}

#[test]
fn recording_against_a_rewritten_file_refuses_publication_without_acknowledging_work() {
    use std::io::Write;
    let list = catalogue();
    let folder = Folder::new();
    let path = folder.0.join("Open.swbpipe");
    let s = start(&list, properties());
    command(&s, None, "apply_changes", &construction()).unwrap();
    let (first, events) = submit(&s, None);
    completed(&s, &first, &events);
    file(&s, SAVE, &path).unwrap();
    let earlier = fs::read(&path).unwrap();
    fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap()
        .write_all(b"x")
        .unwrap();
    let changed = fs::read(&path).unwrap();
    let (second, events) = submit(&s, None);
    let report = &wait_for_job(&s, &second, &events, WAIT)["report"];
    assert_eq!(report["state"], "refused", "{report}");
    assert_eq!(report["result_available"], false);
    assert!(
        report["error_message"]
            .as_str()
            .unwrap()
            .contains("wrote over")
    );
    assert!(s.solved(&second, 2).is_err());
    assert!(s.solved(&first, 2).is_ok());
    assert!(s.unsaved().is_empty());
    assert!(file(&s, SAVE, &path).is_err());
    assert_eq!(fs::read(&path).unwrap(), changed);
    drop(s);
    fs::write(&path, earlier).unwrap();
    let reopened = start(&list, properties());
    file(&reopened, OPEN, &path).unwrap();
    let states = history(&reopened);
    assert_eq!(states[0]["solves"].as_array().unwrap().len(), 1);
    assert_eq!(states[0]["solves"][0]["solve"], first);
}

#[test]
fn a_model_save_cannot_erase_the_open_project_or_follow_an_alias_to_it() {
    let list = catalogue();
    let s = start(&list, properties());
    command(&s, None, "apply_changes", &construction()).unwrap();
    let folder = Folder::new();
    let path = folder.0.join("Kept.swbpipe");
    let (first, events) = submit(&s, None);
    completed(&s, &first, &events);
    file(&s, SAVE, &path).unwrap();
    let saved = history(&s);
    let original = fs::read(&path).unwrap();
    let alias = folder.0.join("Alias.json");
    fs::hard_link(&path, &alias).unwrap();
    apply(&s, None, change_force(-850.), 2).unwrap();
    let (second, events) = submit(&s, None);
    completed(&s, &second, &events);
    let dirty = s.unsaved();
    let pending = history(&s);
    for target in [&path, &alias] {
        let reason = file(&s, "save_model", target).unwrap_err();
        assert!(reason.contains("project"), "{reason}");
        assert_eq!(fs::read(target).unwrap(), original);
        assert_eq!(s.unsaved(), dirty);
        assert_eq!(history(&s), pending);
    }
    let model = folder.0.join("Separate.json");
    file(&s, "save_model", &model).unwrap();
    assert_eq!(fs::read(model).unwrap(), s.current().1.stored().as_bytes());
    let mut remaining = dirty;
    remaining.remove(&Work::Model).unwrap();
    assert_eq!(s.unsaved(), remaining);
    let again = start(&list, properties());
    file(&again, OPEN, &path).unwrap();
    assert_eq!(history(&again), saved);
    let refusal = file(&s, SAVE, &path).unwrap_err();
    assert!(refusal.contains("Use Save As and choose a new name"), "{refusal}");
    assert_eq!(s.unsaved(), remaining);
    assert_eq!(history(&s), pending);
    let both = folder.0.join("Both.swbpipe");
    assert_eq!(file(&s, SAVE, &both).unwrap()["replaced"], false);
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(fs::read(&alias).unwrap(), original);
    let complete = history(&s);
    file(&again, OPEN, &both).unwrap();
    assert_eq!(history(&again), complete);
    assert_eq!(complete[0]["solves"][0]["solve"], first);
    assert_eq!(complete[1]["solves"][0]["solve"], second);
}

#[test]
fn model_saves_refuse_an_external_change_to_the_source_after_saving_copies() {
    let list = catalogue();
    let s = start(&list, properties());
    let folder = Folder::new();
    let model = folder.0.join("Input.json");
    file(&s, "save_model", &model).unwrap();
    file(&s, "open_model", &model).unwrap();
    let mut steps = construction();
    steps["expected"]["model"] = json!(2);
    command(&s, None, "apply_changes", &steps).unwrap();
    let original = fs::read(&model).unwrap();
    let pending = s.unsaved();
    let refusal = file(&s, "save_model", &model).unwrap_err();
    assert!(refusal.contains("Use Save As and choose a new name"), "{refusal}");
    assert_eq!(s.unsaved(), pending);
    for name in ["First.json", "Second.json"] {
        let next = folder.0.join(name);
        assert_eq!(file(&s, "save_model", &next).unwrap()["replaced"], false);
        assert_eq!(fs::read(next).unwrap(), s.current().1.stored().as_bytes());
        assert_eq!(fs::read(&model).unwrap(), original);
    }
    apply(&s, None, change_force(-850.), 3).unwrap();
    let dirty = s.unsaved();
    let theirs = b"another program";
    fs::write(&model, theirs).unwrap();
    for name in ["save_model", SAVE] {
        assert!(file(&s, name, &model).unwrap_err().contains("changed"));
        assert_eq!(fs::read(&model).unwrap(), theirs);
        assert_eq!(s.unsaved(), dirty);
    }
    let copy = folder.0.join("New.json");
    file(&s, "save_model", &copy).unwrap();
    assert_eq!(fs::read(copy).unwrap(), s.current().1.stored().as_bytes());
    assert_eq!(fs::read(&model).unwrap(), theirs);
}

#[test]
fn moving_before_a_checkpoint_refuses_resume_but_the_original_can_save_every_solve() {
    let list = catalogue();
    let session = start(&list, properties());
    command(&session, None, "apply_changes", &construction()).unwrap();
    let folder = Folder::new();
    let original = folder.0.join("Original.swbpipe");
    let moved = folder.0.join("Moved.swbpipe");
    let saved = folder.0.join("New.swbpipe");
    let (first, events) = submit(&session, None);
    completed(&session, &first, &events);
    file(&session, SAVE, &original).unwrap();
    fs::rename(&original, &moved).unwrap();
    let untouched = fs::read(&moved).unwrap();
    let (second, events) = submit(&session, None);
    completed(&session, &second, &events);
    let pending = session.unsaved();
    let before = history(&session);
    let copy = session.checkpoint();
    assert!(Session::resume(copy, jobs(), Bindings::new()).is_err());
    assert_eq!(session.unsaved(), pending);
    assert_eq!(history(&session), before);
    file(&session, SAVE, &saved).unwrap();
    assert!(session.unsaved().is_empty());
    assert_eq!(fs::read(moved).unwrap(), untouched);
    let reopened = start(&list, properties());
    file(&reopened, OPEN, &saved).unwrap();
    let states = history(&reopened);
    assert_eq!(states, history(&session));
    assert_eq!(states[0]["solves"][0]["solve"], first);
    assert_eq!(states[0]["solves"][1]["solve"], second);
}

// Why: This measures a native selection request through publication. Window drawing is a separate trial.
#[cfg(not(debug_assertions))]
#[test]
fn selecting_a_record_stays_responsive_through_rack_recording() {
    use std::time::Instant;
    let list = catalogue();
    let s = start(&list, swbpipe_app::blank());
    file(
        &s,
        "open_model",
        &root().join("../reference/rack/generated/rack.json"),
    )
    .unwrap();
    let node = s
        .current()
        .1
        .records()
        .records
        .iter()
        .find(|r| r.kind == "node")
        .unwrap()
        .id
        .clone();
    let folder = Folder::new();
    for run in 0..3 {
        let (id, events) = submit(&s, None);
        let begun = Instant::now();
        let mut samples = Vec::new();
        loop {
            assert!(begun.elapsed() < Duration::from_secs(400));
            let start = Instant::now();
            let args = request(
                json!({"record":node,"revision":s.current().0}),
                s.current().0,
            );
            let selection = command(&s, None, "read_record", &args).unwrap();
            samples.push(start.elapsed());
            assert_eq!(selection["record"]["id"], node);
            if let Ok(event) = events.try_recv() {
                assert_eq!(event["event"], "outcome");
                assert_eq!(event["report"]["job_id"], id);
                assert_eq!(event["report"]["state"], "completed", "{event}");
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        samples.sort_unstable();
        let count = samples.len();
        let timely = samples
            .iter()
            .filter(|&&d| d <= Duration::from_millis(100))
            .count();
        let p95 = samples[count - 1 - count / 20];
        println!(
            "Rack {run} native selections {timely}/{count} within 100 ms, median {:?}, p95 {p95:?}, maximum {:?}",
            samples[count / 2],
            samples[count - 1]
        );
        assert!(count >= 100 && timely * 100 >= count * 95);
        assert!(s.unsaved().contains_key(&Work::Solve(id)));
        if run == 0 {
            file(&s, SAVE, &folder.0.join("Rack.swbpipe")).unwrap();
        }
    }
}

#[test]
fn every_refused_open_says_what_is_wrong_and_that_the_open_work_is_unchanged() {
    let list = catalogue();
    let folder = Folder::new();
    let s = start(&list, properties());
    command(&s, None, "apply_changes", &construction()).unwrap();
    let (id, events) = submit(&s, None);
    completed(&s, &id, &events);
    let sound = folder.0.join("Sound.swbpipe");
    file(&s, SAVE, &sound).unwrap();
    let bytes = fs::read(&sound).unwrap();
    apply(&s, None, change_force(-850.), 2).unwrap();
    let work = || (s.current().0, s.current().1.state_id(), s.unsaved(), history(&s));
    let before = work();
    let changed = |at: std::ops::Range<usize>| {
        let mut copy = bytes.clone();
        copy[at].iter_mut().for_each(|byte| *byte ^= 0x5a);
        copy
    };
    let unknown = "SWBPIPE does not recognise this file. It is not a project or a model, or its \
                   beginning is damaged.";
    let damaged = "The project file is damaged and could not be opened. ";
    let model = "The model file is damaged or incomplete and could not be opened.\n";
    for (name, contents, reason) in [
        ("empty", vec![], "This file is empty."),
        ("text", b"notes of mine\n".to_vec(), unknown),
        ("beginning", changed(0..16), unknown),
        ("description", changed(16..100), damaged),
        ("middle", changed(bytes.len() / 2..bytes.len() / 2 + 4096), damaged),
        ("short", bytes[..17].to_vec(), damaged),
        ("cut", bytes[..bytes.len() / 2].to_vec(), damaged),
        ("unfinished", b" \n{\"records\": [".to_vec(), model),
    ] {
        let path = folder.0.join(name);
        fs::write(&path, contents).unwrap();
        for action in [OPEN, "open_model"] {
            let refusal = file(&s, action, &path).unwrap_err();
            assert!(refusal.starts_with(reason), "{name}: {refusal}");
            assert!(refusal.ends_with("\nThe open work is unchanged."), "{name}: {refusal}");
            assert!(!refusal.contains(&*folder.0.to_string_lossy()), "{name}: {refusal}");
            assert_eq!(work(), before, "{name}");
        }
    }
    let refusal = file(&s, "open_model", &sound).unwrap_err();
    assert_eq!(
        refusal,
        "Use Open project to open this project file.\nThe open work is unchanged."
    );
    assert_eq!(work(), before);
    let opened = file(&s, OPEN, &sound).unwrap();
    assert_eq!((&opened["solves"], &opened["missing"]), (&json!(1), &json!([])));
    let plain = folder.0.join("Model.json");
    file(&s, "save_model", &plain).unwrap();
    assert_eq!(file(&s, OPEN, &plain).unwrap()["solves"], 0);
}

#[test]
#[cfg(unix)]
fn a_folder_that_cannot_be_synced_gives_a_saved_project_marked_uncertain() {
    with_own_sync_worker(
        "a_folder_that_cannot_be_synced_gives_a_saved_project_marked_uncertain",
        save_without_folder_read_access,
    );
}

#[cfg(unix)]
fn save_without_folder_read_access() {
    use std::os::unix::fs::PermissionsExt;
    let list = catalogue();
    let folder = Folder::new();
    let s = start(&list, properties());
    let path = folder.0.join("Drop box.swbpipe");
    let allow = |mode| fs::set_permissions(&folder.0, fs::Permissions::from_mode(mode)).unwrap();
    // Why: A folder that takes files but cannot be read cannot be opened for the final sync.
    allow(0o300);
    let saved = file(&s, SAVE, &path);
    allow(0o700);
    assert_eq!(saved.unwrap()["durability"], "uncertain");
    assert_eq!(file(&s, OPEN, &path).unwrap()["file"]["state"], s.current().1.state_id());
    let original = fs::read(&path).unwrap();
    let next = folder.0.join("Synced.swbpipe");
    assert_eq!(file(&s, SAVE, &next).unwrap()["durability"], "synced");
    assert_eq!(fs::read(&path).unwrap(), original);
}

#[test]
fn saved_pages_keep_the_solved_support_after_it_moves_and_is_deleted() {
    use swbpipe_project_store::{Annotation, Project};
    let list = catalogue();
    let folder = Folder::new();
    let path = folder.0.join("Before.swbpipe");
    let s = start(&list, swbpipe_app::blank());
    let source = root().join("../checks/real-window/steps/DEL-06-01/project-history.json");
    let trial: Value = serde_json::from_slice(&fs::read(source).unwrap()).unwrap();
    let setup = json!({"id":"runner","request":"fixture","expected":{"model":1},
        "arguments":{"changes": trial["setup"]}});
    command(&s, None, "apply_changes", &setup).unwrap();
    let original = s.current().1.state_id();
    let (first, events) = submit(&s, None);
    completed(&s, &first, &events);
    file(&s, SAVE, &path).unwrap();
    let actor = s.begin("study", "R").unwrap();
    let (second, events) = submit(&s, Some(&actor));
    completed(&s, &second, &events);
    drop(actor);
    assert_ne!(first, second);
    let recorded = history(&s);
    assert_eq!(recorded[0]["solves"][0]["saved"], true);
    assert_eq!(recorded[0]["solves"][1]["saved"], false);
    let earlier = fs::read(&path).unwrap();
    file(&s, SAVE, &folder.0.join("Both.swbpipe")).unwrap();
    let support = json!({"entities":["fixed"],"kinds":["support_reaction_component_v2"],"case":"load_case:tip-load"});
    let tip = json!({"entities":["b"],"kinds":["global_nodal_displacement_y"]});
    let live = |filter: &Value, units| {
        command(&s,None,"prepare_result_table",&request(json!({
            "solve":first,"revision":2,"units":units,"query":{"limit":6,"offset":0,"filter":filter}
        }),2)).unwrap()
    };
    let reactions = live(&support, "stored");
    let stored = live(&tip, "stored");
    let si = live(&tip, "si");
    assert_eq!(reactions["names"]["fixed"], json!({"kind":"support","number":"A2","name":"Rack A"}));
    let force = &reactions["rows"][1]["cells"];
    assert_eq!(force[3], "node");
    assert_eq!(force[4], "global");
    assert_eq!(force[5], "Fy");
    assert_eq!(force[6], "1000.00");
    assert_eq!(force[10], "result:support-action:8:tip-load:5:fixed:Fy");
    assert_eq!(stored["rows"][0]["cells"][6], "-0.493647");
    assert_eq!(si["rows"][0]["cells"][6], "-0.000493647");
    command(
        &s,
        None,
        &operations().operation("update_support").unwrap().name,
        &request(
            json!({"record":"support","target":"fixed","values":{"node":"b"}}),
            2,
        ),
    )
    .unwrap();
    command(
        &s,
        None,
        &operations().operation("rename_support").unwrap().name,
        &request(
            json!({"target":"fixed","values":{"name":"Rack B","number":"B3"}}),
            3,
        ),
    )
    .unwrap();
    let moved = s.current().1.state_id();
    file(&s, SAVE, &folder.0.join("Moved.swbpipe")).unwrap();
    command(
        &s,
        None,
        &operations().operation("delete_support").unwrap().name,
        &request(json!({"target":"fixed"}), 4),
    )
    .unwrap();
    let deleted = s.current().1.state_id();
    let latest = folder.0.join("History.swbpipe");
    file(&s, SAVE, &latest).unwrap();
    assert_eq!(fs::read(&path).unwrap(), earlier);
    drop(s);

    // Why: There is no label editor in the window. Use the store's own label operation.
    let memory = jobs();
    let opened = Project::open(&latest, &memory).unwrap();
    let labelled = folder.0.join("Labelled.swbpipe");
    let labels = |tag: &str| Annotation {
        name: "Rack".into(),
        tags: vec![tag.into()],
        notes: format!("Notes for {tag}"),
    };
    opened
        .project
        .label_state(&original, &labels("A"), &memory)
        .unwrap();
    opened
        .project
        .label_state(&moved, &labels("B"), &memory)
        .unwrap();
    opened
        .project
        .label_solve(&first, &labels("one"), &memory)
        .unwrap();
    opened
        .project
        .label_solve(&second, &labels("two"), &memory)
        .unwrap();
    opened
        .project
        .save(&labelled, &opened.model, &memory)
        .unwrap();
    drop(opened);
    let session = start(&list, swbpipe_app::blank());
    file(&session, OPEN, &labelled).unwrap();
    let actor = session.begin("after", "R").unwrap();
    let before = || {
        (
            session.current().0,
            session.current().1.stored().to_owned(),
            session.unsaved(),
            history(&session),
        )
    };
    let baseline = before();
    assert_eq!(baseline.0, 2);
    assert_eq!(session.current().1.state_id(), deleted);
    assert!(session.current().1.get("fixed").is_none());
    for who in [None, Some(&actor)] {
        let read = |name, args| command(&session, who, name, &request(args, 2)).unwrap();
        let reply = read(HISTORY, json!({}));
        let states = reply["states"].as_array().unwrap();
        assert_eq!(states.len(), 3);
        for (index, (id, saves)) in [(&original, 2), (&moved, 1), (&deleted, 2)]
            .iter()
            .enumerate()
        {
            assert_eq!(states[index]["state"], **id);
            assert_eq!(states[index]["saves"].as_array().unwrap().len(), *saves);
            assert_eq!(
                states[index]["solves"].as_array().unwrap().len(),
                if index == 0 { 2 } else { 0 }
            );
        }
        assert_eq!(states[0]["label"], json!(labels("A")));
        assert_eq!(states[1]["label"], json!(labels("B")));
        for (index, (id, tag)) in [(&first, "one"), (&second, "two")].iter().enumerate() {
            let solve = &states[0]["solves"][index];
            assert_eq!(solve["solve"], **id);
            assert_eq!(solve["state"], original);
            assert_eq!(solve["label"], json!(labels(tag)));
            assert_eq!(solve["solver"], ["person", "assistant"][index]);
            assert_eq!(solve["cases"][0]["result"]["end"], "solved_with_warning");
            assert_eq!(solve["cases"][0]["id"], "tip-load");
            let args = json!({"solve":id,"state":original,"revision":2});
            for (filter, units, expected) in [
                (&support, "stored", &reactions),
                (&tip, "stored", &stored),
                (&tip, "si", &si),
            ] {
                let mut input = args.clone();
                input["query"] = json!({"filter":filter,"offset":0,"limit":6,"units":units});
                let page = read(PAGE, input);
                assert_eq!(page["identity"], args);
                assert_eq!(page["current"], false);
                assert_eq!(page["project_revision"], 2);
                assert!(page.get("selection").is_none());
                for field in ["rows", "columns", "names", "total"] {
                    assert_eq!(page[field], expected[field], "{field}");
                }
                let place = if filter == &support {
                    json!({"fixed":{"id":"a","metres":[3.,-1.25,0.75],
                        "shown_metres":["3.00000","-1.25000","0.750000"]}})
                } else {
                    json!({"b":{"id":"b","metres":[5.,-1.25,0.75],
                        "shown_metres":["5.00000","-1.25000","0.750000"]}})
                };
                assert_eq!(page["places"], place);
            }
        }
        let mut args = json!({"solve":first,"state":original,"revision":2,
            "query":{"units":"stored","limit":2,"offset":2,"filter":support,"sort":{"column":"value","direction":"descending"}}});
        let page = read(PAGE, args.clone());
        assert_eq!(page["total"], 6);
        assert_eq!(page["rows"][0]["cells"][5], "Fx");
        assert_eq!(page["rows"][1]["cells"][5], "Mz");
        for query in [
            json!({"units":null}),
            json!({"units":"us"}),
            json!({"units":"stored","extra":true}),
            json!({"limit":0}),
            json!({"limit":1001}),
            json!({"limit":1.25}),
            json!({"filter":{"entities":vec!["fixed";1001]}}),
        ] {
            let mut wrong = args.clone();
            wrong["query"]
                .as_object_mut()
                .unwrap()
                .extend(query.as_object().unwrap().clone());
            assert!(
                command(&session, who, PAGE, &request(wrong, 2)).is_err(),
                "{query}"
            );
        }
        for (key, other) in [("revision",json!(4)),("state",json!(moved)),("solve",json!("unknown"))] {
            let mut wrong = args.clone();
            wrong[key] = other;
            assert!(command(&session, who, PAGE, &request(wrong, 2)).is_err());
        }
        let mut stale = request(args.clone(), 1);
        assert!(command(&session, who, PAGE, &stale).is_err());
        stale.as_object_mut().unwrap().remove("expected");
        assert!(command(&session, who, PAGE, &stale).is_err());
        args["units"] = json!("si");
        assert!(command(&session, who, PAGE, &request(args, 2)).is_err());
    }
    assert_eq!(before(), baseline);
}

#[test]
fn mixed_unit_positions_keep_the_raw_coordinates_and_the_native_reading() {
    let list = catalogue();
    let folder = Folder::new();
    let path = folder.0.join("Mixed.swbpipe");
    let s = start(&list, swbpipe_app::blank());
    let source = root().join("../checks/real-window/steps/DEL-06-01/project-history.json");
    let mut trial: Value = serde_json::from_slice(&fs::read(source).unwrap()).unwrap();
    for row in trial["setup"].as_array_mut().unwrap() {
        if row["operation"] == operations().operation("create_node").unwrap().name {
            let x = if row["id"] == "a" { q(3., "ft") } else { q(2.9144, "m") };
            row["arguments"]["values"] = json!({"x":x,"y":q(7.,"ft"),"z":q(11.,"in")});
        }
    }
    command(&s, None, "apply_changes", &request(json!({"changes":trial["setup"]}), 1)).unwrap();
    let state = s.current().1.state_id();
    let (job, events) = submit(&s, None);
    completed(&s, &job, &events);
    let inspect = |session: &Session<'_, ()>| {
        let (revision, current) = session.current();
        let actor = session.begin("position", "R").unwrap();
        for caller in [None, Some(&actor)] {
            for units in ["stored", "si"] {
                let page = command(session, caller, PAGE, &request(json!({
                    "solve":job, "state":state, "revision":2,
                    "query":{"units":units, "offset":0, "limit":1,
                             "filter":{"entities":["fixed"], "kinds":["support_reaction_component_v2"]}}
                }), revision)).unwrap();
                assert_eq!(page["identity"], json!({"solve":job,"state":state,"revision":2}));
                assert_eq!(page["current"], false);
                assert_eq!(page["project_revision"], revision);
                assert_eq!(page["places"], json!({"fixed":{"id":"a",
                    "metres":[0.9144000000000001,2.1336,0.2794],
                    "shown_metres":["0.914400","2.13360","0.279400"]}}));
            }
        }
        assert_eq!(session.current().1.stored(), current.stored());
    };
    inspect(&s);
    command(
        &s,
        None,
        &operations().operation("delete_support").unwrap().name,
        &request(json!({"target":"fixed"}), 2),
    )
    .unwrap();
    file(&s, SAVE, &path).unwrap();
    drop(s);
    let reopened = start(&list, swbpipe_app::blank());
    file(&reopened, OPEN, &path).unwrap();
    assert!(reopened.current().1.get("fixed").is_none());
    inspect(&reopened);
}
