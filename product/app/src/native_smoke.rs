//! Test-only main-window driver, queued choices and calls through the installed client.
use serde_json::Value;
use std::{
    collections::VecDeque,
    ffi::OsStr,
    fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
    sync::Mutex,
};
use tauri::{webview::PageLoadEvent, AppHandle, Builder, Manager, Runtime};

/// What a scripted person does with one file command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    File(PathBuf),
    /// Close the file panel without choosing.
    Cancel,
    /// Answer the question about lost work with Keep working.
    Keep,
}

#[derive(Default)]
pub struct SmokeState {
    chosen: Mutex<VecDeque<Answer>>,
    pub(crate) asked: Mutex<Option<String>>,
    keep: std::sync::atomic::AtomicBool,
    pressing: std::sync::atomic::AtomicBool,
    driver_started: Mutex<bool>,
    delivery: Mutex<Delivery>,
}

#[derive(Default)]
enum Delivery {
    #[default]
    Open,
    Waiting(u64),
    Started(u64, String),
    Held(Value),
}

impl Delivery {
    fn intercept(&mut self, event: Value) -> Option<Value> {
        match self {
            Self::Waiting(revision) if event["event"] == "progress" && event["revision"] == *revision => {
                if let Some(job) = event["solve"].as_str() {
                    *self = Self::Started(*revision, job.into());
                }
            }
            Self::Started(revision, job)
                if event["event"] == "outcome" && event["revision"] == *revision
                    && event["report"]["job_id"] == job.as_str() =>
            {
                *self = Self::Held(event);
                return None;
            }
            _ => {}
        }
        Some(event)
    }

    fn release(&mut self, revision: u64, job: &str) -> Result<Value, String> {
        if let Self::Held(event) = self {
            if event["report"]["job_id"] == job
                && event["revision"].as_u64().is_some_and(|old| old < revision)
            {
                let event = event.take();
                *self = Self::Open;
                return Ok(event);
            }
        }
        Err("Expected a held outcome for this job before the model edit".into())
    }
}

pub(crate) fn intercept<R: Runtime>(app: &AppHandle<R>, event: Value) -> Option<Value> {
    app.state::<SmokeState>().delivery.lock().unwrap().intercept(event)
}

// Why: Delay only the window notification. The real worker, publication and status reads run normally.
#[cfg(feature = "native-smoke")]
#[tauri::command]
pub fn native_smoke_delivery(app: AppHandle, action: String, job: Option<String>) -> Result<Option<String>, String> {
    use tauri::Emitter;
    let revision = app.state::<crate::Desktop>().current().0;
    let state = app.state::<SmokeState>();
    let mut gate = state.delivery.lock().unwrap();
    match (action.as_str(), &*gate) {
        ("hold", Delivery::Open) => {
            *gate = Delivery::Waiting(revision);
            Ok(None)
        }
        ("pending", Delivery::Waiting(_) | Delivery::Started(..)) => Ok(None),
        ("pending", Delivery::Held(event)) => Ok(event["report"]["job_id"].as_str().map(str::to_owned)),
        ("release", _) => {
            let event = gate.release(revision, job.as_deref().ok_or("Missing solve identity")?)?;
            drop(gate);
            app.emit_to(crate::command_webview::COMMAND_WEBVIEW, "session-change", event)
                .map_err(|e| e.to_string())?;
            Ok(job)
        }
        _ => Err("Invalid solve delivery sequence".into()),
    }
}

#[test]
fn only_the_next_started_outcome_can_be_released_once_after_an_edit() {
    use serde_json::json;
    let mut gate = Delivery::Waiting(6);
    let result = json!({"event":"outcome","revision":6,"current":true,"report":{"job_id":"J"}});
    assert_eq!(gate.intercept(result.clone()), Some(result.clone()));
    let start = json!({"event":"progress","revision":6,"solve":"J"});
    assert_eq!(gate.intercept(start.clone()), Some(start));
    let other = json!({"event":"outcome","revision":6,"report":{"job_id":"other"}});
    assert_eq!(gate.intercept(other.clone()), Some(other));
    assert!(gate.intercept(result.clone()).is_none());
    let edit = json!({"event":"view","view":{"revision":7}});
    assert_eq!(gate.intercept(edit.clone()), Some(edit));
    assert!(gate.release(6,"J").is_err());
    assert!(gate.release(7,"other").is_err());
    assert_eq!(gate.release(7,"J").unwrap(), result);
    assert!(gate.release(7,"J").is_err());
}

/// Strict chooser mode. With this variable set to this value, a chooser asked with no answer queued ends
/// the app at once with this exit code, before any native dialog; unset, behaviour is unchanged (other kits
/// rely on the fall-through). A launch that must never show a native dialog sets it; the launch helper
/// (`tools/native_launch_guard.py`, when it reaches main) keeps its own copy of these constants.
pub(crate) const STRICT_CHOOSER_ENV: &str = "SWBPIPE_NATIVE_SMOKE_STRICT_CHOOSER";
pub(crate) const STRICT_CHOOSER_VALUE: &str = "1";
pub(crate) const STRICT_CHOOSER_EXIT: i32 = 86;

/// Whether a chooser that found no queued answer must end the app instead of opening a native dialog.
fn strict_stop(answer_queued: bool, mode: Option<&str>) -> bool {
    !answer_queued && mode == Some(STRICT_CHOOSER_VALUE)
}

/// The path the next chooser returns, if the driver named one: the one decision every chooser of the app makes
/// before its native dialog (model document open and save, handoff and report package, the report's canonical HTML,
/// MBF import and export, and the backup folder), through [`chooser_answer`]. `chooser` names the chooser in the strict stop's log line.
pub fn take_chosen_path<R: Runtime>(app: &AppHandle<R>, chooser: &str) -> Option<Answer> {
    let state = app.try_state::<SmokeState>();
    chooser_answer(state.as_deref(), chooser)
}

/// A chooser's decision, made without the app handle:
/// - an answer is queued: it is taken, except that in strict chooser mode an answer outside the home this process
///   was given ([`inside_home`]) ends the app here instead;
/// - nothing is queued: in strict chooser mode the app ends here, before that chooser's native dialog; otherwise
///   `None`, and the chooser shows its native dialog.
///
/// The answer is checked when taken; subsequent pathname operations are not bound to that check. The launch
/// helper's confinement claim additionally depends on establishing that admitted operations cannot redirect those
/// paths outside the supplied home for the duration of their use. The mode governs these choosers only, not any
/// other panel the app or the system can raise.
///
/// Ending the app logs which chooser was reached and why, never the answer's path, and exits STRICT_CHOOSER_EXIT.
/// With strict chooser mode off, a queued answer is taken wherever it points.
fn chooser_answer(state: Option<&SmokeState>, chooser: &str) -> Option<Answer> {
    let mut taken = None;
    if let Some(state) = state {
        if let Ok(mut chosen) = state.chosen.lock() {
            taken = chosen.pop_front();
        }
    }
    let mode = std::env::var(STRICT_CHOOSER_ENV).ok();
    if strict_stop(taken.is_some(), mode.as_deref()) {
        strict_end(chooser, "was asked with no answer queued");
    }
    if let Some(Answer::File(answer)) = &taken {
        if mode.as_deref() == Some(STRICT_CHOOSER_VALUE)
            && !inside_home(answer, std::env::var_os("HOME").as_deref(), std::env::var_os("CFFIXED_USER_HOME").as_deref())
        {
            strict_end(chooser, "was given a queued answer outside the home");
        }
    }
    taken
}

/// Follow one scripted answer through the question, when there is one, and the file panel.
pub fn scripted_choice<R: Runtime>(
    app: &AppHandle<R>,
    answer: Answer,
    question: Option<String>,
) -> Result<Option<PathBuf>, String> {
    let asked = question.is_some();
    *app.state::<SmokeState>().asked.lock().unwrap() = question;
    match (answer, asked) {
        (Answer::Keep, true) => Ok(None),
        (Answer::Keep, false) => Err("Nothing was asked before the file panel".into()),
        (_, true) if native_smoke_plan()?["discard"] != true => Ok(None),
        (Answer::Cancel, _) => Ok(None),
        (Answer::File(path), _) => Ok(Some(path)),
    }
}

/// The question the last scripted file command or quit asked, taken once.
#[tauri::command]
pub fn native_smoke_question(app: AppHandle) -> Option<String> {
    let state = app.state::<SmokeState>();
    // Why: macOS ignores a new quit until it has finished with the one that was just answered.
    if state.pressing.load(std::sync::atomic::Ordering::SeqCst) {
        return None;
    }
    state.asked.lock().unwrap().take()
}

/// Ends the app in strict chooser mode, naming the chooser and the reason (never a path).
fn strict_end(chooser: &str, reason: &str) -> ! {
    eprintln!("[native-smoke] strict chooser: {chooser} {reason}; ending the app before any native dialog, read or write (exit {STRICT_CHOOSER_EXIT})");
    std::process::exit(STRICT_CHOOSER_EXIT)
}

/// Whether a queued answer lies inside the home this process was given, for strict chooser mode. The home is the
/// value of `HOME`; with `HOME` unset, or `CFFIXED_USER_HOME` set to any other value, no answer is inside. Inside is
/// judged on resolved paths: the home resolved, and the answer resolved as far as it exists ([`resolved_answer`]),
/// so a link inside the home that points out of it is outside, and a path not yet created (a save target) is judged
/// by where it would be created. The home itself is inside. The temporary folder is not special: an answer under
/// `TMPDIR` is inside only because a confined launch puts `TMPDIR` inside the home.
fn inside_home(answer: &Path, home: Option<&OsStr>, fixed_home: Option<&OsStr>) -> bool {
    let Some(home) = home else { return false };
    if fixed_home.is_some_and(|fixed| fixed != home) {
        return false;
    }
    let Ok(home) = fs::canonicalize(home) else { return false };
    resolved_answer(answer).is_some_and(|answer| answer.starts_with(&home))
}

/// `path` resolved as far as it exists: its deepest existing ancestor resolved (links followed), then the components
/// below it appended. `None`, which refuses the answer, for a relative path, an existing ancestor that cannot be
/// resolved (a link whose target is missing included), or a `..` among the appended components. Looks up the path's
/// components; opens, reads and writes nothing.
fn resolved_answer(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() {
        return None;
    }
    for ancestor in path.ancestors() {
        match fs::symlink_metadata(ancestor) {
            Ok(_) => {
                let base = fs::canonicalize(ancestor).ok()?;
                let rest = path.strip_prefix(ancestor).ok()?;
                if rest.components().any(|component| !matches!(component, Component::Normal(_))) {
                    return None;
                }
                return Some(base.join(rest));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => return None,
        }
    }
    None
}

#[cfg(test)]
mod strict_chooser_tests {
    #[test]
    fn a_chooser_with_no_answer_stops_only_in_strict_mode() {
        use super::{strict_stop, STRICT_CHOOSER_VALUE};
        assert!(strict_stop(false, Some(STRICT_CHOOSER_VALUE)));
        assert!(!strict_stop(true, Some(STRICT_CHOOSER_VALUE)));
        assert!(!strict_stop(false, None));
        assert!(!strict_stop(false, Some("0")));
        assert!(!strict_stop(false, Some("")));
        assert_eq!(super::STRICT_CHOOSER_EXIT, 86);
    }

    use super::{chooser_answer, inside_home, SmokeState, STRICT_CHOOSER_ENV};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    /// A test folder under this process's temporary folder, removed on every way the test ends (a failed
    /// assertion included): `home` and `outside` side by side, and in `home` a link to `outside` and a link
    /// whose target is missing.
    struct Folder {
        root: PathBuf,
    }

    impl Folder {
        fn new(name: &str) -> Self {
            static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let sequence = SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let root = std::env::temp_dir().join(format!("swbpipe-chooser-test-{name}-{}-{sequence}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let folder = Self { root };
            std::fs::create_dir_all(folder.home().join("tmp")).unwrap();
            std::fs::create_dir_all(folder.outside()).unwrap();
            std::fs::write(folder.home().join("inside.txt"), b"in").unwrap();
            std::fs::write(folder.outside().join("outside.txt"), b"out").unwrap();
            std::os::unix::fs::symlink(folder.outside(), folder.home().join("link-out")).unwrap();
            std::os::unix::fs::symlink(folder.outside().join("missing"), folder.home().join("dangling")).unwrap();
            folder
        }

        fn home(&self) -> PathBuf {
            self.root.join("home")
        }

        fn outside(&self) -> PathBuf {
            self.root.join("outside")
        }

        fn inside(&self, answer: &Path) -> bool {
            inside_home(answer, Some(self.home().as_os_str()), None)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn strict_chooser_home_an_answer_inside_is_inside() {
        let folder = Folder::new("inside");
        assert!(folder.inside(&folder.home().join("inside.txt")));
        assert!(folder.inside(&folder.home()));
        assert!(folder.inside(&folder.home().join("tmp/x.json")), "TMPDIR inside the home is inside by that fact");
    }

    #[test]
    fn strict_chooser_home_an_answer_outside_is_outside() {
        let folder = Folder::new("outside");
        assert!(!folder.inside(&folder.outside().join("outside.txt")));
        assert!(!folder.inside(&folder.outside().join("new.mbf")));
        // The system's temporary folder, not under the home, is outside.
        assert!(!folder.inside(&std::env::temp_dir().join("swbpipe-chooser-test-never-created")));
        assert!(!folder.inside(Path::new("inside.txt")), "a relative answer is refused");
    }

    #[test]
    fn strict_chooser_home_a_link_inside_pointing_out_is_outside() {
        let folder = Folder::new("link");
        assert!(!folder.inside(&folder.home().join("link-out")));
        assert!(!folder.inside(&folder.home().join("link-out/outside.txt")));
        assert!(!folder.inside(&folder.home().join("dangling")), "a link whose target is missing is refused");
    }

    #[test]
    fn strict_chooser_home_a_new_file_under_the_home_is_inside() {
        let folder = Folder::new("new");
        assert!(folder.inside(&folder.home().join("new.mbf")));
        assert!(folder.inside(&folder.home().join("not/yet/made/save.mbf")));
    }

    #[test]
    fn strict_chooser_home_a_new_file_under_a_link_out_is_outside() {
        let folder = Folder::new("new-link");
        assert!(!folder.inside(&folder.home().join("link-out/new.mbf")));
        assert!(!folder.inside(&folder.home().join("link-out/not/yet/save.mbf")));
    }

    #[test]
    fn strict_chooser_home_a_climbing_parent_component_is_outside() {
        let folder = Folder::new("climb");
        assert!(!folder.inside(&folder.home().join("missing/../../outside/new.mbf")));
        assert!(!folder.inside(&folder.home().join("../outside/outside.txt")));
        assert!(!folder.inside(&folder.home().join("missing/..")), "a remaining parent component is refused");
    }

    #[test]
    fn strict_chooser_home_unset_refuses_every_answer() {
        let folder = Folder::new("unset");
        assert!(!inside_home(&folder.home().join("inside.txt"), None, None));
    }

    #[test]
    fn strict_chooser_home_variables_that_differ_refuse_every_answer() {
        let folder = Folder::new("differ");
        let home = folder.home();
        let answer = home.join("inside.txt");
        assert!(!inside_home(&answer, Some(home.as_os_str()), Some(folder.outside().as_os_str())));
        assert!(inside_home(&answer, Some(home.as_os_str()), Some(home.as_os_str())));
    }

    const ENTRY: &str = "native_smoke::strict_chooser_tests::strict_chooser_entry";
    const ENTRY_ENV: &str = "SWBPIPE_TEST_STRICT_CHOOSER_ENTRY";
    const ANSWER_ENV: &str = "SWBPIPE_TEST_STRICT_CHOOSER_ANSWER";

    /// Runs [`chooser_answer`] in a child of this test binary whose environment is cleared and then holds only
    /// `env` (the variables it reads cannot be set in this process, whose other tests run on other threads).
    fn decide(answer: Option<&Path>, env: &[(&str, &std::ffi::OsStr)]) -> Output {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args([ENTRY, "--exact", "--test-threads=1", "--nocapture"]).env_clear().env(ENTRY_ENV, "1");
        if let Some(answer) = answer {
            command.env(ANSWER_ENV, answer);
        }
        command.envs(env.iter().copied()).output().unwrap()
    }

    fn strict(home: &Path) -> Vec<(&'static str, &std::ffi::OsStr)> {
        vec![(STRICT_CHOOSER_ENV, std::ffi::OsStr::new("1")), ("HOME", home.as_os_str())]
    }

    fn assert_ended(output: &Output, reason: &str, path: Option<&Path>) {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(86), "{stdout}\n{stderr}");
        assert!(stderr.contains("strict chooser: test-chooser ") && stderr.contains(reason), "{stderr}");
        assert!(!stdout.contains("taken") && !stdout.contains("dialog"), "{stdout}");
        if let Some(path) = path {
            assert!(!stderr.contains(&*path.to_string_lossy()), "the log names the path: {stderr}");
        }
    }

    fn assert_returned(output: &Output, line: &str) {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{:?}\n{stdout}\n{stderr}", output.status);
        // libtest prints the entry's line after the test's name, on the same line.
        assert!(stdout.lines().any(|l| l.ends_with(&format!("... {line}"))), "expected {line:?}:\n{stdout}");
    }

    #[test]
    fn strict_chooser_decision_nothing_queued_ends_only_in_strict_mode() {
        let folder = Folder::new("none");
        assert_ended(&decide(None, &strict(&folder.home())), "was asked with no answer queued", None);
        assert_returned(&decide(None, &[("HOME", folder.home().as_os_str())]), "dialog");
        assert_returned(&decide(None, &[(STRICT_CHOOSER_ENV, std::ffi::OsStr::new("0"))]), "dialog");
    }

    #[test]
    fn strict_chooser_decision_an_answer_inside_is_taken() {
        let folder = Folder::new("taken");
        let answer = folder.home().join("new.mbf");
        assert_returned(&decide(Some(&answer), &strict(&folder.home())), &format!("taken {}", answer.display()));
    }

    #[test]
    fn strict_chooser_decision_an_answer_outside_ends_the_app_before_touching_it() {
        let folder = Folder::new("refused");
        let answer = folder.outside().join("new.mbf");
        assert_ended(&decide(Some(&answer), &strict(&folder.home())), "outside the home", Some(&answer));
        assert!(!answer.exists());
        let mut left: Vec<_> = std::fs::read_dir(folder.outside()).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, ["outside.txt"]);
        let through_link = folder.home().join("link-out/new.mbf");
        assert_ended(&decide(Some(&through_link), &strict(&folder.home())), "outside the home", Some(&through_link));
    }

    #[test]
    fn strict_chooser_decision_home_unset_or_disagreeing_ends_the_app() {
        let folder = Folder::new("vars");
        let answer = folder.home().join("inside.txt");
        assert_ended(&decide(Some(&answer), &[(STRICT_CHOOSER_ENV, std::ffi::OsStr::new("1"))]), "outside the home", Some(&answer));
        let home = folder.home();
        let mut env = strict(&home);
        let other = folder.outside();
        env.push(("CFFIXED_USER_HOME", other.as_os_str()));
        assert_ended(&decide(Some(&answer), &env), "outside the home", Some(&answer));
    }

    #[test]
    fn strict_chooser_decision_mode_off_takes_an_answer_outside_unchanged() {
        let folder = Folder::new("off");
        let answer = folder.outside().join("outside.txt");
        assert_returned(&decide(Some(&answer), &[("HOME", folder.home().as_os_str())]), &format!("taken {}", answer.display()));
    }

    /// Run only by [`decide`] ([`ENTRY_ENV`]); otherwise it returns at once.
    #[test]
    fn strict_chooser_entry() {
        if std::env::var_os(ENTRY_ENV).is_none() {
            return;
        }
        let state = SmokeState::default();
        if let Some(answer) = std::env::var_os(ANSWER_ENV) {
            state.chosen.lock().unwrap().push_back(super::Answer::File(answer.into()));
        }
        match chooser_answer(Some(&state), "test-chooser") {
            Some(super::Answer::File(path)) => println!("taken {}", path.display()),
            Some(other) => println!("{other:?}"),
            None => println!("dialog"),
        }
    }
}
#[test]
fn a_queued_result_destination_is_taken_once_before_the_dialog() {
    use tauri::test::{mock_builder, mock_context, noop_assets};
    let state = SmokeState::default();
    let destination = PathBuf::from(std::env::var_os("HOME").unwrap()).join("selected.csv");
    state.chosen.lock().unwrap().push_back(Answer::File(destination.clone()));
    let app = mock_builder()
        .manage(state)
        .build(mock_context(noop_assets()))
        .unwrap();
    let list = crate::Capabilities::installed().unwrap();
    let crate::services::Implementation::ChooseSave(dialog, _) =
        list.implementations["save_result_table"].implementation else { panic!("missing save dialog") };
    let chosen = crate::command_webview::choose(app.handle(), dialog, |_| panic!("unexpected dialog"));
    assert_eq!(chosen.unwrap(), Some(destination));
    assert!(app.state::<SmokeState>().chosen.lock().unwrap().is_empty());
}

#[tauri::command]
pub fn native_smoke_choose(app: AppHandle, path: Option<String>, keep: Option<bool>) -> Result<(), String> {
    let answer = match (path, keep) {
        (Some(path), None) => Answer::File(path.into()),
        (None, Some(true)) => Answer::Keep,
        (None, Some(false)) => Answer::Cancel,
        _ => return Err("Expected a path, or whether to keep the open work".into()),
    };
    app.state::<SmokeState>()
        .chosen
        .lock()
        .map_err(|_| "native smoke state poisoned".to_string())?
        .push_back(answer);
    Ok(())
}

/// Drops every chooser path not yet taken, so a save refused before its chooser
/// cannot answer a later one. Returns how many were dropped: a path queued before
/// an action and still dropped here was never asked for by a chooser.
#[tauri::command]
pub fn native_smoke_clear_choices(app: AppHandle) -> Result<usize, String> {
    let state = app.state::<SmokeState>();
    let mut chosen = state.chosen.lock().map_err(|_| "native smoke state poisoned".to_string())?;
    let dropped = chosen.len();
    chosen.clear();
    Ok(dropped)
}

#[tauri::command]
pub fn native_smoke_request_close(app: AppHandle, kind: String) -> Result<(), String> {
    match kind.as_str() {
        "quit" => {
            crate::close_command::request_exit(&app);
            Ok(())
        }
        "window" => {
            let window = app.get_webview_window("main").ok_or_else(|| "NATIVE-WINDOW-UNAVAILABLE: main webview is not installed".to_string())?;
            window.close().map_err(|error| error.to_string())
        }
        other => Err(format!("NATIVE-CLOSE-KIND-UNKNOWN: {other:?}; the kind is \"quit\" or \"window\"")),
    }

}

#[tauri::command]
pub fn native_smoke_plan() -> Result<Value, String> {
    let text = std::env::var("SWBPIPE_NATIVE_SMOKE_PLAN").map_err(|_| "SWBPIPE_NATIVE_SMOKE_PLAN unset".to_string())?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

// Why: The session gains this receiver only with the feature. The startup control builds the page loader alone.
#[cfg(feature = "native-smoke")]
#[tauri::command]
pub fn native_smoke_supplied(session: tauri::State<'_, crate::Desktop>) -> Result<String, String> {
    if native_smoke_plan()?["supplied"] != "cantilever" {
        return Err("The window plan did not request supplied results".into());
    }
    session.supply_cantilever()
}

const CANTILEVER: &str = include_str!("../tests/fixtures/supplied-model.json");

fn cantilever(text: &str) -> Result<crate::Model, String> {
    crate::Model::open(text).map_err(|_| "Invalid supplied cantilever".into())
}

pub(crate) fn opening_model() -> Result<crate::Model, String> {
    if std::env::var_os("SWBPIPE_NATIVE_SMOKE_PLAN").is_none() {
        return Ok(crate::blank());
    }
    let plan = native_smoke_plan()?;
    if !plan.is_object() {
        return Err("Expected a window trial object".into());
    }
    match plan.get("supplied") {
        None => Ok(crate::blank()),
        Some(value) if value == "cantilever" => cantilever(CANTILEVER),
        Some(_) => Err("Unknown supplied result".into()),
    }
}

#[test]
fn damaged_supplied_inputs_never_open_a_different_model() {
    for text in ["{", "null", "{}"] {
        assert_eq!(cantilever(text).err().unwrap(), "Invalid supplied cantilever");
    }
}


#[tauri::command]
pub fn native_smoke_log(line: String) {
    eprintln!("[native-smoke] {line}");
}

#[tauri::command]
pub async fn native_smoke_pause() -> tauri::Result<()> {
    tauri::async_runtime::spawn_blocking(|| std::thread::sleep(std::time::Duration::from_millis(25))).await
}

#[test]
fn the_hook_replies_only_after_the_driver_wait_has_elapsed() {
    let started = std::time::Instant::now();
    tauri::async_runtime::block_on(native_smoke_pause()).unwrap();
    assert!(started.elapsed() >= std::time::Duration::from_millis(25));
}

#[tauri::command]
pub fn native_smoke_finish(app: AppHandle, report: Value, hold: Option<bool>) -> Result<(), String> {
    let path = std::env::var("SWBPIPE_NATIVE_SMOKE_REPORT").map_err(|_| "SWBPIPE_NATIVE_SMOKE_REPORT unset".to_string())?;
    let mut report = report;
    if native_smoke_plan().is_ok_and(|plan| plan["window"] == "minimum-frame") {
        let window = app.get_webview_window(crate::command_webview::COMMAND_WEBVIEW).ok_or("No main window")?;
        let scale = window.scale_factor().map_err(|error| error.to_string())?;
        let frame = window.outer_size().map_err(|error| error.to_string())?.to_logical::<f64>(scale);
        report["frame"] = serde_json::json!([frame.width, frame.height]);
    }
    let text = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
    fs::write(&path, text).map_err(|error| format!("{path}: {error}"))?;
    finish_report(hold, |status| app.exit(status));
    Ok(())
}

fn finish_report(hold: Option<bool>, exit: impl FnOnce(i32)) {
    if !hold.unwrap_or(false) {
        exit(0);
    }
}

#[test]
fn writing_the_report_exits_successfully_unless_the_runner_requests_a_hold() {
    for hold in [None, Some(false), Some(true)] {
        let mut exit = None;
        finish_report(hold, |status| exit = Some(status));
        assert_eq!(exit, if hold == Some(true) { None } else { Some(0) });
    }
}

fn read_stdin_driver(reader: impl Read) -> io::Result<String> {
    let mut script = String::new();
    reader.take(256 * 1024 + 1).read_to_string(&mut script)?;
    if script.len() > 256 * 1024 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "native smoke driver exceeds its input limit"));
    }
    Ok(script)
}

pub fn keep_hidden_page_running<R: Runtime>(context: &mut tauri::Context<R>) {
    if let Ok(plan) = native_smoke_plan() {
        prepare_windows(context, &plan);
    }
    if keeps_hidden_page_running(std::env::var_os("SWBPIPE_NATIVE_SMOKE_KEEP_PAGE_RUNNING").as_deref()) {
        for window in &mut context.config_mut().app.windows {
            window.background_throttling = Some(tauri::utils::config::BackgroundThrottlingPolicy::Disabled);
        }
    }
}

// Why: Tauri counts the macOS title bar in every configured height, so the page gets 32 points less.
const TITLE_BAR: f64 = 32.0;

fn prepare_windows<R: Runtime>(context: &mut tauri::Context<R>, plan: &Value) {
    let background = plan["background_session"] == true;
    for window in &mut context.config_mut().app.windows {
        if background {
            window.focus = false;
            window.visible = false;
        }
        // Why: WebKit can suspend the product driver's timers when the visible window is covered.
        if background || plan["window"] == "product" || plan["window"] == "minimum-frame" {
            window.background_throttling = Some(tauri::utils::config::BackgroundThrottlingPolicy::Disabled);
        }
        // Why: The separate frame trial keeps the same minimum as a normal launch, including window chrome.
        if plan["window"] == "minimum-frame" {
            if let (Some(width), Some(height)) = (window.min_width, window.min_height) {
                window.width = width;
                window.height = height;
            }
        } else if plan["window"] == "product" {
            if let (Some(width), Some(height)) = (window.min_width, window.min_height) {
                window.width = width;
                window.height = height + TITLE_BAR;
                window.min_height = Some(window.height);
            }
        }
    }
}

fn keeps_hidden_page_running(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some_and(|value| value == "1")
}

#[cfg(test)]
mod hidden_page_tests {
    #[test]
    fn the_environment_can_disable_throttling_without_hiding_the_window() {
        const CHECK: &str = "SWBPIPE_TEST_PAGE_THROTTLING";
        if std::env::var_os(CHECK).is_some() {
            let mut context = crate::context();
            assert!(context.config().app.windows[0].background_throttling.is_none());
            super::keep_hidden_page_running(&mut context);
            let window = &context.config().app.windows[0];
            assert!(window.visible);
            assert!(matches!(window.background_throttling,
                Some(tauri::utils::config::BackgroundThrottlingPolicy::Disabled)));
            return;
        }
        // Why: Other launch tests need the process's original environment.
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("the_environment_can_disable_throttling_without_hiding_the_window")
            .env(CHECK, "1")
            .env_remove("SWBPIPE_NATIVE_SMOKE_PLAN")
            .env("SWBPIPE_NATIVE_SMOKE_KEEP_PAGE_RUNNING", "1")
            .output()
            .unwrap();
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stdout));
        assert!(String::from_utf8_lossy(&run.stdout).contains("1 passed"));
    }

    #[test]
    fn the_product_driver_keeps_its_timers_when_another_window_covers_it() {
        let mut context = crate::context();
        let focus = context.config().app.windows[0].focus;
        for plan in [serde_json::json!({}), serde_json::json!({"window":"other"})] {
            super::prepare_windows(&mut context, &plan);
            assert!(context.config().app.windows[0].background_throttling.is_none());
        }
        super::prepare_windows(&mut context, &serde_json::json!({"window":"product"}));
        let window = &context.config().app.windows[0];
        assert!(window.visible);
        assert_eq!(window.focus, focus);
        assert!(matches!(window.background_throttling,
            Some(tauri::utils::config::BackgroundThrottlingPolicy::Disabled)));
    }

    #[test]
    fn the_product_steps_allow_for_the_title_bar_and_other_startup_checks_keep_the_opening_size() {
        let mut context = crate::context();
        let size = |context: &tauri::Context<_>| {
            let window = &context.config().app.windows[0];
            ((window.width, window.height), (window.min_width.unwrap(), window.min_height.unwrap()))
        };
        let (opening, least) = size(&context);
        let driven = (least.0, least.1 + super::TITLE_BAR);
        assert!(least.0 < opening.0 && least.1 < opening.1);
        for plan in [serde_json::json!({}), serde_json::json!({"window":"other"}), serde_json::json!({"background_session":true})] {
            super::prepare_windows(&mut context, &plan);
            assert_eq!(size(&context), (opening, least));
        }
        super::prepare_windows(&mut context, &serde_json::json!({"window":"product"}));
        assert_eq!(size(&context), (driven, driven));
    }

    #[test]
    fn only_an_explicit_background_trial_can_hide_the_session_check() {
        let mut context = crate::context();
        super::keep_hidden_page_running(&mut context);
        assert!(context.config().app.windows[0].visible);
        for plan in [serde_json::json!({}), serde_json::json!({"background_session":false})] {
            super::prepare_windows(&mut context, &plan);
            assert!(context.config().app.windows[0].visible);
        }
        super::prepare_windows(&mut context, &serde_json::json!({"background_session":true}));
        let window = &context.config().app.windows[0];
        assert!(!window.visible);
        assert!(!window.focus);
        assert!(matches!(window.background_throttling,
            Some(tauri::utils::config::BackgroundThrottlingPolicy::Disabled)));
    }

    #[test]
    fn only_the_exact_value_one_keeps_a_hidden_page_running() {
        use std::ffi::OsStr;
        assert!(super::keeps_hidden_page_running(Some(OsStr::new("1"))));
        for value in ["", "0", "true", "1 "] {
            assert!(!super::keeps_hidden_page_running(Some(OsStr::new(value))));
        }
        assert!(!super::keeps_hidden_page_running(None));
    }

}

pub fn install<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.manage(SmokeState::default()).on_page_load(|webview, payload| {
        if payload.event() != PageLoadEvent::Finished {
            return;
        }
        let state = webview.app_handle().state::<SmokeState>();
        let Ok(mut started) = state.driver_started.lock() else { return };
        if *started {
            return;
        }
        let Ok(driver) = std::env::var("SWBPIPE_NATIVE_SMOKE_DRIVER") else {
            eprintln!("[native-smoke] SWBPIPE_NATIVE_SMOKE_DRIVER unset; no driver started");
            return;
        };

        match if driver == "-" { read_stdin_driver(io::stdin().lock()) } else { fs::read_to_string(&driver) } {
            Ok(script) => {
                *started = true;
                if let Err(error) = webview.eval(&script) {
                    eprintln!("[native-smoke] driver eval failed: {error}");
                }
            }
            Err(error) => eprintln!("[native-smoke] {driver}: {error}"),
        }
    })
}

#[cfg(feature = "native-smoke")]
#[tauri::command(async)]
pub fn native_smoke_tool(
    session: tauri::State<'_, crate::Desktop>,
    calls: Vec<(String, String)>,
) -> Result<Vec<Value>, String> {
    session.scripted_turn(calls)
}

pub(crate) fn asked<R: Runtime>(app: &AppHandle<R>, question: &str) {
    eprintln!("[native-smoke] asked before closing: {question}");
    *app.state::<SmokeState>().asked.lock().unwrap() = Some(question.into());
}

/// Ask this application to quit exactly as macOS does, never through our own exit call.
/// `keep` answers the next question with Keep working, whatever the plan says.
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn native_smoke_press_quit(app: AppHandle, how: String, keep: bool) -> Result<(), String> {
    if !["menu", "key", "dock", "logout", "restart", "shutdown"].contains(&how.as_str()) {
        return Err(format!("Unknown way to quit: {how}"));
    }
    use std::sync::atomic::Ordering::SeqCst;
    app.state::<SmokeState>().keep.store(keep, SeqCst);
    app.state::<SmokeState>().pressing.store(true, SeqCst);
    // Why: macOS sends each of these from outside every callback of the window library.
    crate::quit_request::on_main_loop(move || {
        unsafe { press::quit(&how) };
        app.state::<SmokeState>().pressing.store(false, SeqCst);
    });
    Ok(())
}

#[cfg(target_os = "macos")]
mod press {
    use objc2::{Encode, Encoding, class, msg_send, rc::autoreleasepool, runtime::AnyObject, sel};
    use std::ptr::null_mut;

    #[repr(C)]
    struct Point(f64, f64);
    unsafe impl Encode for Point {
        const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
    }

    fn code(name: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*name)
    }

    unsafe fn text(value: &std::ffi::CStr) -> *mut AnyObject {
        unsafe { msg_send![class!(NSString), stringWithUTF8String: value.as_ptr()] }
    }

    pub(super) unsafe fn quit(how: &str) {
        autoreleasepool(|_| unsafe {
            let shared: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let main: *mut AnyObject = msg_send![shared, mainMenu];
            match how {
                "menu" => {
                    let first: *mut AnyObject = msg_send![main, itemAtIndex: 0isize];
                    let menu: *mut AnyObject = msg_send![first, submenu];
                    let _: () = msg_send![menu, update];
                    let none = null_mut::<AnyObject>();
                    let at: isize = msg_send![menu, indexOfItemWithTarget: none, andAction: sel!(terminate:)];
                    assert!(at >= 0, "the application menu has no Quit item");
                    let _: () = msg_send![menu, performActionForItemAtIndex: at];
                }
                "key" => {
                    let letter = text(c"q");
                    let window: *mut AnyObject = msg_send![shared, mainWindow];
                    let number: isize = if window.is_null() { 0 } else { msg_send![window, windowNumber] };
                    let (down, command, q) = (10usize, 1usize << 20, 12u16);
                    let event: *mut AnyObject = msg_send![class!(NSEvent),
                        keyEventWithType: down, location: Point(0.0, 0.0), modifierFlags: command,
                        timestamp: 0.0f64, windowNumber: number, context: null_mut::<AnyObject>(),
                        characters: letter, charactersIgnoringModifiers: letter,
                        isARepeat: false, keyCode: q];
                    // Why: A hidden window passes no key on, so there the menu matches the key itself.
                    let shown: bool = !window.is_null() && msg_send![window, isVisible];
                    if !shown {
                        let matched: bool = msg_send![main, performKeyEquivalent: event];
                        assert!(matched, "no menu item answers Command-Q");
                    } else {
                        let _: () = msg_send![shared, sendEvent: event];
                    }
                }
                _ => {
                    let target: *mut AnyObject = msg_send![class!(NSAppleEventDescriptor), currentProcessDescriptor];
                    let (any, transaction) = (-1i16, 0i32);
                    let event: *mut AnyObject = msg_send![class!(NSAppleEventDescriptor),
                        appleEventWithEventClass: code(b"aevt"), eventID: code(b"quit"),
                        targetDescriptor: target, returnID: any, transactionID: transaction];
                    // Why: The Dock sends the bare event. A log out names its reason.
                    let reason = match how {
                        "logout" => Some(b"rlgo"),
                        "restart" => Some(b"rest"),
                        "shutdown" => Some(b"shut"),
                        _ => None,
                    };
                    if let Some(reason) = reason {
                        let value: *mut AnyObject = msg_send![class!(NSAppleEventDescriptor),
                            descriptorWithEnumCode: code(reason)];
                        let _: () = msg_send![event, setAttributeDescriptor: value, forKeyword: code(b"why?")];
                    }
                    let (no_reply, seconds) = (1usize, 5.0f64);
                    let mut problem: *mut AnyObject = null_mut();
                    let _: *mut AnyObject = msg_send![event, sendEventWithOptions: no_reply,
                        timeout: seconds, error: &mut problem];
                    assert!(problem.is_null(), "the quit event was not sent");
                }
            }
        });
    }
}

pub(crate) fn close_display<R: Runtime>(
    app: &AppHandle<R>,
    native: crate::close_command::Display<R>,
) -> crate::close_command::Display<R> {
    if app.state::<SmokeState>().keep.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return choose_display(native, Some(false));
    }
    let reply = native_smoke_plan().ok().and_then(|plan| plan["discard"].as_bool());
    choose_display(native, reply)
}

fn choose_display<R: Runtime>(
    native: crate::close_command::Display<R>,
    reply: Option<bool>,
) -> crate::close_command::Display<R> {
    match reply {
        Some(true) => |_, answer| { std::thread::spawn(move || answer(true)); },
        Some(false) => |_, answer| answer(false),
        None => native,
    }
}

#[test]
fn no_scripted_answer_preserves_the_native_dialog() {
    use tauri::test::MockRuntime;
    let original: crate::close_command::Display<MockRuntime> = |_, _| panic!("native dialog");
    assert!(std::ptr::fn_addr_eq(choose_display(original, None), original));
    for supplied in [true, false] {
        assert!(!std::ptr::fn_addr_eq(choose_display(original, Some(supplied)), original));
    }
}

#[test]
fn queued_model_files_respect_the_discard_answer() {
    use crate::services::{DocumentFile, Implementation};
    use tauri::test::{mock_builder,mock_context,noop_assets};
    const MARKER: &str = "SWBPIPE_TEST_MODEL_CHOICE";
    if let Some(expected) = std::env::var_os(MARKER) {
        let app = mock_builder().manage(SmokeState::default()).build(mock_context(noop_assets())).unwrap();
        let list = crate::Capabilities::installed().unwrap();
        let choose = |unsaved: Option<usize>| {
            let name = if unsaved.is_some() { "open_model" } else { "save_model" };
            match list.implementations[name].implementation {
                Implementation::Document(DocumentFile::Replace(dialog, _)) =>
                    crate::command_webview::source(app.handle(), dialog,
                        crate::close_guard::Loss::of(&Default::default(), unsaved.unwrap())),
                Implementation::Document(DocumentFile::Persist(dialog, _)) =>
                    crate::command_webview::choose(app.handle(), dialog, |_| panic!("unplanned destination")),
                _ => panic!("missing document handler"),
            }
        };
        if expected == "empty" {
            let _ = choose(None);
            panic!("strict mode allowed an unanswered chooser");
        }
        let state = app.state::<SmokeState>();
        let path = std::env::temp_dir().join("queued model.json");
        for choice in [None, Some(0), Some(1)] {
            state.chosen.lock().unwrap().push_back(Answer::File(path.clone()));
            let chosen=choose(choice);
            if choice == Some(1) {
                if expected == "missing" {
                    assert_eq!(chosen.unwrap_err(),"SWBPIPE_NATIVE_SMOKE_PLAN unset");
                } else {
                    assert_eq!(chosen.unwrap(),(expected=="yes").then(||path.clone()));
                }
            } else {
                assert_eq!(chosen.unwrap(),Some(path.clone()));
            }
            assert!(state.chosen.lock().unwrap().is_empty());
            let asked = state.asked.lock().unwrap().take();
            assert_eq!(asked.as_deref(), (choice == Some(1))
                .then_some("Opening another model will discard a solve that is still running."));
        }
        for (answer, running, expected) in [(Answer::Cancel, 0, Ok(None)), (Answer::Keep, 1, Ok(None)),
            (Answer::Keep, 0, Err("Nothing was asked before the file panel".to_string()))] {
            state.chosen.lock().unwrap().push_back(answer);
            assert_eq!(choose(Some(running)), expected);
        }
        println!("Confirmed queued model choices");
        return;
    }
    for (expected,plan) in [("empty", None),("missing",None),("yes",Some(r#"{"discard":true}"#)),("no",Some(r#"{"discard":false}"#))] {
        let mut command=std::process::Command::new(std::env::current_exe().unwrap());
        command.env_clear().env(MARKER,expected).args(["--exact","native_smoke::queued_model_files_respect_the_discard_answer","--nocapture"]);
        if let Some(plan)=plan {command.env("SWBPIPE_NATIVE_SMOKE_PLAN",plan);}
        if expected == "empty" {
            let output = command.env(STRICT_CHOOSER_ENV, STRICT_CHOOSER_VALUE).output().unwrap();
            assert_eq!(output.status.code(), Some(86));
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(error.contains("strict chooser: Save model was asked with no answer queued"), "{error}");
            continue;
        }
        let output=command.output().unwrap();
        assert!(output.status.success(),"{:?}", String::from_utf8_lossy(&output.stderr));
        assert!(String::from_utf8_lossy(&output.stdout).contains("Confirmed queued model choices"));
    }
}
