//! Typed IPC: the tauri-specta builder and the generated TypeScript bindings.

use std::path::Path;

use tauri_specta::{Builder, collect_commands};

use crate::commands;

/// Where the bindings live, relative to this crate's manifest directory.
pub const BINDINGS_PATH: &str = "../src/lib/ipc/bindings.ts";

/// Registers every command exposed to the frontend.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new().commands(collect_commands![commands::system::app_info])
}

/// Writes the TypeScript bindings for [`specta_builder`] to `path`.
pub fn export_bindings(path: &Path) -> Result<(), specta_typescript::Error> {
    specta_builder().export(specta_typescript::Typescript::default(), path)
}
