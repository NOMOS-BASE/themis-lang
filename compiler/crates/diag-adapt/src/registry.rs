// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::Path;

use themis_tir::{parse_json_strict, Value};

/// Code to registry Title pairs from THEMIS-DIAG-REG-001 section 2.
pub const TITLES: &[(&str, &str)] = &[
    (
        "SYN-ATOMIC-TIER-INVALID",
        "Atomic ordering is not seq or relaxed",
    ),
    (
        "SYN-DISALLOWED-TOKEN",
        "Token is not allowed by the punctuation allowlist or its position",
    ),
    (
        "SYN-DUPLICATE-FIELD",
        "Record declaration or literal repeats a field name",
    ),
    (
        "SYN-EXCLUDED-CONSTRUCT",
        "Reserved excluded-V1 word appears in source",
    ),
    ("SYN-EXPECTED-EXPR", "Expected an expression"),
    ("SYN-EXPECTED-IDENT", "Expected an identifier"),
    ("SYN-EXPECTED-KEYWORD", "Expected a required keyword"),
    (
        "SYN-EXPECTED-TOKEN",
        "Expected a token from the allowed set",
    ),
    ("SYN-EXPECTED-TYPE", "Expected a type"),
    ("SYN-INVALID-ESCAPE", "String escape sequence is malformed"),
    (
        "SYN-MISSING-EFFECTS",
        "Function signature omits the effects clause",
    ),
    (
        "SYN-MISSING-TYPE-ANNOTATION",
        "Missing type annotation at a signature boundary",
    ),
    (
        "SYN-NESTING-DEPTH",
        "Nesting exceeds the parser depth limit",
    ),
    (
        "SYN-NON-ASCII-CHARACTER",
        "Non-ASCII byte appears in source text",
    ),
    (
        "SYN-RESERVED-KEYWORD",
        "Keyword used where an identifier is required",
    ),
    (
        "SYN-UNEXPECTED-EOF",
        "Input ends inside an unfinished construct",
    ),
    (
        "SYN-UNEXPECTED-TOKEN",
        "Token is not accepted in this context",
    ),
    ("SYN-UNTERMINATED-BLOCK", "Block is not closed with end"),
    (
        "SYN-UNTERMINATED-STRING",
        "String literal is not closed before end of line",
    ),
    (
        "TYP-ARITY-MISMATCH",
        "Type or call arity does not match the declaration",
    ),
    ("TYP-ARRAY-SIZE", "Array size is not a valid constant"),
    (
        "TYP-CONFLICTING-INFERENCE",
        "Local inference yields conflicting types",
    ),
    (
        "TYP-DUPLICATE-DECL",
        "Declaration name is already declared in scope",
    ),
    (
        "TYP-EXPORT-INVALID",
        "Export entry does not match a declaration or version",
    ),
    (
        "TYP-IMMUTABLE-ASSIGN",
        "Assignment targets an immutable binding",
    ),
    (
        "TYP-IMPL-SIGNATURE-MISMATCH",
        "Impl signature does not match the trait declaration",
    ),
    (
        "TYP-MISMATCH",
        "Value type does not match the expected type",
    ),
    (
        "TYP-MISSING-FIELD",
        "Record or variant value misses a required field",
    ),
    (
        "TYP-NON-EXHAUSTIVE-MATCH",
        "Match patterns do not cover all values",
    ),
    ("TYP-NOT-CALLABLE", "Callee is not a function type"),
    (
        "TYP-NOT-CONSTANT",
        "Expression is not a compile-time constant",
    ),
    (
        "TYP-OPERATOR-MISMATCH",
        "Operand types are not valid for the operator",
    ),
    (
        "TYP-PATTERN-MISMATCH",
        "Pattern does not match the scrutinee type",
    ),
    (
        "TYP-RETURN-MISMATCH",
        "Returned value does not match the declared return type",
    ),
    (
        "TYP-TRAIT-BOUND-NOT-SATISFIED",
        "Type does not satisfy the required trait bound",
    ),
    (
        "TYP-UNKNOWN-FIELD",
        "Field name does not exist on the record type",
    ),
    ("TYP-UNKNOWN-NAME", "Name is not bound in scope"),
    ("TYP-UNKNOWN-TYPE", "Type name is not declared"),
    (
        "TYP-UNRESOLVED-INFERENCE",
        "Local inference cannot determine the type",
    ),
    (
        "COH-GEN-OVERLAP",
        "Reload would overlap or orphan a live impl",
    ),
    (
        "COH-ORPHAN",
        "Impl is neither for a local trait nor a local type",
    ),
    (
        "COH-OVERLAP",
        "Two impls overlap for the same type and trait pair",
    ),
    (
        "BUDGET-CYCLE",
        "Type or const evaluation cycle exceeds the budget",
    ),
    (
        "BUDGET-DEPTH-LIMIT",
        "Type expansion depth exceeds the depth budget",
    ),
    (
        "BUDGET-FUEL-LIMIT",
        "Const evaluation exceeds the fuel budget",
    ),
    (
        "BUDGET-OVERRIDE-UNBOUNDED",
        "Budget override is not a finite declared value",
    ),
    (
        "BUDGET-TYPE-LENGTH-LIMIT",
        "Type length exceeds the type-length budget",
    ),
    (
        "MONO-CYCLE",
        "Generic instantiation cycle does not terminate",
    ),
    (
        "MONO-DEPTH-LIMIT",
        "Instantiation depth exceeds the per-item cap",
    ),
    (
        "MONO-OVERRIDE-UNBOUNDED",
        "Monomorphization cap override is not finite",
    ),
    (
        "MONO-SIZE-LIMIT",
        "Generated code size or build time exceeds the cap",
    ),
    (
        "MONO-SPEC-LIMIT",
        "Specializations per generic item exceed the cap",
    ),
    ("TIR-18", "Document is not in canonical JSON (JCS) form"),
    ("TIR-19", "Block must have exactly one terminator"),
    ("TIR-20", "Coverage marker pair is missing or invalid"),
    (
        "TIR-21",
        "Document does not satisfy the closed-world schema",
    ),
    (
        "TIR-22",
        "Reference, type or control-flow rule is not satisfied",
    ),
    ("TIR-23", "Hash digest record is invalid"),
    (
        "TIR-CBOR-01",
        "Deterministic CBOR encoding or decoding defect",
    ),
    (
        "TIR-HASH-01",
        "Computed digest does not match the expected digest record",
    ),
];

pub fn embedded_title(code: &str) -> Option<&'static str> {
    TITLES
        .iter()
        .find(|(candidate, _)| *candidate == code)
        .map(|(_, title)| *title)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub category: String,
    pub severity: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registry {
    pub codes: BTreeMap<String, Entry>,
}

impl Registry {
    pub fn from_json(bytes: &[u8]) -> Result<Registry, String> {
        let value = parse_json_strict(bytes).map_err(|error| error.0)?;
        let object = value
            .as_object()
            .ok_or_else(|| "registry must be a JSON object".to_string())?;
        let codes_value = object
            .get("codes")
            .ok_or_else(|| "registry is missing codes array".to_string())?;
        let codes_array = codes_value
            .as_array()
            .ok_or_else(|| "registry.codes must be an array".to_string())?;
        let mut codes = BTreeMap::new();
        for (index, item) in codes_array.iter().enumerate() {
            let entry = item
                .as_object()
                .ok_or_else(|| format!("registry.codes[{}] must be an object", index))?;
            let code = entry
                .get("code")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("registry.codes[{}].code must be a string", index))?
                .to_string();
            let category = entry
                .get("category")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("registry.codes[{}].category must be a string", index))?
                .to_string();
            let severity = entry
                .get("severity")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("registry.codes[{}].severity must be a string", index))?
                .to_string();
            let title = embedded_title(&code)
                .map(str::to_string)
                .unwrap_or_else(|| code.clone());
            codes.insert(
                code,
                Entry {
                    category,
                    severity,
                    title,
                },
            );
        }
        Ok(Registry { codes })
    }

    pub fn from_file(path: &Path) -> Result<Registry, String> {
        let bytes = std::fs::read(path)
            .map_err(|error| format!("cannot read registry {}: {}", path.display(), error))?;
        Registry::from_json(&bytes)
    }

    pub fn entry(&self, code: &str) -> Option<&Entry> {
        self.codes.get(code)
    }

    pub fn title<'a>(&'a self, code: &'a str) -> &'a str {
        match self.codes.get(code) {
            Some(entry) => entry.title.as_str(),
            None => code,
        }
    }
}
