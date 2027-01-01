// SPDX-License-Identifier: Apache-2.0

//! Stage 2a interface record tests: deterministic hashes, independence from
//! private bodies, public-type rule, import binding and record verification.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use themis_modules::interface::{
    extract_module_interface, verify_interface_record, InterfaceHash, ModuleInterface,
};
use themis_parser::parse_module;

fn parse(source: &str) -> themis_parser::Module {
    let result = parse_module(source.as_bytes(), "test.themis");
    assert!(
        result.ok,
        "parse failed: {:?}",
        result.diagnostics
    );
    result.module.expect("module")
}

fn extract(source: &str) -> ModuleInterface {
    let module = parse(source);
    extract_module_interface(&module, &BTreeMap::new()).expect("interface extraction")
}

fn extract_with(
    source: &str,
    providers: &BTreeMap<String, InterfaceHash>,
) -> Result<ModuleInterface, Vec<themis_parser::Diagnostic>> {
    let module = parse(source);
    extract_module_interface(&module, providers)
}

fn digest(source: &str) -> String {
    extract(source).hash.digest
}

const LIB_SOURCE: &str = r#"module lib id "iface.lib" generation 1 aliasing tree_borrows do
  fn private_helper (n: Int) -> Int effects none do
    ret n add 1
  end
  record private_record { value: Int }
  enum private_enum { a, b(Int) }
  const private_const: Int = 3 budget 10
  capability private_cap filesystem
  export version 1 record widget { value: Int }
  export version 1 enum status { idle, done(Int) }
  export version 1 const limit: Int = 9 budget 10
  export version 1 capability audit_cap filesystem
  export version 1 fn add_one (n: Int) -> Int effects none do
    ret private_helper(n)
  end
  export version 1 fn make (n: Int) -> widget effects none do
    ret { value: n }
  end
end
"#;

#[test]
fn interface_hash_is_independent_of_private_bodies_and_private_names() {
    let base = digest(LIB_SOURCE);
    // Body-only change of a private helper and of the exported function body.
    let body_changed = LIB_SOURCE
        .replace("ret n add 1", "ret n add 2")
        .replace("ret private_helper(n)", "ret private_helper(n) add 7");
    assert_eq!(digest(&body_changed), base, "body-only change must keep hash");

    // Rename private declarations (body-only/private surface).
    let renamed_private = LIB_SOURCE
        .replace("private_helper", "renamed_helper")
        .replace("private_record", "renamed_record")
        .replace("private_enum", "renamed_enum")
        .replace("private_const", "renamed_const")
        .replace("private_cap", "renamed_cap");
    assert_eq!(
        digest(&renamed_private),
        base,
        "private declaration names must not enter the hash"
    );

    // Formatting, comments and declaration order of private items do not enter
    // the interface body (exports are sorted by name).
    let formatted = LIB_SOURCE
        .replace("  fn private_helper", "  // helper comment\n  fn private_helper")
        .replace("tree_borrows do\n", "tree_borrows do\n\n");
    assert_eq!(digest(&formatted), base, "comments and whitespace must not enter the hash");

    // Parameter names and generic parameter names are alpha-normalized.
    let renamed_params = r#"module m id "iface.params" generation 1 aliasing tree_borrows do
  export version 1 fn same [t] (value: t) -> t effects none do
    ret value
  end
end
"#;
    let renamed_params_two = r#"module m id "iface.params" generation 1 aliasing tree_borrows do
  export version 1 fn same [u] (arg: u) -> u effects none do
    ret arg
  end
end
"#;
    assert_eq!(digest(renamed_params), digest(renamed_params_two));

    // Reordering export declarations does not change the hash (exports are
    // sorted by name).
    let a = r#"module m id "iface.order" generation 1 aliasing tree_borrows do
  export version 1 fn first () -> Int effects none do
    ret 1
  end
  export version 1 fn second () -> Int effects none do
    ret 2
  end
end
"#;
    let b = r#"module m id "iface.order" generation 1 aliasing tree_borrows do
  export version 1 fn second () -> Int effects none do
    ret 2
  end
  export version 1 fn first () -> Int effects none do
    ret 1
  end
end
"#;
    assert_eq!(digest(a), digest(b), "export declaration order must not enter the hash");
}

#[test]
fn exported_surface_changes_the_hash() {
    let base = digest(LIB_SOURCE);
    let variants: Vec<(&str, String)> = vec![
        (
            "signature type",
            LIB_SOURCE.replace(
                "export version 1 fn add_one (n: Int) -> Int effects none do",
                "export version 1 fn add_one (n: Int) -> Text effects none do",
            ),
        ),
        (
            "export version",
            LIB_SOURCE.replace(
                "export version 1 fn add_one (n: Int) -> Int effects none do",
                "export version 2 fn add_one (n: Int) -> Int effects none do",
            ),
        ),
        (
            "effect set",
            LIB_SOURCE.replace(
                "export version 1 fn add_one (n: Int) -> Int effects none do",
                "export version 1 fn add_one (n: Int) -> Int effects clock do",
            ),
        ),
        (
            "const value",
            LIB_SOURCE.replace(
                "export version 1 const limit: Int = 9 budget 10",
                "export version 1 const limit: Int = 10 budget 10",
            ),
        ),
        (
            "capability class",
            LIB_SOURCE.replace(
                "export version 1 capability audit_cap filesystem",
                "export version 1 capability audit_cap network",
            ),
        ),
        (
            "record field name",
            LIB_SOURCE.replace(
                "export version 1 record widget { value: Int }",
                "export version 1 record widget { amount: Int }",
            ),
        ),
        (
            "record field type",
            LIB_SOURCE.replace(
                "export version 1 record widget { value: Int }",
                "export version 1 record widget { value: Text }",
            ),
        ),
        (
            "enum payload",
            LIB_SOURCE.replace(
                "export version 1 enum status { idle, done(Int) }",
                "export version 1 enum status { idle, done(Text) }",
            ),
        ),
        (
            "enum variant",
            LIB_SOURCE.replace(
                "export version 1 enum status { idle, done(Int) }",
                "export version 1 enum status { idle, finished(Int) }",
            ),
        ),
        ("added export", {
            let mut text = LIB_SOURCE.trim_end().to_string();
            text.truncate(text.len() - 3);
            text.push_str(
                "  export version 1 fn extra () -> Int effects none do\n    ret 0\n  end\nend\n",
            );
            text
        }),
        (
            "grant requires rights",
            LIB_SOURCE.replace(
                "export version 1 fn add_one (n: Int) -> Int effects none do",
                "export version 1 fn add_one (grant c: capability audit_cap requires read, n: Int) -> Int effects none do",
            ),
        ),
    ];
    for (label, source) in variants {
        assert_ne!(digest(&source), base, "{} change must change the hash", label);
    }
}

#[test]
fn private_declarations_are_absent_from_the_interface() {
    let interface = extract(LIB_SOURCE);
    let record = &interface.record;
    let exports = record.get("exports").and_then(|value| value.as_array()).unwrap();
    let names: Vec<&str> = exports
        .iter()
        .filter_map(|entry| entry.get("name").and_then(|name| name.as_str()))
        .collect();
    assert_eq!(names, vec!["add_one", "audit_cap", "limit", "make"]);
    let types = record.get("types").and_then(|value| value.as_array()).unwrap();
    let type_names: Vec<&str> = types
        .iter()
        .filter_map(|entry| entry.get("name").and_then(|name| name.as_str()))
        .collect();
    assert_eq!(type_names, vec!["status", "widget"]);
    assert!(!interface.record_json.contains("private_helper"));
    assert!(!interface.record_json.contains("private_record"));
    assert!(!interface.record_json.contains("private_enum"));
    assert!(!interface.record_json.contains("private_const"));
    assert!(!interface.record_json.contains("private_cap"));
    assert!(interface.export_value("add_one").is_some());
    assert!(interface.export_capability("audit_cap").is_some());
    assert!(interface.export_capability("add_one").is_none());
    assert!(interface.export_type("widget").is_some());
    assert!(interface.exported_enum_variants("status").is_some());
    assert!(interface.export_value("private_helper").is_none());
    assert!(interface.export_type("private_record").is_none());
}

#[test]
fn public_type_rule_rejects_private_local_types() {
    let fn_return = r#"module m id "iface.leak1" generation 1 aliasing tree_borrows do
  record hidden { value: Int }
  export version 1 fn make () -> hidden effects none do
    ret { value: 1 }
  end
end
"#;
    let diagnostics = extract_with(fn_return, &BTreeMap::new()).expect_err("private return type");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, "MOD-ERR-PRIVATE");
    assert!(diagnostics[0].actual.contains("private type `hidden`"));
    assert!(diagnostics[0].actual.contains("fn `make`"));

    let record_field = r#"module m id "iface.leak2" generation 1 aliasing tree_borrows do
  record hidden { value: Int }
  export version 1 record visible { inner: hidden }
end
"#;
    let diagnostics = extract_with(record_field, &BTreeMap::new()).expect_err("private field type");
    assert_eq!(diagnostics[0].code, "MOD-ERR-PRIVATE");
    assert!(diagnostics[0].actual.contains("private type `hidden`"));
    assert!(diagnostics[0].actual.contains("record `visible`"));

    let enum_payload = r#"module m id "iface.leak3" generation 1 aliasing tree_borrows do
  enum hidden { x }
  export version 1 enum visible { a(hidden) }
end
"#;
    let diagnostics = extract_with(enum_payload, &BTreeMap::new()).expect_err("private payload type");
    assert_eq!(diagnostics[0].code, "MOD-ERR-PRIVATE");

    let private_capability = r#"module m id "iface.leak4" generation 1 aliasing tree_borrows do
  capability hidden_cap filesystem
  export version 1 fn use_cap (grant c: capability hidden_cap) -> Int effects none do
    ret 0
  end
end
"#;
    let diagnostics = extract_with(private_capability, &BTreeMap::new()).expect_err("private capability");
    assert_eq!(diagnostics[0].code, "MOD-ERR-PRIVATE");
    assert!(diagnostics[0].actual.contains("private capability `hidden_cap`"));

    let private_bound = r#"module m id "iface.leak5" generation 1 aliasing tree_borrows do
  trait hidden_trait do
  end
  export version 1 fn mark [x: hidden_trait] (v: x) -> Int effects none do
    ret 0
  end
end
"#;
    let diagnostics = extract_with(private_bound, &BTreeMap::new()).expect_err("private trait bound");
    assert_eq!(diagnostics[0].code, "MOD-ERR-PRIVATE");
    assert!(diagnostics[0].actual.contains("private trait `hidden_trait`"));
}

#[test]
fn refinement_types_and_non_literal_consts_fail_closed() {
    let refined = r#"module m id "iface.refine" generation 1 aliasing tree_borrows do
  fn positive (x: Int) -> Bool effects none do
    ret x gt 0
  end
  export version 1 fn bump (x: refine Int where it gt 0) -> Int effects none do
    ret x
  end
end
"#;
    let diagnostics = extract_with(refined, &BTreeMap::new()).expect_err("refined type");
    assert_eq!(diagnostics[0].code, "MOD-ERR-UNSUPPORTED");
    assert!(diagnostics[0].actual.contains("refinement type"));

    let const_expr = r#"module m id "iface.const" generation 1 aliasing tree_borrows do
  const base: Int = 2 budget 10
  export version 1 const doubled: Int = base add base budget 10
end
"#;
    let diagnostics = extract_with(const_expr, &BTreeMap::new()).expect_err("const expression");
    assert_eq!(diagnostics[0].code, "MOD-ERR-UNSUPPORTED");
    assert!(diagnostics[0].actual.contains("non-literal exported constant"));
}

#[test]
fn interface_hash_binds_sorted_imports_and_provider_hashes() {
    let lib = extract(r#"module lib id "iface.dep" generation 1 aliasing tree_borrows do
  export version 1 record widget { value: Int }
  export version 1 fn make (n: Int) -> widget effects none do
    ret { value: n }
  end
end
"#);
    let mut providers = BTreeMap::new();
    providers.insert("iface.dep".to_string(), lib.hash.clone());
    let consumer_a = r#"module app id "iface.app" generation 1 aliasing tree_borrows do
  import "iface.dep" as dep
  export version 1 fn make (n: Int) -> dep.widget effects none do
    ret dep.make(n)
  end
end
"#;
    let consumer_b = consumer_a.replace("as dep", "as d").replace("dep.", "d.");
    let a = extract_with(consumer_a, &providers).expect("consumer a");
    let b = extract_with(&consumer_b, &providers).expect("consumer b");
    assert_eq!(a.hash, b.hash, "local import alias must not enter the hash");
    assert_eq!(a.imports.len(), 1);
    assert_eq!(a.imports[0].0, "iface.dep");
    assert_eq!(a.imports[0].1, lib.hash);
    // The exported imported type is canonicalized to the provider module ID.
    let exports = a.record.get("exports").and_then(|value| value.as_array()).unwrap();
    let signature = exports[0].get("signature").unwrap();
    let result = signature.get("result").unwrap();
    assert_eq!(result.get("module_id").and_then(|v| v.as_str()), Some("iface.dep"));
    assert_eq!(result.get("name").and_then(|v| v.as_str()), Some("widget"));

    // A different provider interface hash changes the consumer hash and is
    // recorded in the imports table.
    let mut other_providers = BTreeMap::new();
    other_providers.insert(
        "iface.dep".to_string(),
        InterfaceHash {
            canonicalization_version: "jcs-rfc8785-1".to_string(),
            hash_algorithm: "sha-256".to_string(),
            digest: "a".repeat(64),
        },
    );
    let changed = extract_with(consumer_a, &other_providers).expect("consumer with other provider");
    assert_ne!(changed.hash, a.hash);
    assert_eq!(changed.imports[0].1.digest, "a".repeat(64));

    // Missing provider interface hash fails closed.
    let diagnostics = extract_with(consumer_a, &BTreeMap::new()).expect_err("missing provider");
    assert_eq!(diagnostics[0].code, "MOD-ERR-MISSING");
    assert!(diagnostics[0].actual.contains("\"iface.dep\""));

    // Import declaration order is normalized by module ID.
    let two_imports = |first: (&str, &str), second: (&str, &str)| {
        format!(
            "module app id \"iface.two\" generation 1 aliasing tree_borrows do\n  import \"{}\" as {}\n  import \"{}\" as {}\n  export version 1 fn main () -> Int effects none do\n    ret 0\n  end\nend\n",
            first.0, first.1, second.0, second.1
        )
    };
    let mut two_providers = BTreeMap::new();
    two_providers.insert("iface.a".to_string(), lib.hash.clone());
    two_providers.insert("iface.b".to_string(), lib.hash.clone());
    let one = extract_with(
        &two_imports(("iface.a", "a"), ("iface.b", "b")),
        &two_providers,
    )
    .expect("two imports a,b");
    let two = extract_with(
        &two_imports(("iface.b", "b"), ("iface.a", "a")),
        &two_providers,
    )
    .expect("two imports b,a");
    assert_eq!(one.hash, two.hash, "import declaration order must not enter the hash");
}

#[test]
fn interface_record_is_canonical_deterministic_and_verifiable() {
    let first = extract(LIB_SOURCE);
    let second = extract(LIB_SOURCE);
    assert_eq!(first.record_json, second.record_json);
    assert_eq!(first.hash, second.hash);
    // Canonical JSON round-trips to the same record and same bytes.
    let parsed = themis_tir::parse_json_strict(first.record_json.as_bytes()).expect("parse record");
    let reparsed = String::from_utf8(themis_tir::canonical_json(&parsed).unwrap()).unwrap();
    assert_eq!(reparsed, first.record_json);
    let verified = verify_interface_record(&parsed, "record.json").expect("verify");
    assert_eq!(verified.module_id, "iface.lib");
    assert_eq!(verified.hash, first.hash);

    // Tampering with a hashed field is detected as a mismatch.
    let mut tampered = parsed.clone();
    if let themis_tir::Value::Object(map) = &mut tampered {
        map.insert(
            "exports".to_string(),
            themis_tir::Value::Array(Vec::new()),
        );
    }
    let diagnostics = verify_interface_record(&tampered, "record.json").expect_err("tampered");
    assert_eq!(diagnostics[0].code, "MOD-ERR-INTERFACE-MISMATCH");
    assert!(diagnostics[0].expected[0].starts_with("interface hash "));
    assert!(diagnostics[0].actual.starts_with("computed interface hash "));

    // Tampering with the recorded hash itself is also a mismatch.
    let mut tampered_hash = parsed.clone();
    if let themis_tir::Value::Object(map) = &mut tampered_hash {
        if let Some(themis_tir::Value::Object(hash)) = map.get_mut("interface_hash") {
            hash.insert(
                "digest".to_string(),
                themis_tir::Value::String("0".repeat(64)),
            );
        }
    }
    let diagnostics =
        verify_interface_record(&tampered_hash, "record.json").expect_err("tampered hash");
    assert_eq!(diagnostics[0].code, "MOD-ERR-INTERFACE-MISMATCH");

    // Unexpected fields and non-canonical ordering are rejected.
    let mut extra_field = parsed.clone();
    if let themis_tir::Value::Object(map) = &mut extra_field {
        map.insert(
            "extension".to_string(),
            themis_tir::Value::String("x".to_string()),
        );
    }
    let diagnostics = verify_interface_record(&extra_field, "record.json").expect_err("extra field");
    assert_eq!(diagnostics[0].code, "MOD-ERR-INTERFACE-VERSION");
    assert!(diagnostics[0].actual.contains("unexpected interface record field `extension`"));

    let mut unsorted = parsed.clone();
    if let themis_tir::Value::Object(map) = &mut unsorted {
        if let Some(themis_tir::Value::Array(exports)) = map.get_mut("exports") {
            exports.reverse();
        }
    }
    let diagnostics = verify_interface_record(&unsorted, "record.json").expect_err("unsorted exports");
    assert_eq!(diagnostics[0].code, "MOD-ERR-INTERFACE-VERSION");
    assert!(diagnostics[0].actual.contains("not") || diagnostics[0].actual.contains("follows"));

    // Unsupported record schema version.
    let mut wrong_schema = parsed.clone();
    if let themis_tir::Value::Object(map) = &mut wrong_schema {
        map.insert(
            "schema_version".to_string(),
            themis_tir::Value::String("themis.module_interface.v2".to_string()),
        );
    }
    let diagnostics = verify_interface_record(&wrong_schema, "record.json").expect_err("schema");
    assert_eq!(diagnostics[0].code, "MOD-ERR-INTERFACE-VERSION");

    // Unsupported hash algorithm in the record.
    let mut wrong_hash = parsed;
    if let themis_tir::Value::Object(map) = &mut wrong_hash {
        if let Some(themis_tir::Value::Object(hash)) = map.get_mut("interface_hash") {
            hash.insert(
                "hash_algorithm".to_string(),
                themis_tir::Value::String("blake3".to_string()),
            );
        }
    }
    let diagnostics = verify_interface_record(&wrong_hash, "record.json").expect_err("algorithm");
    assert_eq!(diagnostics[0].code, "MOD-ERR-INTERFACE-VERSION");
    assert!(diagnostics[0].actual.contains("blake3"));
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn tool() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_themis-interface"))
}

fn run(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(tool())
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("run themis-interface");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn cli_hash_extract_verify_and_workspace_are_deterministic() {
    let temp = std::env::temp_dir().join(format!("themis-interface-cli-{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(&temp).expect("temp dir");
    let source = temp.join("lib.themis");
    fs::write(&source, LIB_SOURCE).expect("write source");
    let record = temp.join("lib.interface.json");

    let (code, first_hash, _) = run(&["hash", source.to_str().unwrap()]);
    assert_eq!(code, 0);
    let (code2, second_hash, _) = run(&["hash", source.to_str().unwrap()]);
    assert_eq!(code2, 0);
    assert_eq!(first_hash, second_hash, "CLI hash must be deterministic");
    assert!(first_hash.contains("\"hash_algorithm\":\"sha-256\""));
    assert!(first_hash.contains("\"canonicalization_version\":\"jcs-rfc8785-1\""));

    let (code, record_out, _) = run(&[
        "extract",
        source.to_str().unwrap(),
        "--emit-record",
        record.to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    assert!(record_out.starts_with("{\"abi_profile_version\":"));
    assert_eq!(record_out.trim(), fs::read_to_string(&record).unwrap().trim());
    let (code, verified, _) = run(&["verify", record.to_str().unwrap()]);
    assert_eq!(code, 0);
    assert!(verified.contains("\"ok\":true"));
    assert!(verified.contains("\"module_id\":\"iface.lib\""));

    // A tampered record is rejected by verify.
    let mut text = fs::read_to_string(&record).unwrap();
    text = text.replace("\"add_one\"", "\"add_two\"");
    let tampered = temp.join("tampered.json");
    fs::write(&tampered, text).unwrap();
    let (code, out, err) = run(&["verify", tampered.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(out.contains("MOD-ERR-INTERFACE-MISMATCH"), "out: {}", out);
    assert!(!err.is_empty());

    // Workspace mode emits one deterministic hash per reachable module.
    let workspace = "tests/imports/cases/positive/import_types";
    let (code, first, _) = run(&["workspace", workspace]);
    assert_eq!(code, 0);
    let (code, second, _) = run(&["workspace", workspace]);
    assert_eq!(code, 0);
    assert_eq!(first, second);
    let value = themis_tir::parse_json_strict(first.as_bytes()).expect("workspace json");
    assert_eq!(value.get("ok").and_then(|v| v.as_bool()), Some(true));
    let modules = value.get("modules").and_then(|v| v.as_array()).unwrap();
    let ids: Vec<&str> = modules
        .iter()
        .filter_map(|entry| entry.get("module_id").and_then(|v| v.as_str()))
        .collect();
    assert_eq!(ids, vec!["imports.types.app", "imports.types.core"]);
    let _ = fs::remove_dir_all(&temp);
}

fn write_workspace(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "themis-interface-pin-{}-{}",
        std::process::id(),
        name
    ));
    let _ = fs::remove_dir_all(&root);
    for (relative, contents) in files {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(&path, contents).expect("write fixture");
    }
    root
}

fn manifest_with_pin(module_id: &str, path: &str, digest: &str, algorithm: &str) -> String {
    format!(
        "{{\n  \"modules\": [\n    {{\n      \"id\": \"{}\",\n      \"path\": \"{}\",\n      \"interface_hash\": {{\"canonicalization_version\": \"jcs-rfc8785-1\", \"hash_algorithm\": \"{}\", \"digest\": \"{}\"}}\n    }},\n    {{\n      \"id\": \"iface.pin.app\",\n      \"path\": \"src/app.themis\"\n    }}\n  ]\n}}\n",
        module_id, path, algorithm, digest
    )
}

#[test]
fn workspace_pins_interface_hash_and_fails_closed() {
    let lib = r#"module lib id "iface.pin.lib" generation 1 aliasing tree_borrows do
  export version 1 fn value () -> Int effects none do
    ret 7
  end
end
"#;
    let app = r#"module app id "iface.pin.app" generation 1 aliasing tree_borrows do
  import "iface.pin.lib" as lib
  export version 1 fn themis_main () -> Int effects none do
    ret lib.value()
  end
end
"#;
    // Extract the provider hash first.
    let provider = extract(lib);
    let digest = provider.hash.digest.clone();
    let root = write_workspace(
        "ok",
        &[
            ("themis.manifest.json", &manifest_with_pin("iface.pin.lib", "src/lib.themis", &digest, "sha-256")),
            ("src/lib.themis", lib),
            ("src/app.themis", app),
        ],
    );
    let linked = themis_modules::link_workspace(&root, None).expect("matching pin links");
    assert_eq!(linked.interfaces["iface.pin.lib"].hash.digest, digest);
    assert!(linked.interfaces["iface.pin.app"]
        .import_hash("iface.pin.lib")
        .is_some());
    let _ = fs::remove_dir_all(&root);

    // An export-version change changes the interface hash; the pin fails closed.
    let lib_v2 = lib.replace("export version 1 fn value", "export version 2 fn value");
    let root = write_workspace(
        "mismatch",
        &[
            ("themis.manifest.json", &manifest_with_pin("iface.pin.lib", "src/lib.themis", &digest, "sha-256")),
            ("src/lib.themis", &lib_v2),
            ("src/app.themis", app),
        ],
    );
    let diagnostics = match themis_modules::link_workspace(&root, None) {
        Ok(_) => panic!("interface mismatch must be rejected"),
        Err(diagnostics) => diagnostics,
    };
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, "MOD-ERR-INTERFACE-MISMATCH");
    assert!(diagnostics[0].expected[0].contains(&digest));
    assert!(diagnostics[0].actual.starts_with("computed interface hash "));
    assert_ne!(diagnostics[0].actual, format!("computed interface hash {}", digest));
    let _ = fs::remove_dir_all(&root);

    // An unsupported pin version/algorithm is rejected before extraction.
    let root = write_workspace(
        "version",
        &[
            ("themis.manifest.json", &manifest_with_pin("iface.pin.lib", "src/lib.themis", &digest, "blake3")),
            ("src/lib.themis", lib),
            ("src/app.themis", app),
        ],
    );
    let diagnostics = match themis_modules::link_workspace(&root, None) {
        Ok(_) => panic!("unsupported pin version must be rejected"),
        Err(diagnostics) => diagnostics,
    };
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, "MOD-ERR-INTERFACE-VERSION");
    assert!(diagnostics[0].actual.contains("blake3"));
    let _ = fs::remove_dir_all(&root);
}
