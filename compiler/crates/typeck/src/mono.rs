// SPDX-License-Identifier: Apache-2.0

//! Monomorphization collector (DR-LDS-O12).
//!
//! The collector runs after all bodies are checked. Every concrete generic
//! instantiation receives its own specialization entry in TIR metadata.
//! There is NO fallback, NO erasure/dictionary/shared lowering branch anywhere:
//! a cap hit only emits a diagnostic (`ok` becomes false), the offending
//! specialization is NOT added, and lookups never switch strategy. Silent
//! deduplication is prohibited; identical concrete identities are reused only
//! as the same specialization, never merged across different concrete args.
//!
//! Determinism: the collector uses only deterministic counters (depth,
//! per-item specialization count, code size) and sorted walks. The
//! `build_time_seconds` cap is never enforced by a wall-clock read; it is
//! recorded in TIR metadata (limit and source) so the JSON document stays
//! reproducible across machines. Wall-clock rejection is therefore not
//! implemented here.
//!
//! Cycle stack definition: the expansion stack holds the identities of generic
//! specializations currently being expanded, from the first specialization
//! reached from a root down to the current one.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use themis_parser::Span;

use crate::budget::MonomorphizationCaps;
use crate::check::Checker;
use crate::diag;
use crate::ty::{subst, type_text, Ty};

pub const SPECIALIZATION_SIZE_BYTES: u64 = 64;
pub const SPECIALIZATION_ARG_BYTES: u64 = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonoKind {
    Fn,
    #[allow(dead_code)]
    Record,
    #[allow(dead_code)]
    Enum,
}

#[derive(Debug, Clone)]
pub struct MonoEdge {
    pub target: String,
    pub is_call: bool,
    pub type_args: Vec<Ty>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MonoItem {
    #[allow(dead_code)]
    pub symbol: String,
    pub kind: MonoKind,
    pub generic_params: Vec<String>,
    pub edges: Vec<MonoEdge>,
    pub span: Span,
}

#[derive(Debug, Clone, Default)]
pub struct MonoState {
    pub items: HashMap<String, MonoItem>,
    pub roots: BTreeSet<String>,
    pub current: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecializationEntry {
    pub identity: String,
    pub symbol: String,
    pub type_args: Vec<String>,
}

impl MonoState {
    pub fn register(
        &mut self,
        symbol: &str,
        kind: MonoKind,
        generic_params: Vec<String>,
        span: &Span,
        root: bool,
    ) {
        let empty = generic_params.is_empty();
        if let Some(existing) = self.items.get_mut(symbol) {
            existing.kind = kind;
            existing.generic_params = generic_params;
            existing.span = span.clone();
        } else {
            self.items.insert(
                symbol.to_string(),
                MonoItem {
                    symbol: symbol.to_string(),
                    kind,
                    generic_params,
                    edges: Vec::new(),
                    span: span.clone(),
                },
            );
        }
        if root && empty {
            self.roots.insert(symbol.to_string());
        }
    }

    pub fn record_edge(&mut self, edge: MonoEdge) {
        let Some(current) = self.current.clone() else {
            return;
        };
        let Some(item) = self.items.get_mut(&current) else {
            return;
        };
        let duplicate = item.edges.iter().any(|existing| {
            existing.target == edge.target
                && existing.is_call == edge.is_call
                && existing
                    .type_args
                    .iter()
                    .map(type_text)
                    .eq(edge.type_args.iter().map(type_text))
        });
        if !duplicate {
            item.edges.push(edge);
        }
    }
}

fn contains_any(ty: &Ty, include_param: bool) -> bool {
    match ty {
        Ty::Param(_) => include_param,
        Ty::Var(_) | Ty::Error => true,
        Ty::Prim(_) => false,
        Ty::Enum { args, .. } => args.iter().any(|arg| contains_any(arg, include_param)),
        Ty::Result { ok, error } => {
            contains_any(ok, include_param) || contains_any(error, include_param)
        }
        Ty::Option { element } => contains_any(element, include_param),
        Ty::Record(fields) => fields
            .iter()
            .any(|(_, field_ty)| contains_any(field_ty, include_param)),
        Ty::Tuple(elems) => elems.iter().any(|elem| contains_any(elem, include_param)),
        Ty::Array(elem, _) | Ty::Slice(elem) | Ty::Linear(elem) | Ty::Atomic(elem) => {
            contains_any(elem, include_param)
        }
        Ty::Borrow { target, .. } => contains_any(target, include_param),
        Ty::Fn { params, ret } => {
            params
                .iter()
                .any(|param| contains_any(param, include_param))
                || contains_any(ret, include_param)
        }
    }
}

pub(crate) fn has_var_or_error(ty: &Ty) -> bool {
    contains_any(ty, false)
}

pub(crate) fn has_param_var_or_error(ty: &Ty) -> bool {
    contains_any(ty, true)
}

fn edge_key(edge: &MonoEdge) -> (String, Vec<String>, bool, u64) {
    (
        edge.target.clone(),
        edge.type_args.iter().map(type_text).collect(),
        edge.is_call,
        edge.span.start_byte,
    )
}

struct PendingDiag {
    code: &'static str,
    span: Span,
    expected: Vec<String>,
    actual: String,
    constraints: Vec<String>,
}

struct Collector {
    items: HashMap<String, MonoItem>,
    caps: MonomorphizationCaps,
    specializations: BTreeMap<String, SpecializationEntry>,
    per_item_count: HashMap<String, u64>,
    total_size: u64,
    expansion_stack: Vec<String>,
    non_generic_stack: Vec<String>,
    non_generic_done: BTreeSet<String>,
    diags: Vec<PendingDiag>,
}

impl Collector {
    fn expand_item(&mut self, symbol: &str, subst_map: &[(String, Ty)]) {
        let Some(item) = self.items.get(symbol).cloned() else {
            return;
        };
        let mut edges = item.edges.clone();
        edges.sort_by_key(edge_key);
        for edge in edges {
            self.process_edge(&edge, subst_map);
        }
    }

    fn process_edge(&mut self, edge: &MonoEdge, subst_map: &[(String, Ty)]) {
        let args: Vec<Ty> = edge
            .type_args
            .iter()
            .map(|ty| subst(ty, subst_map))
            .collect();
        if args.iter().any(has_param_var_or_error) {
            return;
        }
        let Some(target_item) = self.items.get(&edge.target).cloned() else {
            return;
        };
        if target_item.generic_params.is_empty() {
            if self
                .non_generic_stack
                .iter()
                .any(|item| item == &edge.target)
                || self.non_generic_done.contains(&edge.target)
            {
                return;
            }
            self.non_generic_stack.push(edge.target.clone());
            self.expand_item(&edge.target, &[]);
            self.non_generic_stack.pop();
            self.non_generic_done.insert(edge.target.clone());
            return;
        }
        if args.len() != target_item.generic_params.len() {
            return;
        }
        let rendered: Vec<String> = args.iter().map(type_text).collect();
        let identity = format!("{}[{}]", edge.target, rendered.join(","));
        if let Some(first) = self
            .expansion_stack
            .iter()
            .position(|active| active == &identity)
        {
            let mut names: Vec<String> = self.expansion_stack[first..].to_vec();
            names.push(identity);
            let cycle = names.join(" -> ");
            self.diags.push(PendingDiag {
                code: diag::C_MONO_CYCLE,
                span: edge.span.clone(),
                expected: vec!["acyclic monomorphic instantiation".to_string()],
                actual: format!("instantiation cycle {}", cycle),
                constraints: vec![format!("cycle={}", cycle)],
            });
            return;
        }
        if self.specializations.contains_key(&identity) {
            return;
        }
        let depth = self.expansion_stack.len() as u64 + 1;
        let depth_limit = self.caps.instantiation_depth.value;
        if depth > depth_limit {
            self.diags.push(PendingDiag {
                code: diag::C_MONO_DEPTH_LIMIT,
                span: edge.span.clone(),
                expected: vec![format!("instantiation depth within limit {}", depth_limit)],
                actual: format!(
                    "instantiation depth {} exceeds limit {}",
                    depth, depth_limit
                ),
                constraints: vec![
                    "cap_kind=instantiation_depth".to_string(),
                    format!("limit={}", depth_limit),
                    format!("count={}", depth),
                    format!("item={}", edge.target),
                ],
            });
            return;
        }
        let next_count = self.per_item_count.get(&edge.target).copied().unwrap_or(0) + 1;
        let spec_limit = self.caps.specializations_per_item.value;
        if next_count > spec_limit {
            self.diags.push(PendingDiag {
                code: diag::C_MONO_SPEC_LIMIT,
                span: edge.span.clone(),
                expected: vec![format!(
                    "specializations per item within limit {}",
                    spec_limit
                )],
                actual: format!(
                    "specializations for {} {} exceeds limit {}",
                    edge.target, next_count, spec_limit
                ),
                constraints: vec![
                    "cap_kind=specializations_per_item".to_string(),
                    format!("limit={}", spec_limit),
                    format!("count={}", next_count),
                    format!("item={}", edge.target),
                ],
            });
            return;
        }
        let new_total = self.total_size
            + SPECIALIZATION_SIZE_BYTES
            + SPECIALIZATION_ARG_BYTES * args.len() as u64;
        let size_limit = self.caps.code_size_bytes.value;
        if new_total > size_limit {
            self.diags.push(PendingDiag {
                code: diag::C_MONO_SIZE_LIMIT,
                span: edge.span.clone(),
                expected: vec![format!(
                    "monomorphized code size within limit {}",
                    size_limit
                )],
                actual: format!(
                    "monomorphized code size {} exceeds limit {}",
                    new_total, size_limit
                ),
                constraints: vec![
                    "cap_kind=code_size_bytes".to_string(),
                    format!("limit={}", size_limit),
                    format!("count={}", new_total),
                ],
            });
            return;
        }
        self.specializations.insert(
            identity.clone(),
            SpecializationEntry {
                identity: identity.clone(),
                symbol: edge.target.clone(),
                type_args: rendered,
            },
        );
        *self.per_item_count.entry(edge.target.clone()).or_insert(0) += 1;
        self.total_size = new_total;
        self.expansion_stack.push(identity);
        let next_map: Vec<(String, Ty)> = target_item
            .generic_params
            .iter()
            .cloned()
            .zip(args.iter().cloned())
            .collect();
        self.expand_item(&edge.target, &next_map);
        self.expansion_stack.pop();
    }
}

impl Checker {
    pub(crate) fn item_symbol(&self, kind: &str, span: &Span) -> String {
        self.symbol_indexes[self.module_idx]
            .get(&(kind.to_string(), span.start_byte, span.end_byte))
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn record_mono_edge(
        &mut self,
        target: String,
        is_call: bool,
        type_args: Vec<Ty>,
        span: &Span,
    ) {
        if target.is_empty() {
            return;
        }
        self.mono.record_edge(MonoEdge {
            target,
            is_call,
            type_args,
            span: span.clone(),
        });
    }

    pub(crate) fn collect_monomorphization(&mut self) -> Vec<SpecializationEntry> {
        let roots: Vec<String> = self.mono.roots.iter().cloned().collect();
        let caps = self.caps;
        let mut collector = Collector {
            items: self.mono.items.clone(),
            caps,
            specializations: BTreeMap::new(),
            per_item_count: HashMap::new(),
            total_size: 0,
            expansion_stack: Vec::new(),
            non_generic_stack: Vec::new(),
            non_generic_done: BTreeSet::new(),
            diags: Vec::new(),
        };
        for root in roots {
            let Some(item) = collector.items.get(&root) else {
                continue;
            };
            if !item.generic_params.is_empty() {
                continue;
            }
            collector.non_generic_stack.push(root.clone());
            collector.expand_item(&root, &[]);
            collector.non_generic_stack.pop();
            collector.non_generic_done.insert(root);
        }
        let specializations: Vec<SpecializationEntry> =
            collector.specializations.into_values().collect();
        for pending in collector.diags {
            self.emit_in(
                "monomorphization",
                pending.code,
                &pending.span,
                pending.expected,
                pending.actual,
                pending.constraints,
                Vec::new(),
            );
        }
        specializations
    }
}
