// SPDX-License-Identifier: Apache-2.0

//! Golden conformance observations for the C2 `kw-record-delimited` parser:
//! the 96 full corpus tasks (120 module files, T4 tasks contribute main + lib),
//! the 12 pilot tasks (15 module files), the 4 C2 samples and the 7 C2 reject
//! samples. These are test observations over the published fixtures, not a
//! change to the grammar or to the experiment bundle.

mod common;

use std::fs;

use common::{assert_span_valid, c2_modules, repo_root, task_files, TEMPLATES};
use themis_parser::json::parse as parse_json;
use themis_parser::{parse_module, Json};

fn assert_corpus_parses(group: &str) -> (usize, usize) {
    let tasks = task_files(group);
    let mut modules = 0usize;
    for task in &tasks {
        for module in c2_modules(task) {
            let first = parse_module(module.source.as_bytes(), &module.name);
            assert!(
                first.ok,
                "{} {} must parse, diagnostics: {:?}",
                module.task, module.name, first.diagnostics
            );
            assert!(first.diagnostics.is_empty());
            // determinism: two parses of the same input give the same AST and
            // the same symbol IDs.
            let second = parse_module(module.source.as_bytes(), &module.name);
            assert_eq!(
                format!("{:?}", first.module),
                format!("{:?}", second.module)
            );
            assert_eq!(first.symbols, second.symbols);
            modules += 1;
        }
    }
    (tasks.len(), modules)
}

#[test]
fn golden_full_96_tasks_all_parse() {
    let (tasks, modules) = assert_corpus_parses("full");
    assert_eq!(tasks, 96, "full corpus task count");
    assert_eq!(
        modules, 120,
        "full corpus C2 module file count (T4 main + lib)"
    );
    println!(
        "golden full: {}/96 tasks, {}/120 C2 modules parse ok; determinism {}/{}",
        tasks, modules, modules, modules
    );
}

#[test]
fn golden_pilot_12_tasks_all_parse() {
    let (tasks, modules) = assert_corpus_parses("pilot");
    assert_eq!(tasks, 12, "pilot task count");
    assert_eq!(modules, 15, "pilot C2 module file count (T4 main + lib)");
    println!(
        "golden pilot: {}/12 tasks, {}/15 C2 modules parse ok; determinism {}/{}",
        tasks, modules, modules, modules
    );
}

#[test]
fn samples_c2_parse_ok() {
    let path = repo_root().join("tests/grammar/golden/tools/samples.json");
    let json = parse_json(&fs::read_to_string(&path).unwrap()).unwrap();
    let samples = json.get("C2").and_then(Json::as_array).unwrap();
    assert_eq!(samples.len(), 4);
    for (index, sample) in samples.iter().enumerate() {
        let source = sample.as_str().expect("sample is a string");
        let result = parse_module(source.as_bytes(), &format!("sample-{}", index));
        assert!(
            result.ok,
            "C2 sample {} must parse, diagnostics: {:?}",
            index, result.diagnostics
        );
    }
    println!("samples C2: 4/4 parse ok");
}

#[test]
fn rejects_c2_all_rejected() {
    let path = repo_root().join("tests/grammar/golden/tools/rejects.json");
    let json = parse_json(&fs::read_to_string(&path).unwrap()).unwrap();
    let rejects = json.get("C2").and_then(Json::as_array).unwrap();
    assert_eq!(rejects.len(), 7);
    let expected_codes = [
        // reject 0 is `handler h = 1`: post-V1 `handler` is now a keyword and a
        // handler expression needs `handler EXPR with { ... }`, so the module
        // item is an unexpected token (the handler surface is no longer an
        // excluded construct).
        "SYN-UNEXPECTED-TOKEN",
        "SYN-DISALLOWED-TOKEN",
        "SYN-EXPECTED-KEYWORD",
        "SYN-DISALLOWED-TOKEN",
        "SYN-DISALLOWED-TOKEN",
        "SYN-EXCLUDED-CONSTRUCT",
        "SYN-RESERVED-KEYWORD",
    ];
    for (index, sample) in rejects.iter().enumerate() {
        let source = sample.as_str().expect("reject sample is a string");
        let result = parse_module(source.as_bytes(), &format!("reject-{}", index));
        assert!(!result.ok, "C2 reject {} must be rejected", index);
        assert!(!result.diagnostics.is_empty());
        for diagnostic in &result.diagnostics {
            assert!(
                TEMPLATES.contains(&diagnostic.code.as_str()),
                "reject {} code {} is not a diagnostics.md template",
                index,
                diagnostic.code
            );
            assert_span_valid(&diagnostic.span);
        }
        assert_eq!(
            result.diagnostics[0].code, expected_codes[index],
            "reject {} primary code",
            index
        );
    }
    println!("rejects C2: 7/7 rejected with template codes and valid spans");
}
