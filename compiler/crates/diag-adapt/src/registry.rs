// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::Path;

use themis_tir::{parse_json_strict, Value};

/// Code to registry Title pairs from THEMIS-DIAG-REG-001 section 2.
pub const TITLES: &[(&str, &str)] = &[
    (
        "BRW-ALIASING-VIOLATION",
        "Access violates the declared Tree Borrows aliasing rules",
    ),
    (
        "BRW-DANGLING-REFERENCE",
        "Reference outlives the region of the borrowed value",
    ),
    (
        "BRW-LIFETIME-MISMATCH",
        "Borrow lifetime exceeds the declared lifetime relation",
    ),
    (
        "BRW-MUTABLE-ALIAS",
        "Mutable borrow overlaps another live reference",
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
        "CAP-ABSENT",
        "Required capability is not present on the call path",
    ),
    (
        "CAP-ANALYSIS-PARTIAL",
        "Capability analysis coverage is partial and reported as unknown, not absent",
    ),
    (
        "CAP-DERIVED-NON-ATTENUABLE",
        "Derived capability of a non-attenuable root grant",
    ),
    (
        "CAP-RIGHTS-WIDEN",
        "Attenuation requests a right the parent capability does not hold",
    ),
    (
        "CAP-SCOPE-ESCAPE",
        "Capability escapes the lexical scope that granted it",
    ),
    (
        "CAP-UNTRACEABLE-PARENT",
        "Capability derivation record does not trace to an origin grant",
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
        "EFX-ANALYSIS-PARTIAL",
        "Effect analysis coverage is partial and reported as unknown, not absent",
    ),
    (
        "EFX-CANCEL-WITHOUT-TOKEN",
        "Cancel effect is declared or used without a cancel token",
    ),
    (
        "EFX-OUTSIDE-SET",
        "Callee or operation effect is outside the caller's declared effect set",
    ),
    (
        "ERR-CONVERSION-AMBIGUOUS",
        "Conversion relations for the error pair are overlapping or ambiguous",
    ),
    (
        "ERR-CONVERSION-BLANKET",
        "Blanket conversion impl or implicit conversion is not allowed",
    ),
    (
        "ERR-CONVERSION-CHAIN",
        "Implicit transitive conversion chain is not allowed",
    ),
    (
        "ERR-CONVERSION-MISSING",
        "No declared conversion relation for the error type pair",
    ),
    (
        "ERR-CONVERSION-NOT-FAILURE-PATH",
        "Conversion is applied outside the failure path",
    ),
    (
        "ERR-PANIC-BOUNDARY-MIX",
        "Abort and unwind termination are mixed across a boundary",
    ),
    (
        "ERR-PANIC-IMPLICIT-UNWIND",
        "Unwind is not an explicit declared boundary opt-in",
    ),
    (
        "ERR-PANIC-LIVE-CAPABILITY",
        "Panic site is reachable while a capability is live",
    ),
    (
        "ERR-PANIC-LIVE-LINEAR",
        "Panic site is reachable while a linear value is live",
    ),
    (
        "ERR-PROPAGATE-OPERAND",
        "Propagation operand type is not Result or Option",
    ),
    (
        "ERR-PROPAGATE-RETURN-MISMATCH",
        "Enclosing declared return type does not match the propagated operand",
    ),
    (
        "ERR-RUNTIME-CHECK-UNATTRIBUTED",
        "Runtime check lacks a failure result or termination behavior",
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
    (
        "OWN-LINEAR-DUPLICATE",
        "Linear value is used more than once",
    ),
    (
        "OWN-LINEAR-LEAK",
        "Linear value is still live at normal return or branch merge",
    ),
    (
        "OWN-MOVE-OF-BORROWED",
        "Value is moved while a borrow of it is live",
    ),
    (
        "OWN-UNINITIALIZED-USE",
        "Value is used before it is initialized",
    ),
    ("OWN-USE-AFTER-MOVE", "Value is used after it was moved"),
    (
        "RGN-ALLOCATOR-MISMATCH",
        "Allocated value is used with an allocator outside its region",
    ),
    ("RGN-ESCAPE", "Value or reference escapes its region"),
    (
        "RGN-GENERATION-EXPIRED",
        "Region handle generation is released or not reachable",
    ),
    (
        "RGN-RELEASE-LIVE-VALUE",
        "Region is released while a borrowed handle is live",
    ),
    (
        "SCP-CANCEL-MISUSE",
        "Cancellation token is used outside the scope that owns it",
    ),
    (
        "SCP-DATA-RACE",
        "Conflicting non-atomic accesses are not ordered by a synchronization edge",
    ),
    (
        "SCP-JOIN-ESCAPE",
        "Child task handle or child value escapes its scope",
    ),
    (
        "SCP-TASK-ESCAPE",
        "Child task outlives or runs outside its owning scope",
    ),
    (
        "SYN-AMBIGUOUS-LIFETIME",
        "Output reference lifetime is ambiguous under elision",
    ),
    (
        "SYN-ATOMIC-TIER-INVALID",
        "Atomic ordering is not seq or relaxed",
    ),
    (
        "SYN-CANCEL-TOKEN-UNDECLARED",
        "Checkpoint names an undeclared cancel token",
    ),
    (
        "SYN-CHILD-HANDLE-ESCAPE",
        "Child task handle is used outside its scope",
    ),
    (
        "SYN-DISALLOWED-TOKEN",
        "Token is not allowed by the punctuation allowlist or its position",
    ),
    (
        "SYN-DUPLICATE-EFFECT",
        "Effects list repeats an effect name",
    ),
    (
        "SYN-DUPLICATE-FIELD",
        "Record declaration or literal repeats a field name",
    ),
    (
        "SYN-DUPLICATE-RIGHT",
        "Attenuation rights set repeats a right",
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
    (
        "SYN-INVALID-CAPABILITY-CLASS",
        "Capability class is not a member of the closed class set",
    ),
    (
        "SYN-INVALID-CAPABILITY-RIGHT",
        "Attenuation right is not a member of the closed rights set",
    ),
    ("SYN-INVALID-ESCAPE", "String escape sequence is malformed"),
    (
        "SYN-INVALID-PANIC-CLASS",
        "Panic class is not one of the three admitted classes",
    ),
    (
        "SYN-LIFETIME-UNDECLARED",
        "Lifetime/region name is not a declared lifetime parameter",
    ),
    (
        "SYN-LOW-LEVEL-MISPLACED",
        "low_level marker appears outside module top level",
    ),
    (
        "SYN-MISSING-ALLOCATOR",
        "Allocating operation omits the explicit allocator argument",
    ),
    (
        "SYN-MISSING-AUDIT-MARKER",
        "Non-attenuable root grant omits the audit marker",
    ),
    (
        "SYN-MISSING-EFFECTS",
        "Function signature omits the effects clause",
    ),
    (
        "SYN-MISSING-LIFETIME-PARAM",
        "Reference signature omits a lifetime parameter and no elision case applies",
    ),
    (
        "SYN-MISSING-SCOPE-JOIN",
        "Scope block has no join marker before end",
    ),
    (
        "SYN-MISSING-SCOPE-POLICY",
        "Scope header omits the failure policy",
    ),
    (
        "SYN-MISSING-SCOPE-TIMEOUT",
        "Scope header omits the timeout clause",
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
        "SYN-PROPAGATE-MISPLACED",
        "propagate appears without a preceding operand",
    ),
    (
        "SYN-REGION-HANDLE-OUT-OF-SCOPE",
        "Region or arena handle is used outside its block",
    ),
    (
        "SYN-RESERVED-KEYWORD",
        "Keyword used where an identifier is required",
    ),
    (
        "SYN-SCOPE-TIMEOUT-INVALID",
        "Scope timeout unit or duration is invalid",
    ),
    (
        "SYN-TASK-OUTSIDE-SCOPE",
        "Task block appears outside any scope block",
    ),
    (
        "SYN-UNEXPECTED-EOF",
        "Input ends inside an unfinished construct",
    ),
    (
        "SYN-UNEXPECTED-TOKEN",
        "Token is not accepted in this context",
    ),
    (
        "SYN-UNKNOWN-EFFECT",
        "Effect name is not a member of the closed effect keyword set",
    ),
    ("SYN-UNTERMINATED-BLOCK", "Block is not closed with end"),
    (
        "SYN-UNTERMINATED-STRING",
        "String literal is not closed before end of line",
    ),
    (
        "SYN-UNWIND-MISPLACED",
        "unwind appears outside a module termination clause",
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
        "TIR-CHANGE-CLASS-01",
        "Two TIR documents of the same module_id differ in a layout, export or signature change class",
    ),
    (
        "TIR-HASH-01",
        "Computed digest does not match the expected digest record",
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
    pub schema_version: String,
    pub codes: BTreeMap<String, Entry>,
}

impl Registry {
    pub fn from_json(bytes: &[u8]) -> Result<Registry, String> {
        let value = parse_json_strict(bytes).map_err(|error| error.0)?;
        let object = value
            .as_object()
            .ok_or_else(|| "registry must be a JSON object".to_string())?;
        let schema_version = object
            .get("schema_version")
            .and_then(Value::as_str)
            .ok_or_else(|| "registry is missing schema_version".to_string())?
            .to_string();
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
        Ok(Registry {
            schema_version,
            codes,
        })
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
