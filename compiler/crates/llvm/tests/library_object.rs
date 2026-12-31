#![cfg(target_os = "macos")]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use themis_tir::Value;

const BUILD_BIN: &str = env!("CARGO_BIN_EXE_themis-build");

const LIB_FIXTURE: &str = "module m id \"std.core.types\" generation 1 aliasing tree_borrows do\n  export version 1 fn run_one () -> Int effects none do\n    ret 1\n  end\n  fn priv_helper () -> Int effects none do\n    ret 2\n  end\nend\n";

const MAIN_FIXTURE: &str = "module m id \"std.time.clock\" generation 1 aliasing tree_borrows do\n  export version 1 fn themis_main () -> Int effects none do\n    ret monotonic_ns()\n  end\n  fn monotonic_ns () -> Int effects none do\n    ret 7\n  end\nend\n";

const CLOCK_FIXTURE: &str = "module m id \"std.time.clock\" generation 1 aliasing tree_borrows do\n  export version 1 fn run_clock () -> Int effects none do\n    ret monotonic_ns()\n  end\n  fn monotonic_ns () -> Int effects none do\n    ret 7\n  end\nend\n";

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TmpDir {
    path: PathBuf,
}

impl TmpDir {
    fn new(label: &str) -> TmpDir {
        let n = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "themis-library-object-{}-{}-{}",
            label,
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        TmpDir { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TmpDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path
}

fn run_build(args: &[&str]) -> Output {
    let mut command = Command::new(BUILD_BIN);
    for arg in args {
        command.arg(arg);
    }
    command.output().expect("run themis-build")
}

fn nm_object(path: &Path) -> String {
    let output = Command::new("/usr/bin/nm")
        .arg("-m")
        .arg(path)
        .output()
        .expect("run nm");
    assert!(output.status.success(), "nm failed");
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn find_sub(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    (0..=haystack.len() - needle.len()).find(|&i| &haystack[i..i + needle.len()] == needle)
}

fn json_record_ending_at(bytes: &[u8], start: usize) -> Value {
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for (offset, &b) in bytes[start..].iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    let slice = &bytes[start..=start + offset];
                    return themis_tir::parse_json_strict(slice).expect("parse embedded JSON");
                }
            }
            _ => {}
        }
    }
    panic!("unterminated embedded JSON record");
}

/// Find all embedded JSON objects starting with `prefix` and return the first
/// one whose `record_kind` matches `record_kind`.
fn extract_record(bytes: &[u8], prefix: &[u8], record_kind: &str) -> Vec<u8> {
    let mut from = 0;
    while let Some(pos) = find_sub(&bytes[from..], prefix) {
        let start = from + pos;
        let value = json_record_ending_at(bytes, start);
        if value.get("record_kind").and_then(Value::as_str) == Some(record_kind) {
            let mut end = start;
            let mut depth = 0i32;
            let mut in_string = false;
            let mut escaped = false;
            for (offset, &b) in bytes[start..].iter().enumerate() {
                if in_string {
                    if escaped {
                        escaped = false;
                    } else if b == b'\\' {
                        escaped = true;
                    } else if b == b'"' {
                        in_string = false;
                    }
                    continue;
                }
                match b {
                    b'"' => in_string = true,
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = start + offset + 1;
                        }
                    }
                    _ => {}
                }
                if end != start && depth == 0 {
                    break;
                }
            }
            return bytes[start..end].to_vec();
        }
        from = start + 1;
    }
    panic!(
        "embedded record {} not found in object",
        String::from_utf8_lossy(prefix)
    );
}

fn without_meta_sha(meta: &Value) -> Value {
    let mut map = meta.as_object().expect("meta object").clone();
    map.remove("meta_sha256");
    Value::Object(map)
}

fn positive_fixture(label: &str) -> (TmpDir, PathBuf, PathBuf) {
    let dir = TmpDir::new(label);
    let source = write_file(dir.path(), "lib.themis", LIB_FIXTURE);
    let out = dir.path().join("lib.o");
    (dir, source, out)
}

#[test]
fn library_build_emits_object_with_metadata_and_provenance() {
    let (dir, source, out) = positive_fixture("positive");
    let output = run_build(&[
        "--lib",
        source.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
        "--source-root",
        dir.path().to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(out.exists());
    assert!(!dir.path().join("lib.o.o").exists());

    let file_out = Command::new("file").arg(&out).output().unwrap();
    let file_text = String::from_utf8_lossy(&file_out.stdout);
    assert!(
        file_text.contains("Mach-O 64-bit object arm64"),
        "{file_text}"
    );

    let nm = nm_object(&out);
    assert!(
        nm.contains("_themis_std_x2ecore_x2etypes__run_x5fone"),
        "{nm}"
    );
    assert!(nm.contains("themis_meta_std_x2ecore_x2etypes"), "{nm}");
    let private_line = nm
        .lines()
        .find(|l| l.contains("themis_fn_std_x2ecore_x2etypes__std_x2ecore_x2etypes_x2ffn_x231"))
        .unwrap_or_else(|| panic!("private symbol missing:\n{nm}"));
    assert!(private_line.contains("non-external"), "{private_line}");
    assert!(!nm.contains("_main"), "{nm}");

    let (document, _table) =
        themis_llvm::build::load_source_document(&source, dir.path(), None).unwrap();
    let module = document.get("module").unwrap();
    let module_id = module.get("module_id").and_then(Value::as_str).unwrap();
    let generation = module.get("generation_id").and_then(Value::as_str).unwrap();
    assert_eq!(module_id, "std.core.types");
    let module_name = module.get("module_name").and_then(Value::as_str).unwrap();

    let object_bytes = fs::read(&out).unwrap();
    let meta_bytes = extract_record(&object_bytes, b"{\"abi_profile_version\":", "module_meta");
    let meta = themis_tir::parse_json_strict(&meta_bytes).unwrap();

    assert_eq!(
        meta.get("schema_version").and_then(Value::as_str),
        Some("1.0")
    );
    assert_eq!(
        meta.get("record_kind").and_then(Value::as_str),
        Some("module_meta")
    );
    assert_eq!(
        meta.get("abi_profile_version").and_then(Value::as_str),
        Some("0.0.1")
    );
    assert_eq!(
        meta.get("module_id").and_then(Value::as_str),
        Some("std.core.types")
    );
    assert_eq!(
        meta.get("generation_id").and_then(Value::as_str),
        Some(generation)
    );
    assert_eq!(
        meta.get("module_name").and_then(Value::as_str),
        Some(module_name)
    );
    assert_eq!(
        meta.get("tir_schema_version").and_then(Value::as_str),
        Some("0.0.8")
    );
    let tir_hash = themis_tir::tir_hash_record(&document).unwrap().to_value();
    assert_eq!(meta.get("tir_hash"), Some(&tir_hash));

    let exports = meta
        .get("export_table")
        .and_then(|t| t.get("exports"))
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(exports.len(), 1);
    assert_eq!(
        exports[0].get("native_symbol").and_then(Value::as_str),
        Some("themis_std_x2ecore_x2etypes__run_x5fone")
    );
    assert_eq!(
        exports[0].get("visibility").and_then(Value::as_str),
        Some("global")
    );

    let bindings = meta
        .get("symbol_bindings")
        .and_then(Value::as_array)
        .unwrap();
    let ids: Vec<&str> = bindings
        .iter()
        .map(|b| b.get("symbol_id").and_then(Value::as_str).unwrap())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(ids, sorted);
    let binding_of = |display: &str| {
        bindings
            .iter()
            .find(|b| b.get("display_name").and_then(Value::as_str) == Some(display))
            .and_then(|b| b.get("binding").and_then(Value::as_str))
    };
    assert_eq!(binding_of("run_one"), Some("global"));
    assert_eq!(binding_of("priv_helper"), Some("local"));

    let slots = meta
        .get("dispatch_slots")
        .and_then(Value::as_array)
        .unwrap();
    let slot_names: Vec<&str> = slots
        .iter()
        .map(|s| s.get("export_name").and_then(Value::as_str).unwrap())
        .collect();
    let mut sorted_slots = slot_names.clone();
    sorted_slots.sort();
    assert_eq!(slot_names, sorted_slots);
    assert_eq!(
        slots[0].get("slot_symbol").and_then(Value::as_str),
        Some("themis_slot_std_x2ecore_x2etypes__run_x5fone")
    );

    assert_eq!(meta.get("entry_grants"), Some(&Value::Array(Vec::new())));
    assert!(meta
        .get("runtime_checks")
        .and_then(Value::as_array)
        .is_some());

    let span_bytes = fs::read(format!("{}.span_table.json", out.display())).unwrap();
    let span_sha = themis_tir::sha256_hex(&span_bytes);
    assert_eq!(
        meta.get("span_table_sha256").and_then(Value::as_str),
        Some(span_sha.as_str())
    );

    assert_eq!(
        meta.get("provenance_symbol").and_then(Value::as_str),
        Some("themis_pv_std_x2ecore_x2etypes")
    );
    let provenance_bytes = fs::read(format!("{}.provenance.json", out.display())).unwrap();
    let provenance = extract_record(
        &object_bytes,
        b"{\"abi_profile_version\":\"0.0.1\",\"attestation\":",
        "build_provenance",
    );
    assert_eq!(provenance, provenance_bytes);
    assert_eq!(
        meta.get("provenance_len").and_then(Value::as_i64),
        Some(provenance_bytes.len() as i64)
    );

    let meta_sha = meta
        .get("meta_sha256")
        .and_then(Value::as_str)
        .expect("meta_sha256");
    let canonical = themis_tir::canonical_json(&without_meta_sha(&meta)).unwrap();
    assert_eq!(themis_tir::sha256_hex(&canonical), meta_sha);
}

#[test]
fn library_mode_rejects_themis_main_module() {
    let dir = TmpDir::new("reject-main");
    let source = write_file(dir.path(), "main.themis", MAIN_FIXTURE);
    let out = dir.path().join("lib.o");
    let output = run_build(&[
        "--lib",
        source.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
        "--source-root",
        dir.path().to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("BUILD-E-LIB-ENTRY"), "{stderr}");
    assert!(!out.exists());
}

#[test]
fn executable_mode_still_rejects_no_main_module() {
    let (dir, source, out) = positive_fixture("no-main-exe");
    let output = run_build(&[
        source.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
        "--source-root",
        dir.path().to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("BUILD-E-ENTRY"), "{stderr}");
}

#[test]
fn library_object_keeps_host_bound_call_undefined() {
    let dir = TmpDir::new("host-bound");
    let source = write_file(dir.path(), "clock.themis", CLOCK_FIXTURE);
    let out = dir.path().join("clock.o");
    let manifest = write_file(
        dir.path(),
        "bindings.json",
        "{\n  \"schema\": \"themis.host_bindings\",\n  \"schema_version\": \"0.0.2\",\n  \"abi_artifact_version\": \"0.3.0\",\n  \"bindings\": [{\"module_id\":\"std.time.clock\",\"function\":\"monotonic_ns\",\"host_symbol\":\"themis_rt_clock_monotonic\",\"signature\":{\"params\":[],\"result\":\"i64\"}}]\n}\n",
    );
    let output = run_build(&[
        "--lib",
        source.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
        "--source-root",
        dir.path().to_str().unwrap(),
        "--host-bindings",
        manifest.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let nm = nm_object(&out);
    let line = nm
        .lines()
        .find(|l| l.contains("_themis_rt_clock_monotonic"))
        .unwrap_or_else(|| panic!("no host symbol in nm:\n{nm}"));
    assert!(line.contains("undefined"), "{line}");
    assert!(line.contains("external"), "{line}");
    let file_out = Command::new("file").arg(&out).output().unwrap();
    let file_text = String::from_utf8_lossy(&file_out.stdout);
    assert!(
        file_text.contains("Mach-O 64-bit object arm64"),
        "{file_text}"
    );
    let ir = fs::read_to_string(format!("{}.ll", out.display())).unwrap();
    assert!(ir.contains("@themis_rt_clock_monotonic"), "{ir}");
}

#[test]
fn library_build_is_deterministic() {
    let (dir_a, source_a, out_a) = positive_fixture("det-a");
    let (dir_b, source_b, out_b) = positive_fixture("det-b");
    for (source, out, dir) in [
        (&source_a, &out_a, dir_a.path()),
        (&source_b, &out_b, dir_b.path()),
    ] {
        let output = run_build(&[
            "--lib",
            source.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
            "--source-root",
            dir.to_str().unwrap(),
        ]);
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let bytes_a = fs::read(&out_a).unwrap();
    let bytes_b = fs::read(&out_b).unwrap();
    let meta_a = extract_record(&bytes_a, b"{\"abi_profile_version\":", "module_meta");
    let meta_b = extract_record(&bytes_b, b"{\"abi_profile_version\":", "module_meta");
    assert_eq!(meta_a, meta_b);
    assert_eq!(
        themis_tir::sha256_hex(&meta_a),
        themis_tir::sha256_hex(&meta_b)
    );
    let parse_nm = |text: String| -> BTreeMap<String, String> {
        text.lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let _ = parts.next();
                let rest = parts.collect::<Vec<_>>();
                let symbol = rest.last().copied()?.to_string();
                Some((symbol, line.to_string()))
            })
            .collect()
    };
    assert_eq!(parse_nm(nm_object(&out_a)), parse_nm(nm_object(&out_b)));
    // Empirically the pinned clang emits byte-identical Mach-O objects for the
    // same inputs (no timestamp/path fields). Reopening condition: revisit
    // this full-byte equality if a future pinned clang embeds timestamps.
    assert_eq!(bytes_a, bytes_b);
}
