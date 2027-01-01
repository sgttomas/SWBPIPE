//! Only the main webview in the main window reaches the session.
use tauri::ipc::Invoke;
use tauri::Runtime;

/// The label of the one webview, and of its window, that may call an
/// application command: the main window's (`tauri.conf.json` gives it no
/// label, so it takes Tauri's default).
pub(crate) const COMMAND_WEBVIEW: &str = "main";

/// What a command invoked from any other webview is rejected with.
pub(crate) const COMMAND_WEBVIEW_REFUSED: &str = "COMMAND-WEBVIEW-REFUSED";

/// Whether a call from the webview `webview_label`, hosted by the window
/// `window_label`, may reach an application command.
pub(crate) fn from_main(webview_label: &str, window_label: &str) -> bool {
    webview_label == COMMAND_WEBVIEW && window_label == COMMAND_WEBVIEW
}

/// An invoke as the gate sees it: where it came from, and how it is refused.
pub(crate) trait Caller {
    /// Whether the call comes from the main webview ([`from_main`]).
    fn from_main(&self) -> bool;
    /// Rejects the call with [`COMMAND_WEBVIEW_REFUSED`].
    fn refuse(self);
}

impl<R: Runtime> Caller for Invoke<R> {
    fn from_main(&self) -> bool {
        let webview = self.message.webview_ref();
        let window = webview.window_ref();
        from_main(webview.label(), window.label())
    }

    fn refuse(self) {
        self.resolver.reject(COMMAND_WEBVIEW_REFUSED);
    }
}

/// `handler`, entered only for a call from the main webview; any other call
/// is refused and reported handled, so Tauri adds no message of its own.
pub(crate) fn only_from_main<I: Caller>(handler: impl Fn(I) -> bool + Send + Sync + 'static) -> impl Fn(I) -> bool + Send + Sync + 'static {
    move |invoke: I| {
        if invoke.from_main() {
            handler(invoke)
        } else {
            invoke.refuse();
            true
        }
    }
}

/// The app's invoke handler, gated: what `Builder::invoke_handler` is given.
pub(crate) fn main_webview_only<R: Runtime>(handler: impl Fn(Invoke<R>) -> bool + Send + Sync + 'static) -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    only_from_main(handler)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Record {
        ran: Vec<String>,
        refused: Vec<&'static str>,
    }

    /// An invoke of `command` from the webview `webview` in the window `window`.
    struct FakeInvoke {
        webview: &'static str,
        window: &'static str,
        command: String,
        record: Arc<Mutex<Record>>,
    }

    impl Caller for FakeInvoke {
        fn from_main(&self) -> bool {
            from_main(self.webview, self.window)
        }

        fn refuse(self) {
            self.record.lock().unwrap().refused.push(COMMAND_WEBVIEW_REFUSED);
        }
    }

    fn handler_commands() -> (Vec<String>, Vec<String>) {
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let list=crate::Capabilities::discover(&root.join("../crates/operations/declarations"),
            &root.join("services"), &root.join("../crates/results/kinds")).unwrap();
        let own=list.descriptions(crate::Layer::Window).into_keys().collect();
        (own,Vec::new())
    }
    /// The handler as `generate_handler!` writes it, a command's body standing
    /// for its observable effect: a known command runs and is handled, an
    /// unknown one is not handled.
    fn fake_handler(known: Vec<String>) -> impl Fn(FakeInvoke) -> bool + Send + Sync + 'static {
        move |invoke: FakeInvoke| {
            if known.contains(&invoke.command) {
                invoke.record.lock().unwrap().ran.push(invoke.command.clone());
                true
            } else {
                false
            }
        }
    }

    fn call(gated: &impl Fn(FakeInvoke) -> bool, webview: &'static str, window: &'static str, command: &str) -> (bool, Record) {
        let record = Arc::new(Mutex::new(Record::default()));
        let handled = gated(FakeInvoke { webview, window, command: command.to_string(), record: Arc::clone(&record) });
        let record = std::mem::take(&mut *record.lock().unwrap());
        (handled, record)
    }

    fn chosen()->Vec<String>{
        handler_commands().0
    }
    #[test]
    fn only_the_main_label_in_the_main_window_is_from_main() {
        assert!(from_main("main", "main"));
        for (webview, window) in [
            ("report-view-1", "report-view-1"),
            ("report-print-1", "report-print-1"),
            ("main", "report-view-1"),
            ("report-view-1", "main"),
            ("Main", "Main"),
            ("main ", "main "),
            ("", ""),
        ] {
            assert!(!from_main(webview, window), "{webview:?} in {window:?}");
        }
    }

    #[test]
    fn a_report_view_or_print_webview_is_refused_before_any_command_runs() {
        let commands = chosen();
        let gated = only_from_main(fake_handler(commands.clone()));
        for label in ["report-view-1", "report-print-1"] {
            for command in &commands {
                let (handled, record) = call(&gated, label, label, command);
                assert!(handled, "{label} {command}: reported handled, so Tauri adds no message naming the command");
                assert!(record.ran.is_empty(), "{label} {command}: no command body ran");
                assert_eq!(record.refused, [COMMAND_WEBVIEW_REFUSED], "{label} {command}: refused once");
            }
            let (handled, record) = call(&gated, label, label, "no_such_command");
            assert!(handled && record.ran.is_empty() && record.refused == [COMMAND_WEBVIEW_REFUSED], "{label}: an unknown command is refused alike");
        }
    }

    #[test]
    fn the_main_webview_reaches_every_command() {
        let (own, extras) = handler_commands();
        let commands: Vec<String> = own.into_iter().chain(extras).collect();
        let gated = only_from_main(fake_handler(commands.clone()));
        for command in &commands {
            let (handled, record) = call(&gated, "main", "main", command);
            assert!(handled, "{command}");
            assert_eq!(record.ran, [command.clone()], "{command}: its body ran");
            assert!(record.refused.is_empty(), "{command}: not refused");
        }
        let (handled, record) = call(&gated, "main", "main", "no_such_command");
        assert!(!handled && record.ran.is_empty() && record.refused.is_empty(), "an unknown command from main is left to Tauri, as before");
    }

    /// The refusal is one fixed code: nothing of the call is put into it.
    #[test]
    fn the_refusal_is_a_fixed_code() {
        assert_eq!(COMMAND_WEBVIEW_REFUSED, "COMMAND-WEBVIEW-REFUSED");
    }
}

pub(crate) fn dispatch<R: Runtime>(invoke: Invoke<R>) -> bool {
    dispatch_with(invoke, tauri_plugin_dialog::FileDialogBuilder::blocking_save_file)
}

type Show<R> = fn(tauri_plugin_dialog::FileDialogBuilder<R>) -> Option<tauri_plugin_dialog::FilePath>;

pub(crate) fn dispatch_with<R: Runtime>(invoke: Invoke<R>, show: Show<R>) -> bool {
    route(invoke, show, source)
}

type Open<R> = fn(&tauri::AppHandle<R>, crate::services::SourceDialog, crate::close_guard::Loss) -> crate::services::Choice;

pub(crate) fn route<R: Runtime>(invoke: Invoke<R>, show: Show<R>, open: Open<R>) -> bool {
    use tauri::Manager;
    let view = invoke.message.webview_ref();
    let desktop = view.state::<crate::Desktop>();
    if desktop.blocking_command(invoke.message.command()) {
        tauri::async_runtime::spawn_blocking(move || respond(invoke, show, open));
    } else {
        respond(invoke, show, open);
    }
    true
}

fn respond<R: Runtime>(invoke: Invoke<R>, show: Show<R>, open: Open<R>) {
    use tauri::Manager;
    let view = invoke.message.webview_ref();
    let desktop = view.state::<crate::Desktop>();
    let input = match invoke.message.payload() {
        tauri::ipc::InvokeBody::Raw(raw) => std::str::from_utf8(raw).map_err(|e| e.to_string()),
        _ => Err("Submit the original UTF-8 request bytes".to_string()),
    };
    // Why: A personal inspection can return a large snapshot or diagnostic. Keep both charged through delivery.
    let mut inspection = None;
    let reply = input.and_then(|raw| {
        use crate::services::Prompt;
        desktop.window_with_reply(invoke.message.command(), raw, &|prompt| match prompt {
            Prompt::Save(dialog) => choose(view.app_handle(), dialog, show),
            Prompt::Open { dialog, loss } => open(view.app_handle(), dialog, loss),
        }, &mut inspection)
    });
    match reply {
        Ok(reply) if !reply.reserved() => invoke.resolver.resolve(reply.into_value()),
        Ok(reply) => match reply.into_text(|_| 0) {
            Ok((text, _held)) => invoke.resolver.resolve(tauri::ipc::Response::new(text)),
            Err(reason) => invoke.resolver.reject(reason),
        },
        Err(reason) => invoke.resolver.reject(reason),
    }
    drop(inspection);
}

pub(crate) fn choose<R: Runtime>(
    app: &tauri::AppHandle<R>,
    dialog: crate::services::Dialog,
    show: Show<R>,
) -> crate::services::Choice {
    use tauri_plugin_dialog::DialogExt;
    #[cfg(feature = "native-smoke")]
    if let Some(answer) = crate::native_smoke::take_chosen_path(app, dialog.title) {
        return crate::native_smoke::scripted_choice(app, answer, None);
    }
    let builder = app.dialog().file().set_title(dialog.title)
        .add_filter(dialog.filter, &[dialog.extension]).set_file_name(dialog.file);
    show(builder).map(|file| file.into_path().map_err(|error| error.to_string())).transpose()
}

pub(crate) fn source<R: Runtime>(
    app: &tauri::AppHandle<R>,
    dialog: crate::services::SourceDialog,
    loss: crate::close_guard::Loss,
) -> crate::services::Choice {
    pick_source(
        app,
        dialog,
        loss,
        tauri_plugin_dialog::FileDialogBuilder::blocking_pick_file,
        tauri_plugin_dialog::MessageDialogBuilder::blocking_show,
    )
}

fn pick_source<R: Runtime>(
    app: &tauri::AppHandle<R>,
    dialog: crate::services::SourceDialog,
    loss: crate::close_guard::Loss,
    pick: Show<R>,
    confirm: fn(tauri_plugin_dialog::MessageDialogBuilder<R>) -> bool,
) -> crate::services::Choice {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    let question = loss.sentence(dialog.act);
    #[cfg(feature = "native-smoke")]
    if let Some(answer) = crate::native_smoke::take_chosen_path(app, dialog.title) {
        return crate::native_smoke::scripted_choice(app, answer, question);
    }
    if let Some(question) = question
        && !confirm(
            app.dialog()
                .message(question)
                .title(dialog.warning)
                .kind(MessageDialogKind::Warning)
                .buttons(MessageDialogButtons::OkCancelCustom(
                    "Discard and open".into(),
                    "Keep working".into(),
                )),
        )
    {
        return Ok(None);
    }
    let builder = app.dialog().file().set_title(dialog.title)
        .add_filter(dialog.filter, &[dialog.extension]);
    pick(builder).map(|file| file.into_path().map_err(|error| error.to_string())).transpose()
}

#[test]
fn a_dirty_replacement_requires_consent_before_choosing_a_local_source() {
    use tauri::test::{mock_builder, mock_context, noop_assets};
    use tauri_plugin_dialog::FilePath;
    let dialog = crate::services::SourceDialog {
        title: "Inspect sample",
        filter: "Input",
        extension: "json",
        warning: "Discard edits?",
        act: "Inspecting a sample",
        unavailable: "Use the window",
    };
    let app = mock_builder()
        .plugin(tauri_plugin_dialog::init())
        .build(mock_context(noop_assets()))
        .unwrap();
    let pick = |builder: tauri_plugin_dialog::FileDialogBuilder<tauri::test::MockRuntime>| {
        let settings = format!("{builder:?}");
        assert!(settings.contains("Inspect sample") && settings.contains("file_name: None"));
        assert!(settings.contains("json"));
        Some(FilePath::Path("/chosen sample.json".into()))
    };
    let never = |_| panic!("unexpected prompt");
    let lost = crate::close_guard::Loss::of(&Default::default(), 1);
    let nothing = crate::close_guard::Loss::default();
    assert_eq!(pick_source(app.handle(), dialog, lost, |_| panic!("unconfirmed"), |_| false).unwrap(), None);
    let path = Some("/chosen sample.json".into());
    assert_eq!(pick_source(app.handle(), dialog, lost, pick, |_| true).unwrap(), path);
    assert_eq!(pick_source(app.handle(), dialog, nothing, pick, never).unwrap(), path);
    assert!(pick_source(app.handle(), dialog, nothing, |_| Some(FilePath::Url(
        "https://invalid.invalid/sample.json".parse().unwrap()
    )), never).is_err());
}
