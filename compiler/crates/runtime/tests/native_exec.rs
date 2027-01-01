//! Native machine-code bridge integration test (WP-34).
//!
//! Builds real Mach-O executables from canonical TIR with `themis-build`
//! (LLVM backend) and executes them through `EvolutionRuntime`'s native
//! executable bridge. The test is macOS arm64-only because the native
//! toolchain pins Apple clang 21.0.0; elsewhere it compiles to no tests.
//!
//! The unit metadata (`module_id`, `generation_id`, `tir_hash`, `themis_main`
//! dispatch symbol) is decoded from the `themis.module_meta.v1` JSON embedded
//! in each executable, so the manifest and native object agree with the
//! actual native artifact rather than with hand-written identity.

#![cfg(all(target_arch = "aarch64", target_os = "macos"))]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use themis_runtime::evolution::*;
use themis_runtime::load_fixtures::{fixture_digest, manifest_for, slot};
use themis_vm::Value;

/// Canonical TIR 0.0.9 document with one `themis_main () -> i64` function.
/// The placeholders are replaced per generation.
const TIR_TEMPLATE: &str = r#"{"canonical_form_version":"0.0.9","module":{"aliasing":"tree_borrows","declarations":[{"function_id":"f0","kind":"fn","name":"__EXPORT__","symbol_id":"sym.native.exec.answer"}],"export_table":{"exports":[{"export_name":"__EXPORT__","kind":"fn","signature":{"params":[],"result":{"kind":"i64"}},"symbol_id":"sym.native.exec.answer","version":1}],"schema_version":"0.0.9"},"functions":[{"arguments":[],"coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},"display_name":"__EXPORT__","effects":[],"entry_block":"b0","generic_params":[],"id":"f0","regions":[{"blocks":[{"id":"b0","instructions":[{"id":"v0","kind":"const","type":{"kind":"i64"},"value":__VALUE__}],"terminator":{"kind":"return","value":"v0"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}],"signature":{"params":[],"result":{"kind":"i64"}},"symbol_id":"sym.native.exec.answer","visibility":"public"}],"generation_id":"__GENERATION__","metadata":{"compile_time_budgets":{"const_eval_fuel":{"limit":1000000,"source":"default"},"recursion_depth":{"limit":128,"source":"default"},"type_length":{"limit":1048576,"source":"default"}},"monomorphization_caps":{"build_time_seconds":{"limit":300,"source":"default"},"code_size_bytes":{"limit":67108864,"source":"default"},"instantiation_depth":{"limit":128,"source":"default"},"specializations_per_item":{"limit":1024,"source":"default"}},"specializations":[]},"module_id":"__MODULE__","module_name":"m"},"source_revision":"fixture:native-exec","tir_schema_version":"0.0.9"}"#;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "themis-native-exec-{}-{}-{}",
            label,
            std::process::id(),
            n
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        TempDir { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn themis_build_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("THEMIS_BUILD_BIN") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let compiler_dir = manifest_dir.parent()?.parent()?;
    for relative in ["target/debug/themis-build", "target/release/themis-build"] {
        let candidate = compiler_dir.join(relative);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn tir_document(module_id: &str, generation_id: &str, export_name: &str, value: i64) -> String {
    TIR_TEMPLATE
        .replace("__MODULE__", module_id)
        .replace("__GENERATION__", generation_id)
        .replace("__EXPORT__", export_name)
        .replace("__VALUE__", &value.to_string())
}

#[derive(Debug, Clone)]
struct EmbeddedMeta {
    module_id: String,
    generation_id: String,
    tir_hash: ShaRecord,
    target_symbol: String,
}

fn extract_string(text: &str, key: &str) -> Option<String> {
    let start = text.find(key)? + key.len();
    let rest = &text[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// Decode the `themis.module_meta.v1` JSON embedded in the native executable.
fn decode_embedded_meta(exe: &Path) -> EmbeddedMeta {
    let bytes = std::fs::read(exe).expect("read native executable");
    let needle = b"{\"abi_profile_version\":";
    let start = bytes
        .windows(needle.len())
        .position(|window| window == needle)
        .expect("native executable must embed themis.module_meta.v1");
    let rest = &bytes[start..];
    let end = rest
        .iter()
        .position(|byte| *byte == 0)
        .expect("module_meta JSON must be NUL-terminated");
    let meta = String::from_utf8_lossy(&rest[..end]).to_string();
    let module_id = extract_string(&meta, "\"module_id\":\"").expect("module_id in module_meta");
    let generation_id =
        extract_string(&meta, "\"generation_id\":\"").expect("generation_id in module_meta");
    let target_symbol =
        extract_string(&meta, "\"target_symbol\":\"").expect("target_symbol in module_meta");
    let hash_start = meta
        .find("\"tir_hash\":{")
        .expect("tir_hash in module_meta");
    let hash_section = &meta[hash_start..(hash_start + 300).min(meta.len())];
    let canonicalization_version = extract_string(hash_section, "\"canonicalization_version\":\"")
        .expect("tir_hash canonicalization_version");
    let hash_algorithm =
        extract_string(hash_section, "\"hash_algorithm\":\"").expect("tir_hash hash_algorithm");
    let digest = extract_string(hash_section, "\"digest\":\"").expect("tir_hash digest");
    EmbeddedMeta {
        module_id,
        generation_id,
        target_symbol,
        tir_hash: ShaRecord {
            canonicalization_version,
            hash_algorithm,
            digest,
        },
    }
}

/// Build a real native executable from canonical TIR with `themis-build`.
///
/// Returns `Ok(None)` when the pinned Apple clang toolchain is unavailable so
/// the test can skip on a host that cannot build native artifacts.
fn build_native_executable(
    themis_build: &Path,
    directory: &Path,
    module_id: &str,
    generation_id: &str,
    value: i64,
) -> Result<Option<(PathBuf, EmbeddedMeta)>, String> {
    let stem = generation_id.replace(['@', '.'], "_");
    let tir_path = directory.join(format!("{}.tir.json", stem));
    let exe_path = directory.join(format!("{}.exe", stem));
    std::fs::write(
        &tir_path,
        tir_document(module_id, generation_id, "themis_main", value),
    )
    .map_err(|error| format!("write TIR: {}", error))?;
    let output = Command::new(themis_build)
        .arg("--tir")
        .arg(&tir_path)
        .arg("-o")
        .arg(&exe_path)
        .current_dir(directory)
        .output()
        .map_err(|error| format!("cannot run themis-build: {}", error))?;
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() {
        if stderr.contains("BUILD-E-TOOLCHAIN-PIN") {
            eprintln!(
                "native_exec: skipping, pinned Apple clang toolchain unavailable: {}",
                stderr.trim()
            );
            return Ok(None);
        }
        return Err(format!(
            "themis-build failed ({}): {}",
            output.status, stderr
        ));
    }
    if !exe_path.is_file() {
        return Err("themis-build produced no executable".to_string());
    }
    let metadata = decode_embedded_meta(&exe_path);
    Ok(Some((exe_path, metadata)))
}

/// Build a real native library object (`themis-build --lib`) from canonical
/// TIR. The object embeds `themis.module_meta.v1` and exports the mangled
/// `themis_<module>__<export>` symbol; calling it in-process needs a safe
/// host-owned loader API because `themis-runtime` forbids `unsafe`.
fn build_native_library(
    themis_build: &Path,
    directory: &Path,
    module_id: &str,
    generation_id: &str,
    export_name: &str,
    value: i64,
) -> Result<Option<(PathBuf, EmbeddedMeta)>, String> {
    let stem = generation_id.replace(['@', '.'], "_");
    let tir_path = directory.join(format!("{}-lib.tir.json", stem));
    let object_path = directory.join(format!("{}-lib.o", stem));
    std::fs::write(
        &tir_path,
        tir_document(module_id, generation_id, export_name, value),
    )
    .map_err(|error| format!("write TIR: {}", error))?;
    let output = Command::new(themis_build)
        .arg("--lib")
        .arg("--tir")
        .arg(&tir_path)
        .arg("-o")
        .arg(&object_path)
        .current_dir(directory)
        .output()
        .map_err(|error| format!("cannot run themis-build: {}", error))?;
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() {
        if stderr.contains("BUILD-E-TOOLCHAIN-PIN") {
            eprintln!(
                "native_exec: skipping, pinned Apple clang toolchain unavailable: {}",
                stderr.trim()
            );
            return Ok(None);
        }
        return Err(format!(
            "themis-build --lib failed ({}): {}",
            output.status, stderr
        ));
    }
    if !object_path.is_file() {
        return Err("themis-build --lib produced no object".to_string());
    }
    let metadata = decode_embedded_meta(&object_path);
    Ok(Some((object_path, metadata)))
}

fn executable_unit(
    module_id: &str,
    generation_id: &str,
    export_name: &str,
    program: PathBuf,
    metadata: &EmbeddedMeta,
    tier: Tier,
) -> (ReloadableUnitManifest, UnitArtifact) {
    let mut manifest = manifest_for(
        module_id,
        generation_id,
        vec![slot(export_name, "themis_main")],
        '1',
    );
    manifest.tier = tier;
    manifest.carrier = Carrier::AotNative;
    manifest.bytecode_version = None;
    manifest.tir_hash = metadata.tir_hash.clone();
    let object = NativeObject {
        format_version: NATIVE_OBJECT_FORMAT_VERSION.to_string(),
        module_id: module_id.to_string(),
        generation_id: generation_id.to_string(),
        tir_hash: metadata.tir_hash.clone(),
        abi_profile: manifest.abi_profile.clone(),
        symbols: BTreeMap::from([(
            "themis_main".to_string(),
            NativeSymbol {
                params: Vec::new(),
                result: themis_bytecode::TypeToken::I64,
                implementation: NativeFunction::Executable(NativeExecutable {
                    program,
                    working_dir: None,
                }),
            },
        )]),
    };
    (manifest, UnitArtifact::Native(object))
}

#[test]
fn native_executable_bridge_runs_llvm_generated_code() {
    let Some(themis_build) = themis_build_path() else {
        eprintln!("native_exec: skipping, themis-build binary not found; set THEMIS_BUILD_BIN or build -p themis-llvm --bin themis-build");
        return;
    };
    let directory = TempDir::new("llvm");
    let module = "m.native.llvm";
    let g1 = "m.native.llvm@g1";
    let g2 = "m.native.llvm@g2";
    let g3 = "m.native.llvm@g3";

    let built1 = match build_native_executable(&themis_build, &directory.path, module, g1, 1) {
        Ok(Some(value)) => value,
        Ok(None) => return,
        Err(error) => panic!("build g1: {}", error),
    };
    let built2 = match build_native_executable(&themis_build, &directory.path, module, g2, 2) {
        Ok(Some(value)) => value,
        Ok(None) => return,
        Err(error) => panic!("build g2: {}", error),
    };
    let built3 = match build_native_executable(&themis_build, &directory.path, module, g3, 3) {
        Ok(Some(value)) => value,
        Ok(None) => return,
        Err(error) => panic!("build g3: {}", error),
    };

    for (exe, meta) in [
        (&built1.0, &built1.1),
        (&built2.0, &built2.1),
        (&built3.0, &built3.1),
    ] {
        assert_eq!(meta.module_id, module, "embedded module_id");
        assert!(
            meta.generation_id.starts_with(module),
            "embedded generation_id"
        );
        assert_eq!(
            meta.target_symbol, "themis_main",
            "embedded dispatch symbol"
        );
        assert_eq!(meta.tir_hash.hash_algorithm, "sha-256");
        assert_eq!(meta.tir_hash.digest.len(), 64);
        // Execute the artifact directly first: a real Mach-O process returning
        // the value through the OS exit status.
        let direct = Command::new(exe).output().expect("run native executable");
        let expected = if exe == &built1.0 {
            1
        } else if exe == &built2.0 {
            2
        } else {
            3
        };
        assert_eq!(direct.status.code(), Some(expected));
    }

    let (m1, a1) = executable_unit(module, g1, "run", built1.0.clone(), &built1.1, Tier::L2);
    let (m2, a2) = executable_unit(module, g2, "run", built2.0.clone(), &built2.1, Tier::L2);
    let (m3, a3) = executable_unit(module, g3, "run", built3.0.clone(), &built3.1, Tier::L2);

    let mut rt = EvolutionRuntime::new(fixture_digest('b'));
    rt.load_unit(&m1, a1).expect("load LLVM-generated g1");
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(1)));
    let frame = rt.enter(module, "run").expect("enter g1 frame");
    assert_eq!(frame.invoke(&[]), Ok(Value::I64(1)));

    rt.replace_unit(&m2, a2, None)
        .expect("replace with LLVM-generated g2");
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(2)));
    // The live frame is pinned to @g1 and still executes the old Mach-O.
    assert_eq!(frame.invoke(&[]), Ok(Value::I64(1)));

    let report = rt.reachability_report(module, g1).expect("report g1");
    assert!(!report.reclaimable);
    assert_eq!(report.reachable_resources.len(), 1);
    let error = rt.unload(module, g1).expect_err("unload blocked by frame");
    assert_eq!(error.code, EvolutionErrorCode::Reachable);

    rt.release_handle(frame.handle_id()).expect("release frame");
    drop(frame);
    let quiesce = rt.quiesce(module, g1).expect("quiesce g1");
    assert!(quiesce.accepted);
    assert_eq!(quiesce.quiescence_level, QuiescenceLevel::Version);
    rt.unload(module, g1).expect("unload g1");
    assert!(rt.is_generation_reclaimed(module, g1));

    // Load a third generation and roll back to @g2; both execute the real
    // native executables.
    rt.replace_unit(&m3, a3, None)
        .expect("load LLVM-generated g3");
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(3)));
    let rolled = rt.rollback(module).expect("rollback to g2");
    assert_eq!(rolled.current.name, g2);
    assert_eq!(rolled.previous.name, g3);
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(2)));

    let evidence = rt.runtime_evidence();
    assert!(evidence
        .module_generations
        .iter()
        .all(|generation| generation.carrier == Carrier::AotNative && generation.tier == Tier::L2));
    assert!(evidence
        .rollback_events
        .iter()
        .any(|event| event.result == RollbackResultKind::Succeeded));
    evidence.validate_shape().expect("evidence shape");
}

#[test]
fn native_library_object_exposes_module_meta_and_export_symbol() {
    let Some(themis_build) = themis_build_path() else {
        eprintln!("native_exec: skipping, themis-build binary not found");
        return;
    };
    let directory = TempDir::new("lib");
    let module = "m.native.lib";
    let generation = "m.native.lib@g1";
    let built =
        match build_native_library(&themis_build, &directory.path, module, generation, "run", 5) {
            Ok(Some(value)) => value,
            Ok(None) => return,
            Err(error) => panic!("build native library: {}", error),
        };
    let (object, metadata) = built;
    assert_eq!(metadata.module_id, module);
    assert_eq!(metadata.generation_id, generation);
    assert_eq!(
        metadata.target_symbol, "themis_m_x2enative_x2elib__run",
        "mangled export symbol from themis.module_meta.v1"
    );
    assert_eq!(metadata.tir_hash.digest.len(), 64);
    let object_bytes = std::fs::read(&object).expect("read native object");
    let needle = b"{\"abi_profile_version\":";
    assert!(
        object_bytes
            .windows(needle.len())
            .any(|window| window == needle),
        "library object must embed themis.module_meta.v1"
    );
    let nm = Command::new("/usr/bin/nm")
        .arg("-g")
        .arg(&object)
        .output()
        .expect("run nm on native object");
    assert!(
        nm.status.success(),
        "nm failed: {}",
        String::from_utf8_lossy(&nm.stderr)
    );
    let symbols = String::from_utf8_lossy(&nm.stdout);
    assert!(
        symbols.contains(&metadata.target_symbol),
        "native object must export the module_meta target symbol; nm output:\n{}",
        symbols
    );
}
