//! One native question guards every way of closing, even when the page is unavailable.
use crate::session::{CloseAnswer, CloseAttempt};
use crate::{CloseKind, Desktop};
use std::sync::{Mutex, TryLockError};
use tauri::Manager;
use tauri_plugin_dialog::{DialogExt, MessageDialogBuilder, MessageDialogButtons, MessageDialogKind};

pub(crate) type Answer = Box<dyn FnOnce(bool) + Send>;
pub(crate) type Display<R> = fn(MessageDialogBuilder<R>, Answer);

// Why: A duplicate may upgrade the action but must never replace the displayed attempt.
#[derive(Default)]
pub(crate) struct Closing(Mutex<Option<Pending>>);

struct Pending {
    kind: CloseKind,
    reply: Option<fn(bool)>,
}

#[derive(Clone, Copy)]
struct Shown {
    attempt: Option<CloseAttempt>,
    kind: CloseKind,
}

enum Event {
    Request(Pending),
    Check,
    Answer(Shown, bool),
}

enum Decision {
    Wait,
    Ask(Shown, String),
    Keep,
    Close(CloseKind),
}

const UNKNOWN: &str = "SWBPIPE cannot tell whether any work would be lost.";

fn wording(kind: CloseKind) -> (&'static str, &'static str) {
    match kind {
        CloseKind::Window => ("Close the window?", "Discard and close"),
        CloseKind::Quit => ("Quit SWBPIPE?", "Discard and quit"),
    }
}

fn display<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Display<R> {
    let show: Display<R> = MessageDialogBuilder::show;
    #[cfg(feature = "native-smoke")]
    let show = crate::native_smoke::close_display(app, show);
    let _ = app;
    show
}

pub(crate) fn request_close<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    kind: CloseKind,
    prevent: impl FnOnce(),
) {
    if !may_close(app, kind, display(app)) {
        prevent();
    }
}

// Why: While this is false macOS keeps the application open and waits for our reply.
#[cfg(target_os = "macos")]
pub(crate) fn request_termination<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> bool {
    begin(
        app,
        CloseKind::Quit,
        display(app),
        Some(crate::quit_request::reply),
    )
}

fn may_close<R: tauri::Runtime>(app: &tauri::AppHandle<R>, kind: CloseKind, show: Display<R>) -> bool {
    begin(app, kind, show, None)
}

fn begin<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    kind: CloseKind,
    show: Display<R>,
    reply: Option<fn(bool)>,
) -> bool {
    advance(app, show, Event::Request(Pending { kind, reply }))
}

fn decide(session: &Desktop, kind: CloseKind, event: &Event) -> Decision {
    if let Event::Answer(shown, false) = event {
        if let Some(attempt) = shown.attempt {
            session.answer_close(attempt, false);
        }
        return Decision::Keep;
    }
    if session.closed() {
        return Decision::Close(kind);
    }
    let _writer = match session.try_writer() {
        Ok(writer) => writer,
        Err(TryLockError::WouldBlock) => return Decision::Wait,
        Err(TryLockError::Poisoned(_)) => return unavailable(kind, event),
    };
    if let Event::Answer(shown, true) = event {
        // Why: "Discard and close" is not permission to quit the application.
        if shown.kind == kind {
            let Some(attempt) = shown.attempt else {
                return Decision::Close(kind);
            };
            if let CloseAnswer::Close(action) = session.answer_close(attempt, true) {
                return Decision::Close(action);
            }
        }
    }
    match session.close_question(kind) {
        Some(q) => Decision::Ask(
            Shown {
                attempt: Some(q.attempt),
                kind: q.kind,
            },
            q.text,
        ),
        None => Decision::Close(kind),
    }
}

fn unavailable(kind: CloseKind, event: &Event) -> Decision {
    match event {
        Event::Answer(_, false) => Decision::Keep,
        Event::Answer(
            Shown {
                attempt: None,
                kind: shown,
            },
            true,
        ) if *shown == kind => Decision::Close(kind),
        _ => Decision::Ask(Shown { attempt: None, kind }, UNKNOWN.into()),
    }
}

fn advance<R: tauri::Runtime>(app: &tauri::AppHandle<R>, show: Display<R>, mut event: Event) -> bool {
    let closing = app.state::<Closing>();
    let mut pending = closing.0.lock().unwrap();
    let immediate = matches!(event, Event::Request(_));
    if let Event::Request(request) = event {
        if let Some(current) = pending.as_mut() {
            if request.kind == CloseKind::Quit {
                current.kind = CloseKind::Quit;
            }
            current.reply = current.reply.or(request.reply);
            return false;
        }
        *pending = Some(request);
        event = Event::Check;
    }
    let current = pending.as_mut().expect("one owner of the close request");
    let decision = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        decide(&app.state::<Desktop>(), current.kind, &event)
    }))
    .unwrap_or_else(|_| unavailable(current.kind, &event));
    if let Decision::Ask(shown, _) = &decision {
        current.kind = shown.kind;
    }
    let reply = current.reply;
    if matches!(decision, Decision::Close(_) | Decision::Keep) {
        *pending = None;
    }
    // Why: Showing a dialog or replying to the system can immediately call back into this code.
    drop(pending);
    match decision {
        Decision::Wait => {
            let app = app.clone();
            std::thread::spawn(move || {
                app.state::<Desktop>().finish_writing();
                advance(&app, show, event);
            });
        }
        Decision::Ask(shown, text) => ask(app, shown, text, show),
        Decision::Keep => {
            if let Some(reply) = reply {
                reply(false);
            }
        }
        Decision::Close(kind) => {
            if immediate {
                return true;
            }
            if let Some(reply) = reply {
                reply(true);
            } else {
                finish_close(app, kind);
            }
        }
    }
    false
}

fn ask<R: tauri::Runtime>(app: &tauri::AppHandle<R>, shown: Shown, text: String, show: Display<R>) {
    #[cfg(feature = "native-smoke")]
    crate::native_smoke::asked(app, &text);
    let (title, discard) = wording(shown.kind);
    let handle = app.clone();
    let dialog = app
        .dialog()
        .message(text)
        .title(title)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            discard.into(),
            "Keep working".into(),
        ));
    show(
        dialog,
        Box::new(move |discard| {
            advance(&handle, show, Event::Answer(shown, discard));
        }),
    );
}

fn finish_close<R: tauri::Runtime>(app: &tauri::AppHandle<R>, kind: CloseKind) {
    finish(
        kind,
        app.get_webview_window(crate::command_webview::COMMAND_WEBVIEW)
            .as_ref(),
        tauri::WebviewWindow::destroy,
        |status| app.exit(status),
    );
}

fn finish<W, E>(
    kind: CloseKind,
    window: Option<&W>,
    destroy: fn(&W) -> Result<(), E>,
    quit: impl FnOnce(i32),
) {
    match (kind, window) {
        (CloseKind::Window, Some(window)) => {
            if destroy(window).is_err() {
                quit(0);
            }
        }
        _ => quit(0),
    }
}

#[cfg(feature = "native-smoke")]
pub(crate) fn request_exit<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    finish_close(app, CloseKind::Quit);
}

#[cfg(test)]
mod tests {
    use super::*;

    use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};

    static WAITING: Mutex<Vec<Answer>> = Mutex::new(Vec::new());
    static REPLIES: Mutex<Vec<bool>> = Mutex::new(Vec::new());
    static ALONE: Mutex<()> = Mutex::new(());

    fn hold(_: MessageDialogBuilder<MockRuntime>, answer: Answer) {
        WAITING.lock().unwrap().push(answer);
    }

    fn application() -> (tauri::App<MockRuntime>, Desktop) {
        with_jobs(crate::SolveJobRegistry::native().unwrap())
    }

    fn with_jobs(jobs: crate::SolveJobRegistry) -> (tauri::App<MockRuntime>, Desktop) {
        WAITING.lock().unwrap().clear();
        REPLIES.lock().unwrap().clear();
        let app = mock_builder()
            .plugin(tauri_plugin_dialog::init())
            .build(mock_context(noop_assets()))
            .unwrap();
        let session = crate::desktop(
            Box::leak(Box::new(std::sync::OnceLock::new())),
            crate::Capabilities::installed(),
            Ok(jobs),
            crate::Bindings::new(),
        )
        .unwrap();
        app.manage(session.clone());
        app.manage(Closing::default());
        #[cfg(feature = "native-smoke")]
        app.manage(crate::native_smoke::SmokeState::default());
        (app, session)
    }

    fn questions() -> usize {
        WAITING.lock().unwrap().len()
    }

    fn reply(discard: bool) {
        let answer = WAITING.lock().unwrap().remove(0);
        answer(discard);
    }

    fn model() -> (tauri::App<MockRuntime>, Desktop, crate::SolveJobRegistry) {
        use crate::memory_pool::{MemoryPool, test_host::ScriptedHost};
        use std::sync::Arc;
        let jobs = crate::SolveJobRegistry::with_hooks(
            MemoryPool::new(ScriptedHost::normal()),
            Arc::new(swbpipe_solve_process::CurrentExeLauncher),
            // Why: A real job must stay queued until the test answers the question.
            Arc::new(|_| Ok(())),
        );
        let (app, session) = with_jobs(jobs.clone());
        let changes: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/native-session.json")).unwrap();
        let edit = serde_json::json!({"id":"edit","request":"R","expected":{"model":1},
            "arguments":{"changes":changes}});
        session.window("apply_changes", &edit.to_string()).unwrap();
        (app, session, jobs)
    }

    fn start(session: &Desktop) -> serde_json::Value {
        let solve = serde_json::json!({"id":"solve","request":"R","expected":{"model":2},
            "arguments":{"mode":"sparse_interactive"}});
        session.window("solve", &solve.to_string()).unwrap()
    }

    #[test]
    fn a_duplicate_cannot_add_a_running_solve_to_displayed_consent() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let (app, session, jobs) = model();
        let kind = CloseKind::Window;
        tauri::WebviewWindowBuilder::new(
            &app,
            crate::command_webview::COMMAND_WEBVIEW,
            tauri::WebviewUrl::default(),
        )
        .build()
        .unwrap();
        assert!(!may_close(app.handle(), kind, hold));
        let job = start(&session);
        assert!(jobs.unfinished().contains(job["job_id"].as_str().unwrap()));
        assert!(!may_close(app.handle(), kind, hold));
        assert_eq!(questions(), 1);
        reply(true);
        assert!(
            !session.closed(),
            "Discard silently lost a solve absent from the displayed question"
        );
        assert_eq!(questions(), 1);
        reply(false);
    }

    fn request(app: &tauri::App<MockRuntime>, kind: CloseKind) -> bool {
        fn record(quit: bool) {
            REPLIES.lock().unwrap().push(quit);
        }
        if kind == CloseKind::Quit {
            begin(app.handle(), kind, hold, Some(record))
        } else {
            may_close(app.handle(), kind, hold)
        }
    }

    fn shown(app: &tauri::App<MockRuntime>, kind: CloseKind, _text: &str) {
        assert_eq!(questions(), 1);
        assert_eq!(
            app.state::<Closing>().0.lock().unwrap().as_ref().unwrap().kind,
            kind
        );
        #[cfg(feature = "native-smoke")]
        assert_eq!(
            app.state::<crate::native_smoke::SmokeState>()
                .asked
                .lock()
                .unwrap()
                .take()
                .as_deref(),
            Some(_text)
        );
    }

    #[test]
    fn discard_covers_only_the_shown_jobs_even_if_the_count_is_unchanged() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        use CloseKind::{Quit, Window};
        for (first, second) in [(Window, Quit), (Quit, Window), (Quit, Quit), (Window, Window)] {
            for change in ["new", "added", "replaced"] {
                let (app, session, jobs) = model();
                tauri::WebviewWindowBuilder::new(
                    &app,
                    crate::command_webview::COMMAND_WEBVIEW,
                    tauri::WebviewUrl::default(),
                )
                .build()
                .unwrap();
                let initial = if change == "new" {
                    None
                } else {
                    assert!(session.saved(&crate::Work::Model, session.unsaved()[&crate::Work::Model]));
                    Some(start(&session))
                };
                assert!(!request(&app, first));
                let act = if first == Quit {
                    "Quitting"
                } else {
                    "Closing the window"
                };
                let loss = if initial.is_some() {
                    "a solve that is still running"
                } else {
                    "unsaved model changes"
                };
                shown(&app, first, &format!("{act} will discard {loss}."));
                if change == "replaced" {
                    let old = initial.unwrap();
                    jobs.cancel(
                        old["job_id"].as_str().unwrap(),
                        old["backend_cancellation_token"].as_str().unwrap(),
                    )
                    .unwrap();
                    assert!(jobs.unfinished().is_empty());
                }
                let next = start(&session);
                let running = jobs.unfinished();
                assert!(running.contains(next["job_id"].as_str().unwrap()));
                assert_eq!(running.len(), if change == "added" { 2 } else { 1 });
                assert!(!request(&app, second));
                assert_eq!(questions(), 1);
                reply(true);
                assert!(!session.closed());
                assert!(REPLIES.lock().unwrap().is_empty());
                let quit = first == Quit || second == Quit;
                let effective = if quit { Quit } else { Window };
                let act = if quit { "Quitting" } else { "Closing the window" };
                let loss = match change {
                    "new" => "unsaved model changes and a solve that is still running",
                    "added" => "solves that are still running",
                    _ => "a solve that is still running",
                };
                shown(&app, effective, &format!("{act} will discard {loss}."));
                reply(false);
                assert_eq!(jobs.unfinished(), running);
                assert!(!session.closed());
                assert_eq!(questions(), 0);
                assert_eq!(*REPLIES.lock().unwrap(), if quit { vec![false] } else { vec![] });
                assert!(!request(&app, effective));
                shown(&app, effective, &format!("{act} will discard {loss}."));
                reply(true);
                assert!(session.closed());
                assert_eq!(questions(), 0);
                assert_eq!(
                    *REPLIES.lock().unwrap(),
                    if quit { vec![false, true] } else { vec![] }
                );
            }
        }
    }

    #[test]
    fn a_duplicate_before_the_job_starts_cannot_authorize_it_either() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let (app, session, jobs) = model();
        assert!(!request(&app, CloseKind::Quit));
        assert!(!request(&app, CloseKind::Window));
        let job = start(&session);
        reply(true);
        shown(
            &app,
            CloseKind::Quit,
            "Quitting will discard unsaved model changes and a solve that is still running.",
        );
        reply(false);
        assert!(jobs.unfinished().contains(job["job_id"].as_str().unwrap()));
        assert_eq!(*REPLIES.lock().unwrap(), [false]);
        assert!(!session.closed());
    }

    #[test]
    fn a_quit_during_a_deferred_discard_still_needs_its_own_consent() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let (app, session) = application();
        session.acknowledged(crate::Work::Pack).unwrap();
        assert!(!request(&app, CloseKind::Window));
        session.while_writing(|| {
            reply(true);
            assert!(!request(&app, CloseKind::Quit));
            assert!(!request(&app, CloseKind::Quit));
            assert_eq!(questions(), 0);
            assert!(!session.closed());
        });
        wait_for_decision();
        shown(
            &app,
            CloseKind::Quit,
            "Quitting will discard unsaved rule pack changes.",
        );
        reply(false);
        assert_eq!(*REPLIES.lock().unwrap(), [false]);
        assert!(!session.closed());
    }

    #[test]
    fn the_answer_cannot_use_an_attempt_that_was_never_displayed() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let (app, session) = application();
        session.acknowledged(crate::Work::Pack).unwrap();
        assert!(!request(&app, CloseKind::Quit));
        let later = session.request_close(CloseKind::Quit);
        assert!(matches!(later, crate::CloseDecision::Ask { attempt: 2, .. }));
        reply(true);
        assert!(!session.closed());
        assert!(REPLIES.lock().unwrap().is_empty());
        shown(
            &app,
            CloseKind::Quit,
            "Quitting will discard unsaved rule pack changes.",
        );
        reply(true);
        assert!(session.closed());
        assert_eq!(*REPLIES.lock().unwrap(), [true]);
    }

    #[test]
    fn upgrading_a_window_close_requires_consent_to_quit_even_with_the_same_loss() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let (app, session) = application();
        session.acknowledged(crate::Work::Pack).unwrap();
        assert!(!request(&app, CloseKind::Window));
        assert!(!request(&app, CloseKind::Quit));
        reply(true);
        shown(
            &app,
            CloseKind::Quit,
            "Quitting will discard unsaved rule pack changes.",
        );
        assert!(!session.closed());
        reply(false);
        assert_eq!(*REPLIES.lock().unwrap(), [false]);
    }

    #[test]
    fn every_close_holds_unsaved_work_and_asks_again_after_keep_working() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        for kind in [CloseKind::Window, CloseKind::Quit] {
            let (app, session) = application();
            let version = session.acknowledged(crate::Work::Pack).unwrap();
            for _ in 0..2 {
                assert!(!may_close(app.handle(), kind, hold));
                assert_eq!(questions(), 1);
                // Why: A second request while the question is open must not raise another one.
                assert!(!may_close(app.handle(), CloseKind::Quit, hold));
                assert_eq!(questions(), 1);
                reply(false);
                assert!(!session.closed());
                assert_eq!(session.unsaved()[&crate::Work::Pack], version);
            }
            assert!(session.saved(&crate::Work::Pack, version));
            assert!(may_close(app.handle(), kind, hold));
            assert!(session.closed());
            assert_eq!(questions(), 0);
        }
    }

    #[test]
    fn consent_to_an_outdated_question_asks_again_with_the_present_loss() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let (app, session) = application();
        session.acknowledged(crate::Work::Pack).unwrap();
        assert!(!request(&app, CloseKind::Quit));
        session.acknowledged(crate::Work::Model).unwrap();
        reply(true);
        assert!(!session.closed(), "the edit was discarded without being named");
        assert_eq!(questions(), 1);
        shown(
            &app,
            CloseKind::Quit,
            "Quitting will discard unsaved model changes and unsaved rule pack changes.",
        );
        reply(true);
        assert_eq!(*REPLIES.lock().unwrap(), [true]);
        assert!(session.closed());
    }

    fn wait_for_decision() {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while REPLIES.lock().unwrap().is_empty() && questions() == 0 {
            assert!(std::time::Instant::now() < end, "the quit was forgotten");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn a_quit_waits_for_a_save_being_written_before_it_asks_or_leaves() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        for dirty in [true, false] {
            let (app, session) = application();
            if dirty {
                session.acknowledged(crate::Work::Pack).unwrap();
            }
            let (written, finish) = std::sync::mpsc::channel::<()>();
            let (started, begun) = std::sync::mpsc::channel();
            let writer = session.clone();
            let save = std::thread::spawn(move || {
                writer.while_writing(|| {
                    started.send(()).unwrap();
                    finish.recv().unwrap();
                });
            });
            begun.recv().unwrap();
            assert!(!request(&app, CloseKind::Window));
            assert!(!request(&app, CloseKind::Quit));
            assert!(!request(&app, CloseKind::Window));
            assert!(!session.closed() && questions() == 0);
            written.send(()).unwrap();
            save.join().unwrap();
            wait_for_decision();
            assert_eq!((session.closed(), questions()), (!dirty, usize::from(dirty)));
            if dirty {
                shown(
                    &app,
                    CloseKind::Quit,
                    "Quitting will discard unsaved rule pack changes.",
                );
                reply(false);
                assert!(!session.closed());
            }
            assert_eq!(*REPLIES.lock().unwrap(), [!dirty]);
        }
    }

    #[test]
    fn quit_holds_an_unsaved_recording_until_it_is_saved_or_discarded() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        for save in [true, false] {
            let (app, session) = application();
            let solve = crate::Work::Solve("recorded".into());
            let version = session.acknowledged(solve.clone()).unwrap();
            assert!(!request(&app, CloseKind::Quit));
            shown(&app, CloseKind::Quit, "Quitting will discard a recorded solve that is not saved.");
            reply(false);
            assert_eq!(*REPLIES.lock().unwrap(), [false]);
            assert!(!session.closed());
            assert_eq!(session.unsaved()[&solve], version);
            if save {
                assert!(session.saved(&solve, version));
                assert!(request(&app, CloseKind::Quit));
                assert_eq!(questions(), 0);
                assert_eq!(*REPLIES.lock().unwrap(), [false]);
            } else {
                assert!(!request(&app, CloseKind::Quit));
                reply(true);
                assert_eq!(*REPLIES.lock().unwrap(), [false, true]);
            }
            assert!(session.closed());
        }
    }

    #[test]
    fn a_session_that_cannot_answer_is_asked_about_and_never_closed_by_itself() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let (app, session) = application();
        let broken = session.clone();
        let _ = std::thread::spawn(move || broken.fail_while_locked()).join();
        for _ in 0..2 {
            assert!(!request(&app, CloseKind::Quit));
            shown(&app, CloseKind::Quit, UNKNOWN);
            reply(false);
        }
        assert_eq!(*REPLIES.lock().unwrap(), [false, false]);
    }
}

#[test]
fn a_confirmed_close_falls_back_to_quit_when_the_native_window_is_unavailable() {
    use std::cell::Cell;
    let attempts = Cell::new(0);
    let quits = Cell::new(0);
    let quit = |status| {
        assert_eq!(status, 0);
        quits.set(quits.get() + 1);
    };
    let destroy = |count: &Cell<usize>| {
        count.set(count.get() + 1);
        if count.get() == 1 { Ok(()) } else { Err(()) }
    };
    finish(CloseKind::Window, Some(&attempts), destroy, quit);
    assert_eq!((attempts.get(), quits.get()), (1, 0));
    finish(CloseKind::Window, Some(&attempts), destroy, quit);
    assert_eq!((attempts.get(), quits.get()), (2, 1));
    finish(CloseKind::Window, None, destroy, quit);
    assert_eq!((attempts.get(), quits.get()), (2, 2));
    finish(CloseKind::Quit, Some(&attempts), destroy, quit);
    assert_eq!((attempts.get(), quits.get()), (2, 3));
}

#[test]
fn the_buttons_name_the_action() {
    assert_eq!(
        wording(CloseKind::Window),
        ("Close the window?", "Discard and close")
    );
    assert_eq!(wording(CloseKind::Quit), ("Quit SWBPIPE?", "Discard and quit"));
}
