// SPDX-License-Identifier: Apache-2.0

use themis_parser::{Pattern, Span};

use crate::check::{Checker, LocalKind};
use crate::diag;
use crate::resolve::{Lookup, TypeDef};
use crate::ty::{subst, type_text, Prim, Ty};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Coverage {
    CatchAll,
    Variant(String),
    Bool(bool),
    Other,
}

fn pattern_span(pattern: &Pattern) -> &Span {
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

impl Checker {
    pub(crate) fn check_pattern(&mut self, pattern: &Pattern, scrutinee: &Ty) -> Coverage {
        let span = pattern_span(pattern).clone();
        let ty = self.resolve_ty(scrutinee);
        let cov = self.check_pattern_inner(pattern, scrutinee);
        self.record_pattern_ty(&span, ty);
        cov
    }

    fn check_pattern_inner(&mut self, pattern: &Pattern, scrutinee: &Ty) -> Coverage {
        let scrutinee = self.resolve_ty(scrutinee);
        match pattern {
            Pattern::Wildcard { span } => {
                self.record_pattern_kind(span, crate::typed::PatternKindInfo::Wildcard);
                Coverage::CatchAll
            }
            Pattern::Ident { name } => {
                if name.name == "none" {
                    match &scrutinee {
                        Ty::Option { .. } => {
                            let target = crate::typed::TypedIdentTarget::Variant {
                                enum_name: "Option".to_string(),
                                enum_symbol_id: String::new(),
                                variant_symbol_id: "none".to_string(),
                                variant_name: "none".to_string(),
                                payload_types: Vec::new(),
                            };
                            self.record_pattern_kind(
                                &name.span,
                                crate::typed::PatternKindInfo::Ident {
                                    target,
                                    binding_kind: crate::typed::TypedBindingKind::Let {
                                        mutable: false,
                                    },
                                },
                            );
                            return Coverage::Variant("none".to_string());
                        }
                        Ty::Error => return Coverage::Other,
                        other => {
                            self.emit_one(
                                diag::C_PATTERN_MISMATCH,
                                &name.span,
                                vec!["Option<T>".to_string()],
                                type_text(other),
                                "the none pattern requires an Option scrutinee",
                                vec![],
                            );
                            return Coverage::Other;
                        }
                    }
                }
                if let Ty::Enum { name: ename, .. } = &scrutinee {
                    if let Some(variants) = self.enum_variants(ename, &name.span) {
                        if let Some((_, payload_len)) =
                            variants.iter().find(|(variant, _)| variant == &name.name)
                        {
                            if *payload_len != 0 {
                                self.emit_one(
                                    diag::C_PATTERN_MISMATCH,
                                    &name.span,
                                    vec![format!(
                                        "variant {} of enum {} without payload",
                                        name.name, ename
                                    )],
                                    format!("variant {} of enum {}", name.name, ename),
                                    "zero-payload variant pattern used for a payload-carrying variant",
                                    vec![],
                                );
                            }
                            let (enum_symbol_id, variant_symbol_id) =
                                match self.quiet_enum_def(ename) {
                                    Some((owner, def)) => (
                                        def.symbol_id.clone(),
                                        self.variant_symbol_for(owner, &def, &name.name),
                                    ),
                                    None => (String::new(), String::new()),
                                };
                            let target = crate::typed::TypedIdentTarget::Variant {
                                enum_name: ename.clone(),
                                enum_symbol_id,
                                variant_symbol_id,
                                variant_name: name.name.clone(),
                                payload_types: Vec::new(),
                            };
                            self.record_pattern_kind(
                                &name.span,
                                crate::typed::PatternKindInfo::Ident {
                                    target,
                                    binding_kind: crate::typed::TypedBindingKind::Let {
                                        mutable: false,
                                    },
                                },
                            );
                            return Coverage::Variant(name.name.clone());
                        }
                    }
                }
                self.declare_local(
                    &name.name,
                    scrutinee.clone(),
                    LocalKind::Let { mutable: false },
                    &name.span,
                );
                let target = crate::typed::TypedIdentTarget::Local {
                    name: name.name.clone(),
                    ty: scrutinee.clone(),
                    binding_kind: crate::typed::TypedBindingKind::Let { mutable: false },
                };
                self.record_pattern_kind(
                    &name.span,
                    crate::typed::PatternKindInfo::Ident {
                        target,
                        binding_kind: crate::typed::TypedBindingKind::Let { mutable: false },
                    },
                );
                Coverage::CatchAll
            }
            Pattern::Int { span, .. } => {
                if !matches!(scrutinee, Ty::Prim(Prim::Int)) {
                    self.emit_one(
                        diag::C_PATTERN_MISMATCH,
                        span,
                        vec!["Int".to_string()],
                        type_text(&scrutinee),
                        "integer pattern requires an Int scrutinee",
                        vec![],
                    );
                }
                self.record_pattern_kind(span, crate::typed::PatternKindInfo::Int);
                Coverage::Other
            }
            Pattern::String { span, .. } => {
                if !matches!(scrutinee, Ty::Prim(Prim::Text)) {
                    self.emit_one(
                        diag::C_PATTERN_MISMATCH,
                        span,
                        vec!["Text".to_string()],
                        type_text(&scrutinee),
                        "string pattern requires a Text scrutinee",
                        vec![],
                    );
                }
                self.record_pattern_kind(span, crate::typed::PatternKindInfo::String);
                Coverage::Other
            }
            Pattern::Bool { value, span } => {
                if !matches!(scrutinee, Ty::Prim(Prim::Bool)) {
                    self.emit_one(
                        diag::C_PATTERN_MISMATCH,
                        span,
                        vec!["Bool".to_string()],
                        type_text(&scrutinee),
                        "boolean pattern requires a Bool scrutinee",
                        vec![],
                    );
                }
                self.record_pattern_kind(span, crate::typed::PatternKindInfo::Bool);
                Coverage::Bool(*value)
            }
            Pattern::Variant {
                name,
                payload,
                span,
            } => match &scrutinee {
                Ty::Error => {
                    for subpattern in payload {
                        self.check_pattern(subpattern, &Ty::Error);
                    }
                    Coverage::Other
                }
                Ty::Result { ok, error } => {
                    let payload_ty = match name.name.as_str() {
                        "ok" => Some((**ok).clone()),
                        "err" => Some((**error).clone()),
                        _ => None,
                    };
                    let Some(payload_ty) = payload_ty else {
                        self.emit_one(
                            diag::C_PATTERN_MISMATCH,
                            &name.span,
                            vec!["ok or err variant of Result".to_string()],
                            name.name.clone(),
                            "Result pattern must name the ok or err variant",
                            vec![],
                        );
                        for subpattern in payload {
                            self.check_pattern(subpattern, &Ty::Error);
                        }
                        return Coverage::Other;
                    };
                    if payload.len() != 1 {
                        self.emit_one(
                            diag::C_PATTERN_MISMATCH,
                            span,
                            vec!["1 pattern field".to_string()],
                            format!("{} pattern fields", payload.len()),
                            "Result variant pattern must bind exactly one payload value",
                            vec![],
                        );
                    }
                    for subpattern in payload {
                        self.check_pattern(subpattern, &payload_ty);
                    }
                    let recorded = self.resolve_ty(&payload_ty);
                    self.record_pattern_kind(
                        span,
                        crate::typed::PatternKindInfo::Variant {
                            enum_name: "Result".to_string(),
                            enum_symbol_id: String::new(),
                            variant_symbol_id: name.name.clone(),
                            payload_types: vec![recorded],
                        },
                    );
                    Coverage::Variant(name.name.clone())
                }
                Ty::Option { element } => {
                    let expected_payload = match name.name.as_str() {
                        "some" => Some((**element).clone()),
                        "none" => None,
                        _ => {
                            self.emit_one(
                                diag::C_PATTERN_MISMATCH,
                                &name.span,
                                vec!["some or none variant of Option".to_string()],
                                name.name.clone(),
                                "Option pattern must name the some or none variant",
                                vec![],
                            );
                            for subpattern in payload {
                                self.check_pattern(subpattern, &Ty::Error);
                            }
                            return Coverage::Other;
                        }
                    };
                    if name.name == "none" {
                        if !payload.is_empty() {
                            self.emit_one(
                                diag::C_PATTERN_MISMATCH,
                                span,
                                vec!["0 pattern fields".to_string()],
                                format!("{} pattern fields", payload.len()),
                                "the none pattern carries no payload",
                                vec![],
                            );
                        }
                        self.record_pattern_kind(
                            span,
                            crate::typed::PatternKindInfo::Variant {
                                enum_name: "Option".to_string(),
                                enum_symbol_id: String::new(),
                                variant_symbol_id: "none".to_string(),
                                payload_types: Vec::new(),
                            },
                        );
                        return Coverage::Variant("none".to_string());
                    }
                    let payload_ty = expected_payload.expect("some payload");
                    if payload.len() != 1 {
                        self.emit_one(
                            diag::C_PATTERN_MISMATCH,
                            span,
                            vec!["1 pattern field".to_string()],
                            format!("{} pattern fields", payload.len()),
                            "some pattern must bind exactly one payload value",
                            vec![],
                        );
                    }
                    for subpattern in payload {
                        self.check_pattern(subpattern, &payload_ty);
                    }
                    let recorded = self.resolve_ty(&payload_ty);
                    self.record_pattern_kind(
                        span,
                        crate::typed::PatternKindInfo::Variant {
                            enum_name: "Option".to_string(),
                            enum_symbol_id: String::new(),
                            variant_symbol_id: "some".to_string(),
                            payload_types: vec![recorded],
                        },
                    );
                    Coverage::Variant("some".to_string())
                }
                Ty::Enum { name: ename, args } => {
                    let def = match self.lookup_type(ename, &name.span) {
                        Lookup::Found(TypeDef::Enum(def)) => def,
                        Lookup::Ambiguous => {
                            for subpattern in payload {
                                self.check_pattern(subpattern, &Ty::Error);
                            }
                            return Coverage::Other;
                        }
                        _ => {
                            self.emit_one(
                                diag::C_PATTERN_MISMATCH,
                                &name.span,
                                vec![format!("variant of enum {}", ename)],
                                name.name.clone(),
                                "variant pattern must name a variant of the scrutinee enum",
                                vec![],
                            );
                            for subpattern in payload {
                                self.check_pattern(subpattern, &Ty::Error);
                            }
                            return Coverage::Other;
                        }
                    };
                    let Some((payload_tys, generic_count)) = def
                        .variants
                        .iter()
                        .find(|(variant_name, _, _)| variant_name == &name.name)
                        .map(|(_, variant_payload, _)| {
                            (variant_payload.clone(), def.generic_params.len())
                        })
                    else {
                        self.emit_one(
                            diag::C_PATTERN_MISMATCH,
                            &name.span,
                            vec![format!("variant of enum {}", ename)],
                            name.name.clone(),
                            "variant pattern must name a variant of the scrutinee enum",
                            vec![],
                        );
                        for subpattern in payload {
                            self.check_pattern(subpattern, &Ty::Error);
                        }
                        return Coverage::Other;
                    };
                    if payload.len() != payload_tys.len() {
                        self.emit_one(
                            diag::C_PATTERN_MISMATCH,
                            span,
                            vec![format!("{} pattern fields", payload_tys.len())],
                            format!("{} pattern fields", payload.len()),
                            "variant pattern arity must equal the declared payload arity",
                            vec![],
                        );
                    }
                    let payload_tys = if generic_count == args.len() {
                        let generic_names: Vec<String> = def
                            .generic_params
                            .iter()
                            .map(|param| param.name.clone())
                            .collect();
                        if generic_names.len() == args.len() {
                            let map: Vec<(String, Ty)> = generic_names
                                .into_iter()
                                .zip(args.iter().cloned())
                                .collect();
                            payload_tys.iter().map(|ty| subst(ty, &map)).collect()
                        } else {
                            payload_tys
                        }
                    } else {
                        payload_tys
                    };
                    for (subpattern, payload_ty) in payload.iter().zip(payload_tys.iter()) {
                        self.check_pattern(subpattern, payload_ty);
                    }
                    let recorded_payload_types: Vec<Ty> =
                        payload_tys.iter().map(|ty| self.resolve_ty(ty)).collect();
                    let owner = self
                        .quiet_enum_def(ename)
                        .map(|(owner, _)| owner)
                        .unwrap_or(self.module_idx);
                    let variant_symbol_id = self.variant_symbol_for(owner, &def, &name.name);
                    self.record_pattern_kind(
                        span,
                        crate::typed::PatternKindInfo::Variant {
                            enum_name: ename.clone(),
                            enum_symbol_id: def.symbol_id.clone(),
                            variant_symbol_id,
                            payload_types: recorded_payload_types,
                        },
                    );
                    Coverage::Variant(name.name.clone())
                }
                other => {
                    self.emit_one(
                        diag::C_PATTERN_MISMATCH,
                        span,
                        vec!["an enum scrutinee".to_string()],
                        type_text(other),
                        "variant pattern requires an enum scrutinee",
                        vec![],
                    );
                    for subpattern in payload {
                        self.check_pattern(subpattern, &Ty::Error);
                    }
                    Coverage::Other
                }
            },
            Pattern::Record { name, fields, span } => match &scrutinee {
                // Record pattern rule: the pattern name must be a declared record
                // type and every pattern field must exist on the scrutinee record
                // type. The record name in the pattern does NOT constrain nominal
                // identity because record types are structural (Ty::Record(fields):
                // two records with equal fields are the same type). Techlead ruling,
                // structural rule to be written into spec at WP-05.
                Ty::Error => {
                    for field in fields {
                        self.check_pattern(&field.pattern, &Ty::Error);
                    }
                    Coverage::Other
                }
                Ty::Record(sfields) => {
                    match self.lookup_type(&name.name, &name.span) {
                        Lookup::Found(TypeDef::Record(_)) | Lookup::Ambiguous => {}
                        _ => {
                            self.emit_one(
                                diag::C_PATTERN_MISMATCH,
                                &name.span,
                                vec!["declared record type name".to_string()],
                                name.name.clone(),
                                "record pattern must name a declared record type",
                                vec![],
                            );
                        }
                    }
                    let mut all_irrefutable = true;
                    let mut seen: Vec<(String, Span)> = Vec::new();
                    for field in fields {
                        if let Some((_, first_span)) =
                            seen.iter().find(|(key, _)| key == &field.name.name)
                        {
                            self.emit_one(
                                diag::C_DUPLICATE_DECL,
                                &field.name.span,
                                vec![format!("unique field pattern for `{}`", field.name.name)],
                                format!("duplicate field pattern `{}`", field.name.name),
                                "each field may only be matched once in a record pattern",
                                vec![first_span.clone()],
                            );
                        } else {
                            seen.push((field.name.name.clone(), field.name.span.clone()));
                        }
                        if let Some((_, field_ty)) =
                            sfields.iter().find(|(key, _)| key == &field.name.name)
                        {
                            let cov = self.check_pattern(&field.pattern, &field_ty.clone());
                            if !matches!(cov, Coverage::CatchAll) {
                                all_irrefutable = false;
                            }
                        } else {
                            self.emit_one(
                                diag::C_PATTERN_MISMATCH,
                                &field.name.span,
                                vec![format!("field of record {}", name.name)],
                                field.name.name.clone(),
                                "record pattern field must exist on the scrutinee record",
                                vec![],
                            );
                            self.check_pattern(&field.pattern, &Ty::Error);
                            all_irrefutable = false;
                        }
                    }
                    let recorded_fields: Vec<(String, Ty)> = sfields
                        .iter()
                        .map(|(field_name, field_ty)| {
                            (field_name.clone(), self.resolve_ty(field_ty))
                        })
                        .collect();
                    self.record_pattern_kind(
                        span,
                        crate::typed::PatternKindInfo::Record {
                            fields: recorded_fields,
                        },
                    );
                    if all_irrefutable {
                        Coverage::CatchAll
                    } else {
                        Coverage::Other
                    }
                }
                other => {
                    self.emit_one(
                        diag::C_PATTERN_MISMATCH,
                        span,
                        vec!["a record scrutinee".to_string()],
                        type_text(other),
                        "record pattern requires a record scrutinee",
                        vec![],
                    );
                    for field in fields {
                        self.check_pattern(&field.pattern, &Ty::Error);
                    }
                    Coverage::Other
                }
            },
        }
    }

    pub(crate) fn check_exhaustive(&mut self, scrutinee: &Ty, coverages: &[Coverage], span: &Span) {
        let st = self.resolve_ty(scrutinee);
        if matches!(st, Ty::Error) {
            return;
        }
        if coverages
            .iter()
            .any(|coverage| matches!(coverage, Coverage::CatchAll))
        {
            return;
        }
        match &st {
            Ty::Result { .. } | Ty::Option { .. } => {
                let (label, required): (&str, Vec<&str>) = match &st {
                    Ty::Result { .. } => ("Result", vec!["ok", "err"]),
                    _ => ("Option", vec!["some", "none"]),
                };
                let covered: Vec<String> = coverages
                    .iter()
                    .filter_map(|coverage| match coverage {
                        Coverage::Variant(variant) => Some(variant.clone()),
                        _ => None,
                    })
                    .collect();
                let missing: Vec<String> = required
                    .iter()
                    .filter(|variant| !covered.iter().any(|name| name == **variant))
                    .map(|variant| variant.to_string())
                    .collect();
                if !missing.is_empty() {
                    self.emit_one(
                        diag::C_NON_EXHAUSTIVE_MATCH,
                        span,
                        vec![format!(
                            "arms covering every variant of {} ({})",
                            label,
                            required.join(", ")
                        )],
                        format!("missing variants: {}", missing.join(", ")),
                        "match on a Result or Option must cover every variant or provide a catch-all wildcard",
                        vec![],
                    );
                }
            }
            Ty::Enum { name, .. } => {
                let variants = self.enum_variants(name, span).unwrap_or_default();
                let covered: Vec<&str> = coverages
                    .iter()
                    .filter_map(|coverage| match coverage {
                        Coverage::Variant(variant) => Some(variant.as_str()),
                        _ => None,
                    })
                    .collect();
                let missing: Vec<String> = variants
                    .into_iter()
                    .filter(|(variant, _)| !covered.contains(&variant.as_str()))
                    .map(|(variant, _)| variant)
                    .collect();
                if !missing.is_empty() {
                    self.emit_one(
                        diag::C_NON_EXHAUSTIVE_MATCH,
                        span,
                        vec![format!("arms covering every variant of enum {}", name)],
                        format!("missing variants: {}", missing.join(", ")),
                        "match on an enum must cover every variant or provide a catch-all wildcard",
                        vec![],
                    );
                }
            }
            Ty::Prim(Prim::Bool) => {
                let has_true = coverages
                    .iter()
                    .any(|coverage| matches!(coverage, Coverage::Bool(true)));
                let has_false = coverages
                    .iter()
                    .any(|coverage| matches!(coverage, Coverage::Bool(false)));
                if !(has_true && has_false) {
                    let covered = match (has_true, has_false) {
                        (true, false) => "true only",
                        (false, true) => "false only",
                        _ => "none",
                    };
                    self.emit_one(
                        diag::C_NON_EXHAUSTIVE_MATCH,
                        span,
                        vec!["arms for true and false".to_string()],
                        format!("boolean arm patterns cover: {}", covered),
                        "match on Bool must cover true and false or provide a catch-all wildcard",
                        vec![],
                    );
                }
            }
            other => {
                self.emit_one(
                    diag::C_NON_EXHAUSTIVE_MATCH,
                    span,
                    vec!["a catch-all arm (_ or a binding identifier)".to_string()],
                    format!("no catch-all arm for {}", type_text(other)),
                    "match on a non-enum scrutinee must provide a catch-all arm",
                    vec![],
                );
            }
        }
    }

    pub(crate) fn enum_variants(
        &mut self,
        enum_name: &str,
        span: &Span,
    ) -> Option<Vec<(String, usize)>> {
        match self.lookup_type(enum_name, span) {
            Lookup::Found(TypeDef::Enum(def)) => Some(
                def.variants
                    .iter()
                    .map(|(name, payload, _)| (name.clone(), payload.len()))
                    .collect(),
            ),
            _ => None,
        }
    }
}
