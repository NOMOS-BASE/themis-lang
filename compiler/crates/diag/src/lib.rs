#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

pub const DIAGNOSTIC_SCHEMA_VERSION: &str = "1.2";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticCode {
    Tir18,
    Tir19,
    Tir20,
    Tir21,
    Tir22,
    Tir23,
    TirCbor01,
    TirChangeClass01,
    TirHash01,
}

impl DiagnosticCode {
    pub const ALL: [DiagnosticCode; 9] = [
        DiagnosticCode::Tir18,
        DiagnosticCode::Tir19,
        DiagnosticCode::Tir20,
        DiagnosticCode::Tir21,
        DiagnosticCode::Tir22,
        DiagnosticCode::Tir23,
        DiagnosticCode::TirCbor01,
        DiagnosticCode::TirChangeClass01,
        DiagnosticCode::TirHash01,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            DiagnosticCode::Tir18 => "TIR-18",
            DiagnosticCode::Tir19 => "TIR-19",
            DiagnosticCode::Tir20 => "TIR-20",
            DiagnosticCode::Tir21 => "TIR-21",
            DiagnosticCode::Tir22 => "TIR-22",
            DiagnosticCode::Tir23 => "TIR-23",
            DiagnosticCode::TirCbor01 => "TIR-CBOR-01",
            DiagnosticCode::TirChangeClass01 => "TIR-CHANGE-CLASS-01",
            DiagnosticCode::TirHash01 => "TIR-HASH-01",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "TIR-18" => Some(DiagnosticCode::Tir18),
            "TIR-19" => Some(DiagnosticCode::Tir19),
            "TIR-20" => Some(DiagnosticCode::Tir20),
            "TIR-21" => Some(DiagnosticCode::Tir21),
            "TIR-22" => Some(DiagnosticCode::Tir22),
            "TIR-23" => Some(DiagnosticCode::Tir23),
            "TIR-CBOR-01" => Some(DiagnosticCode::TirCbor01),
            "TIR-CHANGE-CLASS-01" => Some(DiagnosticCode::TirChangeClass01),
            "TIR-HASH-01" => Some(DiagnosticCode::TirHash01),
            _ => None,
        }
    }
}

impl fmt::Display for DiagnosticCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownCode(pub String);

impl fmt::Display for UnknownCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown diagnostic code: {}", self.0)
    }
}

impl std::error::Error for UnknownCode {}

impl FromStr for DiagnosticCode {
    type Err = UnknownCode;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        DiagnosticCode::parse(s).ok_or_else(|| UnknownCode(s.to_string()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Info,
    Hint,
}

impl Severity {
    pub const ALL: [Severity; 4] = [
        Severity::Error,
        Severity::Warning,
        Severity::Info,
        Severity::Hint,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
            Severity::Hint => "hint",
        }
    }
}

/// Closed `category` enumeration of diagnostics schema 1.2 (13 members).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Syntax,
    Type,
    Coherence,
    Budget,
    Monomorphization,
    Tir,
    Ownership,
    Borrow,
    Region,
    Scope,
    Effect,
    Capability,
    Error,
}

impl Category {
    pub const ALL: [Category; 13] = [
        Category::Syntax,
        Category::Type,
        Category::Coherence,
        Category::Budget,
        Category::Monomorphization,
        Category::Tir,
        Category::Ownership,
        Category::Borrow,
        Category::Region,
        Category::Scope,
        Category::Effect,
        Category::Capability,
        Category::Error,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Category::Syntax => "syntax",
            Category::Type => "type",
            Category::Coherence => "coherence",
            Category::Budget => "budget",
            Category::Monomorphization => "monomorphization",
            Category::Tir => "tir",
            Category::Ownership => "ownership",
            Category::Borrow => "borrow",
            Category::Region => "region",
            Category::Scope => "scope",
            Category::Effect => "effect",
            Category::Capability => "capability",
            Category::Error => "error",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applicability {
    MachineApplicable,
    MaybeIncorrect,
    HasPlaceholders,
    Unspecified,
}

impl Applicability {
    pub const ALL: [Applicability; 4] = [
        Applicability::MachineApplicable,
        Applicability::MaybeIncorrect,
        Applicability::HasPlaceholders,
        Applicability::Unspecified,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Applicability::MachineApplicable => "MachineApplicable",
            Applicability::MaybeIncorrect => "MaybeIncorrect",
            Applicability::HasPlaceholders => "HasPlaceholders",
            Applicability::Unspecified => "Unspecified",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistryEntry {
    pub code: DiagnosticCode,
    pub severity: Severity,
    pub category: Category,
    pub explanation: &'static str,
}

/// Every TIR code of registry version 0.0.5 is category `tir`, severity `error`.
pub const REGISTRY: &[RegistryEntry] = &[
    RegistryEntry {
        code: DiagnosticCode::Tir18,
        severity: Severity::Error,
        category: Category::Tir,
        explanation: "document is not in canonical JSON (JCS) form",
    },
    RegistryEntry {
        code: DiagnosticCode::Tir19,
        severity: Severity::Error,
        category: Category::Tir,
        explanation: "block must have exactly one terminator",
    },
    RegistryEntry {
        code: DiagnosticCode::Tir20,
        severity: Severity::Error,
        category: Category::Tir,
        explanation: "coverage marker pair is missing or invalid",
    },
    RegistryEntry {
        code: DiagnosticCode::Tir21,
        severity: Severity::Error,
        category: Category::Tir,
        explanation: "document does not satisfy the closed-world schema",
    },
    RegistryEntry {
        code: DiagnosticCode::Tir22,
        severity: Severity::Error,
        category: Category::Tir,
        explanation: "reference, type or control-flow rule is not satisfied",
    },
    RegistryEntry {
        code: DiagnosticCode::Tir23,
        severity: Severity::Error,
        category: Category::Tir,
        explanation: "hash digest record is invalid",
    },
    RegistryEntry {
        code: DiagnosticCode::TirCbor01,
        severity: Severity::Error,
        category: Category::Tir,
        explanation: "deterministic CBOR encoding or decoding defect",
    },
    RegistryEntry {
        code: DiagnosticCode::TirChangeClass01,
        severity: Severity::Error,
        category: Category::Tir,
        explanation: "two tir documents of the same module_id differ in a layout, export or signature change class",
    },
    RegistryEntry {
        code: DiagnosticCode::TirHash01,
        severity: Severity::Error,
        category: Category::Tir,
        explanation: "computed digest does not match the expected digest record",
    },
];

pub fn registry() -> &'static [RegistryEntry] {
    REGISTRY
}

pub fn registry_entry(code: DiagnosticCode) -> &'static RegistryEntry {
    REGISTRY
        .iter()
        .find(|entry| entry.code == code)
        .expect("every diagnostic code has a registry entry")
}

pub fn lookup(code: &str) -> Result<&'static RegistryEntry, UnknownCode> {
    let parsed = DiagnosticCode::from_str(code)?;
    Ok(registry_entry(parsed))
}

/// D-12 span: `{file, start_byte, end_byte, start_line, start_col, end_line, end_col}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub file: String,
    pub start_byte: u64,
    pub end_byte: u64,
    pub start_line: u64,
    pub start_col: u64,
    pub end_line: u64,
    pub end_col: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemediationSpan {
    pub file: String,
    pub start_byte: u64,
    pub end_byte: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remediation {
    pub span: RemediationSpan,
    pub replacement: String,
    pub applicability: Applicability,
}

/// The single TCTL rendered-text formula of diagnostics schema 1.1 (W0
/// section 1.4). Shared by every emitter so the rendered text is always
/// derivable from the structured fields.
pub fn rendered_text(code: &str, span: &Span, expected: &[String], actual: &str) -> String {
    if expected.is_empty() {
        format!(
            "line {}:{}: {}: found {}",
            span.start_line, span.start_col, code, actual
        )
    } else {
        format!(
            "line {}:{}: {}: expected {}, found {}",
            span.start_line,
            span.start_col,
            code,
            expected.join(" or "),
            actual
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub schema_version: String,
    pub code: DiagnosticCode,
    pub severity: Severity,
    pub category: Category,
    pub span: Span,
    pub subject: Option<String>,
    pub expected: Vec<String>,
    pub actual: String,
    pub constraints: Vec<String>,
    pub related: Vec<Span>,
    pub remediation: Option<Remediation>,
    pub rendered: String,
}

impl Diagnostic {
    pub fn new(code: DiagnosticCode, span: Span) -> Self {
        let entry = registry_entry(code);
        let rendered = rendered_text(code.as_str(), &span, &[], "");
        Self {
            schema_version: DIAGNOSTIC_SCHEMA_VERSION.to_string(),
            code,
            severity: entry.severity,
            category: entry.category,
            span,
            subject: None,
            expected: Vec::new(),
            actual: String::new(),
            constraints: Vec::new(),
            related: Vec::new(),
            remediation: None,
            rendered,
        }
    }

    fn refresh_rendered(&mut self) {
        self.rendered = rendered_text(self.code.as_str(), &self.span, &self.expected, &self.actual);
    }

    pub fn with_subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    pub fn with_expected(mut self, expected: impl Into<String>) -> Self {
        self.expected.push(expected.into());
        self.refresh_rendered();
        self
    }

    pub fn with_actual(mut self, actual: impl Into<String>) -> Self {
        self.actual = actual.into();
        self.refresh_rendered();
        self
    }

    pub fn with_constraint(mut self, constraint: impl Into<String>) -> Self {
        self.constraints.push(constraint.into());
        self
    }

    pub fn with_related(mut self, span: Span) -> Self {
        self.related.push(span);
        self
    }

    pub fn with_remediation(mut self, remediation: Remediation) -> Self {
        self.remediation = Some(remediation);
        self
    }

    /// Plain-text summary for the human-readable CLI modes; the JSON envelope
    /// carries only the registry `code` and `rendered` text.
    pub fn message(&self) -> String {
        let entry = registry_entry(self.code);
        let mut out = format!("{}: {}", self.code.as_str(), entry.explanation);
        if let Some(subject) = &self.subject {
            out.push_str(&format!("; subject {}", subject));
        }
        if !self.expected.is_empty() {
            out.push_str(&format!("; expected {}", self.expected.join(" or ")));
        }
        if !self.actual.is_empty() {
            out.push_str(&format!("; actual {}", self.actual));
        }
        if !self.constraints.is_empty() {
            out.push_str(&format!("; constraints {}", self.constraints.join(", ")));
        }
        out
    }

    /// One-line canonical (JCS, sorted keys) schema 1.1 JSON envelope.
    pub fn to_json(&self) -> String {
        String::from_utf8(self.to_canonical_json()).expect("diagnostic JSON is UTF-8")
    }

    pub fn to_canonical_json(&self) -> Vec<u8> {
        let mut out = Vec::new();
        write_json(&self.to_value(), &mut out);
        out
    }

    fn to_value(&self) -> Json {
        let mut span = BTreeMap::new();
        span.insert("file".to_string(), Json::Str(self.span.file.clone()));
        span.insert("start_byte".to_string(), Json::Num(self.span.start_byte));
        span.insert("end_byte".to_string(), Json::Num(self.span.end_byte));
        span.insert("start_line".to_string(), Json::Num(self.span.start_line));
        span.insert("start_col".to_string(), Json::Num(self.span.start_col));
        span.insert("end_line".to_string(), Json::Num(self.span.end_line));
        span.insert("end_col".to_string(), Json::Num(self.span.end_col));

        let mut object = BTreeMap::new();
        object.insert(
            "schema_version".to_string(),
            Json::Str(self.schema_version.clone()),
        );
        object.insert(
            "code".to_string(),
            Json::Str(self.code.as_str().to_string()),
        );
        object.insert(
            "severity".to_string(),
            Json::Str(self.severity.as_str().to_string()),
        );
        object.insert(
            "category".to_string(),
            Json::Str(self.category.as_str().to_string()),
        );
        object.insert("span".to_string(), Json::Object(span));
        object.insert(
            "subject".to_string(),
            self.subject
                .as_ref()
                .map(|s| Json::Str(s.clone()))
                .unwrap_or(Json::Null),
        );
        object.insert(
            "expected".to_string(),
            Json::Array(self.expected.iter().map(|s| Json::Str(s.clone())).collect()),
        );
        object.insert("actual".to_string(), Json::Str(self.actual.clone()));
        object.insert(
            "constraints".to_string(),
            Json::Array(
                self.constraints
                    .iter()
                    .map(|s| Json::Str(s.clone()))
                    .collect(),
            ),
        );
        object.insert(
            "related".to_string(),
            Json::Array(self.related.iter().map(span_value).collect()),
        );
        object.insert(
            "remediation".to_string(),
            match &self.remediation {
                None => Json::Null,
                Some(remediation) => {
                    let mut rem_span = BTreeMap::new();
                    rem_span.insert("file".to_string(), Json::Str(remediation.span.file.clone()));
                    rem_span.insert(
                        "start_byte".to_string(),
                        Json::Num(remediation.span.start_byte),
                    );
                    rem_span.insert("end_byte".to_string(), Json::Num(remediation.span.end_byte));
                    let mut rem = BTreeMap::new();
                    rem.insert("span".to_string(), Json::Object(rem_span));
                    rem.insert(
                        "replacement".to_string(),
                        Json::Str(remediation.replacement.clone()),
                    );
                    rem.insert(
                        "applicability".to_string(),
                        Json::Str(remediation.applicability.as_str().to_string()),
                    );
                    Json::Object(rem)
                }
            },
        );
        object.insert("rendered".to_string(), Json::Str(self.rendered.clone()));
        Json::Object(object)
    }
}

fn span_value(span: &Span) -> Json {
    let mut map = BTreeMap::new();
    map.insert("file".to_string(), Json::Str(span.file.clone()));
    map.insert("start_byte".to_string(), Json::Num(span.start_byte));
    map.insert("end_byte".to_string(), Json::Num(span.end_byte));
    map.insert("start_line".to_string(), Json::Num(span.start_line));
    map.insert("start_col".to_string(), Json::Num(span.start_col));
    map.insert("end_line".to_string(), Json::Num(span.end_line));
    map.insert("end_col".to_string(), Json::Num(span.end_col));
    Json::Object(map)
}

enum Json {
    Null,
    Str(String),
    Num(u64),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

fn write_json(value: &Json, out: &mut Vec<u8>) {
    match value {
        Json::Null => out.extend_from_slice(b"null"),
        Json::Num(n) => out.extend_from_slice(n.to_string().as_bytes()),
        Json::Str(s) => write_jcs_string(s, out),
        Json::Array(items) => {
            out.push(b'[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                write_json(item, out);
            }
            out.push(b']');
        }
        Json::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| utf16_cmp(a, b));
            out.push(b'{');
            for (index, key) in keys.iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                write_jcs_string(key, out);
                out.push(b':');
                write_json(&map[*key], out);
            }
            out.push(b'}');
        }
    }
}

fn write_jcs_string(value: &str, out: &mut Vec<u8>) {
    out.push(b'"');
    for ch in value.chars() {
        let code = ch as u32;
        match ch {
            '"' => out.extend_from_slice(b"\\\""),
            '\\' => out.extend_from_slice(b"\\\\"),
            '\u{08}' => out.extend_from_slice(b"\\b"),
            '\u{0c}' => out.extend_from_slice(b"\\f"),
            '\n' => out.extend_from_slice(b"\\n"),
            '\r' => out.extend_from_slice(b"\\r"),
            '\t' => out.extend_from_slice(b"\\t"),
            _ if code < 0x20 => {
                let escaped = format!("\\u{:04x}", code);
                out.extend_from_slice(escaped.as_bytes());
            }
            _ => {
                let mut buffer = [0u8; 4];
                out.extend_from_slice(ch.encode_utf8(&mut buffer).as_bytes());
            }
        }
    }
    out.push(b'"');
}

fn utf16_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let mut left = a.encode_utf16();
    let mut right = b.encode_utf16();
    loop {
        match (left.next(), right.next()) {
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
            }
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (None, None) => return std::cmp::Ordering::Equal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_span() -> Span {
        Span {
            file: "TIR-01.json".to_string(),
            start_byte: 0,
            end_byte: 10,
            start_line: 1,
            start_col: 1,
            end_line: 1,
            end_col: 11,
        }
    }

    #[test]
    fn closed_enums_have_expected_members() {
        let severities: Vec<&str> = Severity::ALL.iter().map(|s| s.as_str()).collect();
        assert_eq!(severities, vec!["error", "warning", "info", "hint"]);
        let categories: Vec<&str> = Category::ALL.iter().map(|c| c.as_str()).collect();
        assert_eq!(
            categories,
            vec![
                "syntax",
                "type",
                "coherence",
                "budget",
                "monomorphization",
                "tir",
                "ownership",
                "borrow",
                "region",
                "scope",
                "effect",
                "capability",
                "error"
            ]
        );
        let grades: Vec<&str> = Applicability::ALL.iter().map(|a| a.as_str()).collect();
        assert_eq!(
            grades,
            vec![
                "MachineApplicable",
                "MaybeIncorrect",
                "HasPlaceholders",
                "Unspecified"
            ]
        );
    }

    #[test]
    fn registry_lookup_and_unknown_code_rejection() {
        assert_eq!(registry().len(), DiagnosticCode::ALL.len());
        let entry = lookup("TIR-18").unwrap();
        assert_eq!(entry.code, DiagnosticCode::Tir18);
        assert_eq!(entry.severity, Severity::Error);
        assert_eq!(entry.category, Category::Tir);
        assert!(lookup("TIR-20").is_ok());
        assert!(lookup("TIR-21").is_ok());
        assert!(lookup("TIR-CBOR-01").is_ok());
        assert!(lookup("TIR-CHANGE-CLASS-01").is_ok());
        assert!(lookup("TIR-HASH-01").is_ok());
        assert!(lookup("TIR-23").is_ok());
        assert!(DiagnosticCode::parse("TIR-CHANGE-CLASS-01").is_some());
        assert!(lookup("NOT-A-CODE").is_err());
        assert!("TIR-18".parse::<DiagnosticCode>().is_ok());
        assert!("TIR-99".parse::<DiagnosticCode>().is_err());
    }

    #[test]
    fn registry_tir_codes_keep_strings_category_tir_severity_error() {
        let codes: Vec<&str> = DiagnosticCode::ALL.iter().map(|c| c.as_str()).collect();
        assert_eq!(
            codes,
            vec![
                "TIR-18",
                "TIR-19",
                "TIR-20",
                "TIR-21",
                "TIR-22",
                "TIR-23",
                "TIR-CBOR-01",
                "TIR-CHANGE-CLASS-01",
                "TIR-HASH-01"
            ]
        );
        for entry in registry() {
            assert_eq!(entry.category, Category::Tir);
            assert_eq!(entry.severity, Severity::Error);
            assert_eq!(lookup(entry.code.as_str()).unwrap().code, entry.code);
        }
    }

    #[test]
    fn rendered_text_uses_the_single_schema_1_1_formula() {
        let span = Span {
            file: "main.themis".to_string(),
            start_byte: 142,
            end_byte: 149,
            start_line: 7,
            start_col: 13,
            end_line: 7,
            end_col: 20,
        };
        let expected = vec!["seq".to_string(), "relaxed".to_string()];
        assert_eq!(
            rendered_text("SYN-ATOMIC-TIER-INVALID", &span, &expected, "acquire"),
            "line 7:13: SYN-ATOMIC-TIER-INVALID: expected seq or relaxed, found acquire"
        );
        assert_eq!(
            rendered_text("SYN-UNTERMINATED-BLOCK", &span, &[], "EOF"),
            "line 7:13: SYN-UNTERMINATED-BLOCK: found EOF"
        );
        let tir_span = Span {
            file: "x".to_string(),
            start_byte: 0,
            end_byte: 0,
            start_line: 1,
            start_col: 1,
            end_line: 1,
            end_col: 1,
        };
        assert_eq!(
            rendered_text("TIR-21", &tir_span, &["0.0.5".to_string()], "missing"),
            "line 1:1: TIR-21: expected 0.0.5, found missing"
        );
    }

    #[test]
    fn builders_recompute_rendered_from_structured_fields() {
        let diagnostic = Diagnostic::new(DiagnosticCode::Tir21, sample_span())
            .with_expected("0.0.5")
            .with_actual("missing");
        assert_eq!(
            diagnostic.rendered,
            "line 1:1: TIR-21: expected 0.0.5, found missing"
        );
        let bare = Diagnostic::new(DiagnosticCode::Tir18, sample_span()).with_actual("not JCS");
        assert_eq!(bare.rendered, "line 1:1: TIR-18: found not JCS");
        assert_eq!(
            bare.rendered,
            rendered_text(bare.code.as_str(), &bare.span, &bare.expected, &bare.actual)
        );
    }

    #[test]
    fn canonical_json_shape_has_sorted_keys_and_all_fields() {
        let remediation = Remediation {
            span: RemediationSpan {
                file: "TIR-01.json".to_string(),
                start_byte: 0,
                end_byte: 1,
            },
            replacement: "x".to_string(),
            applicability: Applicability::MachineApplicable,
        };
        let diagnostic = Diagnostic::new(DiagnosticCode::Tir21, sample_span())
            .with_subject("sym.hello.main")
            .with_expected("0.0.5")
            .with_actual("missing")
            .with_constraint("closed-world")
            .with_remediation(remediation);
        let json = diagnostic.to_json();
        assert_eq!(
            json,
            String::from_utf8(diagnostic.to_canonical_json()).unwrap()
        );
        assert!(json.starts_with(
            "{\"actual\":\"missing\",\"category\":\"tir\",\"code\":\"TIR-21\",\"constraints\":[\"closed-world\"],\"expected\":[\"0.0.5\"],\"related\":"
        ));
        assert!(json.contains("\"span\":{\"end_byte\":10,\"end_col\":11,\"end_line\":1,\"file\":\"TIR-01.json\",\"start_byte\":0,\"start_col\":1,\"start_line\":1}"));
        assert!(json.contains("\"related\":[]"));
        assert!(json.contains("\"remediation\":{\"applicability\":\"MachineApplicable\",\"replacement\":\"x\",\"span\":{\"end_byte\":1,\"file\":\"TIR-01.json\",\"start_byte\":0}}"));
        assert!(json.contains("\"schema_version\":\"1.2\""));
        assert!(json.contains("\"severity\":\"error\""));
        assert!(json.contains("\"subject\":\"sym.hello.main\""));
        assert!(json.contains("\"rendered\":\"line 1:1: TIR-21: expected 0.0.5, found missing\""));
        assert!(!json.contains("\"message\""));
        assert!(!json.contains('\n'));
    }

    #[test]
    fn absent_optional_fields_serialize_as_null_or_empty() {
        let diagnostic = Diagnostic::new(DiagnosticCode::Tir20, sample_span());
        let json = diagnostic.to_json();
        assert!(json.contains("\"subject\":null"));
        assert!(json.contains("\"expected\":[]"));
        assert!(json.contains("\"actual\":\"\""));
        assert!(json.contains("\"remediation\":null"));
        assert!(json.contains("\"related\":[]"));
        assert!(json.ends_with("\"subject\":null}"));
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.category, Category::Tir);
    }

    #[test]
    fn related_spans_serialize_as_span_array() {
        let mut second = sample_span();
        second.start_line = 2;
        let diagnostic =
            Diagnostic::new(DiagnosticCode::Tir22, sample_span()).with_related(second.clone());
        let json = diagnostic.to_json();
        assert!(json.contains("\"related\":[{\"end_byte\":10,\"end_col\":11,\"end_line\":1,\"file\":\"TIR-01.json\",\"start_byte\":0,\"start_col\":1,\"start_line\":2}]"));
        assert_eq!(diagnostic.related, vec![second]);
    }

    #[test]
    fn remediation_applicability_enum_names() {
        assert_eq!(
            Applicability::MachineApplicable.as_str(),
            "MachineApplicable"
        );
        assert_eq!(Applicability::MaybeIncorrect.as_str(), "MaybeIncorrect");
        assert_eq!(Applicability::HasPlaceholders.as_str(), "HasPlaceholders");
        assert_eq!(Applicability::Unspecified.as_str(), "Unspecified");
    }
}
