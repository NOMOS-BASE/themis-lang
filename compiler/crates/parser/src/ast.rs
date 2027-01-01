// SPDX-License-Identifier: Apache-2.0

use themis_lexer::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub name: Ident,
    pub id: Ident,
    pub generation: Ident,
    pub termination: Option<Termination>,
    /// Explicit module imports, in declared source order
    /// (`import "STABLE.MODULE.ID" as alias`). Only the import-aware
    /// workspace driver interprets these; the single-module compiler and the
    /// legacy multi-file `themis-check FILE...` path keep their existing
    /// behavior.
    pub imports: Vec<ImportDecl>,
    pub items: Vec<Item>,
    pub span: Span,
}

/// One explicit module import declaration. `module_id` keeps the raw string
/// token text (including quotes), matching `module.id`; use
/// `string_literal_value` to decode it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDecl {
    pub module_id: Ident,
    pub alias: Ident,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Termination {
    Abort,
    Unwind,
}

impl Termination {
    pub fn as_str(&self) -> &'static str {
        match self {
            Termination::Abort => "abort",
            Termination::Unwind => "unwind",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityClass {
    Filesystem,
    Network,
    ProcessControl,
    Ffi,
    Device,
}

impl CapabilityClass {
    pub fn as_str(&self) -> &'static str {
        match self {
            CapabilityClass::Filesystem => "filesystem",
            CapabilityClass::Network => "network",
            CapabilityClass::ProcessControl => "process_control",
            CapabilityClass::Ffi => "ffi",
            CapabilityClass::Device => "device",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Right {
    Read,
    Write,
    Call,
    Attenuate,
}

impl Right {
    pub fn as_str(&self) -> &'static str {
        match self {
            Right::Read => "read",
            Right::Write => "write",
            Right::Call => "call",
            Right::Attenuate => "attenuate",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanicClass {
    InvariantViolation,
    ResourceExhaustion,
    ExplicitAbort,
}

impl PanicClass {
    pub fn as_str(&self) -> &'static str {
        match self {
            PanicClass::InvariantViolation => "invariant_violation",
            PanicClass::ResourceExhaustion => "resource_exhaustion",
            PanicClass::ExplicitAbort => "explicit_abort",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Fn(FnDecl),
    Record(RecordDecl),
    Enum(EnumDecl),
    Trait(TraitDecl),
    Impl(ImplDecl),
    Capability(CapabilityDecl),
    Grant(GrantDecl),
    Const(ConstDecl),
    Export(ExportDecl),
    LowLevel {
        items: Vec<Item>,
        span: Span,
    },
    /// Post-V1 user-defined effect declaration:
    /// `effect NAME do fn OP(params) -> T effects ... end ... end`.
    Effect(EffectDecl),
}

impl Item {
    pub fn span(&self) -> &Span {
        match self {
            Item::Fn(d) => &d.span,
            Item::Record(d) => &d.span,
            Item::Enum(d) => &d.span,
            Item::Trait(d) => &d.span,
            Item::Impl(d) => &d.span,
            Item::Capability(d) => &d.span,
            Item::Grant(d) => &d.span,
            Item::Const(d) => &d.span,
            Item::Export(d) => &d.span,
            Item::LowLevel { span, .. } => span,
            Item::Effect(d) => &d.span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnDecl {
    pub name: Ident,
    pub generic_params: Vec<GenericParam>,
    pub lifetime_params: Vec<LifetimeParam>,
    pub params: Vec<Param>,
    pub ret: Type,
    pub effects: Effects,
    pub body: Vec<Stmt>,
    /// Post-V1 dependent-function marker (`dependent fn ...`).
    pub dependent: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericParam {
    pub name: Ident,
    pub bound: Option<Ident>,
    pub span: Span,
}

/// Named lifetime/region parameter of grammar v1.1 part 1: `region NAME`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifetimeParam {
    pub name: Ident,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamMod {
    Move,
    Allocator,
    Grant,
    Region,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub modifier: Option<ParamMod>,
    pub name: Ident,
    pub ty: Type,
    /// `requires RIGHT (, RIGHT)*` annotation on a grant capability parameter
    /// (THEMIS-GRAMMAR-001 v1.2; THEMIS-LANG-LDS-001 section 8.2). Empty when
    /// the annotation is absent.
    pub requires: Vec<Right>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effects {
    None { span: Span },
    Set { refs: Vec<Ident>, span: Span },
}

impl Effects {
    pub fn span(&self) -> &Span {
        match self {
            Effects::None { span } => span,
            Effects::Set { span, .. } => span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordDecl {
    pub name: Ident,
    pub generic_params: Vec<GenericParam>,
    pub lifetime_params: Vec<LifetimeParam>,
    pub fields: Vec<FieldDecl>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDecl {
    pub name: Ident,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumDecl {
    pub name: Ident,
    pub generic_params: Vec<GenericParam>,
    pub lifetime_params: Vec<LifetimeParam>,
    pub variants: Vec<Variant>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    pub name: Ident,
    pub payload: Vec<Type>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraitDecl {
    pub name: Ident,
    pub generic_params: Vec<GenericParam>,
    pub lifetime_params: Vec<LifetimeParam>,
    pub sigs: Vec<TraitSig>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraitSig {
    pub name: Ident,
    pub generic_params: Vec<GenericParam>,
    pub lifetime_params: Vec<LifetimeParam>,
    pub params: Vec<Param>,
    pub ret: Type,
    pub effects: Effects,
    /// Post-V1 dependent-function marker (`dependent fn ...`).
    pub dependent: bool,
    pub span: Span,
}

/// Post-V1 user-defined effect declaration:
/// `effect NAME do fn OP(params) -> T effects ... end ... end`. The operations
/// are declared with the same signature shape as trait signatures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectDecl {
    pub name: Ident,
    pub ops: Vec<TraitSig>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplDecl {
    pub generic_params: Vec<GenericParam>,
    pub lifetime_params: Vec<LifetimeParam>,
    pub trait_name: Ident,
    pub for_type: Type,
    pub items: Vec<FnDecl>,
    /// Post-V1 trait-specialization marker (`impl special ...`).
    pub special: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityDecl {
    pub name: Ident,
    pub class: Option<CapabilityClass>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantDecl {
    pub capability: Ident,
    pub boundary: Ident,
    pub audit: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstDecl {
    pub name: Ident,
    pub ty: Type,
    pub value: Expr,
    pub budget: Ident,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportDecl {
    pub version: Ident,
    pub declaration: Exportable,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exportable {
    Fn(FnDecl),
    Capability(CapabilityDecl),
    Const(ConstDecl),
    /// Post-V1 exportable type declarations: importing modules may name these
    /// types through an import alias. The merged workspace build strips the
    /// export wrapper before type checking; TIR export tables remain limited
    /// to `fn`, `capability` and `const`.
    Record(RecordDecl),
    Enum(EnumDecl),
}

impl Exportable {
    pub fn span(&self) -> &Span {
        match self {
            Exportable::Fn(d) => &d.span,
            Exportable::Capability(d) => &d.span,
            Exportable::Const(d) => &d.span,
            Exportable::Record(d) => &d.span,
            Exportable::Enum(d) => &d.span,
        }
    }
}

/// Replace `export version N record ...` / `export version N enum ...` items
/// with plain `record` / `enum` items. Exported types are an import-surface
/// feature: the workspace driver enforces visibility before checking and then
/// checks/lowers the merged single-module program, whose TIR export table stays
/// limited to `fn`, `capability` and `const`. Normalization keeps the checker,
/// typed model and lowerer unchanged for exported type declarations while
/// preserving declaration order and spans.
pub fn normalize_exported_types(module: &Module) -> Module {
    let mut out = module.clone();
    out.items = out.items.iter().map(normalize_exported_item).collect();
    out
}

fn normalize_exported_item(item: &Item) -> Item {
    match item {
        Item::Export(export) => match &export.declaration {
            Exportable::Record(record) => Item::Record(record.clone()),
            Exportable::Enum(enumeration) => Item::Enum(enumeration.clone()),
            _ => item.clone(),
        },
        Item::LowLevel { items, span } => Item::LowLevel {
            items: items.iter().map(normalize_exported_item).collect(),
            span: span.clone(),
        },
        other => other.clone(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Prim {
        kind: Prim,
        span: Span,
    },
    Named {
        name: Ident,
        args: Vec<Type>,
        span: Span,
    },
    Tuple {
        elems: Vec<Type>,
        span: Span,
    },
    Record {
        fields: Vec<FieldDecl>,
        span: Span,
    },
    Array {
        elem: Box<Type>,
        /// Array size: an integer literal (grammar v1) or, post-V1, the name
        /// of a dependent/indexed size bound (`array T IDENT`).
        size: Ident,
        span: Span,
    },
    Slice {
        elem: Box<Type>,
        span: Span,
    },
    Linear {
        inner: Box<Type>,
        span: Span,
    },
    Atomic {
        inner: Box<Type>,
        span: Span,
    },
    Borrow {
        region: Ident,
        mutable: bool,
        target: Box<Type>,
        span: Span,
    },
    Fn {
        params: Vec<Type>,
        ret: Box<Type>,
        /// Post-V1 dependent-function marker (`dependent fn (T) -> T`).
        dependent: bool,
        span: Span,
    },
    /// Post-V1 information-flow-control type prefix: `secret T`.
    Secret {
        inner: Box<Type>,
        span: Span,
    },
    /// Post-V1 refinement type: `refine T where <expr>`; the refinement
    /// predicate binds the refined value to the identifier `it`.
    Refined {
        base: Box<Type>,
        predicate: Box<Expr>,
        span: Span,
    },
}

impl Type {
    pub fn span(&self) -> &Span {
        match self {
            Type::Prim { span, .. } => span,
            Type::Named { span, .. } => span,
            Type::Tuple { span, .. } => span,
            Type::Record { span, .. } => span,
            Type::Array { span, .. } => span,
            Type::Slice { span, .. } => span,
            Type::Linear { span, .. } => span,
            Type::Atomic { span, .. } => span,
            Type::Borrow { span, .. } => span,
            Type::Fn { span, .. } => span,
            Type::Secret { span, .. } => span,
            Type::Refined { span, .. } => span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prim {
    Int,
    Float,
    Bool,
    Text,
    Bytes,
    Unit,
    Allocator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopePolicy {
    FailFast,
    CollectAll,
}

impl ScopePolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            ScopePolicy::FailFast => "fail_fast",
            ScopePolicy::CollectAll => "collect_all",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeUnit {
    Milliseconds,
    Seconds,
}

impl TimeUnit {
    pub fn as_str(self) -> &'static str {
        match self {
            TimeUnit::Milliseconds => "milliseconds",
            TimeUnit::Seconds => "seconds",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeoutClause {
    pub value: Ident,
    pub unit: TimeUnit,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    Let {
        mutable: bool,
        name: Ident,
        ty: Option<Type>,
        value: Expr,
        span: Span,
    },
    Assign {
        target: LValue,
        value: Expr,
        span: Span,
    },
    Ret {
        value: Expr,
        span: Span,
    },
    Scope {
        name: Ident,
        /// None for the legacy `scope NAME do ... end` compatibility form;
        /// Some for the grammar v1.1 structured scope with policy, timeout,
        /// cancel token and join marker.
        policy: Option<ScopePolicy>,
        timeout: Option<TimeoutClause>,
        cancel: Option<Ident>,
        body: Vec<Stmt>,
        span: Span,
    },
    Task {
        name: Ident,
        body: Vec<Stmt>,
        span: Span,
    },
    Region {
        name: Ident,
        alloc: Ident,
        arena: bool,
        body: Vec<Stmt>,
        span: Span,
    },
    Checkpoint {
        token: Ident,
        span: Span,
    },
    Load {
        path: Ident,
        span: Span,
    },
    Unload {
        name: Ident,
        span: Span,
    },
    Expr {
        expr: Expr,
        span: Span,
    },
    /// Post-V1 detached task: `detached task NAME do ... end`.
    DetachedTask {
        name: Ident,
        body: Vec<Stmt>,
        span: Span,
    },
}

impl Stmt {
    pub fn span(&self) -> &Span {
        match self {
            Stmt::Let { span, .. } => span,
            Stmt::Assign { span, .. } => span,
            Stmt::Ret { span, .. } => span,
            Stmt::Scope { span, .. } => span,
            Stmt::Task { span, .. } => span,
            Stmt::Region { span, .. } => span,
            Stmt::Checkpoint { span, .. } => span,
            Stmt::Load { span, .. } => span,
            Stmt::Unload { span, .. } => span,
            Stmt::Expr { span, .. } => span,
            Stmt::DetachedTask { span, .. } => span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LValue {
    pub parts: Vec<Ident>,
    pub span: Span,
}

/// Grammar v1.1 part 2 expression forms kept out of `ExprKind` so existing
/// exhaustive `ExprKind` matches in downstream crates stay unchanged. Deliberate
/// ponytail choice: downstream semantic cards will give these first-class AST
/// kinds; these expressions carry `ExprKind::Unit` plus `ext`.
///
/// Encodings of the part 2 atoms/types that reuse existing AST nodes:
/// - `none` atom: `ExprKind::Ident(Ident { name: "none", .. })`.
/// - `none` pattern: `Pattern::Ident { name: Ident { name: "none", .. } }`.
/// - `Result <T, E>` / `Option <T>`: `Type::Named` named `"Result"`/`"Option"`.
/// - `capability NAME` type: `Type::Named` named `"capability"` with one arg
///   `Type::Named` for `NAME`; `capability` is a keyword so unambiguous.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expr {
    pub kind: ExprKind,
    pub ext: Option<ExprExt>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprExt {
    Propagate {
        operand: Box<Expr>,
    },
    Attenuate {
        capability: Ident,
        rights: Vec<Right>,
    },
    ConvertTo {
        target: Type,
        operand: Box<Expr>,
    },
    Panic {
        class: PanicClass,
        operand: Box<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

impl BinOp {
    pub fn as_str(&self) -> &'static str {
        match self {
            BinOp::Or => "or",
            BinOp::And => "and",
            BinOp::Eq => "eq",
            BinOp::Ne => "ne",
            BinOp::Lt => "lt",
            BinOp::Le => "le",
            BinOp::Gt => "gt",
            BinOp::Ge => "ge",
            BinOp::Add => "add",
            BinOp::Sub => "sub",
            BinOp::Mul => "mul",
            BinOp::Div => "div",
            BinOp::Rem => "rem",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tier {
    Seq,
    Relaxed,
}

impl Tier {
    pub fn as_str(&self) -> &'static str {
        match self {
            Tier::Seq => "seq",
            Tier::Relaxed => "relaxed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub parts: Vec<Ident>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldInit {
    pub name: Ident,
    pub value: Expr,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arm {
    pub pattern: Pattern,
    pub body: Expr,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprKind {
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
    Ident(Ident),
    BinOp {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Not {
        expr: Box<Expr>,
    },
    Move {
        expr: Box<Expr>,
    },
    Borrow {
        region: Ident,
        mutable: bool,
        target: Box<Expr>,
    },
    Paren {
        inner: Box<Expr>,
    },
    Tuple(Vec<Expr>),
    RecordLit(Vec<FieldInit>),
    ArrayLit(Vec<Expr>),
    If {
        cond: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
    },
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<Arm>,
    },
    Atomic {
        inner: Box<Expr>,
    },
    Alloc {
        allocator: Ident,
        ty: Type,
    },
    Load {
        tier: Tier,
        tier_span: Span,
        place: Place,
        /// True for the grammar v1.1 `atomic TIER load place` form; false for
        /// the legacy `load TIER place` corpus spelling.
        atomic_prefix: bool,
    },
    Store {
        tier: Tier,
        tier_span: Span,
        place: Place,
        value: Box<Expr>,
        atomic_prefix: bool,
    },
    Cas {
        tier: Tier,
        tier_span: Span,
        place: Place,
        expected: Box<Expr>,
        desired: Box<Expr>,
        atomic_prefix: bool,
    },
    Dispatch {
        name: Ident,
        args: Vec<Expr>,
    },
    Field {
        base: Box<Expr>,
        field: Ident,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    /// Post-V1 information-flow-control declassification: `declassify expr`.
    Declassify {
        expr: Box<Expr>,
    },
    /// Post-V1 handled computation:
    /// `handler EXPR with { return IDENT -> EXPR, OP(params) -> EXPR }`.
    Handler {
        body: Box<Expr>,
        clauses: Vec<HandlerClause>,
    },
    /// Post-V1 effect operation invocation: `perform OP(args)` or
    /// `perform EFFECT.OP(args)`.
    Perform {
        effect: Option<Ident>,
        op: Ident,
        args: Vec<Expr>,
    },
    /// Post-V1 handler resumption: `resume(EXPR)`.
    Resume {
        value: Box<Expr>,
    },
}

/// One clause of a post-V1 `handler ... with { ... }` expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandlerClause {
    /// `return IDENT -> EXPR`.
    Return {
        binding: Ident,
        body: Expr,
        span: Span,
    },
    /// `OP(params) -> EXPR`; `params` are identifier bindings.
    Op {
        op: Ident,
        params: Vec<Ident>,
        body: Expr,
        span: Span,
    },
}

impl HandlerClause {
    pub fn span(&self) -> &Span {
        match self {
            HandlerClause::Return { span, .. } => span,
            HandlerClause::Op { span, .. } => span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pattern {
    Wildcard {
        span: Span,
    },
    Ident {
        name: Ident,
    },
    Int {
        text: String,
        span: Span,
    },
    String {
        text: String,
        span: Span,
    },
    Bool {
        value: bool,
        span: Span,
    },
    Variant {
        name: Ident,
        payload: Vec<Pattern>,
        span: Span,
    },
    Record {
        name: Ident,
        fields: Vec<FieldPattern>,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldPattern {
    pub name: Ident,
    pub pattern: Pattern,
    pub span: Span,
}
