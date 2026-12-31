// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Strict std-only JSON parser that records the exact raw source slice of
//! every value (needed for canonical TIR byte comparison).

use std::collections::BTreeMap;

use themis_tir::Value;

#[derive(Debug, Clone)]
pub enum J {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Arr(Vec<N>),
    Obj(Vec<(String, N)>),
}

#[derive(Debug, Clone)]
pub struct N {
    pub raw: String,
    pub j: J,
}

impl N {
    pub fn get(&self, key: &str) -> Option<&N> {
        match &self.j {
            J::Obj(entries) => entries
                .iter()
                .find(|(candidate, _)| candidate == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match &self.j {
            J::Str(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match &self.j {
            J::Int(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&Vec<N>> {
        match &self.j {
            J::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&Vec<(String, N)>> {
        match &self.j {
            J::Obj(entries) => Some(entries),
            _ => None,
        }
    }

    pub fn to_value(&self) -> Value {
        match &self.j {
            J::Null => Value::Null,
            J::Bool(value) => Value::Bool(*value),
            J::Int(value) => Value::Int(*value),
            J::Str(value) => Value::String(value.clone()),
            J::Arr(items) => Value::Array(items.iter().map(N::to_value).collect()),
            J::Obj(entries) => {
                let mut map = BTreeMap::new();
                for (key, value) in entries {
                    map.insert(key.clone(), value.to_value());
                }
                Value::Object(map)
            }
        }
    }
}

pub fn parse(input: &[u8]) -> Result<N, String> {
    let text = std::str::from_utf8(input).map_err(|_| "request is not valid UTF-8".to_string())?;
    let mut parser = Parser {
        text,
        pos: 0,
        depth: 0,
    };
    parser.skip_ws();
    let node = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != text.len() {
        return Err("trailing content after JSON value".to_string());
    }
    Ok(node)
}

struct Parser<'a> {
    text: &'a str,
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn bytes(&self) -> &'a [u8] {
        self.text.as_bytes()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes().get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(byte) = self.peek() {
            if matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<N, String> {
        let start = self.pos;
        let j = match self.peek() {
            Some(b'{') => self.parse_object()?,
            Some(b'[') => self.parse_array()?,
            Some(b'"') => J::Str(self.parse_string()?),
            Some(b't') => {
                self.expect_literal(b"true")?;
                J::Bool(true)
            }
            Some(b'f') => {
                self.expect_literal(b"false")?;
                J::Bool(false)
            }
            Some(b'n') => {
                self.expect_literal(b"null")?;
                J::Null
            }
            Some(b'-') | Some(b'0'..=b'9') => J::Int(self.parse_number()?),
            Some(_) => return Err("invalid JSON value".to_string()),
            None => return Err("unexpected end of JSON input".to_string()),
        };
        Ok(N {
            raw: self.text[start..self.pos].to_string(),
            j,
        })
    }

    fn expect_literal(&mut self, expected: &[u8]) -> Result<(), String> {
        let end = self.pos + expected.len();
        if end <= self.bytes().len() && &self.bytes()[self.pos..end] == expected {
            self.pos = end;
            Ok(())
        } else {
            Err("invalid JSON literal".to_string())
        }
    }

    fn parse_number(&mut self) -> Result<i64, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err("leading zero in JSON number".to_string());
                }
            }
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err("invalid JSON number".to_string()),
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err("JSON numbers must be integers".to_string());
        }
        let token = &self.text[start..self.pos];
        token
            .parse::<i64>()
            .map_err(|_| "integer is outside the i64 range".to_string())
    }

    fn enter(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > 256 {
            return Err("JSON nesting depth limit exceeded".to_string());
        }
        Ok(())
    }

    fn parse_array(&mut self) -> Result<J, String> {
        self.enter()?;
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(J::Arr(items));
        }
        loop {
            self.skip_ws();
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(J::Arr(items));
                }
                _ => return Err("expected ',' or ']' in JSON array".to_string()),
            }
        }
    }

    fn parse_object(&mut self) -> Result<J, String> {
        self.enter()?;
        self.pos += 1;
        let mut entries: Vec<(String, N)> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(J::Obj(entries));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err("expected string object key".to_string());
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err("expected ':' after object key".to_string());
            }
            self.pos += 1;
            self.skip_ws();
            let value = self.parse_value()?;
            if entries.iter().any(|(existing, _)| existing == &key) {
                return Err(format!("duplicate object key: {}", key));
            }
            entries.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(J::Obj(entries));
                }
                _ => return Err("expected ',' or '}' in JSON object".to_string()),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            let byte = match self.peek() {
                Some(byte) => byte,
                None => return Err("unterminated JSON string".to_string()),
            };
            if byte == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if byte == b'\\' {
                self.pos += 1;
                let escape = match self.peek() {
                    Some(byte) => byte,
                    None => return Err("unterminated JSON escape".to_string()),
                };
                self.pos += 1;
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
                                return Err("lone surrogate in string".to_string());
                            }
                            self.pos += 1;
                            if self.peek() != Some(b'u') {
                                return Err("lone surrogate in string".to_string());
                            }
                            self.pos += 1;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err("lone surrogate in string".to_string());
                            }
                            let combined = 0x10000
                                + (((code as u32) - 0xD800) << 10)
                                + ((low as u32) - 0xDC00);
                            let ch = char::from_u32(combined)
                                .ok_or_else(|| "invalid surrogate pair in string".to_string())?;
                            out.push(ch);
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err("lone surrogate in string".to_string());
                        } else {
                            let ch = char::from_u32(code as u32)
                                .ok_or_else(|| "invalid unicode escape in string".to_string())?;
                            out.push(ch);
                        }
                    }
                    _ => return Err("invalid JSON string escape".to_string()),
                }
            } else if byte < 0x20 {
                return Err("unescaped control character in string".to_string());
            } else {
                let ch = self.text[self.pos..]
                    .chars()
                    .next()
                    .ok_or_else(|| "unterminated JSON string".to_string())?;
                self.pos += ch.len_utf8();
                out.push(ch);
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.bytes().len() {
            return Err("short unicode escape in string".to_string());
        }
        let mut value: u16 = 0;
        for _ in 0..4 {
            let byte = self.bytes()[self.pos];
            let digit = match byte {
                b'0'..=b'9' => (byte - b'0') as u16,
                b'a'..=b'f' => (byte - b'a' + 10) as u16,
                b'A'..=b'F' => (byte - b'A' + 10) as u16,
                _ => return Err("invalid unicode escape in string".to_string()),
            };
            value = (value << 4) | digit;
            self.pos += 1;
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_raw_and_rejects_duplicates() {
        let node = parse(br#" {"a": 1, "b": [true, null, "x"]} "#).unwrap();
        assert_eq!(node.raw, r#"{"a": 1, "b": [true, null, "x"]}"#);
        assert_eq!(node.get("a").unwrap().raw, "1");
        assert!(parse(br#"{"a":1,"a":2}"#).is_err());
    }

    #[test]
    fn rejects_trailing_and_floats() {
        assert!(parse(br#"{"a":1} x"#).is_err());
        assert!(parse(br#"{"a":1.5}"#).is_err());
        assert!(parse(br#"{"a":1e2}"#).is_err());
        assert!(parse(br#"{"a":01}"#).is_err());
        assert!(parse(b"").is_err());
    }

    #[test]
    fn string_escapes_decode() {
        let node = parse(br#""a\n\u0041\ud83d\ude00""#).unwrap();
        assert_eq!(node.as_str(), Some("a\nA\u{1f600}"));
        assert!(parse(br#""\ud800""#).is_err());
    }
}
