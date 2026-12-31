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
    let host_runtime_src = manifest_dir
        .join("..")
        .join("host-runtime")
        .join("src")
        .join("lib.rs");
    println!("cargo:rerun-if-changed={}", host_runtime_src.display());
    println!("cargo:rerun-if-changed=build.rs");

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
        .arg(&host_runtime_src)
        .status()
        .expect("spawn rustc for themis-host-runtime");
    if !status.success() {
        panic!("rustc failed building themis-host-runtime staticlib");
    }
}
