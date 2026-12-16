/// SWBPIPE › Quit SWBPIPE (⌘Q); handled natively, never sent to the webview
/// as a menu command.
const QUIT_MENU_ID: &str = "app.quit";

/// A window close or quit from the user, through the unsaved-changes guard.
fn request_close<R: tauri::Runtime>(app: &tauri::AppHandle<R>, kind: close_guard::CloseKind) -> bool {
    let guard = app.state::<close_guard::CloseGuard>();
    match guard.request(kind) {
        close_guard::CloseDecision::Proceed => true,
        close_guard::CloseDecision::Ask { request_id, attempt, kind } => {
            let asked = app
                .get_webview_window("main")
                .map(|webview| webview.eval(&close_guard::close_request_dispatch_script(request_id, attempt, kind)))
                .is_some_and(|result| result.is_ok());
            if !asked {
                // No webview to ask: nothing can show the prompt, so go ahead.
                eprintln!("close request {request_id}: main webview unavailable; proceeding");
                if let Some(kind) = guard.abandon_to_proceed(request_id) {
                    finish_close(app, kind);
                }
                return false;
            }
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(close_guard::ACK_TIMEOUT);
                if let Some(kind) = app.state::<close_guard::CloseGuard>().acknowledgement_deadline(request_id, attempt) {
                    eprintln!("close request {request_id}: the webview did not acknowledge it; proceeding");
                    finish_close(&app, kind);
                }
            });
            false
        }
    }
}

/// Closes or quits once the guard approved the request. First the rendered
/// report is retired and then every report view window is asked to close (the
/// two in turn, neither lock held across the other), so that nothing of the
/// render stays current or shown while the application ends.
fn finish_close<R: tauri::Runtime>(app: &tauri::AppHandle<R>, kind: close_guard::CloseKind) {
    rendered_report_routes::retire_for_shutdown();
    report_view::shutdown();
    match (kind, app.get_webview_window("main")) {
        (close_guard::CloseKind::Window, Some(window)) => {
            if let Err(error) = window.destroy() {
                eprintln!("window close failed: {error}");
                app.exit(0);
            }
        }
        _ => app.exit(0),
    }
}

/// SWBPIPE › Quit SWBPIPE (⌘Q) as the menu click delivers it, and the
/// scripted-run build's `native_smoke_request_close` the same way: through the
/// unsaved-changes guard, exiting here only when the guard has already
/// approved.
fn request_quit<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if request_close(app, close_guard::CloseKind::Quit) {
        app.exit(0);
    }
}

/// The webview received an attempt of a close request (`close_guard.rs`).
/// True when the host accepted it; only then may the webview ask the user.
#[tauri::command]
fn acknowledge_close_request(app: AppHandle, request_id: u64, attempt: u64) -> bool {
    app.state::<close_guard::CloseGuard>().acknowledge(request_id, attempt)
}

/// The user's decision on a close request: `proceed` closes or quits.
#[tauri::command]
fn resolve_close_request(app: AppHandle, request_id: u64, proceed: bool) {
    if let Some(kind) = app.state::<close_guard::CloseGuard>().resolve(request_id, proceed) {
        finish_close(&app, kind);
    }
}
