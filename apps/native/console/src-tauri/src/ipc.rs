//! Typed IPC: the tauri-specta builder and the generated TypeScript bindings.

use std::path::Path;

use tauri_specta::{Builder, collect_commands};

use crate::commands;

/// Where the bindings live, relative to this crate's manifest directory.
pub const BINDINGS_PATH: &str = "../src/lib/ipc/bindings.ts";

/// Registers every command exposed to the frontend.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new().commands(collect_commands![
        commands::system::app_info,
        commands::projects::list_projects,
        commands::projects::recent_projects,
        commands::projects::get_project,
        commands::projects::create_project,
        commands::projects::update_project,
        commands::projects::delete_project,
        commands::projects::list_wristbands,
        commands::projects::get_wristband,
        commands::projects::add_wristband,
        commands::projects::update_wristband,
        commands::projects::delete_wristband,
        commands::projects::list_categories,
        commands::dashboard::dashboard_overview,
        commands::artwork::import_artwork,
        commands::artwork::get_artwork,
        commands::artwork::remove_artwork,
        commands::preview::wristband_preview,
        commands::dataset::get_dataset,
        commands::dataset::set_number_format,
        commands::dataset::generate_qr_codes,
        commands::dataset::read_code_table,
        commands::dataset::check_code_file,
        commands::dataset::check_typed_codes,
        commands::dataset::put_code_file,
        commands::dataset::put_typed_codes,
        commands::dataset::list_records,
        commands::dataset::export_codes_csv,
        commands::dataset::unlock_dataset,
    ])
}

/// Writes the TypeScript bindings for [`specta_builder`] to `path`.
pub fn export_bindings(path: &Path) -> Result<(), specta_typescript::Error> {
    specta_builder().export(specta_typescript::Typescript::default(), path)
}
