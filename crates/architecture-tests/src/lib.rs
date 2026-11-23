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
///
/// `use` statements are read whole (they may span lines) and their `{...}`
/// groups are expanded, so `use std::{fs, path::Path};` reports `std::fs`
/// at the line where the statement starts.
pub fn forbidden_imports(file: &Path, source: &str) -> Vec<Violation> {
    let lines: Vec<&str> = source.lines().map(strip_comment).collect();
    let mut violations = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = index + 1;
        let hits: Vec<&'static str> = if let Some(tree) = use_statement_start(lines[index]) {
            let mut statement = tree.to_owned();
            while !statement.contains(';') && index + 1 < lines.len() {
                index += 1;
                statement.push(' ');
                statement.push_str(lines[index]);
            }
            let tree = statement.split(';').next().unwrap_or_default();
            let paths = expand_use_tree(&normalize_use_tree(tree));
            FORBIDDEN_IN_PURE_CODE
                .iter()
                .copied()
                .filter(|pattern| paths.iter().any(|path| path_references(path, pattern)))
                .collect()
        } else {
            FORBIDDEN_IN_PURE_CODE
                .iter()
                .copied()
                .filter(|pattern| references(lines[index], pattern))
                .collect()
        };
        violations.extend(hits.into_iter().map(|pattern| Violation {
            file: file.to_path_buf(),
            line,
            pattern,
        }));
        index += 1;
    }
    violations
}

fn strip_comment(line: &str) -> &str {
    line.split("//").next().unwrap_or_default()
}

/// The use tree after `use` (with any visibility) when `code` starts a
/// `use` statement.
fn use_statement_start(code: &str) -> Option<&str> {
    let trimmed = code.trim_start();
    let after_visibility = match trimmed.strip_prefix("pub") {
        Some(rest) if rest.starts_with('(') => rest.split_once(')')?.1.trim_start(),
        Some(rest) if rest.starts_with(' ') => rest.trim_start(),
        _ => trimmed,
    };
    after_visibility.strip_prefix("use ")
}

/// Removes whitespace and marks `as` aliases with `@` so leaf names can be
/// trimmed back to the imported path.
fn normalize_use_tree(tree: &str) -> String {
    tree.replace(" as ", "@")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// Expands a use tree such as `std::{fs::{self, File}, io}` into the full
/// paths it imports: `std::fs`, `std::fs::File`, `std::io`.
fn expand_use_tree(tree: &str) -> Vec<String> {
    let tree = tree.trim_start_matches("::");
    let Some(open) = tree.find('{') else {
        return vec![tree.split('@').next().unwrap_or_default().to_owned()];
    };
    let prefix = &tree[..open];
    let close = matching_brace(tree, open);
    let inner = &tree[open + 1..close];
    let mut paths = Vec::new();
    for item in split_top_level(inner) {
        for sub in expand_use_tree(item) {
            if sub == "self" {
                paths.push(prefix.trim_end_matches("::").to_owned());
            } else {
                paths.push(format!("{prefix}{sub}"));
            }
        }
    }
    paths
}

fn matching_brace(tree: &str, open: usize) -> usize {
    let mut depth = 0usize;
    for (index, c) in tree.char_indices().skip(open) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return index;
                }
            }
            _ => {}
        }
    }
    tree.len()
}

fn split_top_level(inner: &str) -> Vec<&str> {
    let mut items = Vec::new();
    let (mut depth, mut start) = (0usize, 0usize);
    for (index, c) in inner.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                items.push(&inner[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    items.push(&inner[start..]);
    items.into_iter().filter(|item| !item.is_empty()).collect()
}

/// True when the imported `path` has `pattern` as whole leading or inner
/// segments (`std::fs`, `std::fs::File`, `crate::infrastructure::Repo`).
fn path_references(path: &str, pattern: &str) -> bool {
    path == pattern
        || path.starts_with(&format!("{pattern}::"))
        || path.contains(&format!("::{pattern}::"))
        || path.ends_with(&format!("::{pattern}"))
}

/// True when `code` uses `pattern` as a whole path segment followed by `::`.
fn references(code: &str, pattern: &str) -> bool {
    code.match_indices(pattern).any(|(start, _)| {
        let before = code[..start].chars().next_back();
        let after = &code[start + pattern.len()..];
        let starts_segment = before.is_none_or(|c| " (<&{:,!".contains(c));
        starts_segment && after.starts_with("::")
    })
}

/// Every `.rs` file that must stay pure: the kernel and each module's
/// `domain` layer (`src/domain.rs` and everything under `src/domain/`).
pub fn pure_source_files(workspace_root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_rust_files(&workspace_root.join("crates/kernel/src"), &mut files);
    if let Ok(modules) = std::fs::read_dir(workspace_root.join("crates/modules")) {
        for module in modules.flatten() {
            let src = module.path().join("src");
            let domain_root = src.join("domain.rs");
            if domain_root.is_file() {
                files.push(domain_root);
            }
            collect_rust_files(&src.join("domain"), &mut files);
        }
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

    #[test]
    fn flags_grouped_and_multiline_use_trees() {
        let src = "use std::{fs, path::Path};
use std::{
    io,
    net::TcpStream,
};
use std::{collections::HashMap, fmt};
";
        let v = forbidden_imports(Path::new("a.rs"), src);
        assert_eq!(
            v.iter().map(|v| (v.line, v.pattern)).collect::<Vec<_>>(),
            vec![(1, "std::fs"), (2, "std::net")]
        );
    }

    #[test]
    fn flags_nested_self_and_crate_groups() {
        let src = "use std::{fs::{self, File}};
use crate::{units::Mm, infrastructure::Repo};
";
        let v = forbidden_imports(Path::new("a.rs"), src);
        assert_eq!(
            v.iter().map(|v| (v.line, v.pattern)).collect::<Vec<_>>(),
            vec![(1, "std::fs"), (2, "infrastructure")]
        );
    }

    #[test]
    fn pure_source_files_include_domain_module_files() {
        let root = tempfile::tempdir().unwrap();
        let write = |rel: &str| {
            let path = root.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        };
        write("crates/kernel/src/lib.rs");
        write("crates/modules/projects/src/domain.rs");
        write("crates/modules/projects/src/domain/project.rs");
        write("crates/modules/projects/src/application.rs");
        let mut rel: Vec<String> = pure_source_files(root.path())
            .iter()
            .map(|p| {
                p.strip_prefix(root.path())
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        rel.sort();
        assert_eq!(
            rel,
            vec![
                "crates/kernel/src/lib.rs",
                "crates/modules/projects/src/domain.rs",
                "crates/modules/projects/src/domain/project.rs",
            ]
        );
    }
}
