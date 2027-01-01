// SPDX-License-Identifier: Apache-2.0

//! Predeclared core functions of THEMIS-LANG-LDS-001 section 4.5.
//!
//! The seventeen names are predeclared functions of the core prelude written
//! with the existing call syntax (no grammar production, keyword or
//! punctuation token is added). They are byte-oriented Text/Bytes operations
//! and wrapping 64-bit Int bitwise operations; the four allocating functions
//! take the explicit allocator argument and must be called inside a lexical
//! region or arena block (checked by the region pass). The bytes conversion
//! names of the V1.1 closure (`bytes_from_text`, `text_from_bytes`) and the
//! one-byte constructor `byte_text` allocate a fresh value through the explicit
//! allocator in the enclosing region.

use crate::ty::{Prim, Ty};

#[derive(Debug, Clone)]
pub(crate) struct PredeclaredSig {
    pub name: &'static str,
    pub params: Vec<Ty>,
    pub ret: Ty,
    /// Index of the explicit allocator argument for the four allocating
    /// primitives (text_slice, text_concat, bytes_slice, bytes_concat).
    pub allocator_param: Option<usize>,
}

fn prim(p: Prim) -> Ty {
    Ty::Prim(p)
}

fn option(element: Ty) -> Ty {
    Ty::Option {
        element: Box::new(element),
    }
}

pub(crate) fn lookup(name: &str) -> Option<PredeclaredSig> {
    let int = || prim(Prim::Int);
    let text = || prim(Prim::Text);
    let bytes = || prim(Prim::Bytes);
    let allocator = || prim(Prim::Allocator);
    match name {
        "text_len" => Some(PredeclaredSig {
            name: "text_len",
            params: vec![text()],
            ret: int(),
            allocator_param: None,
        }),
        "text_byte_at" => Some(PredeclaredSig {
            name: "text_byte_at",
            params: vec![text(), int()],
            ret: option(int()),
            allocator_param: None,
        }),
        "text_slice" => Some(PredeclaredSig {
            name: "text_slice",
            params: vec![text(), int(), int(), allocator()],
            ret: option(text()),
            allocator_param: Some(3),
        }),
        "text_concat" => Some(PredeclaredSig {
            name: "text_concat",
            params: vec![text(), text(), allocator()],
            ret: text(),
            allocator_param: Some(2),
        }),
        "bytes_len" => Some(PredeclaredSig {
            name: "bytes_len",
            params: vec![bytes()],
            ret: int(),
            allocator_param: None,
        }),
        "bytes_get" => Some(PredeclaredSig {
            name: "bytes_get",
            params: vec![bytes(), int()],
            ret: option(int()),
            allocator_param: None,
        }),
        "bytes_slice" => Some(PredeclaredSig {
            name: "bytes_slice",
            params: vec![bytes(), int(), int(), allocator()],
            ret: option(bytes()),
            allocator_param: Some(3),
        }),
        "bytes_concat" => Some(PredeclaredSig {
            name: "bytes_concat",
            params: vec![bytes(), bytes(), allocator()],
            ret: bytes(),
            allocator_param: Some(2),
        }),
        "bytes_from_text" => Some(PredeclaredSig {
            name: "bytes_from_text",
            params: vec![text(), allocator()],
            ret: bytes(),
            allocator_param: Some(1),
        }),
        "text_from_bytes" => Some(PredeclaredSig {
            name: "text_from_bytes",
            params: vec![bytes(), allocator()],
            ret: text(),
            allocator_param: Some(1),
        }),
        "byte_text" => Some(PredeclaredSig {
            name: "byte_text",
            params: vec![int(), allocator()],
            ret: option(text()),
            allocator_param: Some(1),
        }),
        "int_xor" => Some(PredeclaredSig {
            name: "int_xor",
            params: vec![int(), int()],
            ret: int(),
            allocator_param: None,
        }),
        "int_and" => Some(PredeclaredSig {
            name: "int_and",
            params: vec![int(), int()],
            ret: int(),
            allocator_param: None,
        }),
        "int_or" => Some(PredeclaredSig {
            name: "int_or",
            params: vec![int(), int()],
            ret: int(),
            allocator_param: None,
        }),
        "int_not" => Some(PredeclaredSig {
            name: "int_not",
            params: vec![int()],
            ret: int(),
            allocator_param: None,
        }),
        "int_shl" => Some(PredeclaredSig {
            name: "int_shl",
            params: vec![int(), int()],
            ret: int(),
            allocator_param: None,
        }),
        "int_shr" => Some(PredeclaredSig {
            name: "int_shr",
            params: vec![int(), int()],
            ret: int(),
            allocator_param: None,
        }),
        _ => None,
    }
}
