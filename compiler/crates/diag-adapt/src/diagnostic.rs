// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use themis_diag::{Span, DIAGNOSTIC_SCHEMA_VERSION};
use themis_tir::Value;

pub const ENVELOPE_KEYS: [&str; 12] = [
    "schema_version",
    "code",
    "severity",
    "category",
    "span",
    "subject",
    "expected",
    "actual",
    "constraints",
    "related",
    "remediation",
    "rendered",
];

pub const SPAN_KEYS: [&str; 7] = [
    "file",
    "start_byte",
    "end_byte",
    "start_line",
    "start_col",
    "end_line",
    "end_col",
];

pub const APPLICABILITY_GRADES: [&str; 4] = [
    "MachineApplicable",
    "MaybeIncorrect",
    "HasPlaceholders",
    "Unspecified",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemediationSpan {
    pub file: Option<String>,
    pub start_byte: u64,
    pub end_byte: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remediation {
    pub span: RemediationSpan,
    pub replacement: String,
    pub applicability: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Related {
    Span(Span),
    Diagnostic(Box<Diagnostic>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub schema_version: String,
    pub code: String,
    pub severity: String,
    pub category: String,
    pub span: Span,
    pub subject: Option<String>,
    pub expected: Vec<String>,
    pub actual: String,
    pub constraints: Vec<String>,
    pub related: Vec<Related>,
    pub remediation: Option<Remediation>,
    pub rendered: String,
}

impl Diagnostic {
    pub fn from_json(value: &Value) -> Result<Diagnostic, String> {
        let map = expect_object(value, "diagnostic")?;
        check_exact_keys(map, &ENVELOPE_KEYS, "diagnostic")?;
        let schema_version = get_str(map, "schema_version", "diagnostic")?.to_string();
        if schema_version != DIAGNOSTIC_SCHEMA_VERSION {
            return Err(format!(
                "diagnostic schema_version must be \"{}\", got \"{}\"",
                DIAGNOSTIC_SCHEMA_VERSION, schema_version
            ));
        }
        let code = get_str(map, "code", "diagnostic")?.to_string();
        let severity = get_str(map, "severity", "diagnostic")?.to_string();
        let category = get_str(map, "category", "diagnostic")?.to_string();
        let span = parse_span(map.get("span").unwrap(), "diagnostic.span")?;
        let subject = get_optional_string(map, "subject", "diagnostic")?;
        let expected = get_string_array(map, "expected", "diagnostic")?;
        let actual = get_str(map, "actual", "diagnostic")?.to_string();
        let constraints = get_string_array(map, "constraints", "diagnostic")?;
        let related_value = map.get("related").unwrap();
        let related_items = related_value
            .as_array()
            .ok_or_else(|| "diagnostic.related must be an array".to_string())?;
        let mut related = Vec::new();
        for (index, item) in related_items.iter().enumerate() {
            let item_object = item
                .as_object()
                .ok_or_else(|| format!("diagnostic.related[{}] must be an object", index))?;
            if item_object.contains_key("code") {
                let nested = Diagnostic::from_json(item)
                    .map_err(|error| format!("diagnostic.related[{}]: {}", index, error))?;
                related.push(Related::Diagnostic(Box::new(nested)));
            } else {
                let span = parse_span(item, &format!("diagnostic.related[{}]", index))?;
                related.push(Related::Span(span));
            }
        }
        let remediation = match map.get("remediation").unwrap() {
            Value::Null => None,
            Value::Object(rem) => Some(parse_remediation_object(rem, "diagnostic.remediation")?),
            _ => return Err("diagnostic.remediation must be null or an object".to_string()),
        };
        let rendered = get_str(map, "rendered", "diagnostic")?.to_string();
        Ok(Diagnostic {
            schema_version,
            code,
            severity,
            category,
            span,
            subject,
            expected,
            actual,
            constraints,
            related,
            remediation,
            rendered,
        })
    }

    pub fn to_value(&self) -> Value {
        let mut object = BTreeMap::new();
        object.insert(
            "schema_version".to_string(),
            Value::String(self.schema_version.clone()),
        );
        object.insert("code".to_string(), Value::String(self.code.clone()));
        object.insert("severity".to_string(), Value::String(self.severity.clone()));
        object.insert("category".to_string(), Value::String(self.category.clone()));
        object.insert("span".to_string(), span_to_value(&self.span));
        object.insert(
            "subject".to_string(),
            match &self.subject {
                Some(subject) => Value::String(subject.clone()),
                None => Value::Null,
            },
        );
        object.insert(
            "expected".to_string(),
            Value::Array(
                self.expected
                    .iter()
                    .map(|s| Value::String(s.clone()))
                    .collect(),
            ),
        );
        object.insert("actual".to_string(), Value::String(self.actual.clone()));
        object.insert(
            "constraints".to_string(),
            Value::Array(
                self.constraints
                    .iter()
                    .map(|s| Value::String(s.clone()))
                    .collect(),
            ),
        );
        object.insert(
            "related".to_string(),
            Value::Array(
                self.related
                    .iter()
                    .map(|item| match item {
                        Related::Span(span) => span_to_value(span),
                        Related::Diagnostic(diagnostic) => diagnostic.to_value(),
                    })
                    .collect(),
            ),
        );
        object.insert(
            "remediation".to_string(),
            match &self.remediation {
                None => Value::Null,
                Some(remediation) => remediation_to_value(remediation),
            },
        );
        object.insert("rendered".to_string(), Value::String(self.rendered.clone()));
        Value::Object(object)
    }
}

impl From<&themis_diag::Diagnostic> for Diagnostic {
    fn from(diagnostic: &themis_diag::Diagnostic) -> Self {
        let remediation = diagnostic.remediation.as_ref().map(|rem| Remediation {
            span: RemediationSpan {
                file: Some(rem.span.file.clone()),
                start_byte: rem.span.start_byte,
                end_byte: rem.span.end_byte,
            },
            replacement: rem.replacement.clone(),
            applicability: rem.applicability.as_str().to_string(),
        });
        Diagnostic {
            schema_version: diagnostic.schema_version.clone(),
            code: diagnostic.code.as_str().to_string(),
            severity: diagnostic.severity.as_str().to_string(),
            category: diagnostic.category.as_str().to_string(),
            span: diagnostic.span.clone(),
            subject: diagnostic.subject.clone(),
            expected: diagnostic.expected.clone(),
            actual: diagnostic.actual.clone(),
            constraints: diagnostic.constraints.clone(),
            related: diagnostic
                .related
                .iter()
                .map(|span| Related::Span(span.clone()))
                .collect(),
            remediation,
            rendered: diagnostic.rendered.clone(),
        }
    }
}

pub(crate) fn remediation_to_value(remediation: &Remediation) -> Value {
    let mut span = BTreeMap::new();
    if let Some(file) = &remediation.span.file {
        span.insert("file".to_string(), Value::String(file.clone()));
    }
    span.insert(
        "start_byte".to_string(),
        Value::Int(remediation.span.start_byte as i64),
    );
    span.insert(
        "end_byte".to_string(),
        Value::Int(remediation.span.end_byte as i64),
    );
    let mut object = BTreeMap::new();
    object.insert("span".to_string(), Value::Object(span));
    object.insert(
        "replacement".to_string(),
        Value::String(remediation.replacement.clone()),
    );
    object.insert(
        "applicability".to_string(),
        Value::String(remediation.applicability.clone()),
    );
    Value::Object(object)
}

pub(crate) fn span_to_value(span: &Span) -> Value {
    let mut map = BTreeMap::new();
    map.insert("file".to_string(), Value::String(span.file.clone()));
    map.insert("start_byte".to_string(), Value::Int(span.start_byte as i64));
    map.insert("end_byte".to_string(), Value::Int(span.end_byte as i64));
    map.insert("start_line".to_string(), Value::Int(span.start_line as i64));
    map.insert("start_col".to_string(), Value::Int(span.start_col as i64));
    map.insert("end_line".to_string(), Value::Int(span.end_line as i64));
    map.insert("end_col".to_string(), Value::Int(span.end_col as i64));
    Value::Object(map)
}

pub(crate) fn expect_object<'a>(
    value: &'a Value,
    what: &str,
) -> Result<&'a BTreeMap<String, Value>, String> {
    value
        .as_object()
        .ok_or_else(|| format!("{} must be a JSON object", what))
}

pub(crate) fn check_exact_keys(
    map: &BTreeMap<String, Value>,
    keys: &[&str],
    what: &str,
) -> Result<(), String> {
    check_keys_with_required(map, keys, keys, what)
}

pub(crate) fn check_keys_with_required(
    map: &BTreeMap<String, Value>,
    required: &[&str],
    allowed: &[&str],
    what: &str,
) -> Result<(), String> {
    for key in required {
        if !map.contains_key(*key) {
            return Err(format!("{} is missing required key \"{}\"", what, key));
        }
    }
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("{} has unknown key \"{}\"", what, key));
        }
    }
    Ok(())
}

pub(crate) fn get_str<'a>(
    map: &'a BTreeMap<String, Value>,
    key: &str,
    what: &str,
) -> Result<&'a str, String> {
    map.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{}.{} must be a string", what, key))
}

pub(crate) fn get_optional_string(
    map: &BTreeMap<String, Value>,
    key: &str,
    what: &str,
) -> Result<Option<String>, String> {
    match map.get(key) {
        Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("{}.{} must be a string or null", what, key)),
        None => Err(format!("{} is missing required key \"{}\"", what, key)),
    }
}

pub(crate) fn get_string_array(
    map: &BTreeMap<String, Value>,
    key: &str,
    what: &str,
) -> Result<Vec<String>, String> {
    let items = map
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{}.{} must be an array of strings", what, key))?;
    let mut out = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let text = item
            .as_str()
            .ok_or_else(|| format!("{}.{}[{}] must be a string", what, key, index))?;
        out.push(text.to_string());
    }
    Ok(out)
}

pub(crate) fn get_u64(map: &BTreeMap<String, Value>, key: &str, what: &str) -> Result<u64, String> {
    match map.get(key) {
        Some(Value::Int(n)) if *n >= 0 => Ok(*n as u64),
        Some(Value::Int(_)) => Err(format!("{}.{} must be a non-negative integer", what, key)),
        Some(_) => Err(format!("{}.{} must be an integer", what, key)),
        None => Err(format!("{} is missing required key \"{}\"", what, key)),
    }
}

pub(crate) fn parse_span(value: &Value, what: &str) -> Result<Span, String> {
    let map = expect_object(value, what)?;
    check_exact_keys(map, &SPAN_KEYS, what)?;
    let file = get_str(map, "file", what)?.to_string();
    let start_byte = get_u64(map, "start_byte", what)?;
    let end_byte = get_u64(map, "end_byte", what)?;
    let start_line = get_u64(map, "start_line", what)?;
    let start_col = get_u64(map, "start_col", what)?;
    let end_line = get_u64(map, "end_line", what)?;
    let end_col = get_u64(map, "end_col", what)?;
    Ok(Span {
        file,
        start_byte,
        end_byte,
        start_line,
        start_col,
        end_line,
        end_col,
    })
}

pub(crate) fn parse_remediation_object(
    map: &BTreeMap<String, Value>,
    what: &str,
) -> Result<Remediation, String> {
    check_exact_keys(map, &["span", "replacement", "applicability"], what)?;
    let span_map = expect_object(map.get("span").unwrap(), &format!("{}.span", what))?;
    check_keys_with_required(
        span_map,
        &["start_byte", "end_byte"],
        &["file", "start_byte", "end_byte"],
        &format!("{}.span", what),
    )?;
    let file = match span_map.get("file") {
        None => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => return Err(format!("{}.span.file must be a string", what)),
    };
    let start_byte = get_u64(span_map, "start_byte", &format!("{}.span", what))?;
    let end_byte = get_u64(span_map, "end_byte", &format!("{}.span", what))?;
    let replacement = get_str(map, "replacement", what)?.to_string();
    let applicability = get_str(map, "applicability", what)?.to_string();
    if !APPLICABILITY_GRADES.contains(&applicability.as_str()) {
        return Err(format!(
            "{}.applicability must be one of MachineApplicable, MaybeIncorrect, HasPlaceholders, Unspecified; got \"{}\"",
            what, applicability
        ));
    }
    Ok(Remediation {
        span: RemediationSpan {
            file,
            start_byte,
            end_byte,
        },
        replacement,
        applicability,
    })
}
