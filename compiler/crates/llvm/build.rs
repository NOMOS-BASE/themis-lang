//! Build script for `themis-llvm`: compiles the `themis-host-runtime` crate
//! source into a static archive embedded in the `themis-build` driver, so the
//! native link step can provide the closed host runtime symbol set of ABI
//! section 3.4 without an external build step.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let host_runtime_src = manifest_dir
        .join("..")
        .join("host-runtime")
        .join("src")
        .join("lib.rs");
    println!("cargo:rerun-if-changed={}", host_runtime_src.display());
    println!("cargo:rerun-if-changed=build.rs");

    // Rust `#[no_mangle] fn _themis_rt_init` gets Darwin's leading underscore
    // prepended and becomes the Mach-O symbol `__themis_rt_init`, while ABI
    // section 3.4 names the Mach-O symbol `_themis_rt_init` (C identifier
    // `themis_rt_init`). Adapt the exported identifiers in a build-time copy so
    // the linked archive exports exactly the ABI names. Reopening condition:
    // rename the `#[no_mangle]` functions in themis-host-runtime itself and
    // delete this adaptation.
    let source = fs::read_to_string(&host_runtime_src).expect("read host-runtime source");
    let adapted = source.replace("_themis_rt_", "themis_rt_");
    let adapted_src = out_dir.join("host_runtime_adapted.rs");
    fs::write(&adapted_src, adapted).expect("write adapted host-runtime source");

    let archive = out_dir.join("libthemis_host_runtime.a");
    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let status = Command::new(&rustc)
        .arg("--crate-name")
        .arg("themis_host_runtime")
        .arg("--edition")
        .arg("2021")
        .arg("--crate-type")
        .arg("staticlib")
        .arg("-C")
        .arg("opt-level=0")
        .arg("-o")
        .arg(&archive)
        .arg(&adapted_src)
        .status()
        .expect("spawn rustc for themis-host-runtime");
    if !status.success() {
        panic!("rustc failed building themis-host-runtime staticlib");
    }
}
