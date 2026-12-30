// SPDX-License-Identifier: Apache-2.0

//! Minimal JSON parser/serializer tests used by the conformance tests and the
//! `themis-parse` CLI.

mod common;

use common::{c2_modules, tasks_dir};

#[test]
fn json_parse_task_c2_string() {
    let path = tasks_dir("pilot").join("T1-W1.json");
    let modules = c2_modules(&path);
    assert_eq!(modules.len(), 1);
    assert_eq!(modules[0].name, "main");
    assert!(modules[0].source.starts_with("module "));
    assert!(modules[0].source.contains("aliasing tree_borrows do"));
}

#[test]
fn json_parse_multifile_c2() {
    let path = tasks_dir("pilot").join("T4-W1.json");
    let modules = c2_modules(&path);
    assert_eq!(modules.len(), 2);
    assert_eq!(modules[0].name, "lib");
    assert_eq!(modules[1].name, "main");
    assert!(modules[0].source.starts_with("module "));
    assert!(modules[1].source.starts_with("module "));
}

#[test]
fn json_stringify_parse_roundtrip() {
    let original = themis_parser::Json::Obj(vec![
        (
            "text".into(),
            themis_parser::Json::Str("quote \" slash \\ newline \n tab \t u\u{00E9}".into()),
        ),
        ("n".into(), themis_parser::Json::Num("-12.5e3".into())),
        ("skip".into(), themis_parser::Json::Bool(false)),
        ("none".into(), themis_parser::Json::Null),
        (
            "list".into(),
            themis_parser::Json::Arr(vec![
                themis_parser::Json::Num("1".into()),
                themis_parser::Json::Str("two".into()),
            ]),
        ),
    ]);
    let text = themis_parser::stringify_json(&original);
    let parsed = themis_parser::parse_json(&text).expect("roundtrip JSON parses");
    assert_eq!(parsed, original);
    assert!(text.contains("\\\""));
    assert!(text.contains("\\n"));
}

#[test]
fn json_parse_unicode_surrogate_pair() {
    let parsed = themis_parser::parse_json("{\"s\":\"\\u0041\\uD83D\\uDE00\"}").unwrap();
    let value = parsed
        .get("s")
        .and_then(themis_parser::Json::as_str)
        .unwrap();
    assert_eq!(value, "A\u{1F600}");
}

#[test]
fn json_rejects_malformed() {
    assert!(themis_parser::parse_json("").is_err());
    assert!(themis_parser::parse_json("{").is_err());
    assert!(themis_parser::parse_json("{\"a\": }").is_err());
    assert!(themis_parser::parse_json("{} trailing").is_err());
    assert!(themis_parser::parse_json("{\"a\": 1,}").is_err());
}
