//! Load-time validator for the THEMIS-BYTECODE-001 part 2 payloads.
//!
//! Payload encoding decision: the container wire encoding in this crate is the
//! canonical JSON framing projection. Therefore the `module` and `code` section
//! payload bytes are themselves canonical JSON (JCS) bytes encoding the closed
//! payload records of spec §12.1 and §12.2. They are parsed with
//! `crate::json::parse`; parse and shape failures map to V1 `BV-PAYLOAD-FORM`.
//! The `debug` payload is never parsed and carries no validation authority.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::json::{parse as parse_json, Json};
use crate::{Container, ErrorCode, CODE_TAG, DEBUG_TAG, REQUIRED_TAG};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValidationCode {
    PayloadForm,
    IdentityMismatch,
    DuplicateDef,
    FunctionSet,
    UndeclaredValue,
    TypeMismatch,
    ArityMismatch,
    UnknownCallee,
    UnknownLabel,
    CfUnstructured,
    CfMissingTerminator,
    FactCoverage,
    GenMismatch,
}

impl ValidationCode {
    pub const ALL: [ValidationCode; 13] = [
        ValidationCode::PayloadForm,
        ValidationCode::IdentityMismatch,
        ValidationCode::DuplicateDef,
        ValidationCode::FunctionSet,
        ValidationCode::UndeclaredValue,
        ValidationCode::TypeMismatch,
        ValidationCode::ArityMismatch,
        ValidationCode::UnknownCallee,
        ValidationCode::UnknownLabel,
        ValidationCode::CfUnstructured,
        ValidationCode::CfMissingTerminator,
        ValidationCode::FactCoverage,
        ValidationCode::GenMismatch,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ValidationCode::PayloadForm => "BV-PAYLOAD-FORM",
            ValidationCode::IdentityMismatch => "BV-IDENTITY-MISMATCH",
            ValidationCode::DuplicateDef => "BV-DUPLICATE-DEF",
            ValidationCode::FunctionSet => "BV-FUNCTION-SET",
            ValidationCode::UndeclaredValue => "BV-UNDECLARED-VALUE",
            ValidationCode::TypeMismatch => "BV-TYPE-MISMATCH",
            ValidationCode::ArityMismatch => "BV-ARITY-MISMATCH",
            ValidationCode::UnknownCallee => "BV-UNKNOWN-CALLEE",
            ValidationCode::UnknownLabel => "BV-UNKNOWN-LABEL",
            ValidationCode::CfUnstructured => "BV-CF-UNSTRUCTURED",
            ValidationCode::CfMissingTerminator => "BV-CF-MISSING-TERMINATOR",
            ValidationCode::FactCoverage => "BV-FACT-COVERAGE",
            ValidationCode::GenMismatch => "BV-GEN-MISMATCH",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidationError {
    pub code: ValidationCode,
}

impl ValidationError {
    pub fn error_code(&self) -> ValidationCode {
        self.code
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code.as_str())
    }
}

impl std::error::Error for ValidationError {}

fn reject(code: ValidationCode) -> ValidationError {
    ValidationError { code }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Obligation {
    Ownership,
    Lifetime,
    Effect,
    Capability,
}

impl Obligation {
    pub const ALL: [Obligation; 4] = [
        Obligation::Ownership,
        Obligation::Lifetime,
        Obligation::Effect,
        Obligation::Capability,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Obligation::Ownership => "ownership",
            Obligation::Lifetime => "lifetime",
            Obligation::Effect => "effect",
            Obligation::Capability => "capability",
        }
    }
}

fn parse_obligation(text: &str) -> Option<Obligation> {
    match text {
        "ownership" => Some(Obligation::Ownership),
        "lifetime" => Some(Obligation::Lifetime),
        "effect" => Some(Obligation::Effect),
        "capability" => Some(Obligation::Capability),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fragment {
    In,
    Out,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Analysis {
    Complete,
    Partial,
    Undecided,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Coverage {
    Absent,
    Partial,
    Unsupported,
    Unknown,
}

impl Coverage {
    pub const ALL: [Coverage; 4] = [
        Coverage::Absent,
        Coverage::Partial,
        Coverage::Unsupported,
        Coverage::Unknown,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Coverage::Absent => "absent",
            Coverage::Partial => "partial",
            Coverage::Unsupported => "unsupported",
            Coverage::Unknown => "unknown",
        }
    }

    /// true ONLY for Absent; Partial/Unsupported/Unknown are never absent.
    pub fn is_absent(self) -> bool {
        matches!(self, Coverage::Absent)
    }

    /// true for Unknown|Unsupported (they block promotion per DR-ASR-D03).
    pub fn blocks_promotion(self) -> bool {
        matches!(self, Coverage::Unknown | Coverage::Unsupported)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub obligation: Obligation,
    pub subject: String,
    pub fragment: Fragment,
    pub analysis: Analysis,
    pub coverage: Coverage,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeToken {
    I64,
    Bool,
    Unit,
    /// DB-1.0 (bytecode 0.0.2): the byte-oriented `text` type.
    Text,
    /// DB-1.0 (bytecode 0.0.2): the `bytes` type.
    Bytes,
    /// DB-1.0 (bytecode 0.0.2): a first-class function value.
    Fn,
}

impl TypeToken {
    pub fn as_str(self) -> &'static str {
        match self {
            TypeToken::I64 => "i64",
            TypeToken::Bool => "bool",
            TypeToken::Unit => "unit",
            TypeToken::Text => "text",
            TypeToken::Bytes => "bytes",
            TypeToken::Fn => "fn",
        }
    }
}

fn parse_type_token(value: &Json) -> Option<TypeToken> {
    match value.as_str()? {
        "i64" => Some(TypeToken::I64),
        "bool" => Some(TypeToken::Bool),
        "unit" => Some(TypeToken::Unit),
        "text" => Some(TypeToken::Text),
        "bytes" => Some(TypeToken::Bytes),
        "fn" => Some(TypeToken::Fn),
        _ => None,
    }
}

/// Lowercase even-length hexadecimal, the TIR `bytes` constant literal form.
fn is_lowercase_hex(text: &str) -> bool {
    text.len() % 2 == 0
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionSig {
    pub function_id: String,
    pub params: Vec<(String, TypeToken)>,
    pub result: TypeToken,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedModule {
    module_id: String,
    generation_id: String,
    functions: Vec<FunctionSig>,
    facts: Vec<Fact>,
}

impl ValidatedModule {
    pub fn module_id(&self) -> &str {
        &self.module_id
    }

    pub fn generation_id(&self) -> &str {
        &self.generation_id
    }

    pub fn function_ids(&self) -> Vec<&str> {
        self.functions
            .iter()
            .map(|function| function.function_id.as_str())
            .collect()
    }

    pub fn functions(&self) -> &[FunctionSig] {
        &self.functions
    }

    pub fn facts(&self) -> &[Fact] {
        &self.facts
    }

    pub fn coverage(&self, function_id: &str, obligation: Obligation) -> Option<Coverage> {
        self.facts
            .iter()
            .find(|fact| fact.subject == function_id && fact.obligation == obligation)
            .map(|fact| fact.coverage)
    }

    pub fn check_generation(&self, expected_generation_id: &str) -> Result<(), ValidationError> {
        check_generation(&self.generation_id, expected_generation_id)
    }
}

pub fn check_generation(
    loaded_generation_id: &str,
    expected_generation_id: &str,
) -> Result<(), ValidationError> {
    if loaded_generation_id == expected_generation_id {
        Ok(())
    } else {
        Err(reject(ValidationCode::GenMismatch))
    }
}

pub fn check_load_generation(
    current: Option<&str>,
    old: Option<&str>,
    old_reachable: bool,
    incoming: &str,
) -> Result<(), ErrorCode> {
    if let Some(old_id) = old {
        if old_reachable && incoming != old_id && current != Some(incoming) {
            return Err(ErrorCode::GenThirdLoad);
        }
    }
    Ok(())
}

fn non_empty(value: &str) -> bool {
    !value.trim().is_empty()
}

fn exact_keys(map: &BTreeMap<String, Json>, keys: &[&str]) -> bool {
    map.len() == keys.len() && keys.iter().all(|key| map.contains_key(*key))
}

fn non_empty_str(value: &Json) -> Option<String> {
    let text = value.as_str()?;
    if non_empty(text) {
        Some(text.to_string())
    } else {
        None
    }
}

fn parse_i64(value: &Json) -> Option<i64> {
    match value {
        Json::Num(raw) => {
            let digits = raw.strip_prefix('-').unwrap_or(raw);
            if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            raw.parse::<i64>().ok()
        }
        _ => None,
    }
}

fn literal_matches(ty: TypeToken, value: &Json) -> bool {
    match ty {
        TypeToken::I64 => parse_i64(value).is_some(),
        TypeToken::Bool => matches!(value, Json::Bool(_)),
        TypeToken::Unit => matches!(value, Json::Str(text) if text == "unit"),
        TypeToken::Text => matches!(value, Json::Str(_)),
        TypeToken::Bytes => matches!(value, Json::Str(text) if is_lowercase_hex(text)),
        TypeToken::Fn => false,
    }
}

struct ExportEntry {
    symbol: String,
    function_id: String,
}

struct FuncDecl {
    function_id: String,
    params: Vec<(String, TypeToken)>,
    result: TypeToken,
}

struct RawFact {
    obligation: String,
    subject: String,
    fragment: String,
    analysis: String,
    coverage: String,
    detail: Option<String>,
}

struct ModulePayload {
    module_id: String,
    generation_id: String,
    exports: Vec<ExportEntry>,
    functions: Vec<FuncDecl>,
    facts: Vec<RawFact>,
}

struct CodeFunction {
    function_id: String,
    body: Body,
}

struct CodePayload {
    functions: Vec<CodeFunction>,
}

struct Body {
    items: Vec<Item>,
    term: Option<Term>,
}

enum Item {
    Const {
        id: String,
        ty: TypeToken,
    },
    Let {
        id: String,
        value: String,
    },
    Binop {
        id: String,
        op: BinOp,
        lhs: String,
        rhs: String,
    },
    Call {
        id: String,
        callee: String,
        args: Vec<String>,
    },
    BytesFromText {
        id: String,
        text: String,
    },
    TextFromBytes {
        id: String,
        bytes: String,
    },
    BytesEq {
        id: String,
        #[allow(dead_code)]
        op: BytesCmp,
        lhs: String,
        rhs: String,
    },
    FnRef {
        id: String,
        symbol: String,
    },
    CallIndirect {
        id: String,
        callee: String,
        args: Vec<String>,
    },
    Block {
        label: String,
        body: Body,
    },
    Loop {
        label: String,
        body: Body,
    },
    If {
        label: String,
        cond: String,
        then_body: Body,
        else_body: Body,
    },
    InlineTerm,
}

#[derive(Clone, Copy)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Eq,
    Lt,
}

/// `bytes_eq` comparison selector of bytecode 0.0.2 (`eq` or `ne`).
#[derive(Clone, Copy)]
enum BytesCmp {
    Eq,
    Ne,
}

impl BinOp {
    fn parse(name: &str) -> Option<BinOp> {
        match name {
            "add" => Some(BinOp::Add),
            "sub" => Some(BinOp::Sub),
            "mul" => Some(BinOp::Mul),
            "eq" => Some(BinOp::Eq),
            "lt" => Some(BinOp::Lt),
            _ => None,
        }
    }

    fn result_type(self) -> TypeToken {
        match self {
            BinOp::Add | BinOp::Sub | BinOp::Mul => TypeToken::I64,
            BinOp::Eq | BinOp::Lt => TypeToken::Bool,
        }
    }
}

enum Term {
    Return {
        value: String,
    },
    CondBr {
        cond: String,
        if_label: String,
        else_label: String,
    },
}

fn required_string(map: &BTreeMap<String, Json>, key: &str) -> Result<String, ()> {
    map.get(key).and_then(non_empty_str).ok_or(())
}

fn parse_module_payload(value: &Json) -> Result<ModulePayload, ()> {
    let map = value.as_obj().ok_or(())?;
    if !exact_keys(
        map,
        &[
            "kind",
            "module_id",
            "generation_id",
            "exports",
            "functions",
            "facts",
        ],
    ) {
        return Err(());
    }
    if map.get("kind").and_then(Json::as_str) != Some("module") {
        return Err(());
    }
    let module_id = required_string(map, "module_id")?;
    let generation_id = required_string(map, "generation_id")?;

    let exports_json = map.get("exports").and_then(Json::as_arr).ok_or(())?;
    let mut exports = Vec::with_capacity(exports_json.len());
    for entry in exports_json {
        let entry = entry.as_obj().ok_or(())?;
        if !exact_keys(entry, &["symbol", "function_id"]) {
            return Err(());
        }
        exports.push(ExportEntry {
            symbol: required_string(entry, "symbol")?,
            function_id: required_string(entry, "function_id")?,
        });
    }

    let functions_json = map.get("functions").and_then(Json::as_arr).ok_or(())?;
    let mut functions = Vec::with_capacity(functions_json.len());
    for entry in functions_json {
        let entry = entry.as_obj().ok_or(())?;
        if !exact_keys(entry, &["function_id", "params", "result"]) {
            return Err(());
        }
        let function_id = required_string(entry, "function_id")?;
        let params_json = entry.get("params").and_then(Json::as_arr).ok_or(())?;
        let mut params = Vec::with_capacity(params_json.len());
        for param in params_json {
            let param = param.as_obj().ok_or(())?;
            if !exact_keys(param, &["id", "type"]) {
                return Err(());
            }
            let id = required_string(param, "id")?;
            let ty = param.get("type").and_then(parse_type_token).ok_or(())?;
            params.push((id, ty));
        }
        let result = entry.get("result").and_then(parse_type_token).ok_or(())?;
        functions.push(FuncDecl {
            function_id,
            params,
            result,
        });
    }

    let facts_json = map.get("facts").and_then(Json::as_arr).ok_or(())?;
    let mut facts = Vec::with_capacity(facts_json.len());
    for entry in facts_json {
        let entry = entry.as_obj().ok_or(())?;
        for key in ["obligation", "subject", "fragment", "analysis", "coverage"] {
            if !entry.contains_key(key) {
                return Err(());
            }
        }
        if entry.len() > 6
            || entry.keys().any(|key| {
                !matches!(
                    key.as_str(),
                    "obligation" | "subject" | "fragment" | "analysis" | "coverage" | "detail"
                )
            })
        {
            return Err(());
        }
        let obligation = entry.get("obligation").and_then(Json::as_str).ok_or(())?;
        let subject = required_string(entry, "subject")?;
        let fragment = entry.get("fragment").and_then(Json::as_str).ok_or(())?;
        let analysis = entry.get("analysis").and_then(Json::as_str).ok_or(())?;
        let coverage = entry.get("coverage").and_then(Json::as_str).ok_or(())?;
        let detail = match entry.get("detail") {
            None => None,
            Some(detail) => Some(detail.as_str().ok_or(())?.to_string()),
        };
        facts.push(RawFact {
            obligation: obligation.to_string(),
            subject,
            fragment: fragment.to_string(),
            analysis: analysis.to_string(),
            coverage: coverage.to_string(),
            detail,
        });
    }

    Ok(ModulePayload {
        module_id,
        generation_id,
        exports,
        functions,
        facts,
    })
}

fn parse_code_payload(value: &Json) -> Result<CodePayload, ()> {
    let map = value.as_obj().ok_or(())?;
    if !exact_keys(map, &["kind", "functions"]) {
        return Err(());
    }
    if map.get("kind").and_then(Json::as_str) != Some("code") {
        return Err(());
    }
    let functions_json = map.get("functions").and_then(Json::as_arr).ok_or(())?;
    let mut functions = Vec::with_capacity(functions_json.len());
    for entry in functions_json {
        let entry = entry.as_obj().ok_or(())?;
        if !exact_keys(entry, &["function_id", "body"]) {
            return Err(());
        }
        let function_id = required_string(entry, "function_id")?;
        let body = parse_body(entry.get("body").ok_or(())?)?;
        functions.push(CodeFunction { function_id, body });
    }
    Ok(CodePayload { functions })
}

fn parse_body(value: &Json) -> Result<Body, ()> {
    let map = value.as_obj().ok_or(())?;
    if !map.contains_key("items")
        || map
            .keys()
            .any(|key| !matches!(key.as_str(), "items" | "term"))
    {
        return Err(());
    }
    let items_json = map.get("items").and_then(Json::as_arr).ok_or(())?;
    let mut items = Vec::with_capacity(items_json.len());
    for item in items_json {
        items.push(parse_item(item)?);
    }
    let term = match map.get("term") {
        None => None,
        Some(term) => Some(parse_term(term)?),
    };
    Ok(Body { items, term })
}

fn parse_item(value: &Json) -> Result<Item, ()> {
    let map = value.as_obj().ok_or(())?;
    let op = map.get("op").and_then(Json::as_str).ok_or(())?;
    match op {
        "const" => {
            if !exact_keys(map, &["op", "id", "type", "literal"]) {
                return Err(());
            }
            let id = required_string(map, "id")?;
            let ty = map.get("type").and_then(parse_type_token).ok_or(())?;
            let literal = map.get("literal").ok_or(())?;
            if !literal_matches(ty, literal) {
                return Err(());
            }
            Ok(Item::Const { id, ty })
        }
        "let" => {
            if !exact_keys(map, &["op", "id", "value"]) {
                return Err(());
            }
            Ok(Item::Let {
                id: required_string(map, "id")?,
                value: required_string(map, "value")?,
            })
        }
        "binop" => {
            if !exact_keys(map, &["op", "id", "binop", "lhs", "rhs"]) {
                return Err(());
            }
            let binop = map
                .get("binop")
                .and_then(Json::as_str)
                .and_then(BinOp::parse)
                .ok_or(())?;
            Ok(Item::Binop {
                id: required_string(map, "id")?,
                op: binop,
                lhs: required_string(map, "lhs")?,
                rhs: required_string(map, "rhs")?,
            })
        }
        "call" => {
            if !exact_keys(map, &["op", "id", "callee", "args"]) {
                return Err(());
            }
            let id = required_string(map, "id")?;
            let callee = required_string(map, "callee")?;
            let args_json = map.get("args").and_then(Json::as_arr).ok_or(())?;
            let mut args = Vec::with_capacity(args_json.len());
            for arg in args_json {
                args.push(non_empty_str(arg).ok_or(())?);
            }
            Ok(Item::Call { id, callee, args })
        }
        "bytes_from_text" => {
            if !exact_keys(map, &["op", "id", "text"]) {
                return Err(());
            }
            Ok(Item::BytesFromText {
                id: required_string(map, "id")?,
                text: required_string(map, "text")?,
            })
        }
        "text_from_bytes" => {
            if !exact_keys(map, &["op", "id", "bytes"]) {
                return Err(());
            }
            Ok(Item::TextFromBytes {
                id: required_string(map, "id")?,
                bytes: required_string(map, "bytes")?,
            })
        }
        "bytes_eq" => {
            if !exact_keys(map, &["op", "id", "cmp", "lhs", "rhs"]) {
                return Err(());
            }
            let op = match map.get("cmp").and_then(Json::as_str) {
                Some("eq") => BytesCmp::Eq,
                Some("ne") => BytesCmp::Ne,
                _ => return Err(()),
            };
            Ok(Item::BytesEq {
                id: required_string(map, "id")?,
                op,
                lhs: required_string(map, "lhs")?,
                rhs: required_string(map, "rhs")?,
            })
        }
        "fn_ref" => {
            if !exact_keys(map, &["op", "id", "symbol"]) {
                return Err(());
            }
            Ok(Item::FnRef {
                id: required_string(map, "id")?,
                symbol: required_string(map, "symbol")?,
            })
        }
        "call_indirect" => {
            if !exact_keys(map, &["op", "id", "callee", "args"]) {
                return Err(());
            }
            let args_json = map.get("args").and_then(Json::as_arr).ok_or(())?;
            let mut args = Vec::with_capacity(args_json.len());
            for arg in args_json {
                args.push(non_empty_str(arg).ok_or(())?);
            }
            Ok(Item::CallIndirect {
                id: required_string(map, "id")?,
                callee: required_string(map, "callee")?,
                args,
            })
        }
        "block" | "loop" => {
            if !exact_keys(map, &["op", "label", "body"]) {
                return Err(());
            }
            let label = required_string(map, "label")?;
            let body = parse_body(map.get("body").ok_or(())?)?;
            if op == "block" {
                Ok(Item::Block { label, body })
            } else {
                Ok(Item::Loop { label, body })
            }
        }
        "if" => {
            if !exact_keys(map, &["op", "label", "cond", "then", "else"]) {
                return Err(());
            }
            Ok(Item::If {
                label: required_string(map, "label")?,
                cond: required_string(map, "cond")?,
                then_body: parse_body(map.get("then").ok_or(())?)?,
                else_body: parse_body(map.get("else").ok_or(())?)?,
            })
        }
        "return" => {
            if !exact_keys(map, &["op", "value"]) {
                return Err(());
            }
            required_string(map, "value")?;
            Ok(Item::InlineTerm)
        }
        "cond_br" => {
            if !exact_keys(map, &["op", "cond", "if", "else"]) {
                return Err(());
            }
            required_string(map, "cond")?;
            required_string(map, "if")?;
            required_string(map, "else")?;
            Ok(Item::InlineTerm)
        }
        _ => Err(()),
    }
}

fn parse_term(value: &Json) -> Result<Term, ()> {
    let map = value.as_obj().ok_or(())?;
    let op = map.get("op").and_then(Json::as_str).ok_or(())?;
    match op {
        "return" => {
            if !exact_keys(map, &["op", "value"]) {
                return Err(());
            }
            Ok(Term::Return {
                value: required_string(map, "value")?,
            })
        }
        "cond_br" => {
            if !exact_keys(map, &["op", "cond", "if", "else"]) {
                return Err(());
            }
            Ok(Term::CondBr {
                cond: required_string(map, "cond")?,
                if_label: required_string(map, "if")?,
                else_label: required_string(map, "else")?,
            })
        }
        _ => Err(()),
    }
}

fn scan_value_ids(body: &Body, seen: &mut BTreeSet<String>) -> bool {
    for item in &body.items {
        match item {
            Item::Const { id, .. }
            | Item::Let { id, .. }
            | Item::Binop { id, .. }
            | Item::Call { id, .. }
            | Item::BytesFromText { id, .. }
            | Item::TextFromBytes { id, .. }
            | Item::BytesEq { id, .. }
            | Item::FnRef { id, .. }
            | Item::CallIndirect { id, .. } => {
                if !seen.insert(id.clone()) {
                    return true;
                }
            }
            Item::Block { body, .. } | Item::Loop { body, .. } => {
                if scan_value_ids(body, seen) {
                    return true;
                }
            }
            Item::If {
                then_body,
                else_body,
                ..
            } => {
                if scan_value_ids(then_body, seen) || scan_value_ids(else_body, seen) {
                    return true;
                }
            }
            Item::InlineTerm => {}
        }
    }
    false
}

fn scan_labels(body: &Body, seen: &mut BTreeSet<String>) -> bool {
    for item in &body.items {
        match item {
            Item::Block { label, body } | Item::Loop { label, body } => {
                if !seen.insert(label.clone()) || scan_labels(body, seen) {
                    return true;
                }
            }
            Item::If {
                label,
                then_body,
                else_body,
                ..
            } => {
                if !seen.insert(label.clone())
                    || scan_labels(then_body, seen)
                    || scan_labels(else_body, seen)
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn visible(scopes: &[BTreeSet<String>], name: &str) -> bool {
    scopes.iter().rev().any(|scope| scope.contains(name))
}

fn declare_scope(scopes: &mut [BTreeSet<String>], name: &str) {
    if let Some(scope) = scopes.last_mut() {
        scope.insert(name.to_string());
    }
}

fn v5_body(body: &Body, scopes: &mut Vec<BTreeSet<String>>) -> Result<(), ValidationCode> {
    for item in &body.items {
        match item {
            Item::Const { id, .. } => declare_scope(scopes, id),
            Item::Let { id, value } => {
                if !visible(scopes, value) {
                    return Err(ValidationCode::UndeclaredValue);
                }
                declare_scope(scopes, id);
            }
            Item::Binop { id, lhs, rhs, .. } => {
                if !visible(scopes, lhs) || !visible(scopes, rhs) {
                    return Err(ValidationCode::UndeclaredValue);
                }
                declare_scope(scopes, id);
            }
            Item::Call { id, args, .. } | Item::CallIndirect { id, args, .. } => {
                for arg in args {
                    if !visible(scopes, arg) {
                        return Err(ValidationCode::UndeclaredValue);
                    }
                }
                declare_scope(scopes, id);
            }
            Item::BytesFromText { id, text } => {
                if !visible(scopes, text) {
                    return Err(ValidationCode::UndeclaredValue);
                }
                declare_scope(scopes, id);
            }
            Item::TextFromBytes { id, bytes } => {
                if !visible(scopes, bytes) {
                    return Err(ValidationCode::UndeclaredValue);
                }
                declare_scope(scopes, id);
            }
            Item::BytesEq { id, lhs, rhs, .. } => {
                if !visible(scopes, lhs) || !visible(scopes, rhs) {
                    return Err(ValidationCode::UndeclaredValue);
                }
                declare_scope(scopes, id);
            }
            Item::FnRef { id, .. } => {
                declare_scope(scopes, id);
            }
            Item::Block { body, .. } | Item::Loop { body, .. } => {
                scopes.push(BTreeSet::new());
                let outcome = v5_body(body, scopes);
                scopes.pop();
                outcome?;
            }
            Item::If {
                cond,
                then_body,
                else_body,
                ..
            } => {
                if !visible(scopes, cond) {
                    return Err(ValidationCode::UndeclaredValue);
                }
                scopes.push(BTreeSet::new());
                let then_outcome = v5_body(then_body, scopes);
                scopes.pop();
                then_outcome?;
                scopes.push(BTreeSet::new());
                let else_outcome = v5_body(else_body, scopes);
                scopes.pop();
                else_outcome?;
            }
            Item::InlineTerm => {}
        }
    }
    if let Some(term) = &body.term {
        match term {
            Term::Return { value } => {
                if !visible(scopes, value) {
                    return Err(ValidationCode::UndeclaredValue);
                }
            }
            Term::CondBr { cond, .. } => {
                if !visible(scopes, cond) {
                    return Err(ValidationCode::UndeclaredValue);
                }
            }
        }
    }
    Ok(())
}

fn lookup_type(scopes: &[BTreeMap<String, Option<TypeToken>>], name: &str) -> Option<TypeToken> {
    for scope in scopes.iter().rev() {
        if let Some(ty) = scope.get(name) {
            return *ty;
        }
    }
    None
}

fn declare_type(
    scopes: &mut [BTreeMap<String, Option<TypeToken>>],
    name: &str,
    ty: Option<TypeToken>,
) {
    if let Some(scope) = scopes.last_mut() {
        scope.insert(name.to_string(), ty);
    }
}

fn resolve_callee<'a>(
    callee: &str,
    exports: &BTreeMap<&'a str, &'a str>,
    decls: &BTreeMap<&'a str, &'a FuncDecl>,
) -> Option<&'a FuncDecl> {
    let function_id = exports.get(callee)?;
    decls.get(*function_id).copied()
}

fn v6_body(
    body: &Body,
    result: TypeToken,
    scopes: &mut Vec<BTreeMap<String, Option<TypeToken>>>,
    exports: &BTreeMap<&str, &str>,
    decls: &BTreeMap<&str, &FuncDecl>,
) -> Result<(), ValidationCode> {
    for item in &body.items {
        match item {
            Item::Const { id, ty } => declare_type(scopes, id, Some(*ty)),
            Item::Let { id, value } => {
                let ty = lookup_type(scopes, value);
                declare_type(scopes, id, ty);
            }
            Item::Binop { id, op, lhs, rhs } => {
                if let Some(ty) = lookup_type(scopes, lhs) {
                    if ty != TypeToken::I64 {
                        return Err(ValidationCode::TypeMismatch);
                    }
                }
                if let Some(ty) = lookup_type(scopes, rhs) {
                    if ty != TypeToken::I64 {
                        return Err(ValidationCode::TypeMismatch);
                    }
                }
                declare_type(scopes, id, Some(op.result_type()));
            }
            Item::Call { id, callee, args } => {
                if let Some(decl) = resolve_callee(callee, exports, decls) {
                    let limit = args.len().min(decl.params.len());
                    for index in 0..limit {
                        if let Some(ty) = lookup_type(scopes, &args[index]) {
                            if ty != decl.params[index].1 {
                                return Err(ValidationCode::TypeMismatch);
                            }
                        }
                    }
                    declare_type(scopes, id, Some(decl.result));
                } else {
                    declare_type(scopes, id, None);
                }
            }
            Item::BytesFromText { id, text } => {
                if let Some(ty) = lookup_type(scopes, text) {
                    if ty != TypeToken::Text {
                        return Err(ValidationCode::TypeMismatch);
                    }
                }
                declare_type(scopes, id, Some(TypeToken::Bytes));
            }
            Item::TextFromBytes { id, bytes } => {
                if let Some(ty) = lookup_type(scopes, bytes) {
                    if ty != TypeToken::Bytes {
                        return Err(ValidationCode::TypeMismatch);
                    }
                }
                declare_type(scopes, id, Some(TypeToken::Text));
            }
            Item::BytesEq { id, lhs, rhs, .. } => {
                for operand in [lhs, rhs] {
                    if let Some(ty) = lookup_type(scopes, operand) {
                        if ty != TypeToken::Bytes {
                            return Err(ValidationCode::TypeMismatch);
                        }
                    }
                }
                declare_type(scopes, id, Some(TypeToken::Bool));
            }
            Item::FnRef { id, .. } => {
                declare_type(scopes, id, Some(TypeToken::Fn));
            }
            Item::CallIndirect { id, callee, args } => {
                if let Some(ty) = lookup_type(scopes, callee) {
                    if ty != TypeToken::Fn {
                        return Err(ValidationCode::TypeMismatch);
                    }
                }
                for arg in args {
                    // The callee signature is not a static bytecode type token;
                    // argument types are checked at execution time.
                    let _ = lookup_type(scopes, arg);
                }
                // The result type of an indirect call is only known at run time
                // (it is the called function's declared result); flow checks
                // skip values of unknown type, like an unresolved direct call.
                declare_type(scopes, id, None);
            }
            Item::Block { body, .. } | Item::Loop { body, .. } => {
                scopes.push(BTreeMap::new());
                let outcome = v6_body(body, result, scopes, exports, decls);
                scopes.pop();
                outcome?;
            }
            Item::If {
                cond,
                then_body,
                else_body,
                ..
            } => {
                if let Some(ty) = lookup_type(scopes, cond) {
                    if ty != TypeToken::Bool {
                        return Err(ValidationCode::TypeMismatch);
                    }
                }
                scopes.push(BTreeMap::new());
                let then_outcome = v6_body(then_body, result, scopes, exports, decls);
                scopes.pop();
                then_outcome?;
                scopes.push(BTreeMap::new());
                let else_outcome = v6_body(else_body, result, scopes, exports, decls);
                scopes.pop();
                else_outcome?;
            }
            Item::InlineTerm => {}
        }
    }
    if let Some(term) = &body.term {
        match term {
            Term::Return { value } => {
                if let Some(ty) = lookup_type(scopes, value) {
                    if ty != result {
                        return Err(ValidationCode::TypeMismatch);
                    }
                }
            }
            Term::CondBr { cond, .. } => {
                if let Some(ty) = lookup_type(scopes, cond) {
                    if ty != TypeToken::Bool {
                        return Err(ValidationCode::TypeMismatch);
                    }
                }
            }
        }
    }
    Ok(())
}

fn v7_body(
    body: &Body,
    exports: &BTreeMap<&str, &str>,
    decls: &BTreeMap<&str, &FuncDecl>,
) -> Result<(), ValidationCode> {
    for item in &body.items {
        match item {
            Item::Call { callee, args, .. } => {
                if let Some(decl) = resolve_callee(callee, exports, decls) {
                    if args.len() != decl.params.len() {
                        return Err(ValidationCode::ArityMismatch);
                    }
                }
            }
            Item::CallIndirect { callee, .. } => {
                let _ = callee;
            }
            Item::Block { body, .. } | Item::Loop { body, .. } => {
                v7_body(body, exports, decls)?;
            }
            Item::If {
                then_body,
                else_body,
                ..
            } => {
                v7_body(then_body, exports, decls)?;
                v7_body(else_body, exports, decls)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn v8_body(
    body: &Body,
    exports: &BTreeMap<&str, &str>,
    decls: &BTreeMap<&str, &FuncDecl>,
) -> Result<(), ValidationCode> {
    for item in &body.items {
        match item {
            Item::Call { callee, .. } => {
                if !exports.contains_key(callee.as_str()) {
                    return Err(ValidationCode::UnknownCallee);
                }
            }
            Item::FnRef { symbol, .. } => {
                // A function reference names a module function id directly.
                if !decls.contains_key(symbol.as_str()) {
                    return Err(ValidationCode::UnknownCallee);
                }
            }
            Item::Block { body, .. } | Item::Loop { body, .. } => {
                v8_body(body, exports, decls)?;
            }
            Item::If {
                then_body,
                else_body,
                ..
            } => {
                v8_body(then_body, exports, decls)?;
                v8_body(else_body, exports, decls)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn collect_labels(body: &Body, labels: &mut BTreeSet<String>) {
    for item in &body.items {
        match item {
            Item::Block { label, body } | Item::Loop { label, body } => {
                labels.insert(label.clone());
                collect_labels(body, labels);
            }
            Item::If {
                label,
                then_body,
                else_body,
                ..
            } => {
                labels.insert(label.clone());
                collect_labels(then_body, labels);
                collect_labels(else_body, labels);
            }
            _ => {}
        }
    }
}

fn v9_body(body: &Body, labels: &BTreeSet<String>) -> Result<(), ValidationCode> {
    for item in &body.items {
        match item {
            Item::Block { body, .. } | Item::Loop { body, .. } => {
                v9_body(body, labels)?;
            }
            Item::If {
                then_body,
                else_body,
                ..
            } => {
                v9_body(then_body, labels)?;
                v9_body(else_body, labels)?;
            }
            _ => {}
        }
    }
    if let Some(Term::CondBr {
        if_label,
        else_label,
        ..
    }) = &body.term
    {
        if !labels.contains(if_label) || !labels.contains(else_label) {
            return Err(ValidationCode::UnknownLabel);
        }
    }
    Ok(())
}

fn v10_body(body: &Body, stack: &mut Vec<String>) -> Result<(), ValidationCode> {
    for item in &body.items {
        match item {
            Item::Block { label, body } | Item::Loop { label, body } => {
                stack.push(label.clone());
                let outcome = v10_body(body, stack);
                stack.pop();
                outcome?;
            }
            Item::If {
                label,
                then_body,
                else_body,
                ..
            } => {
                stack.push(label.clone());
                let then_outcome = v10_body(then_body, stack);
                let else_outcome = if then_outcome.is_ok() {
                    v10_body(else_body, stack)
                } else {
                    Ok(())
                };
                stack.pop();
                then_outcome?;
                else_outcome?;
            }
            _ => {}
        }
    }
    if let Some(Term::CondBr {
        if_label,
        else_label,
        ..
    }) = &body.term
    {
        if !stack.iter().any(|label| label == if_label)
            || !stack.iter().any(|label| label == else_label)
        {
            return Err(ValidationCode::CfUnstructured);
        }
    }
    Ok(())
}

fn has_inline_term(body: &Body) -> bool {
    for item in &body.items {
        match item {
            Item::InlineTerm => return true,
            Item::Block { body, .. } | Item::Loop { body, .. } => {
                if has_inline_term(body) {
                    return true;
                }
            }
            Item::If {
                then_body,
                else_body,
                ..
            } => {
                if has_inline_term(then_body) || has_inline_term(else_body) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn parse_fragment(text: &str) -> Option<Fragment> {
    match text {
        "in" => Some(Fragment::In),
        "out" => Some(Fragment::Out),
        _ => None,
    }
}

fn parse_analysis(text: &str) -> Option<Analysis> {
    match text {
        "complete" => Some(Analysis::Complete),
        "partial" => Some(Analysis::Partial),
        "undecided" => Some(Analysis::Undecided),
        _ => None,
    }
}

fn parse_coverage(text: &str) -> Option<Coverage> {
    match text {
        "absent" => Some(Coverage::Absent),
        "partial" => Some(Coverage::Partial),
        "unsupported" => Some(Coverage::Unsupported),
        "unknown" => Some(Coverage::Unknown),
        _ => None,
    }
}

fn validate_facts(
    module: &ModulePayload,
    function_ids: &BTreeSet<String>,
) -> Result<Vec<Fact>, ValidationError> {
    let mut facts = Vec::with_capacity(module.facts.len());
    for raw in &module.facts {
        let obligation = parse_obligation(&raw.obligation)
            .ok_or_else(|| reject(ValidationCode::FactCoverage))?;
        let fragment =
            parse_fragment(&raw.fragment).ok_or_else(|| reject(ValidationCode::FactCoverage))?;
        let analysis =
            parse_analysis(&raw.analysis).ok_or_else(|| reject(ValidationCode::FactCoverage))?;
        let coverage =
            parse_coverage(&raw.coverage).ok_or_else(|| reject(ValidationCode::FactCoverage))?;
        if !function_ids.contains(&raw.subject) {
            return Err(reject(ValidationCode::FactCoverage));
        }
        if fragment == Fragment::Out
            && !matches!(coverage, Coverage::Unsupported | Coverage::Unknown)
        {
            return Err(reject(ValidationCode::FactCoverage));
        }
        if analysis == Analysis::Partial
            && !matches!(coverage, Coverage::Partial | Coverage::Unknown)
        {
            return Err(reject(ValidationCode::FactCoverage));
        }
        if analysis == Analysis::Undecided && coverage != Coverage::Unknown {
            return Err(reject(ValidationCode::FactCoverage));
        }
        if coverage == Coverage::Absent
            && !(fragment == Fragment::In && analysis == Analysis::Complete)
        {
            return Err(reject(ValidationCode::FactCoverage));
        }
        facts.push(Fact {
            obligation,
            subject: raw.subject.clone(),
            fragment,
            analysis,
            coverage,
            detail: raw.detail.clone(),
        });
    }

    for function_id in function_ids {
        for obligation in Obligation::ALL {
            let count = facts
                .iter()
                .filter(|fact| fact.subject == *function_id && fact.obligation == obligation)
                .count();
            if count != 1 {
                return Err(reject(ValidationCode::FactCoverage));
            }
        }
    }

    Ok(facts)
}

pub fn validate(container: &Container) -> Result<ValidatedModule, ValidationError> {
    let mut module_section = None;
    let mut module_count = 0usize;
    let mut code_section = None;
    let mut code_count = 0usize;
    let mut debug_count = 0usize;
    for section in &container.sections {
        match section.tag {
            REQUIRED_TAG => {
                module_count += 1;
                module_section = Some(section);
            }
            CODE_TAG => {
                code_count += 1;
                code_section = Some(section);
            }
            DEBUG_TAG => debug_count += 1,
            _ => {}
        }
    }
    if module_count != 1 || code_count > 1 || debug_count > 1 {
        return Err(reject(ValidationCode::PayloadForm));
    }
    let module_section = module_section.ok_or_else(|| reject(ValidationCode::PayloadForm))?;
    let module_json =
        parse_json(&module_section.payload).map_err(|_| reject(ValidationCode::PayloadForm))?;
    let module =
        parse_module_payload(&module_json).map_err(|_| reject(ValidationCode::PayloadForm))?;

    let code = match code_section {
        None => None,
        Some(section) => {
            let code_json =
                parse_json(&section.payload).map_err(|_| reject(ValidationCode::PayloadForm))?;
            Some(parse_code_payload(&code_json).map_err(|_| reject(ValidationCode::PayloadForm))?)
        }
    };

    // V2 identity
    if module.module_id != container.header.module_id
        || module.generation_id != container.header.generation_id
    {
        return Err(reject(ValidationCode::IdentityMismatch));
    }

    // V3 duplicate definitions
    let mut fn_ids = BTreeSet::new();
    for function in &module.functions {
        if !fn_ids.insert(function.function_id.clone()) {
            return Err(reject(ValidationCode::DuplicateDef));
        }
    }
    let mut symbols = BTreeSet::new();
    for export in &module.exports {
        if !symbols.insert(export.symbol.clone()) {
            return Err(reject(ValidationCode::DuplicateDef));
        }
    }
    for function in &module.functions {
        let mut param_ids = BTreeSet::new();
        for (param_id, _) in &function.params {
            if !param_ids.insert(param_id.clone()) {
                return Err(reject(ValidationCode::DuplicateDef));
            }
        }
    }
    let decls: BTreeMap<&str, &FuncDecl> = module
        .functions
        .iter()
        .map(|function| (function.function_id.as_str(), function))
        .collect();
    if let Some(code) = &code {
        for code_function in &code.functions {
            let mut seen = BTreeSet::new();
            if let Some(decl) = decls.get(code_function.function_id.as_str()) {
                for (param_id, _) in &decl.params {
                    if !seen.insert(param_id.clone()) {
                        return Err(reject(ValidationCode::DuplicateDef));
                    }
                }
            }
            if scan_value_ids(&code_function.body, &mut seen) {
                return Err(reject(ValidationCode::DuplicateDef));
            }
        }
    }
    if let Some(code) = &code {
        for code_function in &code.functions {
            let mut labels = BTreeSet::new();
            if scan_labels(&code_function.body, &mut labels) {
                return Err(reject(ValidationCode::DuplicateDef));
            }
        }
    }
    let mut fact_keys = BTreeSet::new();
    for fact in &module.facts {
        if parse_obligation(&fact.obligation).is_some()
            && !fact_keys.insert((fact.subject.clone(), fact.obligation.clone()))
        {
            return Err(reject(ValidationCode::DuplicateDef));
        }
    }
    if let Some(code) = &code {
        let mut code_ids = BTreeSet::new();
        for code_function in &code.functions {
            if !code_ids.insert(code_function.function_id.clone()) {
                return Err(reject(ValidationCode::DuplicateDef));
            }
        }
    }

    // V4 function set
    for export in &module.exports {
        if !fn_ids.contains(&export.function_id) {
            return Err(reject(ValidationCode::FunctionSet));
        }
    }
    match &code {
        None => {
            if !module.functions.is_empty() {
                return Err(reject(ValidationCode::FunctionSet));
            }
        }
        Some(code) => {
            for code_function in &code.functions {
                if !fn_ids.contains(&code_function.function_id) {
                    return Err(reject(ValidationCode::FunctionSet));
                }
            }
            let body_ids: BTreeSet<&str> = code
                .functions
                .iter()
                .map(|code_function| code_function.function_id.as_str())
                .collect();
            for function in &module.functions {
                if !body_ids.contains(function.function_id.as_str()) {
                    return Err(reject(ValidationCode::FunctionSet));
                }
            }
        }
    }

    let bodies: BTreeMap<&str, &Body> = match &code {
        None => BTreeMap::new(),
        Some(code) => code
            .functions
            .iter()
            .map(|code_function| (code_function.function_id.as_str(), &code_function.body))
            .collect(),
    };
    let exports: BTreeMap<&str, &str> = module
        .exports
        .iter()
        .map(|export| (export.symbol.as_str(), export.function_id.as_str()))
        .collect();

    // V5 undeclared value
    for function in &module.functions {
        if let Some(body) = bodies.get(function.function_id.as_str()) {
            let mut root = BTreeSet::new();
            for (param_id, _) in &function.params {
                root.insert(param_id.clone());
            }
            let mut scopes = vec![root];
            v5_body(body, &mut scopes).map_err(reject)?;
        }
    }

    // V6 type mismatch
    for function in &module.functions {
        if let Some(body) = bodies.get(function.function_id.as_str()) {
            let mut root = BTreeMap::new();
            for (param_id, ty) in &function.params {
                root.insert(param_id.clone(), Some(*ty));
            }
            let mut scopes = vec![root];
            v6_body(body, function.result, &mut scopes, &exports, &decls).map_err(reject)?;
        }
    }

    // V7 arity mismatch
    for function in &module.functions {
        if let Some(body) = bodies.get(function.function_id.as_str()) {
            v7_body(body, &exports, &decls).map_err(reject)?;
        }
    }

    // V8 unknown callee
    for function in &module.functions {
        if let Some(body) = bodies.get(function.function_id.as_str()) {
            v8_body(body, &exports, &decls).map_err(reject)?;
        }
    }

    // V9 unknown label
    for function in &module.functions {
        if let Some(body) = bodies.get(function.function_id.as_str()) {
            let mut labels = BTreeSet::new();
            collect_labels(body, &mut labels);
            v9_body(body, &labels).map_err(reject)?;
        }
    }

    // V10 unstructured control flow
    for function in &module.functions {
        if let Some(body) = bodies.get(function.function_id.as_str()) {
            let mut stack = Vec::new();
            v10_body(body, &mut stack).map_err(reject)?;
        }
    }

    // V11 missing terminator / terminator in items
    for function in &module.functions {
        if let Some(body) = bodies.get(function.function_id.as_str()) {
            if body.term.is_none() || has_inline_term(body) {
                return Err(reject(ValidationCode::CfMissingTerminator));
            }
        }
    }

    // V12 fact coverage
    let facts = validate_facts(&module, &fn_ids)?;

    let functions = module
        .functions
        .iter()
        .map(|function| FunctionSig {
            function_id: function.function_id.clone(),
            params: function.params.clone(),
            result: function.result,
        })
        .collect();

    Ok(ValidatedModule {
        module_id: module.module_id,
        generation_id: module.generation_id,
        functions,
        facts,
    })
}
