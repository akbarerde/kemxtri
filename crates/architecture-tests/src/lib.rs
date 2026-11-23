//! Checks for the architecture rules in the design spec:
//! kernel and domain code stay pure, and module crates never depend on each
//! other.

use std::path::{Path, PathBuf};

/// Path roots that kernel and domain code must never reference.
pub const FORBIDDEN_IN_PURE_CODE: &[&str] = &[
    "serde",
    "specta",
    "rusqlite",
    "tauri",
    "krilla",
    "hayro",
    "std::fs",
    "std::net",
    "std::process",
    "infrastructure",
];

/// One forbidden reference found in a source file.
#[derive(Debug, PartialEq)]
pub struct Violation {
    pub file: PathBuf,
    pub line: usize,
    pub pattern: &'static str,
}

/// Lists every line of `source` that references a forbidden path root.
pub fn forbidden_imports(file: &Path, source: &str) -> Vec<Violation> {
    let mut violations = Vec::new();
    for (index, raw) in source.lines().enumerate() {
        let code = raw.split("//").next().unwrap_or("");
        for &pattern in FORBIDDEN_IN_PURE_CODE {
            if references(code, pattern) {
                violations.push(Violation {
                    file: file.to_path_buf(),
                    line: index + 1,
                    pattern,
                });
            }
        }
    }
    violations
}

/// True when `code` uses `pattern` as a whole leading path segment.
fn references(code: &str, pattern: &str) -> bool {
    let trimmed = code.trim_start();
    let use_path = trimmed
        .strip_prefix("pub use ")
        .or_else(|| trimmed.strip_prefix("use "));
    if let Some(rest) = use_path.and_then(|path| path.strip_prefix(pattern))
        && rest.starts_with([':', ';', '{', ' '])
    {
        return true;
    }
    code.match_indices(pattern).any(|(start, _)| {
        let before = code[..start].chars().next_back();
        let after = &code[start + pattern.len()..];
        let starts_segment = before.is_none_or(|c| " (<&{:,!".contains(c));
        starts_segment && after.starts_with("::")
    })
}

/// Every `.rs` file that must stay pure: the kernel and each module's
/// `domain` layer.
pub fn pure_source_files(workspace_root: &Path) -> Vec<PathBuf> {
    let mut roots = vec![workspace_root.join("crates/kernel/src")];
    if let Ok(modules) = std::fs::read_dir(workspace_root.join("crates/modules")) {
        roots.extend(modules.flatten().map(|m| m.path().join("src/domain")));
    }
    let mut files = Vec::new();
    for root in roots {
        collect_rust_files(&root, &mut files);
    }
    files.sort();
    files
}

fn collect_rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// Pairs of (module package, module package it depends on), read from
/// `cargo metadata` output.
pub fn cross_module_dependencies(metadata: &serde_json::Value) -> Vec<(String, String)> {
    let packages = metadata["packages"].as_array().cloned().unwrap_or_default();
    let is_module = |package: &serde_json::Value| {
        package["manifest_path"]
            .as_str()
            .is_some_and(|p| p.replace('\\', "/").contains("/crates/modules/"))
    };
    let module_names: Vec<&str> = packages
        .iter()
        .filter(|p| is_module(p))
        .filter_map(|p| p["name"].as_str())
        .collect();
    let mut pairs = Vec::new();
    for package in packages.iter().filter(|p| is_module(p)) {
        let name = package["name"].as_str().unwrap_or_default();
        for dep in package["dependencies"].as_array().into_iter().flatten() {
            let dep_name = dep["name"].as_str().unwrap_or_default();
            if dep_name != name && module_names.contains(&dep_name) {
                pairs.push((name.to_owned(), dep_name.to_owned()));
            }
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_forbidden_use_statements() {
        let v = forbidden_imports(
            Path::new("a.rs"),
            "use serde::Serialize;\nuse std::fs::read;\nuse crate::units::Mm;\n",
        );
        assert_eq!(
            v.iter().map(|v| (v.line, v.pattern)).collect::<Vec<_>>(),
            vec![(1, "serde"), (2, "std::fs")]
        );
    }

    #[test]
    fn flags_fully_qualified_paths() {
        let v = forbidden_imports(
            Path::new("a.rs"),
            "fn f(p: &str) { let _ = rusqlite::Connection::open(p); }\n",
        );
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].pattern, "rusqlite");
    }

    #[test]
    fn ignores_comments_and_lookalike_names() {
        let src = "// serde:: is mentioned in a comment\nlet tauriness = 1;\nuse crate::infrastructure_free::X;\n";
        assert!(forbidden_imports(Path::new("a.rs"), src).is_empty());
    }

    #[test]
    fn flags_module_to_module_dependencies() {
        let meta = serde_json::json!({ "packages": [
            { "name": "kemxtri-projects", "manifest_path": r"D:\r\crates\modules\projects\Cargo.toml",
              "dependencies": [ { "name": "kemxtri-kernel" }, { "name": "kemxtri-dataset" } ] },
            { "name": "kemxtri-dataset", "manifest_path": "D:/r/crates/modules/dataset/Cargo.toml",
              "dependencies": [ { "name": "kemxtri-kernel" } ] },
            { "name": "kemxtri-kernel", "manifest_path": "D:/r/crates/kernel/Cargo.toml", "dependencies": [] } ] });
        assert_eq!(
            cross_module_dependencies(&meta),
            vec![(
                "kemxtri-projects".to_string(),
                "kemxtri-dataset".to_string()
            )]
        );
    }
}
