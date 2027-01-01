// SPDX-License-Identifier: Apache-2.0

use crate::ty::Ty;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnifyError {
    ConflictVar(u32),
    Mismatch,
}

#[derive(Debug, Default)]
pub(crate) struct Infer {
    bindings: Vec<Option<Ty>>,
}

impl Infer {
    pub(crate) fn new() -> Self {
        Infer {
            bindings: Vec::new(),
        }
    }

    pub(crate) fn fresh(&mut self) -> Ty {
        let id = self.bindings.len() as u32;
        self.bindings.push(None);
        Ty::Var(id)
    }

    pub(crate) fn resolve(&self, ty: &Ty) -> Ty {
        match ty {
            Ty::Var(x) => match &self.bindings[*x as usize] {
                Some(bound) => self.resolve(bound),
                None => ty.clone(),
            },
            Ty::Prim(_) | Ty::Param(_) | Ty::Error => ty.clone(),
            Ty::Enum { name, args } => Ty::Enum {
                name: name.clone(),
                args: args.iter().map(|arg| self.resolve(arg)).collect(),
            },
            Ty::Result { ok, error } => Ty::Result {
                ok: Box::new(self.resolve(ok)),
                error: Box::new(self.resolve(error)),
            },
            Ty::Option { element } => Ty::Option {
                element: Box::new(self.resolve(element)),
            },
            Ty::Record(fields) => Ty::Record(
                fields
                    .iter()
                    .map(|(name, field_ty)| (name.clone(), self.resolve(field_ty)))
                    .collect(),
            ),
            Ty::Tuple(elems) => Ty::Tuple(elems.iter().map(|elem| self.resolve(elem)).collect()),
            Ty::Array(elem, size) => Ty::Array(Box::new(self.resolve(elem)), *size),
            Ty::Slice(elem) => Ty::Slice(Box::new(self.resolve(elem))),
            Ty::Linear(elem) => Ty::Linear(Box::new(self.resolve(elem))),
            Ty::Atomic(elem) => Ty::Atomic(Box::new(self.resolve(elem))),
            Ty::Borrow {
                region,
                mutable,
                target,
            } => Ty::Borrow {
                region: region.clone(),
                mutable: *mutable,
                target: Box::new(self.resolve(target)),
            },
            Ty::Fn { params, ret } => Ty::Fn {
                params: params.iter().map(|param| self.resolve(param)).collect(),
                ret: Box::new(self.resolve(ret)),
            },
        }
    }

    fn occurs(&self, var: u32, ty: &Ty) -> bool {
        let resolved = self.resolve(ty);
        occurs_in(&resolved, var)
    }

    pub(crate) fn unify(&mut self, a: &Ty, b: &Ty) -> Result<(), UnifyError> {
        let a = self.resolve(a);
        let b = self.resolve(b);
        if matches!(a, Ty::Error) || matches!(b, Ty::Error) {
            return Ok(());
        }
        match (&a, &b) {
            (Ty::Var(x), Ty::Var(y)) => {
                if x == y {
                    Ok(())
                } else {
                    self.bindings[*x as usize] = Some(Ty::Var(*y));
                    Ok(())
                }
            }
            (Ty::Var(x), other) | (other, Ty::Var(x)) => {
                if let Some(bound) = self.bindings[*x as usize].clone() {
                    match self.unify(&bound, other) {
                        Ok(()) => Ok(()),
                        Err(_) => Err(UnifyError::ConflictVar(*x)),
                    }
                } else if self.occurs(*x, other) {
                    Err(UnifyError::ConflictVar(*x))
                } else {
                    self.bindings[*x as usize] = Some(other.clone());
                    Ok(())
                }
            }
            (Ty::Prim(x), Ty::Prim(y)) => {
                if x == y {
                    Ok(())
                } else {
                    Err(UnifyError::Mismatch)
                }
            }
            (Ty::Enum { name: an, args: aa }, Ty::Enum { name: bn, args: ba }) => {
                if an != bn || aa.len() != ba.len() {
                    return Err(UnifyError::Mismatch);
                }
                for (x, y) in aa.iter().zip(ba.iter()) {
                    self.unify(x, y)?;
                }
                Ok(())
            }
            (Ty::Record(af), Ty::Record(bf)) => {
                if af.len() != bf.len() {
                    return Err(UnifyError::Mismatch);
                }
                for (name, ty) in af {
                    let Some((_, other_ty)) = bf.iter().find(|(bn, _)| bn == name) else {
                        return Err(UnifyError::Mismatch);
                    };
                    self.unify(ty, other_ty)?;
                }
                Ok(())
            }
            (Ty::Tuple(ae), Ty::Tuple(be)) => {
                if ae.len() != be.len() {
                    return Err(UnifyError::Mismatch);
                }
                for (x, y) in ae.iter().zip(be.iter()) {
                    self.unify(x, y)?;
                }
                Ok(())
            }
            (Ty::Array(ae, asz), Ty::Array(be, bsz)) => {
                // Size 0 is the sentinel for a symbolic/dependent array size;
                // `refinement.rs` enforces the symbolic length relation.
                if *asz != 0 && *bsz != 0 && asz != bsz {
                    return Err(UnifyError::Mismatch);
                }
                self.unify(ae, be)
            }
            (Ty::Slice(x), Ty::Slice(y))
            | (Ty::Linear(x), Ty::Linear(y))
            | (Ty::Atomic(x), Ty::Atomic(y)) => self.unify(x, y),
            (
                Ty::Borrow {
                    region: ar,
                    mutable: am,
                    target: at,
                },
                Ty::Borrow {
                    region: br,
                    mutable: bm,
                    target: bt,
                },
            ) => {
                if ar != br || am != bm {
                    return Err(UnifyError::Mismatch);
                }
                self.unify(at, bt)
            }
            (
                Ty::Fn {
                    params: ap,
                    ret: ar,
                },
                Ty::Fn {
                    params: bp,
                    ret: br,
                },
            ) => {
                if ap.len() != bp.len() {
                    return Err(UnifyError::Mismatch);
                }
                for (x, y) in ap.iter().zip(bp.iter()) {
                    self.unify(x, y)?;
                }
                self.unify(ar, br)
            }
            (Ty::Param(x), Ty::Param(y)) => {
                if x == y {
                    Ok(())
                } else {
                    Err(UnifyError::Mismatch)
                }
            }
            (Ty::Result { ok: ao, error: ae }, Ty::Result { ok: bo, error: be }) => {
                self.unify(ao, bo)?;
                self.unify(ae, be)
            }
            (Ty::Option { element: ae }, Ty::Option { element: be }) => self.unify(ae, be),
            _ => Err(UnifyError::Mismatch),
        }
    }
}

fn occurs_in(ty: &Ty, var: u32) -> bool {
    match ty {
        Ty::Var(x) => *x == var,
        Ty::Prim(_) | Ty::Param(_) | Ty::Error => false,
        Ty::Enum { args, .. } => args.iter().any(|arg| occurs_in(arg, var)),
        Ty::Result { ok, error } => occurs_in(ok, var) || occurs_in(error, var),
        Ty::Option { element } => occurs_in(element, var),
        Ty::Record(fields) => fields.iter().any(|(_, field_ty)| occurs_in(field_ty, var)),
        Ty::Tuple(elems) => elems.iter().any(|elem| occurs_in(elem, var)),
        Ty::Array(elem, _) | Ty::Slice(elem) | Ty::Linear(elem) | Ty::Atomic(elem) => {
            occurs_in(elem, var)
        }
        Ty::Borrow { target, .. } => occurs_in(target, var),
        Ty::Fn { params, ret } => {
            params.iter().any(|param| occurs_in(param, var)) || occurs_in(ret, var)
        }
    }
}

pub(crate) fn types_equal(a: &Ty, b: &Ty) -> bool {
    match (a, b) {
        (Ty::Prim(x), Ty::Prim(y)) => x == y,
        (Ty::Enum { name: an, args: aa }, Ty::Enum { name: bn, args: ba }) => {
            an == bn
                && aa.len() == ba.len()
                && aa.iter().zip(ba.iter()).all(|(x, y)| types_equal(x, y))
        }
        (Ty::Record(af), Ty::Record(bf)) => {
            af.len() == bf.len()
                && af.iter().all(|(name, ty)| {
                    bf.iter()
                        .find(|(bn, _)| bn == name)
                        .map(|(_, other_ty)| types_equal(ty, other_ty))
                        .unwrap_or(false)
                })
        }
        (Ty::Tuple(ae), Ty::Tuple(be)) => {
            ae.len() == be.len() && ae.iter().zip(be.iter()).all(|(x, y)| types_equal(x, y))
        }
        (Ty::Array(ae, asz), Ty::Array(be, bsz)) => asz == bsz && types_equal(ae, be),
        (Ty::Slice(x), Ty::Slice(y))
        | (Ty::Linear(x), Ty::Linear(y))
        | (Ty::Atomic(x), Ty::Atomic(y)) => types_equal(x, y),
        (
            Ty::Borrow {
                region: ar,
                mutable: am,
                target: at,
            },
            Ty::Borrow {
                region: br,
                mutable: bm,
                target: bt,
            },
        ) => ar == br && am == bm && types_equal(at, bt),
        (
            Ty::Fn {
                params: ap,
                ret: ar,
            },
            Ty::Fn {
                params: bp,
                ret: br,
            },
        ) => {
            ap.len() == bp.len()
                && ap.iter().zip(bp.iter()).all(|(x, y)| types_equal(x, y))
                && types_equal(ar, br)
        }
        (Ty::Result { ok: ao, error: ae }, Ty::Result { ok: bo, error: be }) => {
            types_equal(ao, bo) && types_equal(ae, be)
        }
        (Ty::Option { element: ae }, Ty::Option { element: be }) => types_equal(ae, be),
        (Ty::Param(x), Ty::Param(y)) => x == y,
        (Ty::Var(x), Ty::Var(y)) => x == y,
        (Ty::Error, Ty::Error) => true,
        _ => false,
    }
}
