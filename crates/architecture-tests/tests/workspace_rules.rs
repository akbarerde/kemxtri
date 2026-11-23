//! Runs the architecture rules against the real workspace.

use kemxtri_architecture_tests::{cross_module_dependencies, forbidden_imports, pure_source_files};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn pure_code_has_no_forbidden_imports() {
    let files = pure_source_files(&root());
    assert!(!files.is_empty(), "kernel sources must be found");
    let violations: Vec<_> = files
        .iter()
        .flat_map(|f| forbidden_imports(f, &std::fs::read_to_string(f).unwrap()))
        .collect();
    assert!(violations.is_empty(), "{violations:#?}");
}

#[test]
fn modules_do_not_depend_on_each_other() {
    let out = std::process::Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(cross_module_dependencies(&meta).is_empty());
}
