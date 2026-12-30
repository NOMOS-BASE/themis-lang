// SPDX-License-Identifier: Apache-2.0

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Prim {
    Int,
    Float,
    Bool,
    Text,
    Bytes,
    Unit,
    Allocator,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Ty {
    Prim(Prim),
    Enum {
        name: String,
        args: Vec<Ty>,
    },
    Record(Vec<(String, Ty)>),
    Tuple(Vec<Ty>),
    Array(Box<Ty>, u64),
    Slice(Box<Ty>),
    Linear(Box<Ty>),
    Atomic(Box<Ty>),
    Borrow {
        region: String,
        mutable: bool,
        target: Box<Ty>,
    },
    Fn {
        params: Vec<Ty>,
        ret: Box<Ty>,
    },
    /// Builtin expected-failure carriers (DR-LDS-O07).
    Result {
        ok: Box<Ty>,
        error: Box<Ty>,
    },
    Option {
        element: Box<Ty>,
    },
    Param(String),
    Var(u32),
    /// Internal poison for values whose type was already reported as an error;
    /// unifying with it always succeeds and never emits a second diagnostic.
    Error,
}

pub fn type_text(ty: &Ty) -> String {
    match ty {
        Ty::Prim(Prim::Int) => "Int".to_string(),
        Ty::Prim(Prim::Float) => "Float".to_string(),
        Ty::Prim(Prim::Bool) => "Bool".to_string(),
        Ty::Prim(Prim::Text) => "Text".to_string(),
        Ty::Prim(Prim::Bytes) => "Bytes".to_string(),
        Ty::Prim(Prim::Unit) => "Unit".to_string(),
        Ty::Prim(Prim::Allocator) => "Allocator".to_string(),
        Ty::Enum { name, args } => {
            if args.is_empty() {
                name.clone()
            } else {
                let rendered: Vec<String> = args.iter().map(type_text).collect();
                format!("{}<{}>", name, rendered.join(","))
            }
        }
        Ty::Record(fields) => {
            if fields.is_empty() {
                "record { }".to_string()
            } else {
                let rendered: Vec<String> = fields
                    .iter()
                    .map(|(name, ty)| format!("{}: {}", name, type_text(ty)))
                    .collect();
                format!("record {{ {} }}", rendered.join(", "))
            }
        }
        Ty::Tuple(elems) => {
            let rendered: Vec<String> = elems.iter().map(type_text).collect();
            format!("({})", rendered.join(","))
        }
        Ty::Array(elem, size) => format!("array {} {}", type_text(elem), size),
        Ty::Slice(elem) => format!("slice {}", type_text(elem)),
        Ty::Linear(elem) => format!("linear {}", type_text(elem)),
        Ty::Atomic(elem) => format!("atomic {}", type_text(elem)),
        Ty::Borrow {
            region,
            mutable,
            target,
        } => {
            if *mutable {
                format!("borrow {} mut {}", region, type_text(target))
            } else {
                format!("borrow {} {}", region, type_text(target))
            }
        }
        Ty::Fn { params, ret } => {
            let rendered: Vec<String> = params.iter().map(type_text).collect();
            format!("fn ({}) -> {}", rendered.join(","), type_text(ret))
        }
        Ty::Result { ok, error } => {
            format!("Result<{},{}>", type_text(ok), type_text(error))
        }
        Ty::Option { element } => format!("Option<{}>", type_text(element)),
        Ty::Param(name) => name.clone(),
        Ty::Var(v) => format!("?v{}", v),
        Ty::Error => "<error>".to_string(),
    }
}

#[allow(dead_code)]
pub(crate) fn subst(ty: &Ty, map: &[(String, Ty)]) -> Ty {
    match ty {
        Ty::Prim(_) | Ty::Var(_) | Ty::Error => ty.clone(),
        Ty::Param(name) => map
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| ty.clone()),
        Ty::Enum { name, args } => Ty::Enum {
            name: name.clone(),
            args: args.iter().map(|arg| subst(arg, map)).collect(),
        },
        Ty::Result { ok, error } => Ty::Result {
            ok: Box::new(subst(ok, map)),
            error: Box::new(subst(error, map)),
        },
        Ty::Option { element } => Ty::Option {
            element: Box::new(subst(element, map)),
        },
        Ty::Record(fields) => Ty::Record(
            fields
                .iter()
                .map(|(name, field_ty)| (name.clone(), subst(field_ty, map)))
                .collect(),
        ),
        Ty::Tuple(elems) => Ty::Tuple(elems.iter().map(|elem| subst(elem, map)).collect()),
        Ty::Array(elem, size) => Ty::Array(Box::new(subst(elem, map)), *size),
        Ty::Slice(elem) => Ty::Slice(Box::new(subst(elem, map))),
        Ty::Linear(elem) => Ty::Linear(Box::new(subst(elem, map))),
        Ty::Atomic(elem) => Ty::Atomic(Box::new(subst(elem, map))),
        Ty::Borrow {
            region,
            mutable,
            target,
        } => Ty::Borrow {
            region: region.clone(),
            mutable: *mutable,
            target: Box::new(subst(target, map)),
        },
        Ty::Fn { params, ret } => Ty::Fn {
            params: params.iter().map(|param| subst(param, map)).collect(),
            ret: Box::new(subst(ret, map)),
        },
    }
}

#[allow(dead_code)]
pub(crate) fn contains_var(ty: &Ty) -> bool {
    match ty {
        Ty::Var(_) => true,
        Ty::Prim(_) | Ty::Param(_) | Ty::Error => false,
        Ty::Enum { args, .. } => args.iter().any(contains_var),
        Ty::Result { ok, error } => contains_var(ok) || contains_var(error),
        Ty::Option { element } => contains_var(element),
        Ty::Record(fields) => fields.iter().any(|(_, field_ty)| contains_var(field_ty)),
        Ty::Tuple(elems) => elems.iter().any(contains_var),
        Ty::Array(elem, _) | Ty::Slice(elem) | Ty::Linear(elem) | Ty::Atomic(elem) => {
            contains_var(elem)
        }
        Ty::Borrow { target, .. } => contains_var(target),
        Ty::Fn { params, ret } => params.iter().any(contains_var) || contains_var(ret),
    }
}

pub(crate) fn result_ty(ok: Ty, error: Ty) -> Ty {
    Ty::Result {
        ok: Box::new(ok),
        error: Box::new(error),
    }
}

pub(crate) fn option_ty(element: Ty) -> Ty {
    Ty::Option {
        element: Box::new(element),
    }
}

pub(crate) fn capability_ty(capability: &str) -> Ty {
    Ty::Enum {
        name: format!("capability {}", capability),
        args: Vec::new(),
    }
}

pub(crate) fn capability_name_of(ty: &Ty) -> Option<String> {
    match ty {
        Ty::Enum { name, args } if args.is_empty() && name.starts_with("capability ") => {
            Some(name["capability ".len()..].to_string())
        }
        _ => None,
    }
}
