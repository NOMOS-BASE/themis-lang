//! Minimal JSON Schema draft 2020-12 validator over `themis_tir::Value`.

use themis_tir::{parse_json_strict, Value};

pub const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

const SUPPORTED_KEYWORDS: [&str; 15] = [
    "$schema",
    "$defs",
    "$ref",
    "type",
    "const",
    "enum",
    "required",
    "properties",
    "additionalProperties",
    "items",
    "minItems",
    "maxItems",
    "minLength",
    "oneOf",
    "not",
];

#[derive(Debug, Clone)]
pub struct Schema {
    root: Value,
}

impl Schema {
    pub fn root(&self) -> &Value {
        &self.root
    }

    pub fn validate(&self, instance: &Value) -> Result<(), String> {
        scan_schema(&self.root, "$")?;
        validate_node(&self.root, instance, &self.root, "$")
    }
}

pub fn load(text: &str) -> Result<Schema, String> {
    let root = parse_json_strict(text.as_bytes())
        .map_err(|error| format!("schema JSON parse failed: {}", error))?;
    let dialect = root
        .get("$schema")
        .and_then(Value::as_str)
        .ok_or_else(|| "schema is missing $schema".to_string())?;
    if dialect != DIALECT {
        return Err(format!(
            "schema $schema is `{}`, expected `{}`",
            dialect, DIALECT
        ));
    }
    Ok(Schema { root })
}

pub fn embedded() -> Schema {
    let root = parse_json_strict(include_str!("../../expected.schema.json").as_bytes())
        .expect("embedded expected.schema.json parses");
    Schema { root }
}

fn is_supported_keyword(key: &str) -> bool {
    SUPPORTED_KEYWORDS.contains(&key)
}

fn scan_schema(schema: &Value, path: &str) -> Result<(), String> {
    match schema {
        Value::Bool(_) => Ok(()),
        Value::Object(map) => {
            for key in map.keys() {
                if !is_supported_keyword(key) {
                    return Err(format!("{}: unsupported schema keyword `{}`", path, key));
                }
            }
            if let Some(Value::Object(props)) = map.get("properties") {
                for (name, sub) in props {
                    scan_schema(sub, &format!("{}.properties.{}", path, name))?;
                }
            } else if map.contains_key("properties") {
                return Err(format!("{}: properties must be an object", path));
            }
            if let Some(Value::Object(defs)) = map.get("$defs") {
                for (name, sub) in defs {
                    scan_schema(sub, &format!("{}.$defs.{}", path, name))?;
                }
            } else if map.contains_key("$defs") {
                return Err(format!("{}: $defs must be an object", path));
            }
            if let Some(items) = map.get("items") {
                scan_schema(items, &format!("{}.items", path))?;
            }
            if let Some(one_of) = map.get("oneOf") {
                let arr = one_of
                    .as_array()
                    .ok_or_else(|| format!("{}: oneOf must be an array", path))?;
                for (index, sub) in arr.iter().enumerate() {
                    scan_schema(sub, &format!("{}.oneOf[{}]", path, index))?;
                }
            }
            if let Some(not) = map.get("not") {
                scan_schema(not, &format!("{}.not", path))?;
            }
            if let Some(ap) = map.get("additionalProperties") {
                match ap {
                    Value::Bool(_) => {}
                    Value::Object(_) => scan_schema(ap, &format!("{}.additionalProperties", path))?,
                    _ => {
                        return Err(format!(
                            "{}: additionalProperties must be a boolean or object",
                            path
                        ))
                    }
                }
            }
            Ok(())
        }
        _ => Err(format!("{}: schema must be an object or boolean", path)),
    }
}

fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Int(_) => "integer",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn matches_type(name: &str, instance: &Value) -> Option<bool> {
    let matched = match name {
        "null" => matches!(instance, Value::Null),
        "boolean" => matches!(instance, Value::Bool(_)),
        "integer" => matches!(instance, Value::Int(_)),
        "string" => matches!(instance, Value::String(_)),
        "array" => matches!(instance, Value::Array(_)),
        "object" => matches!(instance, Value::Object(_)),
        _ => return None,
    };
    Some(matched)
}

fn check_type(spec: &Value, instance: &Value, path: &str) -> Result<(), String> {
    match spec {
        Value::String(name) => match matches_type(name, instance) {
            Some(true) => Ok(()),
            Some(false) => Err(format!(
                "{}: expected type {}, found {}",
                path,
                name,
                type_name(instance)
            )),
            None => Err(format!("{}: unknown type `{}`", path, name)),
        },
        Value::Array(names) => {
            let mut known = false;
            for entry in names {
                let name = entry
                    .as_str()
                    .ok_or_else(|| format!("{}: type array entries must be strings", path))?;
                match matches_type(name, instance) {
                    Some(true) => return Ok(()),
                    Some(false) => known = true,
                    None => return Err(format!("{}: unknown type `{}`", path, name)),
                }
            }
            if known {
                Err(format!(
                    "{}: expected one of the declared types, found {}",
                    path,
                    type_name(instance)
                ))
            } else {
                Err(format!("{}: empty type array", path))
            }
        }
        _ => Err(format!("{}: type must be a string or array", path)),
    }
}

fn validate_node(schema: &Value, instance: &Value, root: &Value, path: &str) -> Result<(), String> {
    match schema {
        Value::Bool(true) => return Ok(()),
        Value::Bool(false) => return Err(format!("{}: schema false rejects any value", path)),
        Value::Object(map) => {
            if let Some(reference) = map.get("$ref") {
                let reference = reference
                    .as_str()
                    .ok_or_else(|| format!("{}: $ref must be a string", path))?;
                let name = reference
                    .strip_prefix("#/$defs/")
                    .ok_or_else(|| format!("{}: unsupported $ref `{}`", path, reference))?;
                let def = root
                    .get("$defs")
                    .and_then(|defs| defs.get(name))
                    .ok_or_else(|| format!("{}: unresolved $ref `{}`", path, reference))?;
                validate_node(def, instance, root, path)?;
            }
            if let Some(type_spec) = map.get("type") {
                check_type(type_spec, instance, path)?;
            }
            if let Some(expected) = map.get("const") {
                if instance != expected {
                    return Err(format!(
                        "{}: value {} does not equal const {}",
                        path,
                        render(instance),
                        render(expected)
                    ));
                }
            }
            if let Some(Value::Array(options)) = map.get("enum") {
                if !options.iter().any(|option| option == instance) {
                    return Err(format!(
                        "{}: value {} is not in enum",
                        path,
                        render(instance)
                    ));
                }
            } else if map.contains_key("enum") {
                return Err(format!("{}: enum must be an array", path));
            }
            if let Some(Value::Array(required)) = map.get("required") {
                if let Value::Object(obj) = instance {
                    for key in required {
                        let key = key
                            .as_str()
                            .ok_or_else(|| format!("{}: required entries must be strings", path))?;
                        if !obj.contains_key(key) {
                            return Err(format!("{}: missing required property `{}`", path, key));
                        }
                    }
                }
            } else if map.contains_key("required") {
                return Err(format!("{}: required must be an array", path));
            }
            if let Some(Value::Object(properties)) = map.get("properties") {
                if let Value::Object(obj) = instance {
                    for (name, sub) in properties {
                        if let Some(value) = obj.get(name) {
                            validate_node(sub, value, root, &format!("{}.{}", path, name))?;
                        }
                    }
                }
            } else if map.contains_key("properties") {
                return Err(format!("{}: properties must be an object", path));
            }
            if let Some(ap) = map.get("additionalProperties") {
                if let Value::Object(obj) = instance {
                    let allowed = match map.get("properties") {
                        Some(Value::Object(props)) => Some(props),
                        _ => None,
                    };
                    match ap {
                        Value::Bool(false) => {
                            for key in obj.keys() {
                                let declared = allowed.is_some_and(|props| props.contains_key(key));
                                if !declared {
                                    return Err(format!(
                                        "{}: additional property `{}` is not allowed",
                                        path, key
                                    ));
                                }
                            }
                        }
                        Value::Bool(true) => {}
                        other => {
                            for (key, value) in obj {
                                if allowed.is_some_and(|props| props.contains_key(key)) {
                                    continue;
                                }
                                validate_node(other, value, root, &format!("{}.{}", path, key))?;
                            }
                        }
                    }
                }
            }
            if let Some(items) = map.get("items") {
                if let Value::Array(values) = instance {
                    for (index, value) in values.iter().enumerate() {
                        validate_node(items, value, root, &format!("{}[{}]", path, index))?;
                    }
                }
            }
            if let Value::Array(values) = instance {
                if let Some(min) = map.get("minItems").and_then(Value::as_i64) {
                    if (values.len() as i64) < min {
                        return Err(format!(
                            "{}: array has {} items, minimum is {}",
                            path,
                            values.len(),
                            min
                        ));
                    }
                }
                if let Some(max) = map.get("maxItems").and_then(Value::as_i64) {
                    if (values.len() as i64) > max {
                        return Err(format!(
                            "{}: array has {} items, maximum is {}",
                            path,
                            values.len(),
                            max
                        ));
                    }
                }
            }
            if let Value::String(text) = instance {
                if let Some(min) = map.get("minLength").and_then(Value::as_i64) {
                    if (text.chars().count() as i64) < min {
                        return Err(format!(
                            "{}: string length {} is below minimum {}",
                            path,
                            text.chars().count(),
                            min
                        ));
                    }
                }
            }
            if let Some(one_of) = map.get("oneOf") {
                let branches = one_of
                    .as_array()
                    .ok_or_else(|| format!("{}: oneOf must be an array", path))?;
                let mut matched = 0usize;
                let mut first_error: Option<String> = None;
                for branch in branches {
                    match validate_node(branch, instance, root, path) {
                        Ok(()) => matched += 1,
                        Err(error) => {
                            if first_error.is_none() {
                                first_error = Some(error);
                            }
                        }
                    }
                }
                if matched == 0 {
                    return Err(format!(
                        "{}: matched no oneOf branch ({})",
                        path,
                        first_error.unwrap_or_else(|| "no branch detail".to_string())
                    ));
                }
                if matched > 1 {
                    return Err(format!(
                        "{}: matched {} oneOf branches, expected exactly one",
                        path, matched
                    ));
                }
            }
            if let Some(not) = map.get("not") {
                if validate_node(not, instance, root, path).is_ok() {
                    return Err(format!("{}: value matched a forbidden `not` schema", path));
                }
            }
            Ok(())
        }
        other => Err(format!(
            "{}: schema node must be an object or boolean, found {}",
            path,
            type_name(other)
        )),
    }
}

fn render(value: &Value) -> String {
    match themis_tir::canonical_json(value) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).to_string(),
        Err(_) => "<unrenderable>".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_schema_loads_and_rejects_unknown_keyword() {
        let schema = embedded();
        assert_eq!(
            schema.root().get("$schema").and_then(Value::as_str),
            Some(DIALECT)
        );
        let bad = Schema {
            root: parse_json_strict(br#"{"type":"string","pattern":"x"}"#).unwrap(),
        };
        let err = bad.validate(&Value::String("x".to_string())).unwrap_err();
        assert!(
            err.contains("unsupported schema keyword `pattern`"),
            "{}",
            err
        );
    }

    #[test]
    fn integer_type_rejects_bool_and_string() {
        let schema = Schema {
            root: parse_json_strict(br#"{"type":"integer"}"#).unwrap(),
        };
        assert!(schema.validate(&Value::Int(1)).is_ok());
        assert!(schema.validate(&Value::Bool(true)).is_err());
        assert!(schema.validate(&Value::String("1".to_string())).is_err());
    }
}
