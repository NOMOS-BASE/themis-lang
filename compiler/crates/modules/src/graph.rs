// SPDX-License-Identifier: Apache-2.0

//! Workspace loading, module table construction, import validation and
//! deterministic module-graph ordering (stage 2 prototype of
//! `docs/design/module-import-resolution.md`).
//!
//! Resolution rules implemented here:
//! - a module is identified only by the decoded `id "..."` header string;
//! - `themis.manifest.json` (prototype schema 1.1 shape) may list
//!   `modules: [{id, path}]` (or an object `{id: path}`); without a manifest
//!   the driver scans `src/**/*.themis` (or `**/*.themis` when there is no
//!   `src/` directory);
//! - duplicate module IDs, malformed IDs/paths, import declarations on a
//!   module that is not exported by a reachable module, missing targets,
//!   self imports, duplicate imports, alias collisions and cycles are errors;
//! - the module graph is the transitive closure of declared imports from the
//!   entry module; unimported modules are not compiled;
//! - topological order is dependencies first with module ID ascending as the
//!   tie-break, independent of file order and import declaration order.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use themis_parser::{
    parse_module, Diagnostic, Exportable, Expr, ExprKind, HandlerClause, Item, Json, Module,
    Pattern, Span, Stmt,
};

use crate::diag::{diagnostic, file_span, sort_diagnostics};

#[derive(Debug, Clone, Default)]
pub struct ModuleFacts {
    /// All top-level value names: functions, constants, capabilities, enum
    /// variants and impl/effect operation names are NOT included (only the
    /// module import surface cares about top-level declarations).
    pub values: BTreeSet<String>,
    /// All top-level type names (records, enums, traits).
    pub types: BTreeSet<String>,
    /// Enum name -> variant names, for every enum declared in the module.
    pub variants: BTreeMap<String, Vec<String>>,
    /// Capability declarations by name.
    pub capabilities: BTreeSet<String>,
    /// Local binding names anywhere in the module (parameters, let bindings,
    /// pattern bindings); an import alias may not collide with one.
    pub local_names: BTreeSet<String>,
    /// True when the module exports `fn themis_main`. Entry selection uses
    /// this structural fact; the exported surface is otherwise owned by
    /// `ModuleInterface`.
    pub exports_main: bool,
}

/// Pure name sets for existence/private classification. Whether a declaration
/// is *visible* is decided by the extracted `ModuleInterface`, not by these
/// sets.

pub fn is_valid_module_id(id: &str) -> bool {
    let mut chars = id.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-')
}

pub fn module_facts(module: &Module) -> ModuleFacts {
    let mut facts = ModuleFacts::default();
    for item in &module.items {
        collect_facts_item(item, &mut facts);
    }
    for item in &module.items {
        collect_local_names_item(item, &mut facts.local_names);
    }
    facts
}

fn collect_facts_item(item: &Item, facts: &mut ModuleFacts) {
    match item {
        Item::Fn(f) => {
            facts.values.insert(f.name.name.clone());
        }
        Item::Const(c) => {
            facts.values.insert(c.name.name.clone());
        }
        Item::Capability(c) => {
            facts.values.insert(c.name.name.clone());
            facts.capabilities.insert(c.name.name.clone());
        }
        Item::Record(r) => {
            facts.types.insert(r.name.name.clone());
        }
        Item::Enum(e) => {
            facts.types.insert(e.name.name.clone());
            let variants: Vec<String> = e.variants.iter().map(|v| v.name.name.clone()).collect();
            for variant in &variants {
                facts.values.insert(variant.clone());
            }
            facts.variants.insert(e.name.name.clone(), variants);
        }
        Item::Trait(t) => {
            facts.types.insert(t.name.name.clone());
        }
        Item::Export(export) => match &export.declaration {
            Exportable::Fn(f) => {
                facts.values.insert(f.name.name.clone());
                if f.name.name == "themis_main" {
                    facts.exports_main = true;
                }
            }
            Exportable::Const(c) => {
                facts.values.insert(c.name.name.clone());
            }
            Exportable::Capability(c) => {
                facts.values.insert(c.name.name.clone());
                facts.capabilities.insert(c.name.name.clone());
            }
            Exportable::Record(r) => {
                facts.types.insert(r.name.name.clone());
            }
            Exportable::Enum(e) => {
                facts.types.insert(e.name.name.clone());
                let variants: Vec<String> =
                    e.variants.iter().map(|v| v.name.name.clone()).collect();
                for variant in &variants {
                    facts.values.insert(variant.clone());
                }
                facts.variants.insert(e.name.name.clone(), variants);
            }
        },
        Item::LowLevel { items, .. } => {
            for inner in items {
                collect_facts_item(inner, facts);
            }
        }
        Item::Impl(_) | Item::Grant(_) | Item::Effect(_) => {}
    }
}

// ---------------------------------------------------------------------------
// Local binding names (for alias collision checks)
// ---------------------------------------------------------------------------

fn collect_local_names_item(item: &Item, names: &mut BTreeSet<String>) {
    match item {
        Item::Fn(f) => collect_local_names_fn(f, names),
        Item::Impl(decl) => {
            for method in &decl.items {
                collect_local_names_fn(method, names);
            }
        }
        Item::Const(c) => collect_local_names_expr(&c.value, names),
        Item::Export(export) => match &export.declaration {
            Exportable::Fn(f) => collect_local_names_fn(f, names),
            Exportable::Const(c) => collect_local_names_expr(&c.value, names),
            _ => {}
        },
        Item::LowLevel { items, .. } => {
            for inner in items {
                collect_local_names_item(inner, names);
            }
        }
        _ => {}
    }
}

fn collect_local_names_fn(f: &themis_parser::FnDecl, names: &mut BTreeSet<String>) {
    for param in &f.params {
        names.insert(param.name.name.clone());
    }
    collect_local_names_stmts(&f.body, names);
}

fn collect_local_names_stmts(stmts: &[Stmt], names: &mut BTreeSet<String>) {
    for stmt in stmts {
        match stmt {
            Stmt::Let { name, value, .. } => {
                names.insert(name.name.clone());
                collect_local_names_expr(value, names);
            }
            Stmt::Assign { value, .. } => collect_local_names_expr(value, names),
            Stmt::Ret { value, .. } => collect_local_names_expr(value, names),
            Stmt::Scope {
                name, cancel, body, ..
            } => {
                names.insert(name.name.clone());
                if let Some(cancel) = cancel {
                    names.insert(cancel.name.clone());
                }
                collect_local_names_stmts(body, names);
            }
            Stmt::Task { name, body, .. } => {
                names.insert(name.name.clone());
                collect_local_names_stmts(body, names);
            }
            Stmt::Region {
                name, alloc, body, ..
            } => {
                names.insert(name.name.clone());
                names.insert(alloc.name.clone());
                collect_local_names_stmts(body, names);
            }
            Stmt::Checkpoint { token, .. } => {
                names.insert(token.name.clone());
            }
            Stmt::Expr { expr, .. } => collect_local_names_expr(expr, names),
            Stmt::DetachedTask { name, body, .. } => {
                names.insert(name.name.clone());
                collect_local_names_stmts(body, names);
            }
            Stmt::Load { .. } | Stmt::Unload { .. } => {}
        }
    }
}

fn collect_local_names_expr(expr: &Expr, names: &mut BTreeSet<String>) {
    match &expr.kind {
        ExprKind::Ident(_)
        | ExprKind::Int { .. }
        | ExprKind::Float { .. }
        | ExprKind::String { .. }
        | ExprKind::Bool(_)
        | ExprKind::Unit => {}
        ExprKind::BinOp { lhs, rhs, .. } => {
            collect_local_names_expr(lhs, names);
            collect_local_names_expr(rhs, names);
        }
        ExprKind::Not { expr }
        | ExprKind::Move { expr }
        | ExprKind::Paren { inner: expr }
        | ExprKind::Declassify { expr }
        | ExprKind::Resume { value: expr }
        | ExprKind::Borrow { target: expr, .. } => collect_local_names_expr(expr, names),
        ExprKind::Tuple(items) | ExprKind::ArrayLit(items) => {
            for item in items {
                collect_local_names_expr(item, names);
            }
        }
        ExprKind::RecordLit(fields) => {
            for field in fields {
                collect_local_names_expr(&field.value, names);
            }
        }
        ExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            collect_local_names_expr(cond, names);
            collect_local_names_expr(then_branch, names);
            collect_local_names_expr(else_branch, names);
        }
        ExprKind::Match { scrutinee, arms } => {
            collect_local_names_expr(scrutinee, names);
            for arm in arms {
                collect_local_names_pattern(&arm.pattern, names);
                collect_local_names_expr(&arm.body, names);
            }
        }
        ExprKind::Atomic { inner } => collect_local_names_expr(inner, names),
        ExprKind::Alloc { .. } => {}
        ExprKind::Load { .. } => {}
        ExprKind::Store { value, .. } => collect_local_names_expr(value, names),
        ExprKind::Cas {
            expected, desired, ..
        } => {
            collect_local_names_expr(expected, names);
            collect_local_names_expr(desired, names);
        }
        ExprKind::Dispatch { args, .. } => {
            for arg in args {
                collect_local_names_expr(arg, names);
            }
        }
        ExprKind::Field { base, .. } => collect_local_names_expr(base, names),
        ExprKind::Call { callee, args } => {
            collect_local_names_expr(callee, names);
            for arg in args {
                collect_local_names_expr(arg, names);
            }
        }
        ExprKind::Handler { body, clauses } => {
            collect_local_names_expr(body, names);
            for clause in clauses {
                match clause {
                    HandlerClause::Return { binding, body, .. } => {
                        names.insert(binding.name.clone());
                        collect_local_names_expr(body, names);
                    }
                    HandlerClause::Op { params, body, .. } => {
                        for param in params {
                            names.insert(param.name.clone());
                        }
                        collect_local_names_expr(body, names);
                    }
                }
            }
        }
        ExprKind::Perform { args, .. } => {
            for arg in args {
                collect_local_names_expr(arg, names);
            }
        }
    }
    if let Some(ext) = &expr.ext {
        match ext {
            themis_parser::ExprExt::Propagate { operand } => {
                collect_local_names_expr(operand, names)
            }
            themis_parser::ExprExt::ConvertTo { operand, .. } => {
                collect_local_names_expr(operand, names)
            }
            themis_parser::ExprExt::Panic { operand, .. } => {
                collect_local_names_expr(operand, names)
            }
            themis_parser::ExprExt::Attenuate { .. } => {}
        }
    }
}

fn collect_local_names_pattern(pattern: &Pattern, names: &mut BTreeSet<String>) {
    match pattern {
        Pattern::Ident { name } => {
            names.insert(name.name.clone());
        }
        Pattern::Variant { payload, .. } => {
            for sub in payload {
                collect_local_names_pattern(sub, names);
            }
        }
        Pattern::Record { fields, .. } => {
            for field in fields {
                collect_local_names_pattern(&field.pattern, names);
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Workspace loading
// ---------------------------------------------------------------------------

struct ParsedModule {
    id: String,
    display: String,
    module: Module,
    facts: ModuleFacts,
    /// Optional manifest-pinned interface hash for this module. Directory
    /// scans have no pin.
    interface_hash: Option<crate::interface::InterfaceHash>,
}

struct ManifestEntry {
    id: String,
    path: String,
    interface_hash: Option<crate::interface::InterfaceHash>,
}

struct LoadedWorkspace {
    root: PathBuf,
    manifest: Option<String>,
    modules: Vec<ParsedModule>,
}

/// A linked workspace: reachable modules in deterministic topological order
/// plus the single merged module produced for the existing checker/lowerer.
pub struct LinkedWorkspace {
    pub root: PathBuf,
    pub manifest: Option<String>,
    pub entry_id: String,
    /// Reachable module IDs, dependencies first, module ID ascending on ties.
    pub order: Vec<String>,
    pub modules: BTreeMap<String, Module>,
    pub facts: BTreeMap<String, ModuleFacts>,
    pub displays: BTreeMap<String, String>,
    /// Canonical exported interfaces, one per reachable module.
    pub interfaces: BTreeMap<String, crate::interface::ModuleInterface>,
    /// Deterministic linked-name prefix per module (empty for the entry
    /// module). Used by the per-module TIR splitter.
    pub prefixes: BTreeMap<String, String>,
    pub merged: Module,
}

/// One module source supplied by an external resolver (the package module
/// table). The workspace loader parses the file, checks the header module ID
/// against `id`, applies duplicate-ID checks and then resolves imports exactly
/// as for a directory-scan/prototype-manifest workspace.
#[derive(Debug, Clone)]
pub struct SourceModule {
    pub id: String,
    pub path: PathBuf,
    /// Deterministic display name used in diagnostics and build-plan `source`.
    pub display: String,
    /// Optional exact interface-hash pin; package manifest schema 1.1 has no
    /// per-module pins, so this is `None` for package module tables.
    pub interface_hash: Option<crate::interface::InterfaceHash>,
}

fn load_sources(sources: &[SourceModule]) -> Result<LoadedWorkspace, Vec<Diagnostic>> {
    let mut modules: Vec<ParsedModule> = Vec::new();
    let mut parse_diags: Vec<Diagnostic> = Vec::new();
    let mut seen_ids: BTreeMap<String, (String, Span)> = BTreeMap::new();
    for source in sources {
        if !is_valid_module_id(&source.id) {
            parse_diags.push(diagnostic(
                "MOD-ERR-IMPORT-ID",
                &file_span(&source.display),
                vec!["a module ID matching [A-Za-z0-9][A-Za-z0-9._-]*".to_string()],
                format!("\"{}\"", source.id),
                vec![
                    "module IDs are ASCII and are the only source-level module reference key"
                        .to_string(),
                ],
                Vec::new(),
            ));
            continue;
        }
        if let Some((first_display, first_span)) = seen_ids.get(&source.id) {
            parse_diags.push(diagnostic(
                "MOD-ERR-DUPLICATE-ID",
                &file_span(&source.display),
                vec!["unique module IDs in the resolved module table".to_string()],
                format!("duplicate module ID \"{}\"", source.id),
                vec![format!(
                    "module ID \"{}\" is also declared by `{}`; module IDs are globally unique in one build plan",
                    source.id, first_display
                )],
                vec![first_span.clone()],
            ));
            continue;
        }
        let module = match parse_source(&source.path, &source.display) {
            Ok(module) => module,
            Err(mut diags) => {
                parse_diags.append(&mut diags);
                continue;
            }
        };
        let header_id = themis_parser::string_literal_value(&module.id.name);
        if header_id != source.id {
            parse_diags.push(diagnostic(
                "MOD-ERR-ID-MISMATCH",
                &module.id.span,
                vec![format!("module id \"{}\"", source.id)],
                format!("module id \"{}\"", header_id),
                vec![format!(
                    "the resolved module table maps module ID `{}` to `{}`; the file header must declare the same stable identity",
                    source.id, source.display
                )],
                Vec::new(),
            ));
            continue;
        }
        let facts = module_facts(&module);
        seen_ids.insert(
            source.id.clone(),
            (source.display.clone(), module.id.span.clone()),
        );
        modules.push(ParsedModule {
            id: source.id.clone(),
            display: source.display.clone(),
            module,
            facts,
            interface_hash: source.interface_hash.clone(),
        });
    }
    if !parse_diags.is_empty() {
        sort_diagnostics(&mut parse_diags);
        return Err(parse_diags);
    }
    Ok(LoadedWorkspace {
        root: PathBuf::from("."),
        manifest: Some("themis.manifest.json".to_string()),
        modules,
    })
}

/// Resolve and link a workspace from module sources supplied by an external
/// resolver (a `themis.package_module_table.v1` produced by `themis-pkg`).
/// Source files are read only from the supplied paths; header IDs are checked
/// against the resolved module table before import resolution.
pub fn link_workspace_from_sources(
    root: &Path,
    entry: Option<&str>,
    sources: &[SourceModule],
) -> Result<LinkedWorkspace, Vec<Diagnostic>> {
    let mut loaded = load_sources(sources)?;
    loaded.root = root.to_path_buf();
    link_loaded(loaded, entry)
}

fn read_utf8(path: &Path, display: &str) -> Result<String, Diagnostic> {
    fs::read_to_string(path).map_err(|error| {
        diagnostic(
            "MOD-ERR-IO",
            &file_span(display),
            vec!["a readable UTF-8 Themis source file".to_string()],
            format!("cannot read `{}`: {}", display, error),
            vec!["the workspace driver reads every declared or scanned module file".to_string()],
            Vec::new(),
        )
    })
}

fn valid_rel_path(path: &str) -> bool {
    !path.is_empty()
        && path.is_ascii()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains(':')
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn parse_source(path: &Path, display: &str) -> Result<Module, Vec<Diagnostic>> {
    let source = read_utf8(path, display).map_err(|error| vec![error])?;
    let parsed = parse_module(source.as_bytes(), display);
    if parsed.ok && parsed.diagnostics.is_empty() {
        return parsed.module.ok_or_else(|| {
            vec![diagnostic(
                "MOD-ERR-IO",
                &file_span(display),
                vec!["a parsed module".to_string()],
                format!("`{}` produced no module", display),
                Vec::new(),
                Vec::new(),
            )]
        });
    }
    Err(parsed.diagnostics)
}

fn collect_themis_files(
    dir: &Path,
    root: &Path,
    out: &mut Vec<(PathBuf, String)>,
) -> std::io::Result<()> {
    let mut entries: Vec<fs::DirEntry> =
        fs::read_dir(dir)?.filter_map(|entry| entry.ok()).collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let file_type = entry.file_type()?;
        let path = entry.path();
        if file_type.is_dir() {
            collect_themis_files(&path, root, out)?;
        } else if file_type.is_file()
            && path.extension().and_then(|ext| ext.to_str()) == Some("themis")
        {
            let relative = path
                .strip_prefix(root)
                .map(|value| value.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"));
            out.push((path, relative));
        }
    }
    Ok(())
}

fn load_workspace(input: &Path) -> Result<LoadedWorkspace, Vec<Diagnostic>> {
    let (root, manifest_path) = if input.is_file() {
        (
            input
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf(),
            Some(input.to_path_buf()),
        )
    } else {
        let candidate = input.join("themis.manifest.json");
        let manifest = if candidate.is_file() {
            Some(candidate)
        } else {
            None
        };
        (input.to_path_buf(), manifest)
    };

    let mut modules: Vec<ParsedModule> = Vec::new();
    let manifest_display;

    if let Some(manifest_path) = manifest_path {
        manifest_display = Some("themis.manifest.json".to_string());
        let text =
            read_utf8(&manifest_path, "themis.manifest.json").map_err(|error| vec![error])?;
        let json = themis_parser::parse_json(&text).map_err(|message| {
            vec![diagnostic(
                "MOD-ERR-MANIFEST",
                &file_span("themis.manifest.json"),
                vec!["valid JSON in the prototype manifest".to_string()],
                format!("invalid manifest JSON: {}", message),
                Vec::new(),
                Vec::new(),
            )]
        })?;
        let entries = manifest_module_entries(&json)?;
        let mut seen_ids: BTreeMap<String, String> = BTreeMap::new();
        let mut parse_diags: Vec<Diagnostic> = Vec::new();
        for entry in entries {
            let id = entry.id.clone();
            let rel_path = entry.path.clone();
            if let Some(first) = seen_ids.get(&id) {
                parse_diags.push(diagnostic(
                    "MOD-ERR-DUPLICATE-ID",
                    &file_span("themis.manifest.json"),
                    vec!["unique module IDs in the manifest `modules` list".to_string()],
                    format!(
                        "duplicate module ID `{}` (already listed by `{}`)",
                        id, first
                    ),
                    vec!["module IDs are globally unique in one build plan".to_string()],
                    Vec::new(),
                ));
                continue;
            }
            seen_ids.insert(id.clone(), rel_path.clone());
            let path = root.join(&rel_path);
            let module = match parse_source(&path, &rel_path) {
                Ok(module) => module,
                Err(mut diags) => {
                    parse_diags.append(&mut diags);
                    continue;
                }
            };
            let header_id = themis_parser::string_literal_value(&module.id.name);
            if header_id != id {
                parse_diags.push(diagnostic(
                    "MOD-ERR-ID-MISMATCH",
                    &module.id.span,
                    vec![format!("module id \"{}\"", id)],
                    format!("module id \"{}\"", header_id),
                    vec![format!(
                        "the manifest maps module ID `{}` to `{}`; the file header must declare the same stable identity",
                        id, rel_path
                    )],
                    Vec::new(),
                ));
                continue;
            }
            let facts = module_facts(&module);
            modules.push(ParsedModule {
                id,
                display: rel_path,
                module,
                facts,
                interface_hash: entry.interface_hash,
            });
        }
        if !parse_diags.is_empty() {
            sort_diagnostics(&mut parse_diags);
            return Err(parse_diags);
        }
    } else {
        manifest_display = None;
        let scan_root = if root.join("src").is_dir() {
            root.join("src")
        } else {
            root.clone()
        };
        let mut files = Vec::new();
        collect_themis_files(&scan_root, &root, &mut files).map_err(|error| {
            vec![diagnostic(
                "MOD-ERR-IO",
                &file_span("themis.workspace"),
                vec!["a readable workspace directory".to_string()],
                format!("cannot scan `{}`: {}", root.display(), error),
                Vec::new(),
                Vec::new(),
            )]
        })?;
        files.sort_by(|left, right| left.1.cmp(&right.1));
        if files.is_empty() {
            return Err(vec![diagnostic(
                "MOD-ERR-MANIFEST",
                &file_span("themis.workspace"),
                vec!["at least one `.themis` module file".to_string()],
                format!(
                    "no `.themis` module files found under `{}`",
                    scan_root.display()
                ),
                vec![
                    "a workspace is a directory with `themis.manifest.json` and/or Themis module files"
                        .to_string(),
                ],
                Vec::new(),
            )]);
        }
        let mut parse_diags: Vec<Diagnostic> = Vec::new();
        let mut seen_ids: BTreeMap<String, (String, Span)> = BTreeMap::new();
        for (path, display) in files {
            let module = match parse_source(&path, &display) {
                Ok(module) => module,
                Err(mut diags) => {
                    parse_diags.append(&mut diags);
                    continue;
                }
            };
            let id = themis_parser::string_literal_value(&module.id.name);
            if !is_valid_module_id(&id) {
                parse_diags.push(diagnostic(
                    "MOD-ERR-IMPORT-ID",
                    &module.id.span,
                    vec!["a module ID matching [A-Za-z0-9][A-Za-z0-9._-]*".to_string()],
                    format!("\"{}\"", id),
                    vec![
                        "module IDs are ASCII and are the only source-level module reference key"
                            .to_string(),
                    ],
                    Vec::new(),
                ));
                continue;
            }
            if let Some((first_display, first_span)) = seen_ids.get(&id) {
                parse_diags.push(diagnostic(
                    "MOD-ERR-DUPLICATE-ID",
                    &module.id.span,
                    vec!["unique module IDs in the workspace".to_string()],
                    format!("duplicate module ID \"{}\"", id),
                    vec![format!(
                        "module ID \"{}\" is also declared by `{}`; module IDs are globally unique in one build plan",
                        id, first_display
                    )],
                    vec![first_span.clone()],
                ));
                continue;
            }
            seen_ids.insert(id.clone(), (display.clone(), module.id.span.clone()));
            let facts = module_facts(&module);
            modules.push(ParsedModule {
                id,
                display,
                module,
                facts,
                interface_hash: None,
            });
        }
        if !parse_diags.is_empty() {
            sort_diagnostics(&mut parse_diags);
            return Err(parse_diags);
        }
    }

    Ok(LoadedWorkspace {
        root,
        manifest: manifest_display,
        modules,
    })
}

fn manifest_module_entries(json: &Json) -> Result<Vec<ManifestEntry>, Vec<Diagnostic>> {
    let manifest_error = |message: String| {
        vec![diagnostic(
            "MOD-ERR-MANIFEST",
            &file_span("themis.manifest.json"),
            vec!["a prototype manifest with a `modules` list".to_string()],
            message,
            vec![
                "prototype `modules` shape: [{\"id\": \"pkg.mod\", \"path\": \"src/mod.themis\", \"interface_hash\": {\"canonicalization_version\": \"jcs-rfc8785-1\", \"hash_algorithm\": \"sha-256\", \"digest\": \"<64 hex>\"}}] or {\"pkg.mod\": \"src/mod.themis\"}"
                    .to_string(),
            ],
            Vec::new(),
        )]
    };
    let Some(modules) = json.get("modules") else {
        return Err(manifest_error(
            "manifest has no `modules` map; an import-aware build needs module IDs mapped to source paths"
                .to_string(),
        ));
    };
    let mut raw: Vec<ManifestEntry> = Vec::new();
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    match modules {
        Json::Arr(entries) => {
            for (index, entry) in entries.iter().enumerate() {
                let (Some(id), Some(path)) = (
                    entry.get("id").and_then(Json::as_str),
                    entry.get("path").and_then(Json::as_str),
                ) else {
                    return Err(manifest_error(format!(
                        "manifest modules[{}] must be an object with string `id` and `path`",
                        index
                    )));
                };
                let interface_hash = match entry.get("interface_hash") {
                    None => None,
                    Some(pin) => {
                        let value = json_to_tir_value(pin);
                        match crate::interface::InterfaceHash::from_value(&value) {
                            Ok(hash) => Some(hash),
                            Err(reason) => {
                                diagnostics.push(diagnostic(
                                    "MOD-ERR-INTERFACE-VERSION",
                                    &file_span("themis.manifest.json"),
                                    vec!["a supported interface hash digest record".to_string()],
                                    reason,
                                    vec!["a manifest `interface_hash` pin is {canonicalization_version, hash_algorithm, digest} with jcs-rfc8785-1 and sha-256".to_string()],
                                    Vec::new(),
                                ));
                                None
                            }
                        }
                    }
                };
                raw.push(ManifestEntry {
                    id: id.to_string(),
                    path: path.to_string(),
                    interface_hash,
                });
            }
        }
        Json::Obj(entries) => {
            for (id, value) in entries {
                let Some(path) = value.as_str() else {
                    return Err(manifest_error(format!(
                        "manifest modules entry `{}` must be a string path",
                        id
                    )));
                };
                raw.push(ManifestEntry {
                    id: id.clone(),
                    path: path.to_string(),
                    interface_hash: None,
                });
            }
        }
        _ => {
            return Err(manifest_error(
                "manifest `modules` must be an array or an object".to_string(),
            ));
        }
    }
    for entry in raw.iter() {
        if !is_valid_module_id(&entry.id) {
            diagnostics.push(diagnostic(
                "MOD-ERR-IMPORT-ID",
                &file_span("themis.manifest.json"),
                vec!["a module ID matching [A-Za-z0-9][A-Za-z0-9._-]*".to_string()],
                format!("\"{}\"", entry.id),
                vec![
                    "module IDs are ASCII and are the only source-level module reference key"
                        .to_string(),
                ],
                Vec::new(),
            ));
        }
        if !valid_rel_path(&entry.path) {
            diagnostics.push(diagnostic(
                "MOD-ERR-MANIFEST",
                &file_span("themis.manifest.json"),
                vec!["an ASCII package-relative path without `.`/`..` segments".to_string()],
                format!("module `{}` path `{}`", entry.id, entry.path),
                vec![
                    "module paths are relative to the manifest directory and may not escape it"
                        .to_string(),
                ],
                Vec::new(),
            ));
        }
    }
    if !diagnostics.is_empty() {
        sort_diagnostics(&mut diagnostics);
        return Err(diagnostics);
    }
    Ok(raw)
}

fn json_to_tir_value(value: &Json) -> themis_tir::Value {
    match value {
        Json::Null => themis_tir::Value::Null,
        Json::Bool(value) => themis_tir::Value::Bool(*value),
        Json::Num(text) => text
            .parse::<i64>()
            .map(themis_tir::Value::Int)
            .unwrap_or_else(|_| themis_tir::Value::String(text.clone())),
        Json::Str(text) => themis_tir::Value::String(text.clone()),
        Json::Arr(items) => themis_tir::Value::Array(items.iter().map(json_to_tir_value).collect()),
        Json::Obj(entries) => themis_tir::Value::Object(
            entries
                .iter()
                .map(|(key, value)| (key.clone(), json_to_tir_value(value)))
                .collect(),
        ),
    }
}

// ---------------------------------------------------------------------------
// Link: entry selection, import validation, graph order, merged module
// ---------------------------------------------------------------------------

pub fn link_workspace(
    input: &Path,
    entry: Option<&str>,
) -> Result<LinkedWorkspace, Vec<Diagnostic>> {
    let loaded = load_workspace(input)?;
    link_loaded(loaded, entry)
}

fn link_loaded(
    loaded: LoadedWorkspace,
    entry: Option<&str>,
) -> Result<LinkedWorkspace, Vec<Diagnostic>> {
    let by_id: BTreeMap<String, usize> = loaded
        .modules
        .iter()
        .enumerate()
        .map(|(index, module)| (module.id.clone(), index))
        .collect();

    // Entry selection.
    let entry_id = match entry {
        Some(requested) => {
            if !by_id.contains_key(requested) {
                let known: Vec<&str> = by_id.keys().map(String::as_str).collect();
                return Err(vec![diagnostic(
                    "MOD-ERR-ENTRY",
                    &file_span("themis.workspace"),
                    vec!["an entry module ID present in the module table".to_string()],
                    format!("entry module `{}`", requested),
                    vec![format!("module table contains: {}", known.join(", "))],
                    Vec::new(),
                )]);
            }
            let module = &loaded.modules[by_id[requested]];
            if !module.facts.exports_main {
                return Err(vec![diagnostic(
                    "MOD-ERR-ENTRY",
                    &module.module.name.span,
                    vec!["an entry module exporting `fn themis_main`".to_string()],
                    format!("entry module `{}` does not export `themis_main`", requested),
                    vec![
                        "the entry module must export the program entry `themis_main`".to_string(),
                    ],
                    Vec::new(),
                )]);
            }
            requested.to_string()
        }
        None => {
            let candidates: Vec<&ParsedModule> = loaded
                .modules
                .iter()
                .filter(|module| module.facts.exports_main)
                .collect();
            match candidates.len() {
                0 => {
                    return Err(vec![diagnostic(
                        "MOD-ERR-ENTRY",
                        &file_span("themis.workspace"),
                        vec!["one module exporting `fn themis_main`".to_string()],
                        "no module in the workspace exports `themis_main`".to_string(),
                        vec!["pass `--entry MODULE_ID` or export `themis_main` from exactly one module".to_string()],
                        Vec::new(),
                    )]);
                }
                1 => candidates[0].id.clone(),
                _ => {
                    let ids: Vec<&str> =
                        candidates.iter().map(|module| module.id.as_str()).collect();
                    return Err(vec![diagnostic(
                        "MOD-ERR-ENTRY",
                        &candidates[0].module.name.span,
                        vec!["exactly one module exporting `themis_main`".to_string()],
                        format!(
                            "{} modules export `themis_main`: {}",
                            ids.len(),
                            ids.join(", ")
                        ),
                        vec!["pass `--entry MODULE_ID` to choose the program entry".to_string()],
                        candidates
                            .iter()
                            .skip(1)
                            .map(|module| module.module.name.span.clone())
                            .collect(),
                    )]);
                }
            }
        }
    };

    // Reachable closure from the entry following declared imports.
    let mut reachable: BTreeSet<String> = BTreeSet::new();
    let mut stack: Vec<String> = vec![entry_id.clone()];
    while let Some(id) = stack.pop() {
        if !reachable.insert(id.clone()) {
            continue;
        }
        let Some(index) = by_id.get(&id) else {
            continue;
        };
        for import in &loaded.modules[*index].module.imports {
            let target = themis_parser::string_literal_value(&import.module_id.name);
            if by_id.contains_key(&target) {
                stack.push(target);
            }
        }
    }

    // Validate import declarations for reachable modules, in module ID order.
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    for id in reachable.iter() {
        let module = &loaded.modules[by_id[id]];
        let mut seen_targets: BTreeMap<String, Span> = BTreeMap::new();
        let mut seen_aliases: BTreeMap<String, Span> = BTreeMap::new();
        for import in &module.module.imports {
            let target = themis_parser::string_literal_value(&import.module_id.name);
            let alias = import.alias.name.clone();
            if !is_valid_module_id(&target) {
                diagnostics.push(diagnostic(
                    "MOD-ERR-IMPORT-ID",
                    &import.module_id.span,
                    vec!["a module ID matching [A-Za-z0-9][A-Za-z0-9._-]*".to_string()],
                    format!("\"{}\"", target),
                    vec!["an import names a stable module ID, never a file path, package name or display name".to_string()],
                    Vec::new(),
                ));
                continue;
            }
            if target == *id {
                diagnostics.push(diagnostic(
                    "MOD-ERR-SELF-IMPORT",
                    &import.span,
                    vec!["a different module ID".to_string()],
                    format!("import \"{}\" as {}", target, alias),
                    vec!["a module cannot import itself".to_string()],
                    Vec::new(),
                ));
                continue;
            }
            if let Some(previous) = seen_targets.get(&target) {
                diagnostics.push(diagnostic(
                    "MOD-ERR-DUPLICATE-IMPORT",
                    &import.span,
                    vec!["one import per module ID".to_string()],
                    format!("import \"{}\" as {}", target, alias),
                    vec!["the same module ID may be imported only once per module; there is no second alias".to_string()],
                    vec![previous.clone()],
                ));
                continue;
            }
            if let Some(previous) = seen_aliases.get(&alias) {
                diagnostics.push(diagnostic(
                    "MOD-ERR-ALIAS-COLLISION",
                    &import.alias.span,
                    vec!["a unique import alias in the module".to_string()],
                    format!("duplicate import alias `{}`", alias),
                    vec!["two imports cannot use the same alias".to_string()],
                    vec![previous.clone()],
                ));
                continue;
            }
            let Some(target_index) = by_id.get(&target) else {
                let known: Vec<&str> = by_id.keys().map(String::as_str).collect();
                diagnostics.push(diagnostic(
                    "MOD-ERR-MISSING",
                    &import.module_id.span,
                    vec![format!(
                        "a module with ID \"{}\" in the module table",
                        target
                    )],
                    format!("\"{}\"", target),
                    vec![format!("module table contains: {}", known.join(", "))],
                    Vec::new(),
                ));
                continue;
            };
            if module.facts.values.contains(&alias) || module.facts.types.contains(&alias) {
                diagnostics.push(diagnostic(
                    "MOD-ERR-ALIAS-COLLISION",
                    &import.alias.span,
                    vec!["an alias that does not collide with a declaration".to_string()],
                    format!("import alias `{}`", alias),
                    vec!["an import alias is a reserved module-level name and cannot collide with a top-level type, function, constant, capability or enum variant".to_string()],
                    Vec::new(),
                ));
            } else if module.facts.local_names.contains(&alias) {
                diagnostics.push(diagnostic(
                    "MOD-ERR-ALIAS-COLLISION",
                    &import.alias.span,
                    vec!["an alias that does not collide with a local binding".to_string()],
                    format!("import alias `{}`", alias),
                    vec!["an import alias cannot collide with a local binding in any function body of the module".to_string()],
                    Vec::new(),
                ));
            }
            seen_targets.insert(target.clone(), import.module_id.span.clone());
            seen_aliases.insert(alias, import.alias.span.clone());
            let _ = target_index;
        }
    }
    if !diagnostics.is_empty() {
        sort_diagnostics(&mut diagnostics);
        return Err(diagnostics);
    }

    // Deterministic topological order: dependencies first, module ID ascending
    // on ties.
    let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for id in reachable.iter() {
        let module = &loaded.modules[by_id[id]];
        let mut deps: BTreeSet<String> = BTreeSet::new();
        for import in &module.module.imports {
            let target = themis_parser::string_literal_value(&import.module_id.name);
            if reachable.contains(&target) && target != *id {
                deps.insert(target);
            }
        }
        indegree.insert(id.clone(), deps.len());
        for dep in deps {
            dependents.entry(dep).or_default().insert(id.clone());
        }
    }
    let mut ready: BTreeSet<String> = indegree
        .iter()
        .filter(|(_, degree)| **degree == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut order: Vec<String> = Vec::new();
    while let Some(id) = ready.iter().next().cloned() {
        ready.remove(&id);
        order.push(id.clone());
        if let Some(users) = dependents.get(&id) {
            for user in users.iter() {
                if let Some(degree) = indegree.get_mut(user) {
                    *degree -= 1;
                    if *degree == 0 {
                        ready.insert(user.clone());
                    }
                }
            }
        }
    }
    if order.len() != reachable.len() {
        // Find a deterministic cycle: start from the smallest leftover module
        // ID and follow the smallest-ID outgoing edge that is also leftover.
        let leftover: BTreeSet<String> = reachable
            .iter()
            .filter(|id| !order.contains(id))
            .cloned()
            .collect();
        let mut current = leftover.iter().next().cloned().unwrap_or_default();
        let start = current.clone();
        let mut stack: Vec<String> = Vec::new();
        let mut cycle: Vec<String> = loop {
            if let Some(position) = stack.iter().position(|id| id == &current) {
                break stack[position..].to_vec();
            }
            stack.push(current.clone());
            let module = &loaded.modules[by_id[&current]];
            let next = module
                .module
                .imports
                .iter()
                .map(|import| themis_parser::string_literal_value(&import.module_id.name))
                .filter(|target| leftover.contains(target) && target != &current)
                .min();
            match next {
                Some(target) => current = target,
                // Defensive: a self-loop would have been rejected earlier.
                None => break stack,
            }
        };
        // Rotate so the smallest module ID starts the reported cycle.
        if let Some(minimum) = cycle.iter().min().cloned() {
            if let Some(position) = cycle.iter().position(|id| id == &minimum) {
                cycle.rotate_left(position);
            }
        }
        let mut path = cycle.clone();
        if let Some(first) = cycle.first() {
            path.push(first.clone());
        }
        let mut related: Vec<Span> = Vec::new();
        for (index, id) in cycle.iter().enumerate() {
            let target = &cycle[(index + 1) % cycle.len()];
            if let Some(import) = loaded.modules[by_id[id]]
                .module
                .imports
                .iter()
                .find(|import| {
                    themis_parser::string_literal_value(&import.module_id.name) == *target
                })
            {
                related.push(import.span.clone());
            }
        }
        let span = related
            .first()
            .cloned()
            .unwrap_or_else(|| loaded.modules[by_id[&start]].module.id.span.clone());
        return Err(vec![diagnostic(
            "MOD-ERR-CYCLE",
            &span,
            vec!["an acyclic module import graph".to_string()],
            format!("import cycle: {}", path.join(" -> ")),
            vec!["import cycles are rejected in the first increment".to_string()],
            related,
        )]);
    }

    let mut modules: BTreeMap<String, Module> = BTreeMap::new();
    let mut facts: BTreeMap<String, ModuleFacts> = BTreeMap::new();
    let mut displays: BTreeMap<String, String> = BTreeMap::new();
    for id in &order {
        let parsed = &loaded.modules[by_id[id]];
        modules.insert(id.clone(), parsed.module.clone());
        facts.insert(id.clone(), parsed.facts.clone());
        displays.insert(id.clone(), parsed.display.clone());
    }

    // Stage 2a: extract one canonical interface per reachable module in
    // dependency order so every import binds the provider interface hash it
    // was checked against. A failure in a provider stops before dependents are
    // extracted, so the root cause is reported without cascade diagnostics.
    let mut interfaces: BTreeMap<String, crate::interface::ModuleInterface> = BTreeMap::new();
    let mut provider_hashes: BTreeMap<String, crate::interface::InterfaceHash> = BTreeMap::new();
    for id in &order {
        let module = &modules[id];
        match crate::interface::extract_module_interface(module, &provider_hashes) {
            Ok(interface) => {
                provider_hashes.insert(id.clone(), interface.hash.clone());
                interfaces.insert(id.clone(), interface);
            }
            Err(mut diags) => {
                sort_diagnostics(&mut diags);
                return Err(diags);
            }
        }
    }

    // Manifest interface pins: exact interface-hash equality, fail closed.
    let mut pin_diags: Vec<Diagnostic> = Vec::new();
    for id in &order {
        let parsed = &loaded.modules[by_id[id]];
        let Some(pin) = &parsed.interface_hash else {
            continue;
        };
        let computed = &interfaces[id].hash;
        if pin.digest != computed.digest {
            pin_diags.push(diagnostic(
                "MOD-ERR-INTERFACE-MISMATCH",
                &file_span("themis.manifest.json"),
                vec![format!(
                    "interface hash {} for module `{}`",
                    pin.digest, id
                )],
                format!("computed interface hash {}", computed.digest),
                vec![format!(
                    "the manifest pins the provider interface of `{}`; a changed export, signature, exported type, effect, capability or import contract is an interface mismatch and fails closed",
                    id
                )],
                Vec::new(),
            ));
        }
    }
    if !pin_diags.is_empty() {
        sort_diagnostics(&mut pin_diags);
        return Err(pin_diags);
    }

    // Link: the visibility surface is the extracted interface, not ad-hoc
    // export name sets.
    let mut merge_diags: Vec<Diagnostic> = Vec::new();
    let (merged, prefixes) = crate::merge::merge_modules(
        &order,
        &modules,
        &facts,
        &interfaces,
        &entry_id,
        &mut merge_diags,
    );
    if !merge_diags.is_empty() {
        sort_diagnostics(&mut merge_diags);
        return Err(merge_diags);
    }

    Ok(LinkedWorkspace {
        root: loaded.root,
        manifest: loaded.manifest,
        entry_id,
        order,
        modules,
        facts,
        displays,
        interfaces,
        prefixes,
        merged,
    })
}
