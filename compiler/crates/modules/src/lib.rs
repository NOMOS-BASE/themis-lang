// SPDX-License-Identifier: Apache-2.0

//! `themis-modules`: first-increment module/import resolution for Themis.
//!
//! Scope of this prototype (stage 2 of `docs/design/module-import-resolution.md`):
//!
//! - explicit imports `import "STABLE.MODULE.ID" as alias` in a module header;
//! - a module table built from a prototype `themis.manifest.json` `modules`
//!   map or a deterministic directory scan of module headers;
//! - strict visibility: only `export version N ...` declarations of the target
//!   module are reachable through an alias; private names are rejected;
//! - no implicit cross-module globals: unqualified names never resolve to
//!   another module's declarations;
//! - deterministic graph resolution (duplicate IDs, missing modules, self
//!   import, duplicate import, alias collisions, cycles and entry selection are
//!   diagnosed);
//! - stage 2a interface extraction: one canonical `themis.module_interface.v1`
//!   record and hash per reachable module, independent of private bodies; the
//!   linker decides visibility from these interfaces and the prototype manifest
//!   may pin an expected interface hash (exact equality, fail closed);
//! - **merged lowering**: the reachable modules are linked into one synthetic
//!   Themis module and compiled by the existing single-module pipeline. This
//!   is not separate compilation and does not use the ABI external-symbol /
//!   dispatch-slot external-reference design.
//!
//! Limits are listed in `docs/module-imports.md`.

mod diag;
pub mod graph;
pub mod interface;
mod merge;
mod permodule;
mod plan;
mod split;

use std::path::Path;

pub use diag::{diagnostic, file_span, sort_diagnostics};
pub use graph::{
    is_valid_module_id, link_workspace, link_workspace_from_sources, LinkedWorkspace, ModuleFacts,
    SourceModule,
};
pub use interface::{
    extract_module_interface, verify_interface_json, verify_interface_record, ExportKind,
    InterfaceHash, ModuleInterface, TypeExport, ValueExport, VerifiedInterface,
    ABI_PROFILE_VERSION, INTERFACE_CANONICALIZATION_VERSION, INTERFACE_HASH_ALGORITHM,
    MODULE_INTERFACE_SCHEMA_VERSION, TARGET_TRIPLE,
};
pub use permodule::{build_per_module_tir, per_module_tir_for};
pub use plan::{
    build_plan_json, build_plan_v2_json, build_plan_v2_value, build_plan_value,
    package_build_record_hash_value, package_build_record_json, package_build_record_value,
    verify_module_tir_set, PackageBuildRecordInputs,
};
pub use split::{split_per_module_tir, ModuleTirSet};
use themis_parser::Diagnostic;
use themis_tir::Value;

/// Result of a workspace check (`themis-build --workspace DIR --check`).
pub struct CheckWorkspace {
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
    /// Reachable module IDs in deterministic build order when resolution
    /// succeeded, even if checking failed.
    pub module_ids: Vec<String>,
    pub entry_id: Option<String>,
    pub linked: Option<LinkedWorkspace>,
}

/// Result of a workspace lowering (`themis-build --workspace DIR ...`).
pub struct LowerWorkspace {
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub internal_error: Option<String>,
    pub tir: Option<Value>,
    pub tir_json: Option<String>,
    pub module_ids: Vec<String>,
    pub entry_id: Option<String>,
    pub linked: Option<LinkedWorkspace>,
    /// Opaque build-plan summary used in the driver's success line.
    pub plan_hash: Option<String>,
}

/// Extract the canonical interface of every reachable module in dependency
/// order. This runs the same resolution and link phase as `link_workspace`
/// (including strict visibility and manifest interface pins); it is the entry
/// point behind `themis-interface workspace`.
pub fn extract_workspace_interfaces(
    input: &Path,
    entry: Option<&str>,
) -> Result<std::collections::BTreeMap<String, ModuleInterface>, Vec<Diagnostic>> {
    let linked = link_workspace(input, entry)?;
    Ok(linked.interfaces)
}

/// Canonical text of the linked synthetic single module. This is the
/// selfhost-bridge projection: a single ordinary module that a consumer which
/// only parses single-module sources can compile. It is not a source-level
/// import implementation.
pub fn merged_source(linked: &LinkedWorkspace) -> String {
    themis_parser::canonical_text(&linked.merged)
}

fn link_error_check(mut diagnostics: Vec<Diagnostic>, entry: Option<&str>) -> CheckWorkspace {
    sort_diagnostics(&mut diagnostics);
    CheckWorkspace {
        ok: false,
        diagnostics,
        module_ids: Vec::new(),
        entry_id: entry.map(|value| value.to_string()),
        linked: None,
    }
}

/// Type check an already linked workspace's merged module and package the
/// result as a [`CheckWorkspace`].
fn check_linked(linked: LinkedWorkspace) -> CheckWorkspace {
    let result = themis_typeck::check_module(&linked.merged);
    let mut diagnostics = result.diagnostics;
    sort_diagnostics(&mut diagnostics);
    CheckWorkspace {
        ok: diagnostics.is_empty(),
        diagnostics,
        module_ids: linked.order.clone(),
        entry_id: Some(linked.entry_id.clone()),
        linked: Some(linked),
    }
}

/// Parse, resolve and link a workspace, then run the existing type checker on
/// the merged module.
pub fn check_workspace(input: &Path, entry: Option<&str>) -> CheckWorkspace {
    match link_workspace(input, entry) {
        Err(diagnostics) => link_error_check(diagnostics, entry),
        Ok(linked) => check_linked(linked),
    }
}

/// Check a workspace resolved from external module sources (the package
/// module table) instead of directory discovery or the prototype manifest.
pub fn check_workspace_from_sources(
    root: &Path,
    entry: Option<&str>,
    sources: &[SourceModule],
) -> CheckWorkspace {
    match link_workspace_from_sources(root, entry, sources) {
        Err(diagnostics) => link_error_check(diagnostics, entry),
        Ok(linked) => check_linked(linked),
    }
}

/// Lower an already checked workspace to one merged TIR document.
fn lower_checked(check: CheckWorkspace) -> LowerWorkspace {
    let module_ids = check.module_ids.clone();
    let entry_id = check.entry_id.clone();
    if !check.ok {
        return LowerWorkspace {
            ok: false,
            diagnostics: check.diagnostics,
            internal_error: None,
            tir: None,
            tir_json: None,
            module_ids,
            entry_id,
            linked: check.linked,
            plan_hash: None,
        };
    }
    let Some(linked) = check.linked else {
        return LowerWorkspace {
            ok: false,
            diagnostics: check.diagnostics,
            internal_error: Some("check succeeded without a linked workspace".to_string()),
            tir: None,
            tir_json: None,
            module_ids,
            entry_id,
            linked: None,
            plan_hash: None,
        };
    };
    let revision = format!(
        "sha256:{}",
        themis_tir::sha256_hex(themis_parser::canonical_text(&linked.merged).as_bytes())
    );
    let outcome = themis_tir_lower::lower_module_with_revision(&linked.merged, &revision);
    if !outcome.ok {
        let internal_error = outcome.internal_error.or_else(|| {
            outcome
                .diagnostics
                .first()
                .map(|first| format!("{}: {}", first.code, first.actual))
        });
        let mut diagnostics = outcome.diagnostics;
        sort_diagnostics(&mut diagnostics);
        return LowerWorkspace {
            ok: false,
            diagnostics,
            internal_error,
            tir: None,
            tir_json: None,
            module_ids,
            entry_id,
            linked: Some(linked),
            plan_hash: None,
        };
    }
    let tir_json = outcome.tir_json.clone();
    let plan_source = canonical_plan(&linked);
    let plan_hash = Some(format!(
        "sha256:{}",
        themis_tir::sha256_hex(plan_source.as_bytes())
    ));
    LowerWorkspace {
        ok: true,
        diagnostics: Vec::new(),
        internal_error: None,
        tir: outcome.tir,
        tir_json,
        module_ids,
        entry_id,
        linked: Some(linked),
        plan_hash,
    }
}

/// Parse, resolve, link, type check and lower a workspace to one merged TIR
/// document. The document is byte-identical to what `themis-lower` produces
/// for the merged module and is deterministic for identical inputs.
pub fn lower_workspace(input: &Path, entry: Option<&str>) -> LowerWorkspace {
    lower_checked(check_workspace(input, entry))
}

/// Lower a workspace resolved from external module sources (the package
/// module table) to one merged TIR document.
pub fn lower_workspace_from_sources(
    root: &Path,
    entry: Option<&str>,
    sources: &[SourceModule],
) -> LowerWorkspace {
    lower_checked(check_workspace_from_sources(root, entry, sources))
}

/// Deterministic textual build-plan projection for the prototype: module IDs
/// in topological order, each with its source path, direct import IDs sorted,
/// and the entry ID. (A canonical JSON `themis.build_plan.v1` record is a
/// later stage; this projection is only a stable summary for provenance.)
pub fn canonical_plan(linked: &LinkedWorkspace) -> String {
    let mut out = String::new();
    out.push_str("themis.build_plan.prototype.v0\n");
    out.push_str(&format!("entry\t{}\n", linked.entry_id));
    for id in &linked.order {
        let module = &linked.modules[id];
        let mut imports: Vec<String> = module
            .imports
            .iter()
            .map(|import| themis_parser::string_literal_value(&import.module_id.name))
            .collect();
        imports.sort();
        let display = linked
            .displays
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.clone());
        out.push_str(&format!(
            "module\t{}\t{}\t{}\n",
            id,
            display,
            if imports.is_empty() {
                "-".to_string()
            } else {
                imports.join(",")
            }
        ));
    }
    out
}
