//! Typed IPC: the tauri-specta builder and the generated TypeScript bindings.

use std::path::Path;

use tauri::Runtime;
use tauri_specta::{Builder, collect_commands};

use crate::commands;

/// Where the bindings live, relative to this crate's manifest directory.
pub const BINDINGS_PATH: &str = "../src/lib/ipc/bindings.ts";

/// Registers every command exposed to the frontend, for the real runtime.
pub fn specta_builder() -> Builder<tauri::Wry> {
    specta_builder_for::<tauri::Wry>()
}

/// Registers every command exposed to the frontend, for any runtime (the
/// mock runtime in tests).
pub fn specta_builder_for<R: Runtime>() -> Builder<R> {
    Builder::<R>::new().commands(collect_commands![commands::system::app_info])
}

/// Writes the TypeScript bindings for [`specta_builder`] to `path`.
pub fn export_bindings(path: &Path) -> Result<(), specta_typescript::Error> {
    specta_builder().export(specta_typescript::Typescript::default(), path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn bindings_are_up_to_date() {
        let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join(BINDINGS_PATH);
        if std::env::var_os("UPDATE_BINDINGS").is_some() {
            export_bindings(&committed).unwrap();
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let fresh = tmp.path().join("bindings.ts");
        export_bindings(&fresh).unwrap();
        let norm = |p: &Path| std::fs::read_to_string(p).unwrap().replace("\r\n", "\n");
        assert_eq!(
            norm(&committed),
            norm(&fresh),
            "bindings.ts is stale: run `UPDATE_BINDINGS=1 cargo test -p kemxtri-console bindings_are_up_to_date`"
        );
    }

    #[test]
    fn app_info_round_trips_over_ipc() {
        use std::sync::Mutex;

        use kemxtri_kernel::clock::FixedClock;
        use tauri::Manager;

        use crate::db::{all_migrations, migrate, open_database};
        use crate::state::AppState;

        let tmp = tempfile::tempdir().unwrap();
        let mut conn = open_database(&tmp.path().join("kemxtri.db")).unwrap();
        migrate(&mut conn, &all_migrations(), &FixedClock(1)).unwrap();
        let app = tauri::test::mock_builder()
            .invoke_handler(specta_builder_for::<tauri::test::MockRuntime>().invoke_handler())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        app.manage(AppState {
            db: Mutex::new(conn),
            data_dir: tmp.path().to_path_buf(),
        });
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let response = tauri::test::get_ipc_response(
            &webview,
            tauri::webview::InvokeRequest {
                cmd: "app_info".into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: "http://tauri.localhost".parse().unwrap(),
                body: tauri::ipc::InvokeBody::default(),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.to_string(),
            },
        )
        .unwrap();
        let info: serde_json::Value = response.deserialize().unwrap();
        assert_eq!(info["version"], "0.0.1");
        assert_eq!(info["dataDir"], tmp.path().display().to_string());
        assert_eq!(
            info["schema"],
            serde_json::json!([{ "module": "system", "version": 1 }])
        );
    }
}
