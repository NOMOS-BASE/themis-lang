// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use themis_parser::json::{parse as parse_json, Json};

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

pub fn tasks_dir(group: &str) -> PathBuf {
    repo_root().join("experiments/grammar-v1/tasks").join(group)
}

/// Sorted list of Stage 0 task JSON files (`T*.json`) in a task group.
pub fn task_files(group: &str) -> Vec<PathBuf> {
    let dir = tasks_dir(group);
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap_or_else(|error| panic!("cannot read {}: {}", dir.display(), error))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.starts_with('T') && name.ends_with(".json"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    files
}

pub struct ModuleSource {
    pub task: String,
    pub name: String,
    pub source: String,
}

/// Read `golden.C2` of a task JSON: a string is one module named `main`, an
/// object `{"files": {"main": ..., "lib": ...}}` is a T4 multi-file task and
/// every file becomes one module source (sorted by key for determinism).
pub fn c2_modules(task_path: &Path) -> Vec<ModuleSource> {
    let text = fs::read_to_string(task_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {}", task_path.display(), error));
    let json = parse_json(&text).unwrap_or_else(|error| panic!("invalid JSON: {}", error));
    let c2 = json
        .get("golden")
        .and_then(|golden| golden.get("C2"))
        .unwrap_or_else(|| panic!("{} has no golden.C2", task_path.display()));
    modules_from_c2(task_path, c2)
}

/// Read `golden_canonical_text.C2` of a task JSON using the same module
/// shaping as `c2_modules` (string = one `main` module, object = T4 files
/// sorted by key).
pub fn canonical_c2_modules(task_path: &Path) -> Vec<ModuleSource> {
    let text = fs::read_to_string(task_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {}", task_path.display(), error));
    let json = parse_json(&text).unwrap_or_else(|error| panic!("invalid JSON: {}", error));
    let canonical = json
        .get("golden_canonical_text")
        .and_then(|golden| golden.get("C2"))
        .unwrap_or_else(|| panic!("{} has no golden_canonical_text.C2", task_path.display()));
    modules_from_c2(task_path, canonical)
}

fn modules_from_c2(task_path: &Path, c2: &Json) -> Vec<ModuleSource> {
    let task = task_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    match c2 {
        Json::Str(source) => vec![ModuleSource {
            task,
            name: "main".to_string(),
            source: source.clone(),
        }],
        Json::Obj(_) => {
            let files = c2
                .get("files")
                .and_then(|files| files.as_obj())
                .unwrap_or_else(|| panic!("{} golden.C2 has no files object", task_path.display()));
            let mut entries: Vec<(String, String)> = files
                .iter()
                .map(|(name, value)| {
                    (
                        name.clone(),
                        value
                            .as_str()
                            .unwrap_or_else(|| panic!("file {} is not a string", name))
                            .to_string(),
                    )
                })
                .collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            entries
                .into_iter()
                .map(|(name, source)| ModuleSource {
                    task: task.clone(),
                    name,
                    source,
                })
                .collect()
        }
        _ => panic!("unexpected golden.C2 shape in {}", task_path.display()),
    }
}

pub const TEMPLATES: [&str; 19] = [
    "SYN-EXPECTED-TOKEN",
    "SYN-UNEXPECTED-TOKEN",
    "SYN-UNEXPECTED-EOF",
    "SYN-EXPECTED-IDENT",
    "SYN-EXPECTED-TYPE",
    "SYN-EXPECTED-EXPR",
    "SYN-EXPECTED-KEYWORD",
    "SYN-UNTERMINATED-BLOCK",
    "SYN-UNTERMINATED-STRING",
    "SYN-INVALID-ESCAPE",
    "SYN-EXCLUDED-CONSTRUCT",
    "SYN-RESERVED-KEYWORD",
    "SYN-NON-ASCII-CHARACTER",
    "SYN-MISSING-TYPE-ANNOTATION",
    "SYN-MISSING-EFFECTS",
    "SYN-DUPLICATE-FIELD",
    "SYN-ATOMIC-TIER-INVALID",
    "SYN-DISALLOWED-TOKEN",
    "SYN-NESTING-DEPTH",
];

/// A span is well formed when offsets are ordered, lines/columns are one-based
/// and the end never precedes the start.
pub fn assert_span_valid(span: &themis_parser::Span) {
    assert!(!span.file.is_empty(), "span file is empty");
    assert!(
        span.start_byte <= span.end_byte,
        "start_byte {} > end_byte {}",
        span.start_byte,
        span.end_byte
    );
    assert!(span.start_line >= 1, "start_line must be one-based");
    assert!(
        span.end_line >= span.start_line,
        "end_line before start_line"
    );
    assert!(span.start_col >= 1, "start_col must be one-based");
    assert!(span.end_col >= 1, "end_col must be one-based");
    if span.end_line == span.start_line {
        assert!(
            span.end_col >= span.start_col,
            "end_col {} before start_col {}",
            span.end_col,
            span.start_col
        );
    }
}
