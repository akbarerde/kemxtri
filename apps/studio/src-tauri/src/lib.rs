//! KEMXTRI Studio composition root: wires the Studio modules, their SQLite
//! store and IPC together. Studio is fully local: no sign-in, no server.

pub mod commands;
pub mod db;
pub mod error;
pub mod ipc;
pub mod startup;
pub mod state;
pub mod workflows;

use std::sync::Mutex;

use kemxtri_artwork::Artworks;
use kemxtri_kernel::clock::SystemClock;
use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::db::{all_migrations, migrate, open_database};
use crate::state::AppState;

/// Starts the desktop app.
pub fn run() {
    let Some((data_dir, replaced)) = startup::data_dir() else {
        startup::fail("Windows didn't report the AppData folder.");
    };
    let context = tauri::generate_context!();
    // Another KEMXTRI Studio uses this data: hand over to it without
    // touching the data (no log rotation, no migration). A lock failure
    // fails closed with a dialog instead of racing the holder.
    match startup::claim_instance(&data_dir) {
        startup::Claim::Held => {}
        startup::Claim::HeldByOther => {
            hand_over(context);
            return;
        }
        startup::Claim::Failed(reason) => {
            startup::init_log(&data_dir);
            startup::fail(&format!(
                "Couldn't lock the data folder ({reason}). Another app may be using it, or the folder isn't writable."
            ));
        }
    }
    startup::init_log(&data_dir);
    if replaced {
        startup::log(&format!(
            "Warning: KEMXTRI_DATA_DIR is set; using {}",
            data_dir.display()
        ));
    }
    startup::install_panic_log();
    // Before Tauri starts: its event loop would close the error dialog.
    let conn = open_and_migrate(&data_dir.join("kemxtri.db"))
        .unwrap_or_else(|error| startup::fail(&error.to_string()));
    // Nothing imports artwork yet, so no file being added can be taken
    // for an unused one.
    let assets_dir = data_dir.join("assets");
    match Artworks::new(&conn, &SystemClock, &assets_dir).remove_unused_files() {
        Ok(0) => {}
        Ok(n) => startup::log(&format!("Removed {n} unused artwork files")),
        Err(error) => startup::log(&format!("Couldn't remove unused artwork files: {error}")),
    }
    match workflows::cascade::remove_orphan_runs(&conn) {
        Ok(0) => {}
        Ok(n) => startup::log(&format!(
            "Removed the export runs of {n} deleted wristbands"
        )),
        Err(error) => startup::log(&format!("Couldn't remove orphaned export runs: {error}")),
    }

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
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
            startup::log(&format!(
                "Started {}; data in {}",
                app.package_info().version,
                data_dir.display()
            ));
            app.manage(AppState {
                db: Mutex::new(conn),
                assets_dir,
                data_dir,
                generation: Default::default(),
                pending_files: Default::default(),
            });
            let publications = app.handle().clone();
            std::thread::spawn(move || {
                workflows::generate::recover_publications(&publications.state::<AppState>())
            });
            let handle = app.handle().clone();
            std::thread::spawn(move || workflows::backup::daily(&handle.state::<AppState>()));
            // The window starts hidden; the launch screen shows it once it
            // has painted, so it never flashes blank. Should the page fail
            // to load, show the window anyway.
            if let Some(window) = app.get_webview_window("main") {
                fit_and_center(&window);
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    let _ = window.show();
                });
            }
            Ok(())
        })
        .run(context)
        .unwrap_or_else(|error| startup::fail(&error.to_string()));
}

/// Opens the window at its configured size (1440 × 900) when that fits the
/// screen's work area, else at 90% of it (never below the minimum size),
/// centered in the work area, so the taskbar never covers it.
fn fit_and_center(window: &WebviewWindow) {
    let (Ok(Some(monitor)), Ok(size)) = (window.current_monitor(), window.outer_size()) else {
        return;
    };
    let area = monitor.work_area();
    let width = size.width.min(area.size.width * 9 / 10);
    let height = size.height.min(area.size.height * 9 / 10);
    let _ = window.set_size(PhysicalSize::new(width, height));
    // The minimum size may have kept it bigger than asked.
    let size = window
        .outer_size()
        .unwrap_or(PhysicalSize::new(width, height));
    let x = area.position.x + (area.size.width.saturating_sub(size.width) / 2) as i32;
    let y = area.position.y + (area.size.height.saturating_sub(size.height) / 2) as i32;
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

/// Lets the single-instance plugin bring the running window forward, then
/// exits. Reaching `setup` means the plugin didn't find that window: the
/// other launch is still starting and opens its own. No window is created
/// here, so this launch holds the plugin's claim only for a moment.
fn hand_over(mut context: tauri::Context) {
    context.config_mut().app.windows.clear();
    let _ = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .setup(|_| std::process::exit(0))
        .run(context);
}

fn open_and_migrate(path: &std::path::Path) -> Result<rusqlite::Connection, db::DbError> {
    let mut conn = open_database(path)?;
    migrate(&mut conn, &all_migrations(), &SystemClock)?;
    Ok(conn)
}
