//! Writes the TypeScript bindings without starting the app (a debug launch
//! would hand over to a running KEMXTRI Console): `pnpm bindings`.

use std::path::Path;

use kemxtri_console_lib::ipc::{BINDINGS_PATH, export_bindings};

fn main() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(BINDINGS_PATH);
    if let Err(error) = export_bindings(&path) {
        eprintln!("Couldn't write {}: {error}", path.display());
        std::process::exit(1);
    }
    println!("Wrote {}", path.display());
}
