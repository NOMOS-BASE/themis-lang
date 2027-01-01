//! Build script for `themis-llvm`: compiles the `themis-host-runtime` crate
//! source into a static archive embedded in the `themis-build` driver, so the
//! native link step can provide the closed host runtime symbol set of ABI
//! section 3.4 without an external build step.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let host_runtime_dir = manifest_dir.join("..").join("host-runtime").join("src");
    let host_runtime_src = host_runtime_dir.join("lib.rs");
    // The archive is compiled directly with rustc, so Cargo does not track the
    // sibling modules on its own; list every module compiled into the crate or
    // an edit to resources.rs/macos.rs alone would leave a stale archive.
    for name in ["lib.rs", "macos.rs", "resources.rs", "scheduler.rs", "tls.rs"] {
        println!(
            "cargo:rerun-if-changed={}",
            host_runtime_dir.join(name).display()
        );
    }
    println!("cargo:rerun-if-changed=build.rs");

    let archive = out_dir.join("libthemis_host_runtime.a");
    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    // Production archive: opt-level=2 with one codegen unit gives the
    // measured runtime win (scheduler, host-buffer fallback, TCP; see
    // docs/design/runtime-performance-baseline.md) while keeping the archive
    // byte-deterministic for the fixed `libthemis_host_runtime.a` basename.
    // The archive is compiled directly by rustc; `llvm/src` (the TCB C9c
    // source digest) is unchanged by these build flags.
    let status = Command::new(&rustc)
        .arg("--crate-name")
        .arg("themis_host_runtime")
        .arg("--edition")
        .arg("2021")
        .arg("--crate-type")
        .arg("staticlib")
        .arg("-C")
        .arg("opt-level=2")
        .arg("-C")
        .arg("codegen-units=1")
        .arg("-o")
        .arg(&archive)
        .arg(&host_runtime_src)
        .status()
        .expect("spawn rustc for themis-host-runtime");
    if !status.success() {
        panic!("rustc failed building themis-host-runtime staticlib");
    }
}
