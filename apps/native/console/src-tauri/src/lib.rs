//! KEMXTRI composition root: wires modules, storage and IPC together.

pub mod commands;
pub mod db;
pub mod error;
pub mod ipc;
pub mod state;
pub mod workflows;

use std::sync::Mutex;

use kemxtri_kernel::clock::SystemClock;
use tauri::Manager;

use crate::db::{all_migrations, migrate, open_database};
use crate::state::AppState;

/// Starts the desktop app.
pub fn run() {
    let builder = ipc::specta_builder();

    #[cfg(debug_assertions)]
    ipc::export_bindings(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(ipc::BINDINGS_PATH),
    )
    .expect("failed to export TypeScript bindings");

    tauri::Builder::default()
        // Must be the first plugin: a second launch hands over to the
        // running instance and exits before anything else starts.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
            let data_dir = app.path().data_dir()?.join("KEMXTRI");
            let mut conn = open_database(&data_dir.join("kemxtri.db"))?;
            migrate(&mut conn, &all_migrations(), &SystemClock)?;
            app.manage(AppState {
                db: Mutex::new(conn),
                assets_dir: data_dir.join("assets"),
                data_dir,
                generation: Default::default(),
            });
            // The window starts hidden; the launch screen shows it once it
            // has painted, so it never flashes blank. Should the page fail
            // to load, show the window anyway.
            if let Some(window) = app.get_webview_window("main") {
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    let _ = window.show();
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running KEMXTRI Console");
}
