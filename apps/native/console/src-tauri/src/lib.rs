//! Kemxtri composition root: wires modules, storage and IPC together.

pub mod commands;
pub mod db;
pub mod error;
pub mod ipc;
pub mod state;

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
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
            let data_dir = app.path().data_dir()?.join("Kemxtri");
            let mut conn = open_database(&data_dir.join("kemxtri.db"))?;
            migrate(&mut conn, &all_migrations(), &SystemClock)?;
            app.manage(AppState {
                db: Mutex::new(conn),
                data_dir,
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Kemxtri Console");
}
