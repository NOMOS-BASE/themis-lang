// SPDX-License-Identifier: Apache-2.0

//! Deterministic AST link for the first module-import milestone.
//!
//! The workspace driver does **not** implement separate compilation. It
//! resolves imports and visibility, then merges the reachable modules into one
//! synthetic Themis module for the existing checker, lowerer and LLVM
//! backend:
//!
//! - the entry module keeps its identity, header and export names (so the ABI
//!   entry `themis_main` and the TIR export table still refer to the program
//!   entry);
//! - every non-entry module has all top-level type and value names
//!   (functions, constants, capabilities and enum variants) renamed with a
//!   deterministic per-module prefix; local bindings, generic parameters and
//!   trait method names that share such a name are renamed the same way, which
//!   preserves shadowing semantics;
//! - every qualified reference `alias.name`, `alias.Enum.Variant`,
//!   `alias.Type` and `capability alias.CAP` is resolved against the imported
//!   module's export surface and rewritten to the target's linked name;
//! - every import declaration is removed from the merged module.
//!
//! Because all top-level names of non-entry modules are renamed, an
//! *unqualified* reference to another module's declaration cannot resolve:
//! there are no implicit cross-module globals in the linked program.
//!
//! `export version N record/enum` wrappers are stripped: exported types are an
//! import-surface feature checked here, while the TIR export table stays
//! limited to `fn`, `capability` and `const`. Non-entry exports are stripped
//! as well, so only the entry module's exports reach TIR/ABI.

use std::collections::BTreeMap;

use themis_parser::{
    CapabilityDecl, ConstDecl, Diagnostic, EffectDecl, EnumDecl, ExportDecl, Exportable, Expr,
    ExprExt, ExprKind, FnDecl, GenericParam, GrantDecl, Ident, ImplDecl, Item, LValue, Module,
    Param, Pattern, RecordDecl, Span, Stmt, TraitDecl, TraitSig, Type,
};

use crate::diag::diagnostic;
use crate::graph::ModuleFacts;
use crate::interface::ModuleInterface;

struct Slot {
    id: String,
    is_entry: bool,
    value_map: BTreeMap<String, String>,
    type_map: BTreeMap<String, String>,
}

struct Linker {
    slots: Vec<Slot>,
    aliases: Vec<BTreeMap<String, usize>>,
    facts: Vec<ModuleFacts>,
    /// Extracted public surfaces. Visibility decisions use these interfaces,
    /// not the name facts (which only classify existence/private in the error
    /// message when an export is absent).
    interfaces: Vec<ModuleInterface>,
    diags: Vec<Diagnostic>,
}

pub fn merge_modules(
    order: &[String],
    modules: &BTreeMap<String, Module>,
    facts: &BTreeMap<String, ModuleFacts>,
    interfaces: &BTreeMap<String, ModuleInterface>,
    entry_id: &str,
    diags: &mut Vec<Diagnostic>,
) -> (Module, BTreeMap<String, String>) {
    let entry_index = order
        .iter()
        .position(|id| id == entry_id)
        .unwrap_or(0);
    // Deterministic, collision-resistant prefix derived from the sorted module
    // IDs of the graph.
    let mut sorted_ids: Vec<&str> = modules.keys().map(String::as_str).collect();
    sorted_ids.sort_unstable();
    let digest = themis_tir::sha256_hex(format!("themis-linked-v1\n{}", sorted_ids.join("\n")).as_bytes());
    let token = &digest[..10];

    let mut slots: Vec<Slot> = Vec::new();
    let mut prefixes: BTreeMap<String, String> = BTreeMap::new();
    let mut aliases: Vec<BTreeMap<String, usize>> = Vec::new();
    let mut fact_vec: Vec<ModuleFacts> = Vec::new();
    let mut interface_vec: Vec<ModuleInterface> = Vec::new();
    for (index, id) in order.iter().enumerate() {
        let module = &modules[id];
        let is_entry = index == entry_index;
        let mut value_map = BTreeMap::new();
        let mut type_map = BTreeMap::new();
        if !is_entry {
            let prefix = format!("__themis_lk{}_m{}_", token, index);
            prefixes.insert(id.clone(), prefix.clone());
            let module_facts = &facts[id];
            for name in module_facts.values.iter() {
                value_map.insert(name.clone(), format!("{}{}", prefix, name));
            }
            for name in module_facts.types.iter() {
                type_map.insert(name.clone(), format!("{}{}", prefix, name));
            }
        }
        let mut module_aliases = BTreeMap::new();
        for import in &module.imports {
            let target_id = themis_parser::string_literal_value(&import.module_id.name);
            if let Some(target_index) = order.iter().position(|candidate| candidate == &target_id) {
                module_aliases.insert(import.alias.name.clone(), target_index);
            }
        }
        slots.push(Slot {
            id: id.clone(),
            is_entry,
            value_map,
            type_map,
        });
        aliases.push(module_aliases);
        fact_vec.push(facts[id].clone());
        interface_vec.push(interfaces[id].clone());
    }

    let mut linker = Linker {
        slots,
        aliases,
        facts: fact_vec,
        interfaces: interface_vec,
        diags: Vec::new(),
    };

    let mut merged_items: Vec<Item> = Vec::new();
    for index in 0..order.len() {
        let module = &modules[&order[index]];
        let mut items = linker.rw_items(index, &module.items);
        merged_items.append(&mut items);
    }

    diags.append(&mut linker.diags);

    let entry_module = &modules[entry_id];
    prefixes.insert(entry_id.to_string(), String::new());
    (
        Module {
            name: entry_module.name.clone(),
            id: entry_module.id.clone(),
            generation: entry_module.generation.clone(),
            termination: entry_module.termination,
            imports: Vec::new(),
            items: merged_items,
            span: entry_module.span.clone(),
        },
        prefixes,
    )
}

impl Linker {
    fn map_value(&self, slot: usize, ident: &Ident) -> Ident {
        let name = self.slots[slot]
            .value_map
            .get(&ident.name)
            .cloned()
            .unwrap_or_else(|| ident.name.clone());
        Ident {
            name,
            span: ident.span.clone(),
        }
    }

    fn map_type(&self, slot: usize, ident: &Ident) -> Ident {
        let name = self.slots[slot]
            .type_map
            .get(&ident.name)
            .cloned()
            .unwrap_or_else(|| ident.name.clone());
        Ident {
            name,
            span: ident.span.clone(),
        }
    }

    fn unknown_alias(&mut self, slot: usize, alias: &str, span: &Span) {
        let aliases: Vec<String> = self.aliases[slot].keys().cloned().collect();
        let known = if aliases.is_empty() {
            "the module declares no imports".to_string()
        } else {
            format!("declared import aliases: {}", aliases.join(", "))
        };
        let module = self.slots[slot].id.clone();
        self.diags.push(diagnostic(
            "MOD-ERR-UNKNOWN-ALIAS",
            span,
            vec!["an import alias declared by `import \"STABLE.MODULE.ID\" as alias`".to_string()],
            format!("`{}`", alias),
            vec![format!("in module `{}`: {}", module, known)],
            Vec::new(),
        ));
    }

    fn private_member(&mut self, span: &Span, qualified: &str) {
        self.diags.push(diagnostic(
            "MOD-ERR-PRIVATE",
            span,
            vec!["a declaration exported with `export version N ...` in the target module".to_string()],
            format!("private declaration `{}`", qualified),
            vec!["only explicitly exported declarations are visible through an import alias; private declarations are local to their defining module".to_string()],
            Vec::new(),
        ));
    }

    fn unknown_member(&mut self, span: &Span, qualified: &str, constraint: &str) {
        self.diags.push(diagnostic(
            "MOD-ERR-UNKNOWN-MEMBER",
            span,
            vec!["a declaration exported by the imported module under this name".to_string()],
            format!("`{}`", qualified),
            vec![constraint.to_string()],
            Vec::new(),
        ));
    }

    /// Resolve `alias.name` (len 2 chain) to a value-namespace export.
    fn resolve_value_chain(&mut self, slot: usize, chain: &[(String, Span)]) -> Option<String> {
        let alias = &chain[0].0;
        let Some(&target) = self.aliases[slot].get(alias) else {
            self.unknown_alias(slot, alias, &chain[0].1);
            return None;
        };
        let member = &chain[1].0;
        let qualified = format!("{}.{}", alias, member);
        if self.interfaces[target].export_value(member).is_some() {
            let mapped = self.slots[target]
                .value_map
                .get(member)
                .cloned()
                .unwrap_or_else(|| member.clone());
            return Some(mapped);
        }
        if self.facts[target].values.contains(member) {
            if self.facts[target]
                .variants
                .values()
                .any(|variants| variants.contains(member))
            {
                self.unknown_member(
                    &chain[1].1,
                    &qualified,
                    "a value reference names an exported function, constant or capability; enum variants are referenced as `alias.EnumName.VariantName`",
                );
            } else {
                self.private_member(&chain[1].1, &qualified);
            }
            return None;
        }
        if self.facts[target].types.contains(member) {
            self.unknown_member(
                &chain[1].1,
                &qualified,
                "a type is not a value; use `alias.Type` in a type position",
            );
            return None;
        }
        self.unknown_member(
            &chain[1].1,
            &qualified,
            "the member does not exist in the imported module",
        );
        None
    }

    /// Resolve `alias.EnumName.VariantName` (len 3 chain) to a variant value.
    fn resolve_variant_chain(&mut self, slot: usize, chain: &[(String, Span)]) -> Option<String> {
        let alias = &chain[0].0;
        let Some(&target) = self.aliases[slot].get(alias) else {
            self.unknown_alias(slot, alias, &chain[0].1);
            return None;
        };
        let enum_name = &chain[1].0;
        let variant = &chain[2].0;
        let qualified = format!("{}.{}.{}", alias, enum_name, variant);
        if let Some(exported_variants) = self.interfaces[target].exported_enum_variants(enum_name) {
            if exported_variants.iter().any(|candidate| candidate == variant) {
                let mapped = self.slots[target]
                    .value_map
                    .get(variant)
                    .cloned()
                    .unwrap_or_else(|| variant.clone());
                return Some(mapped);
            }
            let list = exported_variants.join(", ");
            self.unknown_member(
                &chain[2].1,
                &qualified,
                &format!("exported enum `{}` has variants: {}", enum_name, list),
            );
            return None;
        }
        if let Some(variants) = self.facts[target].variants.get(enum_name) {
            if variants.iter().any(|candidate| candidate == variant) {
                self.private_member(&chain[2].1, &qualified);
                return None;
            }
            let list = variants.join(", ");
            self.unknown_member(
                &chain[2].1,
                &qualified,
                &format!("enum `{}` has variants: {}", enum_name, list),
            );
            return None;
        }
        if self.interfaces[target].export_type(enum_name).is_some()
            || self.facts[target].types.contains(enum_name)
        {
            self.unknown_member(
                &chain[1].1,
                &qualified,
                &format!("`{}` is not an enum declared by the imported module", enum_name),
            );
            return None;
        }
        self.unknown_member(
            &chain[1].1,
            &qualified,
            "the enum does not exist in the imported module",
        );
        None
    }

    /// Resolve `alias.Type` (a dotted type or pattern name) to a type export.
    fn resolve_qualified_type(&mut self, slot: usize, name: &str, span: &Span) -> Option<String> {
        let segments: Vec<&str> = name.split('.').collect();
        let alias = segments.first().copied().unwrap_or("");
        let Some(&target) = self.aliases[slot].get(alias) else {
            self.unknown_alias(slot, alias, span);
            return None;
        };
        if segments.len() != 2 {
            self.unknown_member(
                span,
                name,
                "a qualified type name is `alias.Type`; enum variants are values or patterns, not types",
            );
            return None;
        }
        let member = segments[1];
        if self.interfaces[target].export_type(member).is_some() {
            let mapped = self.slots[target]
                .type_map
                .get(member)
                .cloned()
                .unwrap_or_else(|| member.to_string());
            return Some(mapped);
        }
        if self.facts[target].types.contains(member) {
            self.private_member(span, name);
            return None;
        }
        self.unknown_member(
            span,
            name,
            "the type does not exist in the imported module",
        );
        None
    }

    /// Resolve a capability name in a `capability NAME` type or `grant NAME`
    /// declaration; `name` may be `alias.CAP` or a local capability name.
    fn resolve_capability_name(&mut self, slot: usize, ident: &Ident) -> Ident {
        if let Some((alias, rest)) = ident.name.split_once('.') {
            if rest.contains('.') {
                self.unknown_member(
                    &ident.span,
                    &ident.name,
                    "a qualified capability name is `alias.CAPABILITY`",
                );
                return ident.clone();
            }
            let Some(&target) = self.aliases[slot].get(alias) else {
                self.unknown_alias(slot, alias, &ident.span);
                return ident.clone();
            };
            if self.interfaces[target].export_capability(rest).is_some() {
                let mapped = self.slots[target]
                    .value_map
                    .get(rest)
                    .cloned()
                    .unwrap_or_else(|| rest.to_string());
                return Ident {
                    name: mapped,
                    span: ident.span.clone(),
                };
            }
            if self.facts[target].capabilities.contains(rest) {
                self.private_member(&ident.span, &ident.name);
            } else {
                self.unknown_member(
                    &ident.span,
                    &ident.name,
                    "the capability does not exist in the imported module",
                );
            }
            return ident.clone();
        }
        self.map_value(slot, ident)
    }

    /// Resolve a dotted pattern name. `alias.Enum.Variant` is a variant;
    /// anything else is an error.
    fn resolve_qualified_variant(&mut self, slot: usize, name: &str, span: &Span) -> Option<String> {
        let segments: Vec<&str> = name.split('.').collect();
        if segments.len() < 2 {
            return None;
        }
        let alias = segments[0];
        let Some(&target) = self.aliases[slot].get(alias) else {
            self.unknown_alias(slot, alias, span);
            return None;
        };
        if segments.len() != 3 {
            self.unknown_member(
                span,
                name,
                "enum variants are referenced as `alias.EnumName.VariantName`; two-segment `alias.Variant` is not accepted",
            );
            return None;
        }
        let enum_name = segments[1];
        let variant = segments[2];
        if let Some(exported_variants) = self.interfaces[target].exported_enum_variants(enum_name) {
            if exported_variants.iter().any(|candidate| candidate == variant) {
                let mapped = self.slots[target]
                    .value_map
                    .get(variant)
                    .cloned()
                    .unwrap_or_else(|| variant.to_string());
                return Some(mapped);
            }
            let list = exported_variants.join(", ");
            self.unknown_member(
                span,
                name,
                &format!("exported enum `{}` has variants: {}", enum_name, list),
            );
            return None;
        }
        if let Some(variants) = self.facts[target].variants.get(enum_name) {
            if variants.iter().any(|candidate| candidate == variant) {
                self.private_member(span, name);
                return None;
            }
            let list = variants.join(", ");
            self.unknown_member(
                span,
                name,
                &format!("enum `{}` has variants: {}", enum_name, list),
            );
            return None;
        }
        if self.interfaces[target].export_type(enum_name).is_some()
            || self.facts[target].types.contains(enum_name)
        {
            self.unknown_member(
                span,
                name,
                &format!("`{}` is not an enum declared by the imported module", enum_name),
            );
            return None;
        }
        self.unknown_member(
            span,
            name,
            "the enum does not exist in the imported module",
        );
        None
    }

    fn rw_items(&mut self, slot: usize, items: &[Item]) -> Vec<Item> {
        items.iter().map(|item| self.rw_item(slot, item)).collect()
    }

    fn rw_item(&mut self, slot: usize, item: &Item) -> Item {
        let is_entry = self.slots[slot].is_entry;
        match item {
            Item::Fn(f) => Item::Fn(self.rw_fn(slot, f, true)),
            Item::Record(r) => Item::Record(self.rw_record(slot, r)),
            Item::Enum(e) => Item::Enum(self.rw_enum(slot, e)),
            Item::Trait(t) => Item::Trait(self.rw_trait(slot, t)),
            Item::Impl(decl) => Item::Impl(self.rw_impl(slot, decl)),
            Item::Capability(c) => Item::Capability(self.rw_capability(slot, c)),
            Item::Grant(g) => Item::Grant(self.rw_grant(slot, g)),
            Item::Const(c) => Item::Const(self.rw_const(slot, c)),
            Item::Effect(e) => Item::Effect(self.rw_effect(slot, e)),
            Item::LowLevel { items, span } => Item::LowLevel {
                items: self.rw_items(slot, items),
                span: span.clone(),
            },
            Item::Export(export) => match &export.declaration {
                Exportable::Fn(f) => {
                    let function = self.rw_fn(slot, f, true);
                    if is_entry {
                        Item::Export(ExportDecl {
                            version: export.version.clone(),
                            declaration: Exportable::Fn(function),
                            span: export.span.clone(),
                        })
                    } else {
                        Item::Fn(function)
                    }
                }
                Exportable::Const(c) => {
                    let constant = self.rw_const(slot, c);
                    if is_entry {
                        Item::Export(ExportDecl {
                            version: export.version.clone(),
                            declaration: Exportable::Const(constant),
                            span: export.span.clone(),
                        })
                    } else {
                        Item::Const(constant)
                    }
                }
                Exportable::Capability(c) => {
                    let capability = self.rw_capability(slot, c);
                    if is_entry {
                        Item::Export(ExportDecl {
                            version: export.version.clone(),
                            declaration: Exportable::Capability(capability),
                            span: export.span.clone(),
                        })
                    } else {
                        Item::Capability(capability)
                    }
                }
                // Exported types are an import-surface feature only; TIR has no
                // record/enum export kind, so the wrapper is always stripped.
                Exportable::Record(r) => Item::Record(self.rw_record(slot, r)),
                Exportable::Enum(e) => Item::Enum(self.rw_enum(slot, e)),
            },
        }
    }

    fn rw_generic_params(&mut self, slot: usize, params: &[GenericParam]) -> Vec<GenericParam> {
        params
            .iter()
            .map(|param| GenericParam {
                name: self.map_type(slot, &param.name),
                bound: param.bound.as_ref().map(|bound| self.map_type(slot, bound)),
                span: param.span.clone(),
            })
            .collect()
    }

    fn rw_params(&mut self, slot: usize, params: &[Param]) -> Vec<Param> {
        params
            .iter()
            .map(|param| Param {
                modifier: param.modifier.clone(),
                name: self.map_value(slot, &param.name),
                ty: self.rw_type(slot, &param.ty),
                requires: param.requires.clone(),
                span: param.span.clone(),
            })
            .collect()
    }

    fn rw_effects(&mut self, slot: usize, effects: &themis_parser::Effects) -> themis_parser::Effects {
        match effects {
            themis_parser::Effects::None { span } => themis_parser::Effects::None { span: span.clone() },
            themis_parser::Effects::Set { refs, span } => themis_parser::Effects::Set {
                refs: refs.iter().map(|reference| self.map_type(slot, reference)).collect(),
                span: span.clone(),
            },
        }
    }

    fn rw_fn(&mut self, slot: usize, f: &FnDecl, rename: bool) -> FnDecl {
        FnDecl {
            name: if rename {
                self.map_value(slot, &f.name)
            } else {
                f.name.clone()
            },
            generic_params: self.rw_generic_params(slot, &f.generic_params),
            lifetime_params: f.lifetime_params.clone(),
            params: self.rw_params(slot, &f.params),
            ret: self.rw_type(slot, &f.ret),
            effects: self.rw_effects(slot, &f.effects),
            body: self.rw_stmts(slot, &f.body),
            dependent: f.dependent,
            span: f.span.clone(),
        }
    }

    fn rw_record(&mut self, slot: usize, r: &RecordDecl) -> RecordDecl {
        RecordDecl {
            name: self.map_type(slot, &r.name),
            generic_params: self.rw_generic_params(slot, &r.generic_params),
            lifetime_params: r.lifetime_params.clone(),
            fields: r
                .fields
                .iter()
                .map(|field| themis_parser::FieldDecl {
                    name: field.name.clone(),
                    ty: self.rw_type(slot, &field.ty),
                    span: field.span.clone(),
                })
                .collect(),
            span: r.span.clone(),
        }
    }

    fn rw_enum(&mut self, slot: usize, e: &EnumDecl) -> EnumDecl {
        EnumDecl {
            name: self.map_type(slot, &e.name),
            generic_params: self.rw_generic_params(slot, &e.generic_params),
            lifetime_params: e.lifetime_params.clone(),
            variants: e
                .variants
                .iter()
                .map(|variant| themis_parser::Variant {
                    name: self.map_value(slot, &variant.name),
                    payload: variant
                        .payload
                        .iter()
                        .map(|payload| self.rw_type(slot, payload))
                        .collect(),
                    span: variant.span.clone(),
                })
                .collect(),
            span: e.span.clone(),
        }
    }

    fn rw_sig(&mut self, slot: usize, sig: &TraitSig) -> TraitSig {
        TraitSig {
            name: sig.name.clone(),
            generic_params: self.rw_generic_params(slot, &sig.generic_params),
            lifetime_params: sig.lifetime_params.clone(),
            params: self.rw_params(slot, &sig.params),
            ret: self.rw_type(slot, &sig.ret),
            effects: self.rw_effects(slot, &sig.effects),
            dependent: sig.dependent,
            span: sig.span.clone(),
        }
    }

    fn rw_trait(&mut self, slot: usize, t: &TraitDecl) -> TraitDecl {
        TraitDecl {
            name: self.map_type(slot, &t.name),
            generic_params: self.rw_generic_params(slot, &t.generic_params),
            lifetime_params: t.lifetime_params.clone(),
            sigs: t.sigs.iter().map(|sig| self.rw_sig(slot, sig)).collect(),
            span: t.span.clone(),
        }
    }

    fn rw_impl(&mut self, slot: usize, decl: &ImplDecl) -> ImplDecl {
        let trait_name = if decl.trait_name.name.contains('.') {
            let mapped = self
                .resolve_qualified_type(slot, &decl.trait_name.name, &decl.trait_name.span)
                .unwrap_or_else(|| decl.trait_name.name.clone());
            Ident {
                name: mapped,
                span: decl.trait_name.span.clone(),
            }
        } else {
            self.map_type(slot, &decl.trait_name)
        };
        ImplDecl {
            generic_params: self.rw_generic_params(slot, &decl.generic_params),
            lifetime_params: decl.lifetime_params.clone(),
            trait_name,
            for_type: self.rw_type(slot, &decl.for_type),
            items: decl
                .items
                .iter()
                .map(|method| self.rw_fn(slot, method, false))
                .collect(),
            special: decl.special,
            span: decl.span.clone(),
        }
    }

    fn rw_capability(&mut self, slot: usize, c: &CapabilityDecl) -> CapabilityDecl {
        CapabilityDecl {
            name: self.map_value(slot, &c.name),
            class: c.class,
            span: c.span.clone(),
        }
    }

    fn rw_grant(&mut self, slot: usize, g: &GrantDecl) -> GrantDecl {
        GrantDecl {
            capability: self.resolve_capability_name(slot, &g.capability),
            boundary: g.boundary.clone(),
            audit: g.audit,
            span: g.span.clone(),
        }
    }

    fn rw_const(&mut self, slot: usize, c: &ConstDecl) -> ConstDecl {
        ConstDecl {
            name: self.map_value(slot, &c.name),
            ty: self.rw_type(slot, &c.ty),
            value: self.rw_expr(slot, &c.value),
            budget: c.budget.clone(),
            span: c.span.clone(),
        }
    }

    fn rw_effect(&mut self, slot: usize, e: &EffectDecl) -> EffectDecl {
        EffectDecl {
            name: self.map_type(slot, &e.name),
            ops: e.ops.iter().map(|sig| self.rw_sig(slot, sig)).collect(),
            span: e.span.clone(),
        }
    }

    // -- statements ---------------------------------------------------------

    fn rw_stmts(&mut self, slot: usize, stmts: &[Stmt]) -> Vec<Stmt> {
        stmts.iter().map(|stmt| self.rw_stmt(slot, stmt)).collect()
    }

    fn rw_lvalue(&mut self, slot: usize, lvalue: &LValue) -> LValue {
        let mut parts = lvalue.parts.clone();
        if let Some(first) = parts.first_mut() {
            *first = self.map_value(slot, first);
        }
        LValue {
            parts,
            span: lvalue.span.clone(),
        }
    }

    fn rw_place(&mut self, slot: usize, place: &themis_parser::Place) -> themis_parser::Place {
        let mut parts = place.parts.clone();
        if let Some(first) = parts.first_mut() {
            *first = self.map_value(slot, first);
        }
        themis_parser::Place {
            parts,
            span: place.span.clone(),
        }
    }

    fn rw_stmt(&mut self, slot: usize, stmt: &Stmt) -> Stmt {
        match stmt {
            Stmt::Let {
                mutable,
                name,
                ty,
                value,
                span,
            } => Stmt::Let {
                mutable: *mutable,
                name: self.map_value(slot, name),
                ty: ty.as_ref().map(|ty| self.rw_type(slot, ty)),
                value: self.rw_expr(slot, value),
                span: span.clone(),
            },
            Stmt::Assign {
                target,
                value,
                span,
            } => Stmt::Assign {
                target: self.rw_lvalue(slot, target),
                value: self.rw_expr(slot, value),
                span: span.clone(),
            },
            Stmt::Ret { value, span } => Stmt::Ret {
                value: self.rw_expr(slot, value),
                span: span.clone(),
            },
            Stmt::Scope {
                name,
                policy,
                timeout,
                cancel,
                body,
                span,
            } => Stmt::Scope {
                name: self.map_value(slot, name),
                policy: *policy,
                timeout: timeout.clone(),
                cancel: cancel.as_ref().map(|cancel| self.map_value(slot, cancel)),
                body: self.rw_stmts(slot, body),
                span: span.clone(),
            },
            Stmt::Task { name, body, span } => Stmt::Task {
                name: self.map_value(slot, name),
                body: self.rw_stmts(slot, body),
                span: span.clone(),
            },
            Stmt::Region {
                name,
                alloc,
                arena,
                body,
                span,
            } => Stmt::Region {
                name: self.map_value(slot, name),
                alloc: self.map_value(slot, alloc),
                arena: *arena,
                body: self.rw_stmts(slot, body),
                span: span.clone(),
            },
            Stmt::Checkpoint { token, span } => Stmt::Checkpoint {
                token: self.map_value(slot, token),
                span: span.clone(),
            },
            Stmt::Load { path, span } => Stmt::Load {
                path: path.clone(),
                span: span.clone(),
            },
            Stmt::Unload { name, span } => Stmt::Unload {
                name: name.clone(),
                span: span.clone(),
            },
            Stmt::Expr { expr, span } => Stmt::Expr {
                expr: self.rw_expr(slot, expr),
                span: span.clone(),
            },
            Stmt::DetachedTask { name, body, span } => Stmt::DetachedTask {
                name: self.map_value(slot, name),
                body: self.rw_stmts(slot, body),
                span: span.clone(),
            },
        }
    }

    // -- expressions --------------------------------------------------------

    fn rw_ext(&mut self, slot: usize, ext: Option<&ExprExt>) -> Option<ExprExt> {
        ext.map(|ext| match ext {
            ExprExt::Propagate { operand } => ExprExt::Propagate {
                operand: Box::new(self.rw_expr(slot, operand)),
            },
            ExprExt::Attenuate { capability, rights } => ExprExt::Attenuate {
                capability: self.map_value(slot, capability),
                rights: rights.clone(),
            },
            ExprExt::ConvertTo { target, operand } => ExprExt::ConvertTo {
                target: self.rw_type(slot, target),
                operand: Box::new(self.rw_expr(slot, operand)),
            },
            ExprExt::Panic { class, operand } => ExprExt::Panic {
                class: *class,
                operand: Box::new(self.rw_expr(slot, operand)),
            },
        })
    }

    fn rw_expr(&mut self, slot: usize, expr: &Expr) -> Expr {
        // Detect a field-access chain rooted at an import alias.
        if let Some(chain) = qualified_chain(expr) {
            if chain.len() >= 2 && self.aliases[slot].contains_key(&chain[0].0) {
                if let Some(replacement) = self.rw_qualified_chain(slot, &chain, expr) {
                    return replacement;
                }
                return expr.clone();
            }
        }
        let ext = self.rw_ext(slot, expr.ext.as_ref());
        let kind = match &expr.kind {
            ExprKind::Int { text } => ExprKind::Int { text: text.clone() },
            ExprKind::Float { text } => ExprKind::Float { text: text.clone() },
            ExprKind::String { text } => ExprKind::String { text: text.clone() },
            ExprKind::Bool(value) => ExprKind::Bool(*value),
            ExprKind::Unit => ExprKind::Unit,
            ExprKind::Ident(ident) => ExprKind::Ident(self.map_value(slot, ident)),
            ExprKind::BinOp { op, lhs, rhs } => ExprKind::BinOp {
                op: op.clone(),
                lhs: Box::new(self.rw_expr(slot, lhs)),
                rhs: Box::new(self.rw_expr(slot, rhs)),
            },
            ExprKind::Not { expr } => ExprKind::Not {
                expr: Box::new(self.rw_expr(slot, expr)),
            },
            ExprKind::Move { expr } => ExprKind::Move {
                expr: Box::new(self.rw_expr(slot, expr)),
            },
            ExprKind::Borrow {
                region,
                mutable,
                target,
            } => ExprKind::Borrow {
                region: region.clone(),
                mutable: *mutable,
                target: Box::new(self.rw_expr(slot, target)),
            },
            ExprKind::Paren { inner } => ExprKind::Paren {
                inner: Box::new(self.rw_expr(slot, inner)),
            },
            ExprKind::Tuple(items) => {
                ExprKind::Tuple(items.iter().map(|item| self.rw_expr(slot, item)).collect())
            }
            ExprKind::RecordLit(fields) => ExprKind::RecordLit(
                fields
                    .iter()
                    .map(|field| themis_parser::FieldInit {
                        name: field.name.clone(),
                        value: self.rw_expr(slot, &field.value),
                        span: field.span.clone(),
                    })
                    .collect(),
            ),
            ExprKind::ArrayLit(items) => {
                ExprKind::ArrayLit(items.iter().map(|item| self.rw_expr(slot, item)).collect())
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => ExprKind::If {
                cond: Box::new(self.rw_expr(slot, cond)),
                then_branch: Box::new(self.rw_expr(slot, then_branch)),
                else_branch: Box::new(self.rw_expr(slot, else_branch)),
            },
            ExprKind::Match { scrutinee, arms } => ExprKind::Match {
                scrutinee: Box::new(self.rw_expr(slot, scrutinee)),
                arms: arms
                    .iter()
                    .map(|arm| themis_parser::Arm {
                        pattern: self.rw_pattern(slot, &arm.pattern),
                        body: self.rw_expr(slot, &arm.body),
                        span: arm.span.clone(),
                    })
                    .collect(),
            },
            ExprKind::Atomic { inner } => ExprKind::Atomic {
                inner: Box::new(self.rw_expr(slot, inner)),
            },
            ExprKind::Alloc { allocator, ty } => ExprKind::Alloc {
                allocator: self.map_value(slot, allocator),
                ty: self.rw_type(slot, ty),
            },
            ExprKind::Load {
                tier,
                tier_span,
                place,
                atomic_prefix,
            } => ExprKind::Load {
                tier: tier.clone(),
                tier_span: tier_span.clone(),
                place: self.rw_place(slot, place),
                atomic_prefix: *atomic_prefix,
            },
            ExprKind::Store {
                tier,
                tier_span,
                place,
                value,
                atomic_prefix,
            } => ExprKind::Store {
                tier: tier.clone(),
                tier_span: tier_span.clone(),
                place: self.rw_place(slot, place),
                value: Box::new(self.rw_expr(slot, value)),
                atomic_prefix: *atomic_prefix,
            },
            ExprKind::Cas {
                tier,
                tier_span,
                place,
                expected,
                desired,
                atomic_prefix,
            } => ExprKind::Cas {
                tier: tier.clone(),
                tier_span: tier_span.clone(),
                place: self.rw_place(slot, place),
                expected: Box::new(self.rw_expr(slot, expected)),
                desired: Box::new(self.rw_expr(slot, desired)),
                atomic_prefix: *atomic_prefix,
            },
            ExprKind::Dispatch { name, args } => {
                if !self.slots[slot].is_entry {
                    let module = self.slots[slot].id.clone();
                    self.diags.push(diagnostic(
                        "MOD-ERR-UNSUPPORTED",
                        &expr.span,
                        vec!["a direct call in an imported module".to_string()],
                        format!("`dispatch {}` in non-entry module `{}`", name.name, module),
                        vec!["the merged first-increment build keeps the export table for the entry module only; `dispatch` targets the current module's own export table and is not available in imported modules".to_string()],
                        Vec::new(),
                    ));
                }
                ExprKind::Dispatch {
                    name: self.map_value(slot, name),
                    args: args.iter().map(|arg| self.rw_expr(slot, arg)).collect(),
                }
            }
            ExprKind::Field { base, field } => ExprKind::Field {
                base: Box::new(self.rw_expr(slot, base)),
                field: field.clone(),
            },
            ExprKind::Call { callee, args } => ExprKind::Call {
                callee: Box::new(self.rw_expr(slot, callee)),
                args: args.iter().map(|arg| self.rw_expr(slot, arg)).collect(),
            },
            ExprKind::Declassify { expr } => ExprKind::Declassify {
                expr: Box::new(self.rw_expr(slot, expr)),
            },
            ExprKind::Handler { body, clauses } => ExprKind::Handler {
                body: Box::new(self.rw_expr(slot, body)),
                clauses: clauses
                    .iter()
                    .map(|clause| match clause {
                        themis_parser::HandlerClause::Return { binding, body, span } => {
                            themis_parser::HandlerClause::Return {
                                binding: self.map_value(slot, binding),
                                body: self.rw_expr(slot, body),
                                span: span.clone(),
                            }
                        }
                        themis_parser::HandlerClause::Op { op, params, body, span } => {
                            themis_parser::HandlerClause::Op {
                                op: op.clone(),
                                params: params.iter().map(|param| self.map_value(slot, param)).collect(),
                                body: self.rw_expr(slot, body),
                                span: span.clone(),
                            }
                        }
                    })
                    .collect(),
            },
            ExprKind::Perform { effect, op, args } => ExprKind::Perform {
                effect: effect.as_ref().map(|effect| self.map_type(slot, effect)),
                op: op.clone(),
                args: args.iter().map(|arg| self.rw_expr(slot, arg)).collect(),
            },
            ExprKind::Resume { value } => ExprKind::Resume {
                value: Box::new(self.rw_expr(slot, value)),
            },
        };
        Expr {
            kind,
            ext,
            span: expr.span.clone(),
        }
    }

    fn rw_qualified_chain(
        &mut self,
        slot: usize,
        chain: &[(String, Span)],
        original: &Expr,
    ) -> Option<Expr> {
        let member = match chain.len() {
            2 => self.resolve_value_chain(slot, chain)?,
            3 => self.resolve_variant_chain(slot, chain)?,
            _ => {
                let actual = chain
                    .iter()
                    .map(|(name, _)| name.as_str())
                    .collect::<Vec<_>>()
                    .join(".");
                let span = chain.last().map(|(_, span)| span.clone())?;
                self.unknown_member(
                    &span,
                    &actual,
                    "qualified references are `alias.name` for functions/constants/capabilities and `alias.EnumName.VariantName` for enum variants",
                );
                return None;
            }
        };
        Some(Expr {
            kind: ExprKind::Ident(Ident {
                name: member,
                span: original.span.clone(),
            }),
            ext: original.ext.clone(),
            span: original.span.clone(),
        })
    }

    // -- patterns -----------------------------------------------------------

    fn rw_pattern(&mut self, slot: usize, pattern: &Pattern) -> Pattern {
        match pattern {
            Pattern::Wildcard { span } => Pattern::Wildcard { span: span.clone() },
            Pattern::Int { text, span } => Pattern::Int {
                text: text.clone(),
                span: span.clone(),
            },
            Pattern::String { text, span } => Pattern::String {
                text: text.clone(),
                span: span.clone(),
            },
            Pattern::Bool { value, span } => Pattern::Bool {
                value: *value,
                span: span.clone(),
            },
            Pattern::Ident { name } => {
                if name.name.contains('.') {
                    let mapped = self
                        .resolve_qualified_variant(slot, &name.name, &name.span)
                        .unwrap_or_else(|| name.name.clone());
                    Pattern::Ident {
                        name: Ident {
                            name: mapped,
                            span: name.span.clone(),
                        },
                    }
                } else {
                    Pattern::Ident {
                        name: self.map_value(slot, name),
                    }
                }
            }
            Pattern::Variant {
                name,
                payload,
                span,
            } => {
                let mapped = if name.name.contains('.') {
                    self.resolve_qualified_variant(slot, &name.name, &name.span)
                        .unwrap_or_else(|| name.name.clone())
                } else {
                    self.map_value(slot, name).name
                };
                Pattern::Variant {
                    name: Ident {
                        name: mapped,
                        span: name.span.clone(),
                    },
                    payload: payload
                        .iter()
                        .map(|sub| self.rw_pattern(slot, sub))
                        .collect(),
                    span: span.clone(),
                }
            }
            Pattern::Record { name, fields, span } => {
                let mapped = if name.name.contains('.') {
                    self.resolve_qualified_type(slot, &name.name, &name.span)
                        .unwrap_or_else(|| name.name.clone())
                } else {
                    self.map_type(slot, name).name
                };
                Pattern::Record {
                    name: Ident {
                        name: mapped,
                        span: name.span.clone(),
                    },
                    fields: fields
                        .iter()
                        .map(|field| themis_parser::FieldPattern {
                            name: field.name.clone(),
                            pattern: self.rw_pattern(slot, &field.pattern),
                            span: field.span.clone(),
                        })
                        .collect(),
                    span: span.clone(),
                }
            }
        }
    }

    // -- types --------------------------------------------------------------

    fn rw_type(&mut self, slot: usize, ty: &Type) -> Type {
        match ty {
            Type::Prim { kind, span } => Type::Prim {
                kind: kind.clone(),
                span: span.clone(),
            },
            Type::Named { name, args, span } => {
                if name.name == "capability" && args.len() == 1 {
                    if let Type::Named {
                        name: cap_name,
                        args: cap_args,
                        span: cap_span,
                    } = &args[0]
                    {
                        if cap_args.is_empty() {
                            let resolved = self.resolve_capability_name(slot, cap_name);
                            return Type::Named {
                                name: name.clone(),
                                args: vec![Type::Named {
                                    name: resolved,
                                    args: Vec::new(),
                                    span: cap_span.clone(),
                                }],
                                span: span.clone(),
                            };
                        }
                    }
                }
                if name.name.contains('.') {
                    let mapped = self
                        .resolve_qualified_type(slot, &name.name, &name.span)
                        .unwrap_or_else(|| name.name.clone());
                    Type::Named {
                        name: Ident {
                            name: mapped,
                            span: name.span.clone(),
                        },
                        args: args.iter().map(|arg| self.rw_type(slot, arg)).collect(),
                        span: span.clone(),
                    }
                } else {
                    Type::Named {
                        name: self.map_type(slot, name),
                        args: args.iter().map(|arg| self.rw_type(slot, arg)).collect(),
                        span: span.clone(),
                    }
                }
            }
            Type::Tuple { elems, span } => Type::Tuple {
                elems: elems.iter().map(|elem| self.rw_type(slot, elem)).collect(),
                span: span.clone(),
            },
            Type::Record { fields, span } => Type::Record {
                fields: fields
                    .iter()
                    .map(|field| themis_parser::FieldDecl {
                        name: field.name.clone(),
                        ty: self.rw_type(slot, &field.ty),
                        span: field.span.clone(),
                    })
                    .collect(),
                span: span.clone(),
            },
            Type::Array { elem, size, span } => Type::Array {
                elem: Box::new(self.rw_type(slot, elem)),
                size: size.clone(),
                span: span.clone(),
            },
            Type::Slice { elem, span } => Type::Slice {
                elem: Box::new(self.rw_type(slot, elem)),
                span: span.clone(),
            },
            Type::Linear { inner, span } => Type::Linear {
                inner: Box::new(self.rw_type(slot, inner)),
                span: span.clone(),
            },
            Type::Atomic { inner, span } => Type::Atomic {
                inner: Box::new(self.rw_type(slot, inner)),
                span: span.clone(),
            },
            Type::Borrow {
                region,
                mutable,
                target,
                span,
            } => Type::Borrow {
                region: region.clone(),
                mutable: *mutable,
                target: Box::new(self.rw_type(slot, target)),
                span: span.clone(),
            },
            Type::Fn {
                params,
                ret,
                dependent,
                span,
            } => Type::Fn {
                params: params.iter().map(|param| self.rw_type(slot, param)).collect(),
                ret: Box::new(self.rw_type(slot, ret)),
                dependent: *dependent,
                span: span.clone(),
            },
            Type::Secret { inner, span } => Type::Secret {
                inner: Box::new(self.rw_type(slot, inner)),
                span: span.clone(),
            },
            Type::Refined {
                base,
                predicate,
                span,
            } => Type::Refined {
                base: Box::new(self.rw_type(slot, base)),
                predicate: Box::new(self.rw_expr(slot, predicate)),
                span: span.clone(),
            },
        }
    }
}

/// Return the identifier chain of a pure field-access expression rooted at an
/// identifier. `core.widget` -> `[("core", ..), ("widget", ..)]`;
/// `core.kind.ready` -> three entries. Returns `None` for any other base.
fn qualified_chain(expr: &Expr) -> Option<Vec<(String, Span)>> {
    match &expr.kind {
        ExprKind::Ident(ident) => Some(vec![(ident.name.clone(), ident.span.clone())]),
        ExprKind::Field { base, field } => {
            let mut chain = qualified_chain(base)?;
            chain.push((field.name.clone(), field.span.clone()));
            Some(chain)
        }
        _ => None,
    }
}
