//! Bounded, deterministic JSON decoder for independent TIR verification.
//!
//! The decoder is self-contained (std-only) and enforces byte, depth, node,
//! instruction and type-nesting bounds before the document reaches the
//! structural or obligation checks. It never panics on arbitrary input.

use std::collections::BTreeMap;

use themis_tir::Value;

pub const MAX_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_DEPTH: usize = 128;
pub const MAX_NODES: usize = 500_000;
pub const MAX_INSTRUCTIONS: usize = 100_000;
pub const MAX_TYPE_NESTING: usize = 64;

const TYPE_KINDS: [&str; 22] = [
    "i64",
    "bool",
    "unit",
    "f64",
    "text",
    "bytes",
    "allocator",
    "region",
    "arena",
    "capability",
    "result",
    "option",
    "record",
    "enum",
    "tuple",
    "array",
    "slice",
    "linear",
    "atomic",
    "borrow",
    "fn",
    "param",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError {
    pub code: &'static str,
    pub message: String,
}

impl DecodeError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        DecodeError {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for DecodeError {}

/// Decode JSON bytes into the TIR `Value` model with explicit bounds.
pub fn decode_bounded(bytes: &[u8]) -> Result<Value, DecodeError> {
    if bytes.len() > MAX_BYTES {
        return Err(DecodeError::new(
            "VR-DECODE-BYTE-LIMIT",
            format!("input is {} bytes, limit is {}", bytes.len(), MAX_BYTES),
        ));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| DecodeError::new("VR-DECODE-JSON", "input is not valid UTF-8"))?;
    let mut parser = Parser {
        bytes: text.as_bytes(),
        position: 0,
        depth: 0,
        nodes: 0,
        allow_floats: false,
    };
    let value = parser.parse_value()?;
    parser.skip_whitespace();
    if parser.position != parser.bytes.len() {
        return Err(DecodeError::new(
            "VR-DECODE-JSON",
            "trailing content after JSON value",
        ));
    }
    Ok(value)
}

/// Syntax-only JSON check that ignores JSON floating-point tokens. Used by the
/// verifier to classify a valid-JSON float document as the canonical TIR-18
/// projection failure rather than a decoder syntax failure.
pub(crate) fn is_valid_json_with_floats(bytes: &[u8]) -> bool {
    if bytes.len() > MAX_BYTES {
        return false;
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut parser = Parser {
        bytes: text.as_bytes(),
        position: 0,
        depth: 0,
        nodes: 0,
        allow_floats: true,
    };
    if parser.parse_value().is_err() {
        return false;
    }
    parser.skip_whitespace();
    parser.position == parser.bytes.len()
}

/// Count function/region/block instructions and maximum type nesting.
pub fn check_document_bounds(document: &Value) -> Result<(), DecodeError> {
    let mut instructions: usize = 0;
    if let Some(functions) = document
        .get("module")
        .and_then(|module| module.get("functions"))
        .and_then(Value::as_array)
    {
        for function in functions {
            let Some(regions) = function.get("regions").and_then(Value::as_array) else {
                continue;
            };
            for region in regions {
                let Some(blocks) = region.get("blocks").and_then(Value::as_array) else {
                    continue;
                };
                for block in blocks {
                    if let Some(items) = block.get("instructions").and_then(Value::as_array) {
                        instructions = instructions.saturating_add(items.len());
                        if instructions > MAX_INSTRUCTIONS {
                            return Err(DecodeError::new(
                                "VR-DECODE-INSTRUCTIONS",
                                format!("instruction count exceeds limit {}", MAX_INSTRUCTIONS),
                            ));
                        }
                    }
                }
            }
        }
    }

    // Iterative walk keeps this safe on arbitrary programmatically built values.
    let mut stack: Vec<(&Value, usize)> = vec![(document, 0)];
    while let Some((value, depth)) = stack.pop() {
        match value {
            Value::Object(map) => {
                let kind = map.get("kind").and_then(Value::as_str);
                let is_type_object = kind.map(|kind| TYPE_KINDS.contains(&kind)).unwrap_or(false)
                    && !map.contains_key("id")
                    && !map.contains_key("symbol_id");
                let next_depth = if is_type_object {
                    let next = depth + 1;
                    if next > MAX_TYPE_NESTING {
                        return Err(DecodeError::new(
                            "VR-DECODE-TYPE-NESTING",
                            format!("type nesting exceeds limit {}", MAX_TYPE_NESTING),
                        ));
                    }
                    next
                } else {
                    depth
                };
                for child in map.values() {
                    stack.push((child, next_depth));
                }
            }
            Value::Array(items) => {
                for item in items {
                    stack.push((item, depth));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

struct Parser<'a> {
    bytes: &'a [u8],
    position: usize,
    depth: usize,
    nodes: usize,
    allow_floats: bool,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.position).copied()
    }

    fn json_error(&self, message: impl Into<String>) -> DecodeError {
        DecodeError::new("VR-DECODE-JSON", message)
    }

    fn skip_whitespace(&mut self) {
        while let Some(byte) = self.peek() {
            if matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
                self.position += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<Value, DecodeError> {
        self.nodes = self.nodes.saturating_add(1);
        if self.nodes > MAX_NODES {
            return Err(DecodeError::new(
                "VR-DECODE-NODES",
                format!("node count exceeds limit {}", MAX_NODES),
            ));
        }
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => Ok(Value::String(self.parse_string()?)),
            Some(b't') => {
                self.expect_literal(b"true")?;
                Ok(Value::Bool(true))
            }
            Some(b'f') => {
                self.expect_literal(b"false")?;
                Ok(Value::Bool(false))
            }
            Some(b'n') => {
                self.expect_literal(b"null")?;
                Ok(Value::Null)
            }
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(self.json_error("invalid JSON value")),
            None => Err(self.json_error("unexpected end of JSON input")),
        }
    }

    fn expect_literal(&mut self, expected: &[u8]) -> Result<(), DecodeError> {
        let end = self.position.saturating_add(expected.len());
        if end <= self.bytes.len() && &self.bytes[self.position..end] == expected {
            self.position = end;
            Ok(())
        } else {
            Err(self.json_error("invalid JSON literal"))
        }
    }

    fn parse_number(&mut self) -> Result<Value, DecodeError> {
        let start = self.position;
        if self.peek() == Some(b'-') {
            self.position += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.position += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(self.json_error("leading zero in JSON number"));
                }
            }
            Some(b'1'..=b'9') => {
                self.position += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.position += 1;
                }
            }
            _ => return Err(self.json_error("invalid JSON number")),
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            if !self.allow_floats {
                return Err(self.json_error("floating-point numbers are rejected"));
            }
            if self.peek() == Some(b'.') {
                self.position += 1;
                if !matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(self.json_error("invalid JSON fraction"));
                }
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.position += 1;
                }
            }
            if matches!(self.peek(), Some(b'e' | b'E')) {
                self.position += 1;
                if matches!(self.peek(), Some(b'+' | b'-')) {
                    self.position += 1;
                }
                if !matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(self.json_error("invalid JSON exponent"));
                }
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.position += 1;
                }
            }
            return Ok(Value::Null);
        }
        let token = std::str::from_utf8(&self.bytes[start..self.position])
            .map_err(|_| self.json_error("invalid number bytes"))?;
        token
            .parse::<i64>()
            .map(Value::Int)
            .map_err(|_| self.json_error("integer is outside the i64 range"))
    }

    fn parse_array(&mut self) -> Result<Value, DecodeError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.depth -= 1;
            return Err(DecodeError::new(
                "VR-DECODE-DEPTH",
                format!("JSON nesting exceeds limit {}", MAX_DEPTH),
            ));
        }
        let result = self.parse_array_inner();
        self.depth -= 1;
        result
    }

    fn parse_array_inner(&mut self) -> Result<Value, DecodeError> {
        self.position += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.position += 1;
            return Ok(Value::Array(items));
        }
        loop {
            self.skip_whitespace();
            items.push(self.parse_value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.position += 1;
                }
                Some(b']') => {
                    self.position += 1;
                    return Ok(Value::Array(items));
                }
                _ => return Err(self.json_error("expected ',' or ']' in JSON array")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Value, DecodeError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.depth -= 1;
            return Err(DecodeError::new(
                "VR-DECODE-DEPTH",
                format!("JSON nesting exceeds limit {}", MAX_DEPTH),
            ));
        }
        let result = self.parse_object_inner();
        self.depth -= 1;
        result
    }

    fn parse_object_inner(&mut self) -> Result<Value, DecodeError> {
        self.position += 1;
        let mut map: BTreeMap<String, Value> = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.position += 1;
            return Ok(Value::Object(map));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(self.json_error("expected string key in JSON object"));
            }
            let key = self.parse_string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(self.json_error("expected ':' after JSON object key"));
            }
            self.position += 1;
            let value = self.parse_value()?;
            if map.contains_key(&key) {
                return Err(self.json_error("duplicate object key"));
            }
            map.insert(key, value);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.position += 1;
                }
                Some(b'}') => {
                    self.position += 1;
                    return Ok(Value::Object(map));
                }
                _ => return Err(self.json_error("expected ',' or '}' in JSON object")),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, DecodeError> {
        self.position += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let Some(byte) = self.peek() else {
                return Err(self.json_error("unterminated JSON string"));
            };
            match byte {
                b'"' => {
                    self.position += 1;
                    return String::from_utf8(out)
                        .map_err(|_| self.json_error("invalid UTF-8 in JSON string"));
                }
                b'\\' => {
                    self.position += 1;
                    let Some(escape) = self.peek() else {
                        return Err(self.json_error("unterminated JSON escape"));
                    };
                    self.position += 1;
                    match escape {
                        b'"' => out.push(b'"'),
                        b'\\' => out.push(b'\\'),
                        b'/' => out.push(b'/'),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0c),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let code_unit = self.parse_hex4()?;
                            let scalar = if (0xD800..=0xDBFF).contains(&code_unit) {
                                if self.peek() != Some(b'\\') {
                                    return Err(
                                        self.json_error("lone high surrogate in JSON string")
                                    );
                                }
                                self.position += 1;
                                if self.peek() != Some(b'u') {
                                    return Err(
                                        self.json_error("lone high surrogate in JSON string")
                                    );
                                }
                                self.position += 1;
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(
                                        self.json_error("lone high surrogate in JSON string")
                                    );
                                }
                                let combined = 0x10000
                                    + (((code_unit as u32) - 0xD800) << 10)
                                    + ((low as u32) - 0xDC00);
                                char::from_u32(combined)
                                    .ok_or_else(|| self.json_error("invalid surrogate pair"))?
                            } else if (0xDC00..=0xDFFF).contains(&code_unit) {
                                return Err(self.json_error("lone low surrogate in JSON string"));
                            } else {
                                char::from_u32(code_unit as u32)
                                    .ok_or_else(|| self.json_error("invalid unicode escape"))?
                            };
                            let mut buffer = [0u8; 4];
                            out.extend_from_slice(scalar.encode_utf8(&mut buffer).as_bytes());
                        }
                        _ => return Err(self.json_error("invalid escape in JSON string")),
                    }
                }
                0x00..=0x1f => {
                    return Err(self.json_error("unescaped control character in JSON string"));
                }
                _ => {
                    out.push(byte);
                    self.position += 1;
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, DecodeError> {
        let mut value: u16 = 0;
        for _ in 0..4 {
            let Some(byte) = self.peek() else {
                return Err(self.json_error("unterminated unicode escape"));
            };
            self.position += 1;
            let digit = match byte {
                b'0'..=b'9' => (byte - b'0') as u16,
                b'a'..=b'f' => (byte - b'a' + 10) as u16,
                b'A'..=b'F' => (byte - b'A' + 10) as u16,
                _ => return Err(self.json_error("invalid hex digit in unicode escape")),
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }
}
