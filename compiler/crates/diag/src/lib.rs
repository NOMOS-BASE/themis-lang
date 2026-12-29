#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

pub const DIAGNOSTIC_SCHEMA_VERSION: &str = "0.0.1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticCode {
    Tir18,
    Tir19,
    Tir20,
    Tir21,
    Tir22,
    Tir23,
    TirCbor01,
    TirHash01,
}

impl DiagnosticCode {
    pub const ALL: [DiagnosticCode; 8] = [
        DiagnosticCode::Tir18,
        DiagnosticCode::Tir19,
        DiagnosticCode::Tir20,
        DiagnosticCode::Tir21,
        DiagnosticCode::Tir22,
        DiagnosticCode::Tir23,
        DiagnosticCode::TirCbor01,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Schema,
    Canonicalization,
    Serialization,
    Hash,
    Reference,
    Type,
    Coverage,
    Limit,
}

impl Category {
    pub const ALL: [Category; 8] = [
        Category::Schema,
        Category::Canonicalization,
        Category::Serialization,
        Category::Hash,
        Category::Reference,
        Category::Type,
        Category::Coverage,
        Category::Limit,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Category::Schema => "schema",
            Category::Canonicalization => "canonicalization",
            Category::Serialization => "serialization",
            Category::Hash => "hash",
            Category::Reference => "reference",
            Category::Type => "type",
            Category::Coverage => "coverage",
            Category::Limit => "limit",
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

pub const REGISTRY: &[RegistryEntry] = &[
    RegistryEntry {
        code: DiagnosticCode::Tir18,
        severity: Severity::Error,
        category: Category::Canonicalization,
        explanation: "document is not in canonical JSON (JCS) form",
    },
    RegistryEntry {
        code: DiagnosticCode::Tir19,
        severity: Severity::Error,
        category: Category::Schema,
        explanation: "block must have exactly one terminator",
    },
    RegistryEntry {
        code: DiagnosticCode::Tir20,
        severity: Severity::Error,
        category: Category::Coverage,
        explanation: "coverage marker pair is missing or invalid",
    },
    RegistryEntry {
        code: DiagnosticCode::Tir21,
        severity: Severity::Error,
        category: Category::Schema,
        explanation: "document does not satisfy the closed-world schema",
    },
    RegistryEntry {
        code: DiagnosticCode::Tir22,
        severity: Severity::Error,
        category: Category::Reference,
        explanation: "reference or type rule is not satisfied",
    },
    RegistryEntry {
        code: DiagnosticCode::Tir23,
        severity: Severity::Error,
        category: Category::Hash,
        explanation: "hash digest record is invalid",
    },
    RegistryEntry {
        code: DiagnosticCode::TirCbor01,
        severity: Severity::Error,
        category: Category::Serialization,
        explanation: "deterministic CBOR encoding or decoding defect",
    },
    RegistryEntry {
        code: DiagnosticCode::TirHash01,
        severity: Severity::Error,
        category: Category::Hash,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRange {
    pub file: String,
    pub start_byte: u64,
    pub end_byte: u64,
    pub start_line: u64,
    pub start_column: u64,
    pub end_line: u64,
    pub end_column: u64,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub schema_version: String,
    pub code: DiagnosticCode,
    pub severity: Severity,
    pub category: Category,
    pub subject: Option<String>,
    pub range: SourceRange,
    pub expected: Option<String>,
    pub actual: Option<String>,
    pub constraints: Vec<String>,
    pub related: Vec<Diagnostic>,
    pub remediation: Option<Remediation>,
}

impl Diagnostic {
    pub fn new(code: DiagnosticCode, range: SourceRange) -> Self {
        let entry = registry_entry(code);
        Self {
            schema_version: DIAGNOSTIC_SCHEMA_VERSION.to_string(),
            code,
            severity: entry.severity,
            category: entry.category,
            subject: None,
            range,
            expected: None,
            actual: None,
            constraints: Vec::new(),
            related: Vec::new(),
            remediation: None,
        }
    }

    pub fn with_subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    pub fn with_expected(mut self, expected: impl Into<String>) -> Self {
        self.expected = Some(expected.into());
        self
    }

    pub fn with_actual(mut self, actual: impl Into<String>) -> Self {
        self.actual = Some(actual.into());
        self
    }

    pub fn with_constraint(mut self, constraint: impl Into<String>) -> Self {
        self.constraints.push(constraint.into());
        self
    }

    pub fn with_remediation(mut self, remediation: Remediation) -> Self {
        self.remediation = Some(remediation);
        self
    }

    pub fn message(&self) -> String {
        let entry = registry_entry(self.code);
        let mut out = format!("{}: {}", self.code.as_str(), entry.explanation);
        if let Some(subject) = &self.subject {
            out.push_str(&format!("; subject {}", subject));
        }
        if let Some(expected) = &self.expected {
            out.push_str(&format!("; expected {}", expected));
        }
        if let Some(actual) = &self.actual {
            out.push_str(&format!("; actual {}", actual));
        }
        if !self.constraints.is_empty() {
            out.push_str(&format!("; constraints {}", self.constraints.join(", ")));
        }
        out
    }

    pub fn to_canonical_json(&self) -> Vec<u8> {
        let mut out = Vec::new();
        write_json(&self.to_json(), &mut out);
        out
    }

    fn to_json(&self) -> Json {
        let mut range = BTreeMap::new();
        range.insert("file".to_string(), Json::Str(self.range.file.clone()));
        range.insert("start_byte".to_string(), Json::Num(self.range.start_byte));
        range.insert("end_byte".to_string(), Json::Num(self.range.end_byte));
        range.insert("start_line".to_string(), Json::Num(self.range.start_line));
        range.insert(
            "start_column".to_string(),
            Json::Num(self.range.start_column),
        );
        range.insert("end_line".to_string(), Json::Num(self.range.end_line));
        range.insert("end_column".to_string(), Json::Num(self.range.end_column));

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
        object.insert("message".to_string(), Json::Str(self.message()));
        object.insert(
            "subject".to_string(),
            self.subject
                .as_ref()
                .map(|s| Json::Str(s.clone()))
                .unwrap_or(Json::Null),
        );
        object.insert("range".to_string(), Json::Object(range));
        object.insert(
            "expected".to_string(),
            self.expected
                .as_ref()
                .map(|s| Json::Str(s.clone()))
                .unwrap_or(Json::Null),
        );
        object.insert(
            "actual".to_string(),
            self.actual
                .as_ref()
                .map(|s| Json::Str(s.clone()))
                .unwrap_or(Json::Null),
        );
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
            Json::Array(self.related.iter().map(|d| d.to_json()).collect()),
        );
        object.insert(
            "remediation".to_string(),
            match &self.remediation {
                None => Json::Null,
                Some(remediation) => {
                    let mut span = BTreeMap::new();
                    span.insert("file".to_string(), Json::Str(remediation.span.file.clone()));
                    span.insert(
                        "start_byte".to_string(),
                        Json::Num(remediation.span.start_byte),
                    );
                    span.insert("end_byte".to_string(), Json::Num(remediation.span.end_byte));
                    let mut rem = BTreeMap::new();
                    rem.insert("span".to_string(), Json::Object(span));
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
        Json::Object(object)
    }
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

    fn sample_range() -> SourceRange {
        SourceRange {
            file: "TIR-01.json".to_string(),
            start_byte: 0,
            end_byte: 10,
            start_line: 1,
            start_column: 1,
            end_line: 1,
            end_column: 11,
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
                "schema",
                "canonicalization",
                "serialization",
                "hash",
                "reference",
                "type",
                "coverage",
                "limit"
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
        assert_eq!(entry.category, Category::Canonicalization);
        assert!(lookup("TIR-20").is_ok());
        assert!(lookup("TIR-21").is_ok());
        assert!(lookup("TIR-CBOR-01").is_ok());
        assert!(lookup("TIR-HASH-01").is_ok());
        assert!(lookup("TIR-23").is_ok());
        assert!(lookup("NOT-A-CODE").is_err());
        assert!("TIR-18".parse::<DiagnosticCode>().is_ok());
        assert!("TIR-99".parse::<DiagnosticCode>().is_err());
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
        let diagnostic = Diagnostic::new(DiagnosticCode::Tir21, sample_range())
            .with_subject("sym.hello.main")
            .with_expected("0.0.1")
            .with_actual("missing")
            .with_constraint("closed-world")
            .with_remediation(remediation);
        let json = String::from_utf8(diagnostic.to_canonical_json()).unwrap();
        assert!(json.starts_with(
            "{\"actual\":\"missing\",\"category\":\"schema\",\"code\":\"TIR-21\",\"constraints\":[\"closed-world\"],\"expected\":\"0.0.1\",\"message\":"
        ));
        assert!(json.contains("\"constraints\":[\"closed-world\"]"));
        assert!(json.contains("\"expected\":\"0.0.1\""));
        assert!(json.contains("\"message\":"));
        assert!(json.contains("\"range\":{\"end_byte\":10,\"end_column\":11,\"end_line\":1,\"file\":\"TIR-01.json\",\"start_byte\":0,\"start_column\":1,\"start_line\":1}"));
        assert!(json.contains("\"related\":[]"));
        assert!(json.contains("\"remediation\":{\"applicability\":\"MachineApplicable\",\"replacement\":\"x\",\"span\":{\"end_byte\":1,\"file\":\"TIR-01.json\",\"start_byte\":0}}"));
        assert!(json.contains("\"schema_version\":\"0.0.1\""));
        assert!(json.contains("\"severity\":\"error\""));
        assert!(json.contains("\"subject\":\"sym.hello.main\""));
        assert!(!json.contains('\n'));
    }

    #[test]
    fn absent_optional_fields_serialize_as_null_or_empty() {
        let diagnostic = Diagnostic::new(DiagnosticCode::Tir20, sample_range());
        let json = String::from_utf8(diagnostic.to_canonical_json()).unwrap();
        assert!(json.contains("\"subject\":null"));
        assert!(json.contains("\"expected\":null"));
        assert!(json.contains("\"actual\":null"));
        assert!(json.contains("\"remediation\":null"));
        assert!(json.contains("\"related\":[]"));
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.category, Category::Coverage);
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
