use std::collections::BTreeMap;

use crate::error::CanonicalizationError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Value::Object(map) => Some(map),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(map) => map.get(key),
            _ => None,
        }
    }
}

pub fn parse_json_strict(data: &[u8]) -> Result<Value, CanonicalizationError> {
    let text = std::str::from_utf8(data)
        .map_err(|_| CanonicalizationError("document is not valid UTF-8".to_string()))?;
    let mut parser = Parser {
        text,
        position: 0,
        depth: 0,
    };
    parser.skip_whitespace();
    let value = parser.parse_value()?;
    parser.skip_whitespace();
    if parser.position != parser.text.len() {
        return Err(CanonicalizationError(
            "trailing content after JSON value".to_string(),
        ));
    }
    Ok(value)
}

struct Parser<'a> {
    text: &'a str,
    position: usize,
    /// Current array/object nesting depth. The strict parser is recursive, so
    /// untrusted input must be bounded before it can exhaust the native stack.
    depth: usize,
}

impl<'a> Parser<'a> {
    /// Maximum accepted array/object nesting depth. A deeper document is a
    /// deterministic parse error, never a stack overflow.
    pub const MAX_DEPTH: usize = 256;

    fn bytes(&self) -> &'a [u8] {
        self.text.as_bytes()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes().get(self.position).copied()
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

    fn parse_value(&mut self) -> Result<Value, CanonicalizationError> {
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => Ok(Value::String(self.parse_string()?)),
            Some(b't') => {
                self.expect_bytes(b"true")?;
                Ok(Value::Bool(true))
            }
            Some(b'f') => {
                self.expect_bytes(b"false")?;
                Ok(Value::Bool(false))
            }
            Some(b'n') => {
                self.expect_bytes(b"null")?;
                Ok(Value::Null)
            }
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(CanonicalizationError("invalid JSON value".to_string())),
            None => Err(CanonicalizationError(
                "unexpected end of JSON input".to_string(),
            )),
        }
    }

    fn expect_bytes(&mut self, expected: &[u8]) -> Result<(), CanonicalizationError> {
        let end = self.position + expected.len();
        if end <= self.bytes().len() && &self.bytes()[self.position..end] == expected {
            self.position = end;
            Ok(())
        } else {
            Err(CanonicalizationError("invalid JSON literal".to_string()))
        }
    }

    fn parse_number(&mut self) -> Result<Value, CanonicalizationError> {
        let start = self.position;
        if self.peek() == Some(b'-') {
            self.position += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.position += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(CanonicalizationError(
                        "leading zero in JSON number".to_string(),
                    ));
                }
            }
            Some(b'1'..=b'9') => {
                self.position += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.position += 1;
                }
            }
            _ => return Err(CanonicalizationError("invalid JSON number".to_string())),
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err(CanonicalizationError(
                "floating-point numbers are not JSON numbers in TIR schema 0.0.9; Float values are canonical decimal strings".to_string(),
            ));
        }
        let token = &self.text[start..self.position];
        token.parse::<i64>().map(Value::Int).map_err(|_| {
            CanonicalizationError(format!("integer {} is outside the i64 range", token))
        })
    }

    fn parse_array(&mut self) -> Result<Value, CanonicalizationError> {
        if self.depth >= Self::MAX_DEPTH {
            return Err(CanonicalizationError(format!(
                "JSON nesting depth exceeds the limit of {}",
                Self::MAX_DEPTH
            )));
        }
        self.depth += 1;
        self.position += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.position += 1;
            self.depth -= 1;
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
                    self.depth -= 1;
                    return Ok(Value::Array(items));
                }
                _ => {
                    return Err(CanonicalizationError(
                        "expected ',' or ']' in JSON array".to_string(),
                    ))
                }
            }
        }
    }

    fn parse_object(&mut self) -> Result<Value, CanonicalizationError> {
        if self.depth >= Self::MAX_DEPTH {
            return Err(CanonicalizationError(format!(
                "JSON nesting depth exceeds the limit of {}",
                Self::MAX_DEPTH
            )));
        }
        self.depth += 1;
        self.position += 1;
        let mut map = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.position += 1;
            self.depth -= 1;
            return Ok(Value::Object(map));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(CanonicalizationError(
                    "expected string object key".to_string(),
                ));
            }
            let key = self.parse_string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(CanonicalizationError(
                    "expected ':' after object key".to_string(),
                ));
            }
            self.position += 1;
            self.skip_whitespace();
            let value = self.parse_value()?;
            if map.contains_key(&key) {
                return Err(CanonicalizationError(format!(
                    "duplicate object key: {}",
                    key
                )));
            }
            map.insert(key, value);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.position += 1;
                }
                Some(b'}') => {
                    self.position += 1;
                    self.depth -= 1;
                    return Ok(Value::Object(map));
                }
                _ => {
                    return Err(CanonicalizationError(
                        "expected ',' or '}' in JSON object".to_string(),
                    ))
                }
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, CanonicalizationError> {
        self.position += 1;
        let mut out = String::new();
        loop {
            let byte = self
                .peek()
                .ok_or_else(|| CanonicalizationError("unterminated JSON string".to_string()))?;
            if byte == b'"' {
                self.position += 1;
                return Ok(out);
            }
            if byte == b'\\' {
                self.position += 1;
                let escape = self
                    .peek()
                    .ok_or_else(|| CanonicalizationError("unterminated JSON escape".to_string()))?;
                self.position += 1;
                match escape {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{08}'),
                    b'f' => out.push('\u{0c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if self.peek() != Some(b'\\') {
                                return Err(CanonicalizationError(
                                    "lone surrogate in string".to_string(),
                                ));
                            }
                            self.position += 1;
                            if self.peek() != Some(b'u') {
                                return Err(CanonicalizationError(
                                    "lone surrogate in string".to_string(),
                                ));
                            }
                            self.position += 1;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(CanonicalizationError(
                                    "lone surrogate in string".to_string(),
                                ));
                            }
                            let combined = 0x10000
                                + (((code as u32) - 0xD800) << 10)
                                + ((low as u32) - 0xDC00);
                            let ch = char::from_u32(combined).ok_or_else(|| {
                                CanonicalizationError(
                                    "invalid surrogate pair in string".to_string(),
                                )
                            })?;
                            out.push(ch);
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err(CanonicalizationError(
                                "lone surrogate in string".to_string(),
                            ));
                        } else {
                            let ch = char::from_u32(code as u32).ok_or_else(|| {
                                CanonicalizationError(
                                    "invalid unicode escape in string".to_string(),
                                )
                            })?;
                            out.push(ch);
                        }
                    }
                    _ => {
                        return Err(CanonicalizationError(
                            "invalid JSON string escape".to_string(),
                        ))
                    }
                }
            } else if byte < 0x20 {
                return Err(CanonicalizationError(
                    "unescaped control character in string".to_string(),
                ));
            } else {
                let ch = self.text[self.position..]
                    .chars()
                    .next()
                    .ok_or_else(|| CanonicalizationError("unterminated JSON string".to_string()))?;
                self.position += ch.len_utf8();
                out.push(ch);
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, CanonicalizationError> {
        if self.position + 4 > self.bytes().len() {
            return Err(CanonicalizationError(
                "short unicode escape in string".to_string(),
            ));
        }
        let mut value: u16 = 0;
        for _ in 0..4 {
            let byte = self.bytes()[self.position];
            let digit = match byte {
                b'0'..=b'9' => (byte - b'0') as u16,
                b'a'..=b'f' => (byte - b'a' + 10) as u16,
                b'A'..=b'F' => (byte - b'A' + 10) as u16,
                _ => {
                    return Err(CanonicalizationError(
                        "invalid unicode escape in string".to_string(),
                    ))
                }
            };
            value = (value << 4) | digit;
            self.position += 1;
        }
        Ok(value)
    }
}
