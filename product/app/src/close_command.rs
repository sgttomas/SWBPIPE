//! A native confirmation guards a dirty close even when the page is unavailable.
use crate::{CloseDecision, CloseKind, Desktop};
use tauri::Manager;
use tauri_plugin_dialog::{
    DialogExt, MessageDialogBuilder, MessageDialogButtons, MessageDialogKind,
};

pub(crate) type Answer = Box<dyn FnOnce(bool) + Send>;
pub(crate) type Display<R> = fn(MessageDialogBuilder<R>, Answer);

fn warning(kind: CloseKind) -> (&'static str, &'static str) {
    let title = match kind {
        CloseKind::Window => "Close without saving?",
        CloseKind::Quit => "Quit without saving?",
    };
    (
        title,
        "Discarding will lose all unsaved work, including changes to rule packs.",
    )
}

pub(crate) fn request_close<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    kind: CloseKind,
    prevent: impl FnOnce(),
) {
    let show: Display<R> = MessageDialogBuilder::show;
    #[cfg(feature = "native-smoke")]
    let show = crate::native_smoke::close_display(show);
    decide(app, kind, prevent, show);
}

fn decide<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    kind: CloseKind,
    prevent: impl FnOnce(),
    show: impl FnOnce(MessageDialogBuilder<R>, Answer),
) {
    if let CloseDecision::Ask {
        request_id,
        attempt,
        kind: requested,
    } = app.state::<Desktop>().request_close(kind)
    {
        // Why: The dialog can answer synchronously, so hold the original request first.
        prevent();
        let (title, message) = warning(requested);
        let handle = app.clone();
        let dialog = app
            .dialog()
            .message(message)
            .title(title)
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "Discard".into(),
                "Keep working".into(),
            ));
        show(
            dialog,
            Box::new(move |discard| {
                if let Some(decision) = handle
                    .state::<Desktop>()
                    .resolve_close(request_id, attempt, discard)
                {
                    finish_close(&handle, decision);
                }
            }),
        );
    }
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
pub(crate) fn request_quit<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    finish_close(app, CloseKind::Quit);
}

#[test]
fn the_window_and_quit_handlers_hold_dirty_work_before_asking_and_let_clean_work_close() {
    use std::cell::Cell;
    use tauri::test::{mock_builder, mock_context, noop_assets};
    for kind in [CloseKind::Window, CloseKind::Quit] {
        let app = mock_builder()
            .plugin(tauri_plugin_dialog::init())
            .build(mock_context(noop_assets()))
            .unwrap();
        let session = crate::desktop(
            Box::leak(Box::new(std::sync::OnceLock::new())),
            crate::Capabilities::installed(),
            crate::SolveJobRegistry::native(),
            crate::Bindings::new(),
        )
        .unwrap();
        app.manage(session.clone());
        let version = session.acknowledged(crate::Work::Pack).unwrap();
        let held = Cell::new(false);
        let asked = Cell::new(false);
        decide(
            app.handle(),
            kind,
            || held.set(true),
            |_, answer| {
                assert!(held.get());
                asked.set(true);
                answer(false);
            },
        );
        assert!(held.get() && asked.get());
        assert_eq!(session.unsaved()[&crate::Work::Pack], version);
        assert!(session.saved(&crate::Work::Pack, version));
        decide(
            app.handle(),
            kind,
            || panic!("held clean close"),
            |_, _| panic!("asked on clean close"),
        );
        assert_eq!(session.request_close(kind), CloseDecision::Proceed);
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
fn the_native_prompt_names_the_action_and_covers_changes_outside_the_model() {
    for (kind, expected) in [
        (CloseKind::Window, "Close without saving?"),
        (CloseKind::Quit, "Quit without saving?"),
    ] {
        let (title, message) = warning(kind);
        assert_eq!(title, expected);
        assert!(message.contains("all unsaved work"));
        assert!(message.contains("rule packs"));
    }
}
