// SPDX-License-Identifier: Apache-2.0

#![allow(dead_code)]

use themis_parser::{Effects, FieldDecl, Span, TraitSig, Type, Variant};

use crate::ty::Ty;

pub(crate) struct EffectSet(pub Vec<String>);

#[derive(Debug, Clone)]
pub(crate) struct GenericParamInfo {
    pub name: String,
    pub bound: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub(crate) struct FnInfo {
    pub generic_params: Vec<GenericParamInfo>,
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub effects: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub(crate) struct RecordDef {
    pub name: String,
    pub generic_params: Vec<GenericParamInfo>,
    pub fields_ast: Vec<FieldDecl>,
    pub fields: Vec<(String, Ty)>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub(crate) struct EnumDef {
    pub name: String,
    pub generic_params: Vec<GenericParamInfo>,
    pub variants: Vec<(String, Vec<Ty>, Span)>,
    pub variants_ast: Vec<Variant>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub(crate) struct TraitDef {
    pub name: String,
    pub generic_params: Vec<GenericParamInfo>,
    pub sigs: Vec<TraitSigInfo>,
    pub sigs_ast: Vec<TraitSig>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub(crate) struct TraitSigInfo {
    pub name: String,
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub effects: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub(crate) enum ValueDef {
    Fn(FnInfo),
    Const {
        ty: Ty,
        span: Span,
    },
    Capability {
        span: Span,
    },
    Variant {
        enum_name: String,
        enum_generic_params: Vec<GenericParamInfo>,
        payload: Vec<Ty>,
        payload_ast: Vec<Type>,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub(crate) enum TypeDef {
    Record(RecordDef),
    Enum(EnumDef),
    Trait(TraitDef),
}

pub(crate) fn effects_to_vec(effects: &Effects) -> Vec<String> {
    match effects {
        Effects::None { .. } => Vec::new(),
        Effects::Set { refs, .. } => refs.iter().map(|ident| ident.name.clone()).collect(),
    }
}
