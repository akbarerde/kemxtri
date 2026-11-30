//! SQLite storage: opening the database and running per-module migrations.
//! The migration framework and the module list live in
//! `kemxtri-project-file`, shared with the server's import.

pub use kemxtri_project_file::db::*;
