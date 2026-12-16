//! The desktop shell. `unsafe` code is denied here and in every module but
//! the fourteen that carry `#[allow(unsafe_code)]` on their `mod` line, a list the
//! user-release reach scan pins (DEL-08-01 Design `report-user-release.md`
//! §2.8, "Symbol-level FFI"; code review r9 at #1682).
#![deny(unsafe_code)]


mod close_guard;
mod command_ingress;
mod command_webview;

#[allow(unsafe_code)]
mod host_memory;
#[allow(unsafe_code)]
mod ingress;

mod memory_pool;

#[cfg(feature = "native-smoke")]
mod native_smoke;

#[path = "native_replay_tests.rs"]
mod native_replay_tests;
#[cfg(test)]
#[path = "native_ledger_tests.rs"]
mod native_ledger_tests;

#[allow(unsafe_code)]
mod solve_jobs;
#[allow(unsafe_code)]
mod solve_worker;

pub use solve_worker::{run_solve_worker, WORKER_FLAG as SOLVE_WORKER_FLAG};

pub fn run() {
    // Without an issue tag no handle can be issued: the app does not start, and says why.
    let registry = SolveJobRegistry::new(memory_pool::MemoryPool::new(Arc::new(host_memory::MacHostMemory)))
        .unwrap_or_else(|error| panic!("{error}"));
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol(rendered_report_print::SCHEME, rendered_report_print::serve)
        .register_asynchronous_uri_scheme_protocol(report_view::SCHEME, report_view::serve)
        .manage(registry.clone())
        .manage(native_result_download::SaveAdmission::default())
        .manage(Arc::new(native_csv_stream::CsvStreams::default()))
        .manage(close_guard::CloseGuard::default())
        .manage(mbf_worker::MbfRuns::default())
        .manage(mbf_import::MbfImports::default())
        .manage(saved_package_entries::SessionHeldEntries::default())
        .menu(|handle| build_app_menu(handle))
        .on_menu_event(|app, event| {
            if event.id().0 == QUIT_MENU_ID {
                request_quit(app);
                return;
            }
            restore_native_check_item_after_activation(app, &event.id().0);
            dispatch_native_menu_command(app, &event.id().0);
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" && !request_close(window.app_handle(), close_guard::CloseKind::Window) {
                    api.prevent_close();
                }
            }
        });
    #[cfg(target_os = "macos")]
    let builder = builder.manage(embedded_agent::live_host::Host::new(registry.clone()));
    #[cfg(not(feature = "native-smoke"))]
    let builder = builder.invoke_handler(command_webview::main_webview_only(app_invoke_handler!()));
    #[cfg(feature = "native-smoke")]
    let builder = native_smoke::install(builder).invoke_handler(command_webview::main_webview_only(app_invoke_handler!(
        native_smoke::native_smoke_choose,
        native_smoke::native_smoke_clear_choices,
        native_smoke::native_smoke_menu,
        native_smoke::native_smoke_request_close,
        native_smoke::native_smoke_menu_items,
        native_smoke::native_smoke_show_window,
        native_smoke::native_smoke_plan,
        native_smoke::native_smoke_profile_readers,
        native_smoke::native_smoke_log,
        native_smoke::native_smoke_external_save,
        native_smoke::native_smoke_verify_handoff_package,
        native_smoke::native_smoke_read_report_package,
        native_smoke::native_smoke_take_report_prints,
        native_smoke::native_smoke_close_report_print,
        native_smoke::native_smoke_take_report_views,
        native_smoke::native_smoke_close_report_views,
        native_smoke::native_smoke_checkpoint,
        native_smoke::native_smoke_finish,
    )));
    #[allow(unused_mut)]
    let mut context = tauri::generate_context!();
    #[cfg(feature = "native-smoke")]
    native_smoke::keep_hidden_page_running(&mut context);
    builder
        .build(context)
        .expect("error while building SWBPIPE")
        .run(|app, event| {
            // A report view window's destruction, and the main window's, from
            // the callback that exists from setup (report_view, "Closing").
            if let tauri::RunEvent::WindowEvent { label, event: tauri::WindowEvent::Destroyed, .. } = &event {
                report_view::window_destroyed(label);
            }
            // An exit request (an accepted quit, or the last window gone),
            // before the embedded host can hold the exit while it drains: the
            // render is retired, then every view window is asked to close.
            if let tauri::RunEvent::ExitRequested { .. } = &event {
                rendered_report_routes::retire_for_shutdown();
                report_view::shutdown();
            }
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                if !app.state::<embedded_agent::live_host::Host>().shutdown(app) {
                    api.prevent_exit();
                }
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}
