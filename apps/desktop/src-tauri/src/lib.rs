//! Kemxtri composition root: wires modules, storage and IPC together.

pub mod db;
pub mod state;

use std::sync::Mutex;

use kemxtri_kernel::clock::SystemClock;
use tauri::Manager;

use crate::db::{all_migrations, migrate, open_database};
use crate::state::AppState;

/// Starts the desktop app.
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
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
        .expect("error while running the Kemxtri app");
}
