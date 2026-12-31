use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(map) => map.get(key),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Int(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&BTreeMap<String, Json>> {
        match self {
            Json::Obj(map) => Some(map),
            _ => None,
        }
    }
}

pub fn obj(entries: Vec<(&str, Json)>) -> Json {
    let mut map = BTreeMap::new();
    for (key, value) in entries {
        map.insert(key.to_string(), value);
    }
    Json::Obj(map)
}

pub fn arr(items: Vec<Json>) -> Json {
    Json::Arr(items)
}

pub fn str_(value: &str) -> Json {
    Json::Str(value.to_string())
}

pub fn int_(value: i64) -> Json {
    Json::Int(value)
}

pub fn parse(input: &str) -> Result<Json, String> {
    let mut parser = Parser { src: input, pos: 0 };
    parser.skip_ws();
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.src.len() {
        return Err(format!("trailing content at byte {}", parser.pos));
    }
    Ok(value)
}

pub fn to_jcs(value: &Json) -> String {
    try_to_jcs(value).expect("non-finite number in canonical JSON")
}

pub fn try_to_jcs(value: &Json) -> Result<String, String> {
    let mut out = String::new();
    write_jcs(value, &mut out)?;
    Ok(out)
}

fn is_measured_threshold_row(map: &BTreeMap<String, Json>) -> bool {
    let is_row = map.contains_key("metric")
        && map.contains_key("operator")
        && map.contains_key("threshold")
        && map.contains_key("outcome");
    let metric = map.get("metric").and_then(Json::as_str);
    is_row && matches!(metric, Some("build_time") | Some("verification_cost"))
}

/// Remove every object member named `measured` recursively, and the value of
/// threshold rows for measured-class metrics (wall-clock values are excluded
/// from the deterministic report content).
pub fn strip_measured(value: &Json) -> Json {
    match value {
        Json::Obj(map) => {
            let measured_row = is_measured_threshold_row(map);
            let mut out = BTreeMap::new();
            for (key, val) in map {
                if key == "measured" || (measured_row && key == "value") {
                    continue;
                }
                out.insert(key.clone(), strip_measured(val));
            }
            Json::Obj(out)
        }
        Json::Arr(items) => Json::Arr(items.iter().map(strip_measured).collect()),
        other => other.clone(),
    }
}

fn write_jcs(value: &Json, out: &mut String) -> Result<(), String> {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Int(number) => out.push_str(&number.to_string()),
        Json::Num(number) => write_es6_number(*number, out)?,
        Json::Str(text) => write_string(text, out),
        Json::Arr(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_jcs(item, out)?;
            }
            out.push(']');
        }
        Json::Obj(map) => {
            out.push('{');
            for (index, (key, val)) in map.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_string(key, out);
                out.push(':');
                write_jcs(val, out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

fn write_es6_number(value: f64, out: &mut String) -> Result<(), String> {
    if !value.is_finite() {
        return Err(format!("non-finite number in canonical JSON: {}", value));
    }
    if value == 0.0 {
        out.push('0');
        return Ok(());
    }
    if value < 0.0 {
        out.push('-');
    }
    let mag = value.abs();
    let sci = format!("{:e}", mag);
    let (mantissa, exp_text) = sci
        .split_once('e')
        .ok_or_else(|| format!("malformed scientific notation '{}'", sci))?;
    let exp: i32 = exp_text
        .parse()
        .map_err(|_| format!("malformed exponent in '{}'", sci))?;
    let digits: String = mantissa.chars().filter(|ch| *ch != '.').collect();
    let k = digits.len() as i32;
    let n = exp + 1;

    if k <= n && n <= 21 {
        out.push_str(&digits);
        for _ in 0..(n - k) {
            out.push('0');
        }
    } else if 0 < n && n <= 21 {
        let split = n as usize;
        out.push_str(&digits[..split]);
        out.push('.');
        out.push_str(&digits[split..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        for _ in 0..(-n) {
            out.push('0');
        }
        out.push_str(&digits);
    } else if k == 1 {
        out.push_str(&digits);
        write_exponent(n - 1, out);
    } else {
        out.push_str(&digits[..1]);
        out.push('.');
        out.push_str(&digits[1..]);
        write_exponent(n - 1, out);
    }
    Ok(())
}

fn write_exponent(exp: i32, out: &mut String) {
    out.push('e');
    if exp >= 0 {
        out.push('+');
    } else {
        out.push('-');
    }
    out.push_str(&exp.unsigned_abs().to_string());
}

fn write_string(value: &str, out: &mut String) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek() {
            if matches!(ch, ' ' | '\t' | '\n' | '\r') {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        let ch = match self.peek() {
            Some(ch) => ch,
            None => return Err("unexpected end of input".to_string()),
        };
        match ch {
            '{' => self.parse_object(),
            '[' => self.parse_array(),
            '"' => self.parse_string().map(Json::Str),
            't' => {
                self.expect_literal("true")?;
                Ok(Json::Bool(true))
            }
            'f' => {
                self.expect_literal("false")?;
                Ok(Json::Bool(false))
            }
            'n' => {
                self.expect_literal("null")?;
                Ok(Json::Null)
            }
            '-' | '0'..='9' => self.parse_number(),
            _ => Err(format!(
                "unexpected character '{}' at byte {}",
                ch, self.pos
            )),
        }
    }

    fn expect_literal(&mut self, literal: &str) -> Result<(), String> {
        if self.src[self.pos..].starts_with(literal) {
            self.pos += literal.len();
            Ok(())
        } else {
            Err(format!("expected {} at byte {}", literal, self.pos))
        }
    }

    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        match self.peek() {
            Some('0') => {
                self.pos += 1;
                if matches!(self.peek(), Some('0'..='9')) {
                    return Err(format!("leading zero in number at byte {}", start));
                }
            }
            Some('1'..='9') => {
                while matches!(self.peek(), Some('0'..='9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(format!("invalid number at byte {}", start)),
        }
        let mut is_float = false;
        if self.peek() == Some('.') {
            is_float = true;
            self.pos += 1;
            if !matches!(self.peek(), Some('0'..='9')) {
                return Err(format!("invalid fraction at byte {}", self.pos));
            }
            while matches!(self.peek(), Some('0'..='9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some('0'..='9')) {
                return Err(format!("invalid exponent at byte {}", self.pos));
            }
            while matches!(self.peek(), Some('0'..='9')) {
                self.pos += 1;
            }
        }
        let raw = &self.src[start..self.pos];
        if is_float {
            let value: f64 = raw
                .parse()
                .map_err(|_| format!("invalid number '{}' at byte {}", raw, start))?;
            if !value.is_finite() {
                return Err(format!("non-finite number '{}' at byte {}", raw, start));
            }
            Ok(Json::Num(value))
        } else {
            let value: i64 = raw
                .parse()
                .map_err(|_| format!("integer out of range '{}' at byte {}", raw, start))?;
            Ok(Json::Int(value))
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some('"') {
            return Err(format!("expected string at byte {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let ch = match self.advance() {
                Some(ch) => ch,
                None => return Err("unterminated string".to_string()),
            };
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let esc = match self.advance() {
                        Some(esc) => esc,
                        None => return Err("unterminated escape".to_string()),
                    };
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{08}'),
                        'f' => out.push('\u{0c}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let first = self.parse_hex4()?;
                            let code = if (0xD800..=0xDBFF).contains(&first) {
                                if self.advance() != Some('\\') || self.advance() != Some('u') {
                                    return Err("missing low surrogate".to_string());
                                }
                                let second = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&second) {
                                    return Err("invalid low surrogate".to_string());
                                }
                                0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                            } else if (0xDC00..=0xDFFF).contains(&first) {
                                return Err("unpaired low surrogate".to_string());
                            } else {
                                first
                            };
                            match char::from_u32(code) {
                                Some(ch) => out.push(ch),
                                None => return Err("invalid unicode scalar".to_string()),
                            }
                        }
                        _ => return Err(format!("invalid escape \\{}", esc)),
                    }
                }
                ch if (ch as u32) < 0x20 => {
                    return Err(format!("control character in string at byte {}", self.pos));
                }
                ch => out.push(ch),
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, String> {
        let mut value: u32 = 0;
        for _ in 0..4 {
            let ch = match self.advance() {
                Some(ch) => ch,
                None => return Err("short unicode escape".to_string()),
            };
            let digit = match ch {
                '0'..='9' => ch as u32 - '0' as u32,
                'a'..='f' => ch as u32 - 'a' as u32 + 10,
                'A'..='F' => ch as u32 - 'A' as u32 + 10,
                _ => return Err(format!("invalid hex digit '{}'", ch)),
            };
            value = value * 16 + digit;
        }
        Ok(value)
    }

    fn parse_array(&mut self) -> Result<Json, String> {
        self.pos += 1;
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            let value = self.parse_value()?;
            items.push(value);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some(']') => {
                    self.pos += 1;
                    return Ok(Json::Arr(items));
                }
                _ => return Err(format!("expected ',' or ']' at byte {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Json, String> {
        self.pos += 1;
        self.skip_ws();
        let mut map = BTreeMap::new();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(Json::Obj(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            if map.contains_key(&key) {
                return Err(format!("duplicate key '{}'", key));
            }
            self.skip_ws();
            if self.peek() != Some(':') {
                return Err(format!("expected ':' at byte {}", self.pos));
            }
            self.pos += 1;
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some('}') => {
                    self.pos += 1;
                    return Ok(Json::Obj(map));
                }
                _ => return Err(format!("expected ',' or '}}' at byte {}", self.pos)),
            }
        }
    }
}
