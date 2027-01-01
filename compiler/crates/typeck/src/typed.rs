// SPDX-License-Identifier: Apache-2.0

//! Public typed-model API for checked modules.
//!
//! The typed model is built from the same checker state that produces
//! `CheckResult`; it performs no re-checking and emits no diagnostics. All
//! spans and types are recorded by the ordinary checking passes and read back
//! while walking the module AST in source order.

use std::collections::HashMap;

use themis_parser::{
    BinOp, Exportable, Expr, ExprKind, FnDecl, GenericParam, Item, Module, ParamMod, Pattern, Span,
    Stmt, Tier,
};

use crate::check::{Checker, LocalKind};
use crate::resolve::{EnumDef, TypeDef, ValueDef};
use crate::ty::{type_text, Ty};
use crate::{
    CompileTimeBudgets, ConstValue, ImplSelectionEntry, MonomorphizationCaps, SpecializationEntry,
};

pub(crate) type SpanKey = (usize, u64, u64);

pub(crate) fn key_for(module_idx: usize, span: &Span) -> SpanKey {
    (module_idx, span.start_byte, span.end_byte)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedCheck {
    pub result: crate::CheckResult,
    pub typed: Option<TypedModule>,
}

pub fn check_module_typed(module: &Module) -> TypedCheck {
    let (result, typed) = crate::check::check_build_internal(
        &[(String::new(), module.clone())],
        crate::BuildProfile::default(),
        true,
    );
    TypedCheck { result, typed }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedModule {
    pub module_id: String,
    pub module_name: String,
    pub generation_id: String,
    /// Parser grammar only accepts `tree_borrows`, so this is fixed.
    pub aliasing: String,
    pub declarations: Vec<TypedDeclaration>,
    pub functions: Vec<TypedFunction>,
    pub compile_time_budgets: CompileTimeBudgets,
    pub monomorphization_caps: MonomorphizationCaps,
    pub specializations: Vec<SpecializationEntry>,
    pub impl_selection: Vec<ImplSelectionEntry>,
    pub type_instantiations: Vec<TypedTypeInstantiation>,
    pub capability_decls: Vec<TypedCapabilityDecl>,
    pub capability_grants: Vec<TypedCapabilityGrant>,
    pub capability_values: Vec<TypedCapabilityValue>,
    pub attenuations: Vec<TypedAttenuation>,
    /// Stage B WP-09 error-model metadata (DR-LDS-O07/O08/O09, D-16).
    pub conversion_relations: Vec<TypedConversionRelation>,
    pub propagations: Vec<TypedPropagation>,
    pub conversions: Vec<TypedConversion>,
    pub failure_paths: Vec<TypedFailurePath>,
    pub panic_sites: Vec<TypedPanicSite>,
    pub carrier_constructors: Vec<TypedCarrierConstructor>,
    pub error_path_coverage: TypedErrorPathCoverage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedConversionRelation {
    pub id: String,
    pub from: Ty,
    pub to: Ty,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedPropagation {
    pub span: Span,
    pub operand_ty: Ty,
    pub success_ty: Ty,
    pub return_ty: Ty,
    pub conversion_relation_id: Option<String>,
    /// Fixed match desugaring: success/Some branch binds and continues, the
    /// failure/None branch returns through the single convert node.
    pub desugar_success_pattern: String,
    pub desugar_failure_pattern: String,
    pub conversion_node_count: usize,
    pub path_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedConversion {
    pub span: Span,
    pub operand_ty: Ty,
    pub target_ty: Ty,
    pub conversion_relation_id: String,
    pub conversion_node_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedFailurePath {
    pub path_id: String,
    pub category: String,
    pub exit_kind: String,
    pub node: Option<String>,
    pub conversion_relation_id: Option<String>,
    pub branch: String,
    pub arm_span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedPanicSite {
    pub span: Span,
    pub class: String,
    pub termination: String,
    pub runtime_check_id: String,
    pub path_id: String,
    pub live_linear: Vec<String>,
    pub live_capability: Vec<String>,
    pub function: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedCarrierConstructor {
    pub span: Span,
    pub constructor: String,
    pub carrier_ty: Ty,
    pub payload_ty: Option<Ty>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedErrorPathCoverage {
    /// D-16 domain 9 path universe emitted by the compiler: every path id in
    /// canonical form, listed as uncovered until verifier/test evidence is bound.
    pub marker: String,
    pub path_ids: Vec<String>,
    pub covered_path_ids: Vec<String>,
    pub uncovered_path_ids: Vec<String>,
    pub result_failure_edges: usize,
    pub propagation_failure_edges: usize,
    pub abnormal_termination_paths: usize,
}

/// Typed form of the Stage B expression extensions that are otherwise dropped
/// (DR-LDS-O07/O08/O09). Errors-conversion relations and failure-path ids are
/// recorded here for the typed model and later stages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedExprExt {
    Propagate {
        operand: Box<TypedExpr>,
        conversion_relation_id: Option<String>,
        failure_path_id: String,
        desugar_success_pattern: String,
        desugar_failure_pattern: String,
        conversion_node_count: usize,
    },
    ConvertTo {
        target: Ty,
        operand: Box<TypedExpr>,
        conversion_relation_id: String,
        conversion_node_count: usize,
    },
    Panic {
        class: String,
        termination: String,
        operand: Box<TypedExpr>,
        runtime_check_id: String,
        path_id: String,
    },
    /// Stage B capability attenuation kept from the AST (DR-LDS-O13):
    /// `attenuate PARENT { rights }`.
    Attenuate {
        parent: String,
        capability: String,
        rights: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedCoverage {
    pub effects: String,
    pub capabilities: String,
    /// Region-analysis coverage marker (schema 0.0.7 section 1.8): present
    /// when the function body contains a region, arena, scope or task block,
    /// absent when the analysis ran and found no region obligation.
    pub regions: String,
    pub obligations: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedCapabilityDecl {
    pub symbol_id: String,
    pub name: String,
    pub class: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedCapabilityGrant {
    pub symbol_id: String,
    pub capability: String,
    pub boundary: String,
    pub audit: bool,
    pub is_param: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedCapabilityValue {
    pub name: String,
    pub capability: String,
    pub rights: Vec<String>,
    pub parent: Option<String>,
    pub chain: Vec<String>,
    pub root_boundary: String,
    pub origin_scope: usize,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedAttenuation {
    pub span: Span,
    pub parent: String,
    pub capability: String,
    pub rights: Vec<String>,
    pub parent_chain: Vec<String>,
    pub root_boundary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedTypeInstantiation {
    pub span: Span,
    pub symbol_id: String,
    pub name: String,
    pub kind: String,
    pub type_args: Vec<Ty>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedDeclaration {
    pub symbol_id: String,
    pub name: String,
    pub span: Span,
    pub kind: TypedDeclarationKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedDeclarationKind {
    Record {
        generic_params: Vec<TypedGenericParam>,
        fields: Vec<(String, Ty)>,
    },
    Enum {
        generic_params: Vec<TypedGenericParam>,
        variants: Vec<(String, Vec<Ty>)>,
    },
    Trait {
        generic_params: Vec<TypedGenericParam>,
        methods: Vec<TypedTraitMethod>,
    },
    Impl {
        generic_params: Vec<TypedGenericParam>,
        trait_name: String,
        for_type: Ty,
        method_fn_ids: Vec<String>,
    },
    Capability,
    Grant {
        capability: String,
        boundary: String,
    },
    Const {
        name: String,
        ty: Ty,
        value: Option<ConstValue>,
        budget: String,
    },
    Fn {
        function_index: usize,
    },
    Export {
        version: String,
        kind: String,
        symbol_id: String,
        name: String,
        function_index: Option<usize>,
        inner: Box<TypedDeclarationKind>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedTraitMethod {
    pub name: String,
    pub params: Vec<TypedParam>,
    pub ret: Ty,
    pub effects: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedFunction {
    pub symbol_id: String,
    pub name: String,
    /// `"public"` for an exported function, `"private"` otherwise.
    pub visibility: String,
    pub generic_params: Vec<TypedGenericParam>,
    pub effects: Vec<String>,
    pub params: Vec<TypedParam>,
    pub ret: Ty,
    pub coverage: TypedCoverage,
    /// True for a function lowered from a `low_level` block.
    pub low_level: bool,
    pub body: TypedFnBody,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedGenericParam {
    pub name: String,
    pub bound: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedParam {
    /// `"move"`, `"allocator"` or `"grant"` when present.
    pub modifier: Option<String>,
    pub name: String,
    pub ty: Ty,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedFnBody {
    pub stmts: Vec<TypedStmt>,
}

/// Binding kind of a locally bound name. Pattern bindings are immutable let
/// bindings; const and other non-local place bases are recorded as immutable
/// let bindings too (they only occur in rejected programs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedBindingKind {
    Let { mutable: bool },
    Param,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedStmt {
    pub span: Span,
    pub kind: TypedStmtKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedTimeoutClause {
    pub value: String,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedStmtKind {
    Let {
        mutable: bool,
        binding_kind: TypedBindingKind,
        name: String,
        ty: Ty,
        value: TypedExpr,
    },
    Assign {
        target: TypedPlace,
        value: TypedExpr,
    },
    Ret {
        value: TypedExpr,
    },
    Scope {
        name: String,
        policy: Option<String>,
        timeout: Option<TypedTimeoutClause>,
        cancel_token: Option<String>,
        body: Vec<TypedStmt>,
    },
    Task {
        name: String,
        body: Vec<TypedStmt>,
    },
    Checkpoint {
        token: String,
    },
    Region {
        name: String,
        alloc: String,
        arena: bool,
        body: Vec<TypedStmt>,
    },
    Load {
        path_raw: String,
        module_id: String,
    },
    Unload {
        name: String,
    },
    Expr {
        expr: TypedExpr,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedExpr {
    pub ty: Ty,
    pub span: Span,
    pub kind: TypedExprKind,
    /// Stage B propagate/convert_to/panic extension kept from the AST.
    pub ext: Option<TypedExprExt>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedExprKind {
    Int {
        text: String,
    },
    Float {
        text: String,
    },
    String {
        text: String,
    },
    Bool(bool),
    Unit,
    Ident {
        name: String,
        target: TypedIdentTarget,
    },
    BinOp {
        op: BinOp,
        lhs: Box<TypedExpr>,
        rhs: Box<TypedExpr>,
    },
    Not {
        expr: Box<TypedExpr>,
    },
    Move {
        expr: Box<TypedExpr>,
    },
    Borrow {
        region: String,
        mutable: bool,
        target: Box<TypedExpr>,
    },
    Paren {
        inner: Box<TypedExpr>,
    },
    Tuple(Vec<TypedExpr>),
    RecordLit {
        fields: Vec<TypedFieldInit>,
    },
    ArrayLit(Vec<TypedExpr>),
    If {
        cond: Box<TypedExpr>,
        then_branch: Box<TypedExpr>,
        else_branch: Box<TypedExpr>,
    },
    Match {
        scrutinee: Box<TypedExpr>,
        arms: Vec<TypedArm>,
    },
    Atomic {
        inner: Box<TypedExpr>,
    },
    Alloc {
        allocator: String,
        allocator_target: TypedIdentTarget,
        ty: Ty,
    },
    Load {
        tier: Tier,
        place: TypedPlace,
    },
    Store {
        tier: Tier,
        place: TypedPlace,
        value: Box<TypedExpr>,
    },
    Cas {
        tier: Tier,
        place: TypedPlace,
        expected: Box<TypedExpr>,
        desired: Box<TypedExpr>,
    },
    Dispatch {
        name: String,
        target: TypedCallTarget,
        args: Vec<TypedExpr>,
    },
    Field {
        base: Box<TypedExpr>,
        field: String,
        field_ty: Ty,
    },
    Call {
        callee: Box<TypedExpr>,
        args: Vec<TypedExpr>,
        target: TypedCallTarget,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedFieldInit {
    pub name: String,
    pub value: TypedExpr,
    pub ty: Ty,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedArm {
    pub pattern: TypedPattern,
    pub body: TypedExpr,
    pub span: Span,
    /// D-16 failure-path record for a failure (err/none) branch of a
    /// Result/Option match; None for success/catch-all branches.
    pub failure_path: Option<TypedFailurePath>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedIdentTarget {
    Local {
        name: String,
        ty: Ty,
        binding_kind: TypedBindingKind,
    },
    Const {
        name: String,
        symbol_id: String,
        ty: Ty,
    },
    Fn {
        name: String,
        symbol_id: String,
        ty: Ty,
    },
    Variant {
        enum_name: String,
        enum_symbol_id: String,
        variant_symbol_id: String,
        variant_name: String,
        payload_types: Vec<Ty>,
    },
    Unresolved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedCallTarget {
    Fn {
        symbol_id: String,
        name: String,
        type_args: Vec<Ty>,
        param_types: Vec<Ty>,
        ret: Ty,
    },
    Variant {
        enum_symbol_id: String,
        enum_name: String,
        variant_symbol_id: String,
        variant_name: String,
        enum_type_args: Vec<Ty>,
        payload_types: Vec<Ty>,
        ret: Ty,
    },
    Indirect {
        param_types: Vec<Ty>,
        ret: Ty,
    },
    /// Predeclared core function of THEMIS-LANG-LDS-001 section 4.5 written
    /// with the existing call syntax.
    Builtin {
        name: String,
        param_types: Vec<Ty>,
        ret: Ty,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedPlace {
    pub binding: TypedPlaceBinding,
    pub parts: Vec<String>,
    pub steps: Vec<TypedPlaceStep>,
    pub ty: Ty,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedPlaceBinding {
    pub name: String,
    pub binding_kind: TypedBindingKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedPlaceStep {
    pub field: String,
    pub ty: Ty,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedPattern {
    pub ty: Ty,
    pub span: Span,
    pub kind: TypedPatternKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedPatternKind {
    Wildcard,
    Ident {
        name: String,
        target: TypedIdentTarget,
        binding_kind: TypedBindingKind,
    },
    Int {
        text: String,
    },
    String {
        text: String,
    },
    Bool(bool),
    Variant {
        name: String,
        enum_name: String,
        enum_symbol_id: String,
        variant_symbol_id: String,
        payload: Vec<TypedPattern>,
        payload_types: Vec<Ty>,
    },
    Record {
        name: String,
        fields: Vec<TypedFieldPattern>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedFieldPattern {
    pub name: String,
    pub pattern: TypedPattern,
    pub ty: Ty,
}

#[derive(Debug, Clone)]
pub(crate) struct TypedFunctionHeader {
    pub symbol_id: String,
    pub name: String,
    pub generic_params: Vec<TypedGenericParam>,
    pub effects: Vec<String>,
    pub params: Vec<TypedParam>,
    pub ret: Ty,
}

#[derive(Debug, Clone)]
pub(crate) enum PatternKindInfo {
    Wildcard,
    Ident {
        target: TypedIdentTarget,
        binding_kind: TypedBindingKind,
    },
    Int,
    String,
    Bool,
    Variant {
        enum_name: String,
        enum_symbol_id: String,
        variant_symbol_id: String,
        payload_types: Vec<Ty>,
    },
    Record {
        fields: Vec<(String, Ty)>,
    },
}

#[derive(Default, Clone)]
pub(crate) struct TypedState {
    pub expr_types: HashMap<SpanKey, Ty>,
    pub ident_targets: HashMap<SpanKey, TypedIdentTarget>,
    pub call_targets: HashMap<SpanKey, TypedCallTarget>,
    pub places: HashMap<SpanKey, TypedPlace>,
    pub stmt_let_types: HashMap<SpanKey, Ty>,
    pub pattern_types: HashMap<SpanKey, Ty>,
    pub pattern_kinds: HashMap<SpanKey, PatternKindInfo>,
    pub fn_headers: HashMap<SpanKey, TypedFunctionHeader>,
    pub impl_for_types: HashMap<SpanKey, Ty>,
    pub type_instantiations: Vec<TypedTypeInstantiation>,
    pub propagations: HashMap<SpanKey, TypedPropagation>,
    pub conversions: HashMap<SpanKey, TypedConversion>,
    pub carrier_constructors: HashMap<SpanKey, TypedCarrierConstructor>,
    pub failure_paths: HashMap<SpanKey, TypedFailurePath>,
    pub panic_sites: HashMap<SpanKey, TypedPanicSite>,
}

pub(crate) fn map_local_kind(kind: LocalKind) -> TypedBindingKind {
    match kind {
        LocalKind::Let { mutable } => TypedBindingKind::Let { mutable },
        LocalKind::Param => TypedBindingKind::Param,
    }
}

pub(crate) fn generic_params_from_ast(params: &[GenericParam]) -> Vec<TypedGenericParam> {
    params
        .iter()
        .map(|p| TypedGenericParam {
            name: p.name.name.clone(),
            bound: p.bound.as_ref().map(|b| b.name.clone()),
        })
        .collect()
}

pub(crate) fn param_modifier(modifier: &Option<ParamMod>) -> Option<String> {
    modifier.as_ref().map(|m| match m {
        ParamMod::Move => "move".to_string(),
        ParamMod::Allocator => "allocator".to_string(),
        ParamMod::Grant => "grant".to_string(),
        ParamMod::Region => "region".to_string(),
        ParamMod::Cancel => "cancel".to_string(),
    })
}

fn span_pattern(pattern: &Pattern) -> &Span {
    match pattern {
        Pattern::Wildcard { span }
        | Pattern::Int { span, .. }
        | Pattern::String { span, .. }
        | Pattern::Bool { span, .. }
        | Pattern::Variant { span, .. }
        | Pattern::Record { span, .. } => span,
        Pattern::Ident { name } => &name.span,
    }
}

fn concrete(ty: &Ty) -> bool {
    !crate::coherence::contains_unresolved(ty)
}

impl Checker {
    fn tkey(&self, span: &Span) -> SpanKey {
        key_for(self.module_idx, span)
    }

    pub(crate) fn record_expr_ty(&mut self, span: &Span, ty: Ty) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.expr_types.insert(key, ty);
    }

    pub(crate) fn record_ident_target(&mut self, span: &Span, target: TypedIdentTarget) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.ident_targets.insert(key, target);
    }

    pub(crate) fn record_call_target(&mut self, span: &Span, target: TypedCallTarget) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.call_targets.insert(key, target);
    }

    pub(crate) fn record_place(&mut self, span: &Span, place: TypedPlace) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.places.insert(key, place);
    }

    pub(crate) fn record_stmt_let(&mut self, span: &Span, ty: Ty) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.stmt_let_types.insert(key, ty);
    }

    pub(crate) fn record_pattern_ty(&mut self, span: &Span, ty: Ty) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.pattern_types.insert(key, ty);
    }

    pub(crate) fn record_pattern_kind(&mut self, span: &Span, info: PatternKindInfo) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.pattern_kinds.insert(key, info);
    }

    pub(crate) fn record_fn_header(&mut self, span: &Span, header: TypedFunctionHeader) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.fn_headers.insert(key, header);
    }

    pub(crate) fn record_impl_for_type(&mut self, span: &Span, ty: Ty) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.impl_for_types.insert(key, ty);
    }

    pub(crate) fn record_propagation(&mut self, span: &Span, info: TypedPropagation) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.propagations.insert(key, info);
    }

    pub(crate) fn record_conversion(&mut self, span: &Span, info: TypedConversion) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.conversions.insert(key, info);
    }

    pub(crate) fn record_carrier_constructor(
        &mut self,
        span: &Span,
        info: TypedCarrierConstructor,
    ) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.carrier_constructors.insert(key, info);
    }

    pub(crate) fn record_failure_path(&mut self, arm_span: &Span, info: TypedFailurePath) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(arm_span);
        self.typed.failure_paths.insert(key, info);
    }

    pub(crate) fn record_panic_site(&mut self, span: &Span, info: TypedPanicSite) {
        if !self.typed_enabled {
            return;
        }
        let key = self.tkey(span);
        self.typed.panic_sites.insert(key, info);
    }

    pub(crate) fn record_type_instantiation(
        &mut self,
        span: &Span,
        symbol_id: String,
        name: String,
        kind: &str,
        type_args: Vec<Ty>,
    ) {
        if !self.typed_enabled {
            return;
        }
        if !type_args.iter().all(concrete) {
            return;
        }
        self.typed.type_instantiations.push(TypedTypeInstantiation {
            span: span.clone(),
            symbol_id,
            name,
            kind: kind.to_string(),
            type_args,
        });
    }

    pub(crate) fn quiet_enum_def(&self, name: &str) -> Option<(usize, EnumDef)> {
        if let Some(TypeDef::Enum(def)) = self.ns[self.module_idx].types.get(name) {
            return Some((self.module_idx, def.clone()));
        }
        let mut found: Option<(usize, EnumDef)> = None;
        for (index, ns) in self.ns.iter().enumerate() {
            if index == self.module_idx {
                continue;
            }
            if let Some(TypeDef::Enum(def)) = ns.types.get(name) {
                if found.is_some() {
                    return None;
                }
                found = Some((index, def.clone()));
            }
        }
        found
    }

    pub(crate) fn variant_symbol_for(&self, owner: usize, def: &EnumDef, variant: &str) -> String {
        def.variants_ast
            .iter()
            .find(|v| v.name.name == variant)
            .map(|v| self.symbol_for(owner, "variant", &v.name.span))
            .unwrap_or_default()
    }

    pub(crate) fn symbol_for(&self, module_idx: usize, kind: &str, span: &Span) -> String {
        self.symbol_indexes
            .get(module_idx)
            .and_then(|map| {
                map.get(&(kind.to_string(), span.start_byte, span.end_byte))
                    .cloned()
            })
            .unwrap_or_default()
    }

    pub(crate) fn build_typed_module(&self, module: &Module, module_idx: usize) -> TypedModule {
        let (_, cap_summary) = crate::capability::analyze_module(module);
        let (_, fx_summary) = crate::effects::analyze_module(module);
        let mut functions: Vec<TypedFunction> = Vec::new();
        let mut fn_index: HashMap<String, usize> = HashMap::new();

        let mut push_fn = |f: &FnDecl, visibility: &str| {
            let function =
                self.build_function(f, visibility, module_idx, &fx_summary, &cap_summary);
            fn_index.insert(function.symbol_id.clone(), functions.len());
            functions.push(function);
        };

        for item in &module.items {
            match item {
                Item::Fn(f) => push_fn(f, "private"),
                Item::Export(exp) => {
                    if let Exportable::Fn(f) = &exp.declaration {
                        push_fn(f, "public");
                    }
                }
                Item::Impl(decl) => {
                    for method in &decl.items {
                        push_fn(method, "private");
                    }
                }
                _ => {}
            }
        }

        let mut declarations: Vec<TypedDeclaration> = Vec::new();
        for item in &module.items {
            // Stage B: a `low_level` block is a module-level marker (TIR
            // `module.low_level: true`); the checker does not type its inner
            // items, so the typed declaration stream skips the block itself.
            if matches!(item, Item::LowLevel { .. } | Item::Effect(_)) {
                continue;
            }
            let (symbol_id, name, span, kind) = match item {
                Item::Record(r) => {
                    let symbol_id = self.symbol_for(module_idx, "record", &r.name.span);
                    let fields = match self.ns[module_idx].types.get(&r.name.name) {
                        Some(TypeDef::Record(def)) => def.fields.clone(),
                        _ => Vec::new(),
                    };
                    (
                        symbol_id,
                        r.name.name.clone(),
                        r.span.clone(),
                        TypedDeclarationKind::Record {
                            generic_params: generic_params_from_ast(&r.generic_params),
                            fields,
                        },
                    )
                }
                Item::Enum(e) => {
                    let symbol_id = self.symbol_for(module_idx, "enum", &e.name.span);
                    let variants = match self.ns[module_idx].types.get(&e.name.name) {
                        Some(TypeDef::Enum(def)) => def
                            .variants
                            .iter()
                            .map(|(name, payload, _)| (name.clone(), payload.clone()))
                            .collect(),
                        _ => Vec::new(),
                    };
                    (
                        symbol_id,
                        e.name.name.clone(),
                        e.span.clone(),
                        TypedDeclarationKind::Enum {
                            generic_params: generic_params_from_ast(&e.generic_params),
                            variants,
                        },
                    )
                }
                Item::Trait(t) => {
                    let symbol_id = self.symbol_for(module_idx, "trait", &t.name.span);
                    let sigs = match self.ns[module_idx].types.get(&t.name.name) {
                        Some(TypeDef::Trait(def)) => def.sigs.clone(),
                        _ => Vec::new(),
                    };
                    let mut methods = Vec::new();
                    for sig in &t.sigs {
                        let info = sigs.iter().find(|s| s.name == sig.name.name);
                        let params = if let Some(info) = info {
                            sig.params
                                .iter()
                                .zip(info.params.iter())
                                .map(|(p, ty)| TypedParam {
                                    modifier: param_modifier(&p.modifier),
                                    name: p.name.name.clone(),
                                    ty: ty.clone(),
                                })
                                .collect()
                        } else {
                            sig.params
                                .iter()
                                .map(|p| TypedParam {
                                    modifier: param_modifier(&p.modifier),
                                    name: p.name.name.clone(),
                                    ty: Ty::Error,
                                })
                                .collect()
                        };
                        let ret = info.map(|i| i.ret.clone()).unwrap_or(Ty::Error);
                        let effects = info
                            .map(|i| i.effects.clone())
                            .unwrap_or_else(|| crate::resolve::effects_to_vec(&sig.effects));
                        methods.push(TypedTraitMethod {
                            name: sig.name.name.clone(),
                            params,
                            ret,
                            effects,
                        });
                    }
                    (
                        symbol_id,
                        t.name.name.clone(),
                        t.span.clone(),
                        TypedDeclarationKind::Trait {
                            generic_params: generic_params_from_ast(&t.generic_params),
                            methods,
                        },
                    )
                }
                Item::Impl(decl) => {
                    let symbol_id = self.symbol_for(module_idx, "impl", &decl.trait_name.span);
                    let for_type = self
                        .typed
                        .impl_for_types
                        .get(&key_for(module_idx, &decl.span))
                        .cloned()
                        .unwrap_or(Ty::Error);
                    let method_fn_ids = decl
                        .items
                        .iter()
                        .map(|m| self.symbol_for(module_idx, "fn", &m.name.span))
                        .collect();
                    (
                        symbol_id,
                        decl.trait_name.name.clone(),
                        decl.span.clone(),
                        TypedDeclarationKind::Impl {
                            generic_params: generic_params_from_ast(&decl.generic_params),
                            trait_name: decl.trait_name.name.clone(),
                            for_type,
                            method_fn_ids,
                        },
                    )
                }
                Item::Capability(c) => (
                    self.symbol_for(module_idx, "capability", &c.name.span),
                    c.name.name.clone(),
                    c.span.clone(),
                    TypedDeclarationKind::Capability,
                ),
                Item::Grant(g) => (
                    self.symbol_for(module_idx, "grant", &g.capability.span),
                    g.capability.name.clone(),
                    g.span.clone(),
                    TypedDeclarationKind::Grant {
                        capability: g.capability.name.clone(),
                        boundary: g.boundary.name.clone(),
                    },
                ),
                Item::Const(c) => (
                    self.symbol_for(module_idx, "const", &c.name.span),
                    c.name.name.clone(),
                    c.span.clone(),
                    self.build_const_kind(c, module_idx),
                ),
                Item::Fn(f) => {
                    let symbol_id = self.symbol_for(module_idx, "fn", &f.name.span);
                    let function_index = fn_index.get(&symbol_id).copied().unwrap_or(0);
                    (
                        symbol_id,
                        f.name.name.clone(),
                        f.span.clone(),
                        TypedDeclarationKind::Fn { function_index },
                    )
                }
                Item::LowLevel { .. } => unreachable!("low_level blocks are skipped above"),
                Item::Effect(_) => unreachable!("effect declarations are skipped above"),
                Item::Export(exp) => {
                    let (version, kind, symbol_id, name, function_index, inner) =
                        match &exp.declaration {
                            Exportable::Fn(f) => {
                                let symbol_id = self.symbol_for(module_idx, "fn", &f.name.span);
                                let function_index = fn_index.get(&symbol_id).copied();
                                (
                                    exp.version.name.clone(),
                                    "fn".to_string(),
                                    symbol_id,
                                    f.name.name.clone(),
                                    function_index,
                                    Box::new(TypedDeclarationKind::Fn {
                                        function_index: function_index.unwrap_or(0),
                                    }),
                                )
                            }
                            Exportable::Capability(c) => (
                                exp.version.name.clone(),
                                "capability".to_string(),
                                self.symbol_for(module_idx, "capability", &c.name.span),
                                c.name.name.clone(),
                                None,
                                Box::new(TypedDeclarationKind::Capability),
                            ),
                            Exportable::Const(c) => (
                                exp.version.name.clone(),
                                "const".to_string(),
                                self.symbol_for(module_idx, "const", &c.name.span),
                                c.name.name.clone(),
                                None,
                                Box::new(self.build_const_kind(c, module_idx)),
                            ),
                            Exportable::Record(_) | Exportable::Enum(_) => unreachable!(
                                "exported record/enum declarations are normalized before typed-model construction"
                            ),
                        };
                    (
                        symbol_id.clone(),
                        name.clone(),
                        exp.span.clone(),
                        TypedDeclarationKind::Export {
                            version,
                            kind,
                            symbol_id,
                            name,
                            function_index,
                            inner,
                        },
                    )
                }
            };
            declarations.push(TypedDeclaration {
                symbol_id,
                name,
                span,
                kind,
            });
        }

        let mut type_instantiations = self.typed.type_instantiations.clone();
        type_instantiations.sort_by(|left, right| {
            (
                left.span.start_byte,
                left.span.end_byte,
                &left.symbol_id,
                &left.kind,
                &left.name,
                left.type_args.iter().map(type_text).collect::<Vec<_>>(),
            )
                .cmp(&(
                    right.span.start_byte,
                    right.span.end_byte,
                    &right.symbol_id,
                    &right.kind,
                    &right.name,
                    right.type_args.iter().map(type_text).collect::<Vec<_>>(),
                ))
        });
        type_instantiations.dedup();

        let mut capability_decls: Vec<TypedCapabilityDecl> = cap_summary
            .decls
            .iter()
            .map(|d| TypedCapabilityDecl {
                symbol_id: self.symbol_for(module_idx, "capability", &d.span),
                name: d.name.clone(),
                class: d.class.clone(),
                span: d.span.clone(),
            })
            .collect();
        capability_decls.sort_by(|left, right| {
            (left.span.start_byte, left.span.end_byte, &left.name).cmp(&(
                right.span.start_byte,
                right.span.end_byte,
                &right.name,
            ))
        });

        let mut capability_grants: Vec<TypedCapabilityGrant> = cap_summary
            .grants
            .iter()
            .map(|g| TypedCapabilityGrant {
                symbol_id: if g.is_param {
                    self.symbol_for(module_idx, "fn", &g.name_span)
                } else {
                    self.symbol_for(module_idx, "grant", &g.name_span)
                },
                capability: g.capability.clone(),
                boundary: g.boundary.clone(),
                audit: g.audit,
                is_param: g.is_param,
                span: g.span.clone(),
            })
            .collect();
        capability_grants.sort_by(|left, right| {
            (left.span.start_byte, left.span.end_byte, &left.capability).cmp(&(
                right.span.start_byte,
                right.span.end_byte,
                &right.capability,
            ))
        });

        let mut capability_values: Vec<TypedCapabilityValue> = cap_summary
            .values
            .iter()
            .map(|v| TypedCapabilityValue {
                name: v.name.clone(),
                capability: v.capability.clone(),
                rights: v.rights.clone(),
                parent: v.parent.clone(),
                chain: v.chain.clone(),
                root_boundary: v.root_boundary.clone(),
                origin_scope: v.origin_scope,
                span: v.span.clone(),
            })
            .collect();
        capability_values.sort_by(|left, right| {
            (left.span.start_byte, left.span.end_byte, &left.name).cmp(&(
                right.span.start_byte,
                right.span.end_byte,
                &right.name,
            ))
        });

        let mut attenuations: Vec<TypedAttenuation> = cap_summary
            .attenuations
            .iter()
            .map(|a| TypedAttenuation {
                span: a.span.clone(),
                parent: a.parent.clone(),
                capability: a.capability.clone(),
                rights: a.rights.clone(),
                parent_chain: a.parent_chain.clone(),
                root_boundary: a.root_boundary.clone(),
            })
            .collect();
        attenuations.sort_by(|left, right| {
            (
                left.span.start_byte,
                left.span.end_byte,
                &left.parent,
                &left.capability,
            )
                .cmp(&(
                    right.span.start_byte,
                    right.span.end_byte,
                    &right.parent,
                    &right.capability,
                ))
        });

        let em_analysis = crate::error_model::analyze_module(module);
        let mut panic_sites: Vec<TypedPanicSite> = em_analysis.panic_sites.clone();
        for site in panic_sites.iter_mut() {
            let key = key_for(module_idx, &site.span);
            if let Some(recorded) = self.typed.panic_sites.get(&key) {
                if !recorded.live_linear.is_empty() {
                    site.live_linear = recorded.live_linear.clone();
                }
                if !recorded.live_capability.is_empty() {
                    site.live_capability = recorded.live_capability.clone();
                }
            }
        }
        panic_sites.sort_by(|left, right| {
            (left.span.start_byte, left.span.end_byte, &left.path_id).cmp(&(
                right.span.start_byte,
                right.span.end_byte,
                &right.path_id,
            ))
        });
        let mut propagation_list: Vec<TypedPropagation> =
            self.typed.propagations.values().cloned().collect();
        propagation_list.sort_by(|left, right| {
            (left.span.start_byte, left.span.end_byte, &left.path_id).cmp(&(
                right.span.start_byte,
                right.span.end_byte,
                &right.path_id,
            ))
        });
        let mut conversion_list: Vec<TypedConversion> =
            self.typed.conversions.values().cloned().collect();
        conversion_list.sort_by(|left, right| {
            (
                left.span.start_byte,
                left.span.end_byte,
                &left.conversion_relation_id,
            )
                .cmp(&(
                    right.span.start_byte,
                    right.span.end_byte,
                    &right.conversion_relation_id,
                ))
        });
        let mut carrier_list: Vec<TypedCarrierConstructor> =
            self.typed.carrier_constructors.values().cloned().collect();
        carrier_list.sort_by(|left, right| {
            (left.span.start_byte, left.span.end_byte, &left.constructor).cmp(&(
                right.span.start_byte,
                right.span.end_byte,
                &right.constructor,
            ))
        });
        let mut failure_paths: Vec<TypedFailurePath> =
            self.typed.failure_paths.values().cloned().collect();
        for site in em_analysis.panic_sites.iter() {
            failure_paths.push(TypedFailurePath {
                path_id: site.path_id.clone(),
                category: "abnormal_termination".to_string(),
                exit_kind: if site.termination == "unwind" {
                    "panic_unwind".to_string()
                } else {
                    "panic_abort".to_string()
                },
                node: None,
                conversion_relation_id: None,
                branch: site.class.clone(),
                arm_span: Some(site.span.clone()),
            });
        }
        for propagation in propagation_list.iter() {
            failure_paths.push(TypedFailurePath {
                path_id: propagation.path_id.clone(),
                category: "result_failure_return".to_string(),
                exit_kind: "return_error".to_string(),
                node: None,
                conversion_relation_id: propagation.conversion_relation_id.clone(),
                branch: propagation.desugar_failure_pattern.clone(),
                arm_span: Some(propagation.span.clone()),
            });
        }
        failure_paths.sort_by(|left, right| {
            (left.path_id.as_str(), left.category.as_str())
                .cmp(&(right.path_id.as_str(), right.category.as_str()))
        });
        failure_paths.dedup_by(|left, right| left.path_id == right.path_id);
        let mut path_ids: Vec<String> = failure_paths
            .iter()
            .map(|path| path.path_id.clone())
            .collect();
        path_ids.sort();
        path_ids.dedup();
        let result_failure_edges = failure_paths
            .iter()
            .filter(|path| path.category == "result_failure_return")
            .count();
        let propagation_failure_edges = propagation_list
            .iter()
            .filter(|prop| prop.conversion_relation_id.is_some())
            .count();
        let abnormal_termination_paths = panic_sites.len();
        let error_path_coverage = TypedErrorPathCoverage {
            marker: if path_ids.is_empty() {
                "absent".to_string()
            } else {
                "present".to_string()
            },
            uncovered_path_ids: path_ids.clone(),
            covered_path_ids: Vec::new(),
            path_ids,
            result_failure_edges,
            propagation_failure_edges,
            abnormal_termination_paths,
        };
        let conversion_relations = self
            .conversion_relations
            .iter()
            .map(|relation| TypedConversionRelation {
                id: relation.id.clone(),
                from: relation.from.clone(),
                to: relation.to.clone(),
                span: relation.span.clone(),
            })
            .collect();
        TypedModule {
            module_id: themis_parser::string_literal_value(&module.id.name),
            module_name: module.name.name.clone(),
            generation_id: module.generation.name.clone(),
            aliasing: "tree_borrows".to_string(),
            declarations,
            functions,
            compile_time_budgets: CompileTimeBudgets::default(),
            monomorphization_caps: MonomorphizationCaps::default(),
            specializations: Vec::new(),
            impl_selection: Vec::new(),
            type_instantiations,
            capability_decls,
            capability_grants,
            capability_values,
            attenuations,
            conversion_relations,
            propagations: propagation_list,
            conversions: conversion_list,
            failure_paths,
            panic_sites,
            carrier_constructors: carrier_list,
            error_path_coverage,
        }
    }

    fn build_const_kind(
        &self,
        c: &themis_parser::ConstDecl,
        module_idx: usize,
    ) -> TypedDeclarationKind {
        let ty = match self.ns[module_idx].values.get(&c.name.name) {
            Some(ValueDef::Const { ty, .. }) => ty.clone(),
            _ => Ty::Error,
        };
        let value = self
            .const_values
            .get(&(module_idx, c.name.name.clone()))
            .cloned()
            .flatten();
        TypedDeclarationKind::Const {
            name: c.name.name.clone(),
            ty,
            value,
            budget: c.budget.name.clone(),
        }
    }

    fn expr_has_dispatch(expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Dispatch { .. } => true,
            ExprKind::Paren { inner }
            | ExprKind::Move { expr: inner }
            | ExprKind::Not { expr: inner }
            | ExprKind::Borrow { target: inner, .. }
            | ExprKind::Atomic { inner }
            | ExprKind::Field { base: inner, .. } => Self::expr_has_dispatch(inner),
            ExprKind::BinOp { lhs, rhs, .. } => {
                Self::expr_has_dispatch(lhs) || Self::expr_has_dispatch(rhs)
            }
            ExprKind::Call { callee, args } => {
                Self::expr_has_dispatch(callee) || args.iter().any(Self::expr_has_dispatch)
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                Self::expr_has_dispatch(cond)
                    || Self::expr_has_dispatch(then_branch)
                    || Self::expr_has_dispatch(else_branch)
            }
            ExprKind::Match { scrutinee, arms } => {
                Self::expr_has_dispatch(scrutinee)
                    || arms.iter().any(|arm| Self::expr_has_dispatch(&arm.body))
            }
            ExprKind::RecordLit(fields) => fields.iter().any(|f| Self::expr_has_dispatch(&f.value)),
            ExprKind::Tuple(elems) | ExprKind::ArrayLit(elems) => {
                elems.iter().any(Self::expr_has_dispatch)
            }
            _ => false,
        }
    }

    fn stmts_have_dispatch(stmts: &[Stmt]) -> bool {
        stmts.iter().any(|stmt| match stmt {
            Stmt::Let { value, .. } | Stmt::Ret { value, .. } => Self::expr_has_dispatch(value),
            Stmt::Assign { value, .. } => Self::expr_has_dispatch(value),
            Stmt::Expr { expr, .. } => Self::expr_has_dispatch(expr),
            Stmt::Scope { body, .. } | Stmt::Task { body, .. } | Stmt::Region { body, .. } => {
                Self::stmts_have_dispatch(body)
            }
            _ => false,
        })
    }

    fn stmts_have_region(stmts: &[Stmt]) -> bool {
        stmts.iter().any(|stmt| {
            matches!(
                stmt,
                Stmt::Region { .. } | Stmt::Scope { .. } | Stmt::Task { .. }
            )
        })
    }

    fn build_function(
        &self,
        f: &FnDecl,
        visibility: &str,
        module_idx: usize,
        fx_summary: &crate::effects::FxSummary,
        cap_summary: &crate::capability::CapSummary,
    ) -> TypedFunction {
        let key = key_for(module_idx, &f.name.span);
        let span_key = (f.name.span.start_byte, f.name.span.end_byte);
        let declared = crate::resolve::effects_to_vec(&f.effects);
        let fx = fx_summary.fn_fx.get(&span_key);
        let capcov = cap_summary.fn_caps.get(&span_key);
        let has_dispatch = Self::stmts_have_dispatch(&f.body);
        let effects_marker = match fx {
            Some(info) if info.incomplete => "incomplete",
            _ if has_dispatch
                || !declared.is_empty()
                || fx.map(|info| !info.observed.is_empty()).unwrap_or(false) =>
            {
                if has_dispatch {
                    "incomplete"
                } else {
                    "present"
                }
            }
            _ => "absent",
        };
        let capabilities_marker = match capcov {
            Some(cov) if cov.partial => "incomplete",
            Some(cov) if cov.present => "present",
            _ if has_dispatch => "incomplete",
            _ => "absent",
        };
        let regions_marker = if Self::stmts_have_region(&f.body) {
            "present"
        } else {
            "absent"
        };
        let obligations = Some(
            if fx.map(|info| info.incomplete).unwrap_or(false)
                || capcov.map(|cov| cov.partial).unwrap_or(false)
            {
                "partial"
            } else if effects_marker == "present" || capabilities_marker == "present" {
                "proven"
            } else {
                "absent"
            }
            .to_string(),
        );
        let header = match self.typed.fn_headers.get(&key) {
            Some(header) => header.clone(),
            None => TypedFunctionHeader {
                symbol_id: self.symbol_for(module_idx, "fn", &f.name.span),
                name: f.name.name.clone(),
                generic_params: generic_params_from_ast(&f.generic_params),
                effects: crate::resolve::effects_to_vec(&f.effects),
                params: f
                    .params
                    .iter()
                    .map(|p| TypedParam {
                        modifier: param_modifier(&p.modifier),
                        name: p.name.name.clone(),
                        ty: Ty::Error,
                    })
                    .collect(),
                ret: Ty::Error,
            },
        };
        TypedFunction {
            symbol_id: header.symbol_id,
            name: header.name,
            visibility: visibility.to_string(),
            generic_params: header.generic_params,
            effects: header.effects,
            params: header.params,
            ret: header.ret,
            coverage: TypedCoverage {
                effects: effects_marker.to_string(),
                capabilities: capabilities_marker.to_string(),
                regions: regions_marker.to_string(),
                obligations,
            },
            low_level: false,
            body: TypedFnBody {
                stmts: self.build_stmts(&f.body, module_idx),
            },
        }
    }

    fn build_stmts(&self, stmts: &[Stmt], module_idx: usize) -> Vec<TypedStmt> {
        stmts
            .iter()
            .map(|stmt| self.build_stmt(stmt, module_idx))
            .collect()
    }

    fn build_stmt(&self, stmt: &Stmt, module_idx: usize) -> TypedStmt {
        let span = stmt.span().clone();
        let kind = match stmt {
            Stmt::Let {
                mutable,
                name,
                value,
                ..
            } => {
                let value_expr = self.build_expr(value, module_idx);
                let ty = self
                    .typed
                    .stmt_let_types
                    .get(&key_for(module_idx, &span))
                    .cloned()
                    .unwrap_or_else(|| value_expr.ty.clone());
                TypedStmtKind::Let {
                    mutable: *mutable,
                    binding_kind: TypedBindingKind::Let { mutable: *mutable },
                    name: name.name.clone(),
                    ty,
                    value: value_expr,
                }
            }
            Stmt::Assign { target, value, .. } => TypedStmtKind::Assign {
                target: self.build_place(&target.span, &target.parts, module_idx),
                value: self.build_expr(value, module_idx),
            },
            Stmt::Ret { value, .. } => TypedStmtKind::Ret {
                value: self.build_expr(value, module_idx),
            },
            Stmt::Scope {
                name,
                policy,
                timeout,
                cancel,
                body,
                ..
            } => TypedStmtKind::Scope {
                name: name.name.clone(),
                policy: policy.map(|p| p.as_str().to_string()),
                timeout: timeout.as_ref().map(|t| TypedTimeoutClause {
                    value: t.value.name.clone(),
                    unit: t.unit.as_str().to_string(),
                }),
                cancel_token: cancel.as_ref().map(|c| c.name.clone()),
                body: self.build_stmts(body, module_idx),
            },
            Stmt::Task { name, body, .. } => TypedStmtKind::Task {
                name: name.name.clone(),
                body: self.build_stmts(body, module_idx),
            },
            // Post-V1 detached task: the typed stream has no separate detached
            // node yet; the body is carried as a Task node so downstream typed
            // consumers still see the statements.
            Stmt::DetachedTask { name, body, .. } => TypedStmtKind::Task {
                name: name.name.clone(),
                body: self.build_stmts(body, module_idx),
            },
            Stmt::Checkpoint { token, .. } => TypedStmtKind::Checkpoint {
                token: token.name.clone(),
            },
            Stmt::Region {
                name,
                alloc,
                arena,
                body,
                ..
            } => TypedStmtKind::Region {
                name: name.name.clone(),
                alloc: alloc.name.clone(),
                arena: *arena,
                body: self.build_stmts(body, module_idx),
            },
            Stmt::Load { path, .. } => TypedStmtKind::Load {
                path_raw: path.name.clone(),
                module_id: themis_parser::string_literal_value(&path.name),
            },
            Stmt::Unload { name, .. } => TypedStmtKind::Unload {
                name: name.name.clone(),
            },
            Stmt::Expr { expr, .. } => TypedStmtKind::Expr {
                expr: self.build_expr(expr, module_idx),
            },
        };
        TypedStmt { span, kind }
    }

    fn build_place(
        &self,
        span: &Span,
        parts: &[themis_parser::Ident],
        module_idx: usize,
    ) -> TypedPlace {
        self.typed
            .places
            .get(&key_for(module_idx, span))
            .cloned()
            .unwrap_or_else(|| TypedPlace {
                binding: TypedPlaceBinding {
                    name: parts.first().map(|p| p.name.clone()).unwrap_or_default(),
                    binding_kind: TypedBindingKind::Let { mutable: false },
                },
                parts: parts.iter().map(|p| p.name.clone()).collect(),
                steps: Vec::new(),
                ty: Ty::Error,
            })
    }

    fn build_expr(&self, expr: &themis_parser::Expr, module_idx: usize) -> TypedExpr {
        let span = expr.span.clone();
        let ty = self
            .typed
            .expr_types
            .get(&key_for(module_idx, &span))
            .cloned()
            .unwrap_or(Ty::Error);
        let kind = match &expr.kind {
            themis_parser::ExprKind::Int { text } => TypedExprKind::Int { text: text.clone() },
            themis_parser::ExprKind::Float { text } => TypedExprKind::Float { text: text.clone() },
            themis_parser::ExprKind::String { text } => {
                TypedExprKind::String { text: text.clone() }
            }
            themis_parser::ExprKind::Bool(value) => TypedExprKind::Bool(*value),
            themis_parser::ExprKind::Unit => TypedExprKind::Unit,
            themis_parser::ExprKind::Ident(id) => TypedExprKind::Ident {
                name: id.name.clone(),
                target: self
                    .typed
                    .ident_targets
                    .get(&key_for(module_idx, &span))
                    .cloned()
                    .unwrap_or(TypedIdentTarget::Unresolved),
            },
            themis_parser::ExprKind::BinOp { op, lhs, rhs } => TypedExprKind::BinOp {
                op: op.clone(),
                lhs: Box::new(self.build_expr(lhs, module_idx)),
                rhs: Box::new(self.build_expr(rhs, module_idx)),
            },
            themis_parser::ExprKind::Not { expr: inner } => TypedExprKind::Not {
                expr: Box::new(self.build_expr(inner, module_idx)),
            },
            themis_parser::ExprKind::Move { expr: inner } => TypedExprKind::Move {
                expr: Box::new(self.build_expr(inner, module_idx)),
            },
            themis_parser::ExprKind::Borrow {
                region,
                mutable,
                target,
            } => TypedExprKind::Borrow {
                region: region.name.clone(),
                mutable: *mutable,
                target: Box::new(self.build_expr(target, module_idx)),
            },
            themis_parser::ExprKind::Paren { inner } => TypedExprKind::Paren {
                inner: Box::new(self.build_expr(inner, module_idx)),
            },
            themis_parser::ExprKind::Tuple(elems) => TypedExprKind::Tuple(
                elems
                    .iter()
                    .map(|e| self.build_expr(e, module_idx))
                    .collect(),
            ),
            themis_parser::ExprKind::RecordLit(fields) => TypedExprKind::RecordLit {
                fields: fields
                    .iter()
                    .map(|f| {
                        let value = self.build_expr(&f.value, module_idx);
                        TypedFieldInit {
                            name: f.name.name.clone(),
                            ty: value.ty.clone(),
                            value,
                        }
                    })
                    .collect(),
            },
            themis_parser::ExprKind::ArrayLit(elems) => TypedExprKind::ArrayLit(
                elems
                    .iter()
                    .map(|e| self.build_expr(e, module_idx))
                    .collect(),
            ),
            themis_parser::ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => TypedExprKind::If {
                cond: Box::new(self.build_expr(cond, module_idx)),
                then_branch: Box::new(self.build_expr(then_branch, module_idx)),
                else_branch: Box::new(self.build_expr(else_branch, module_idx)),
            },
            themis_parser::ExprKind::Match { scrutinee, arms } => TypedExprKind::Match {
                scrutinee: Box::new(self.build_expr(scrutinee, module_idx)),
                arms: arms
                    .iter()
                    .map(|arm| TypedArm {
                        pattern: self.build_pattern(&arm.pattern, module_idx),
                        body: self.build_expr(&arm.body, module_idx),
                        span: arm.span.clone(),
                        failure_path: self
                            .typed
                            .failure_paths
                            .get(&key_for(module_idx, &arm.span))
                            .cloned(),
                    })
                    .collect(),
            },
            themis_parser::ExprKind::Atomic { inner } => TypedExprKind::Atomic {
                inner: Box::new(self.build_expr(inner, module_idx)),
            },
            themis_parser::ExprKind::Load { tier, place, .. } => TypedExprKind::Load {
                tier: tier.clone(),
                place: self.build_place(&place.span, &place.parts, module_idx),
            },
            themis_parser::ExprKind::Store {
                tier, place, value, ..
            } => TypedExprKind::Store {
                tier: tier.clone(),
                place: self.build_place(&place.span, &place.parts, module_idx),
                value: Box::new(self.build_expr(value, module_idx)),
            },
            themis_parser::ExprKind::Cas {
                tier,
                place,
                expected,
                desired,
                ..
            } => TypedExprKind::Cas {
                tier: tier.clone(),
                place: self.build_place(&place.span, &place.parts, module_idx),
                expected: Box::new(self.build_expr(expected, module_idx)),
                desired: Box::new(self.build_expr(desired, module_idx)),
            },
            themis_parser::ExprKind::Dispatch { name, args } => TypedExprKind::Dispatch {
                name: name.name.clone(),
                target: self
                    .typed
                    .call_targets
                    .get(&key_for(module_idx, &span))
                    .cloned()
                    .unwrap_or(TypedCallTarget::Indirect {
                        param_types: Vec::new(),
                        ret: ty.clone(),
                    }),
                args: args
                    .iter()
                    .map(|a| self.build_expr(a, module_idx))
                    .collect(),
            },
            themis_parser::ExprKind::Alloc { allocator, .. } => TypedExprKind::Alloc {
                allocator: allocator.name.clone(),
                allocator_target: self
                    .typed
                    .ident_targets
                    .get(&key_for(module_idx, &allocator.span))
                    .cloned()
                    .unwrap_or(TypedIdentTarget::Unresolved),
                ty: ty.clone(),
            },
            themis_parser::ExprKind::Field { base, field } => TypedExprKind::Field {
                base: Box::new(self.build_expr(base, module_idx)),
                field: field.name.clone(),
                field_ty: ty.clone(),
            },
            themis_parser::ExprKind::Call { callee, args } => TypedExprKind::Call {
                callee: Box::new(self.build_expr(callee, module_idx)),
                args: args
                    .iter()
                    .map(|a| self.build_expr(a, module_idx))
                    .collect(),
                target: self
                    .typed
                    .call_targets
                    .get(&key_for(module_idx, &span))
                    .cloned()
                    .unwrap_or(TypedCallTarget::Indirect {
                        param_types: Vec::new(),
                        ret: ty.clone(),
                    }),
            },
            // Post-V1 expression forms are carried conservatively in the
            // typed stream: declassify/resume are transparent wrappers and a
            // perform/argument list keeps its operands. Handler clause bodies
            // are post-V1 runtime semantics and are not represented yet.
            themis_parser::ExprKind::Declassify { expr: inner } => TypedExprKind::Paren {
                inner: Box::new(self.build_expr(inner, module_idx)),
            },
            themis_parser::ExprKind::Handler { body, .. } => TypedExprKind::Paren {
                inner: Box::new(self.build_expr(body, module_idx)),
            },
            themis_parser::ExprKind::Perform { args, .. } => TypedExprKind::Tuple(
                args.iter()
                    .map(|a| self.build_expr(a, module_idx))
                    .collect(),
            ),
            themis_parser::ExprKind::Resume { value } => TypedExprKind::Paren {
                inner: Box::new(self.build_expr(value, module_idx)),
            },
        };
        let ext = match &expr.ext {
            Some(themis_parser::ExprExt::Propagate { operand }) => {
                let key = key_for(module_idx, &span);
                self.typed
                    .propagations
                    .get(&key)
                    .map(|info| TypedExprExt::Propagate {
                        operand: Box::new(self.build_expr(operand, module_idx)),
                        conversion_relation_id: info.conversion_relation_id.clone(),
                        failure_path_id: info.path_id.clone(),
                        desugar_success_pattern: info.desugar_success_pattern.clone(),
                        desugar_failure_pattern: info.desugar_failure_pattern.clone(),
                        conversion_node_count: info.conversion_node_count,
                    })
            }
            Some(themis_parser::ExprExt::ConvertTo { target: _, operand }) => {
                let key = key_for(module_idx, &span);
                self.typed
                    .conversions
                    .get(&key)
                    .map(|info| TypedExprExt::ConvertTo {
                        target: info.target_ty.clone(),
                        operand: Box::new(self.build_expr(operand, module_idx)),
                        conversion_relation_id: info.conversion_relation_id.clone(),
                        conversion_node_count: info.conversion_node_count,
                    })
            }
            Some(themis_parser::ExprExt::Panic { class, operand }) => {
                let key = key_for(module_idx, &span);
                let termination = self
                    .typed
                    .panic_sites
                    .get(&key)
                    .map(|site| site.termination.clone())
                    .unwrap_or_else(|| self.module_termination_text());
                Some(TypedExprExt::Panic {
                    class: class.as_str().to_string(),
                    termination: termination.clone(),
                    operand: Box::new(self.build_expr(operand, module_idx)),
                    runtime_check_id: format!("rc_{}", span.start_byte),
                    path_id: format!("p.panic.{}", span.start_byte),
                })
            }
            Some(themis_parser::ExprExt::Attenuate { capability, rights }) => {
                Some(TypedExprExt::Attenuate {
                    parent: capability.name.clone(),
                    capability: crate::ty::capability_name_of(&ty).unwrap_or_default(),
                    rights: rights
                        .iter()
                        .map(|right| right.as_str().to_string())
                        .collect(),
                })
            }
            None => None,
        };
        TypedExpr {
            ty,
            span,
            kind,
            ext,
        }
    }

    fn build_pattern(&self, pattern: &Pattern, module_idx: usize) -> TypedPattern {
        let span = span_pattern(pattern).clone();
        let ty = self
            .typed
            .pattern_types
            .get(&key_for(module_idx, &span))
            .cloned()
            .unwrap_or(Ty::Error);
        let info = self
            .typed
            .pattern_kinds
            .get(&key_for(module_idx, &span))
            .cloned();
        let kind = match pattern {
            Pattern::Wildcard { .. } => TypedPatternKind::Wildcard,
            Pattern::Ident { name } => match info {
                Some(PatternKindInfo::Ident {
                    target,
                    binding_kind,
                }) => TypedPatternKind::Ident {
                    name: name.name.clone(),
                    target,
                    binding_kind,
                },
                Some(PatternKindInfo::Variant {
                    enum_name,
                    enum_symbol_id,
                    variant_symbol_id,
                    payload_types,
                }) => TypedPatternKind::Variant {
                    name: name.name.clone(),
                    enum_name,
                    enum_symbol_id,
                    variant_symbol_id,
                    payload: Vec::new(),
                    payload_types,
                },
                _ => TypedPatternKind::Ident {
                    name: name.name.clone(),
                    target: TypedIdentTarget::Local {
                        name: name.name.clone(),
                        ty: ty.clone(),
                        binding_kind: TypedBindingKind::Let { mutable: false },
                    },
                    binding_kind: TypedBindingKind::Let { mutable: false },
                },
            },
            Pattern::Int { text, .. } => TypedPatternKind::Int { text: text.clone() },
            Pattern::String { text, .. } => TypedPatternKind::String { text: text.clone() },
            Pattern::Bool { value, .. } => TypedPatternKind::Bool(*value),
            Pattern::Variant { name, payload, .. } => match info {
                Some(PatternKindInfo::Variant {
                    enum_name,
                    enum_symbol_id,
                    variant_symbol_id,
                    payload_types,
                }) => {
                    let payload = payload
                        .iter()
                        .map(|p| self.build_pattern(p, module_idx))
                        .collect();
                    TypedPatternKind::Variant {
                        name: name.name.clone(),
                        enum_name,
                        enum_symbol_id,
                        variant_symbol_id,
                        payload,
                        payload_types,
                    }
                }
                _ => TypedPatternKind::Variant {
                    name: name.name.clone(),
                    enum_name: String::new(),
                    enum_symbol_id: String::new(),
                    variant_symbol_id: String::new(),
                    payload: payload
                        .iter()
                        .map(|p| self.build_pattern(p, module_idx))
                        .collect(),
                    payload_types: Vec::new(),
                },
            },
            Pattern::Record { name, fields, .. } => {
                let field_types: Vec<(String, Ty)> = match info {
                    Some(PatternKindInfo::Record { fields, .. }) => fields,
                    _ => Vec::new(),
                };
                let fields = fields
                    .iter()
                    .map(|field| {
                        let pattern = self.build_pattern(&field.pattern, module_idx);
                        let ty = field_types
                            .iter()
                            .find(|(n, _)| n == &field.name.name)
                            .map(|(_, ty)| ty.clone())
                            .unwrap_or_else(|| pattern.ty.clone());
                        TypedFieldPattern {
                            name: field.name.name.clone(),
                            pattern,
                            ty,
                        }
                    })
                    .collect();
                TypedPatternKind::Record {
                    name: name.name.clone(),
                    fields,
                }
            }
        };
        TypedPattern { ty, span, kind }
    }
}
