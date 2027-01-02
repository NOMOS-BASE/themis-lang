// SPDX-License-Identifier: Apache-2.0

//! Optional flat JSON resource configuration for `themis-run`.
//!
//! The file is a single JSON object with these optional keys:
//! `jobs`, `max_tasks`, `max_threads` (integer or `"auto"`), `memory_limit`
//! (string with MB/MiB/GB/GiB or integer MiB, or `"auto"`), `memory_metric`
//! (`"rss"`, `"footprint"`, or `"auto"`), `host_memory_preflight` (`"off"`,
//! `"warn"`, `"refuse"`, or `"auto"`), `cpu_budget` (duration string or
//! `"auto"`), and `cpu_rate_percent` (integer or `"auto"`).
//! Unknown keys, floats, arrays and nested objects are configuration errors
//! (`RES-E-CONFIG`, exit 2). Precedence is flags, then environment, then this
//! file, then the automatic policy.

use std::path::Path;

use crate::error::RunnerError;
use crate::policy::{
    parse_cpu_budget, parse_memory_limit, MemoryMetric, MemoryPreflight, Requested,
};

#[derive(Clone, Debug, PartialEq)]
enum ConfigValue {
    Str(String),
    Num(i64),
    Null,
}

fn config_error(message: impl Into<String>) -> RunnerError {
    RunnerError::usage("RES-E-CONFIG", message)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn expect(&mut self, byte: u8) -> Result<(), RunnerError> {
        self.skip_ws();
        if self.peek() == Some(byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(config_error(format!(
                "expected `{}` at byte {}",
                byte as char, self.pos
            )))
        }
    }

    fn parse_string(&mut self) -> Result<String, RunnerError> {
        self.expect(b'"')?;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let byte = self.bytes[self.pos];
            self.pos += 1;
            match byte {
                b'"' => return Ok(out),
                b'\\' => {
                    let Some(escape) = self.peek() else {
                        return Err(config_error("unterminated string escape"));
                    };
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err(config_error("truncated unicode escape"));
                            }
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                                .map_err(|_| config_error("invalid unicode escape"))?;
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| config_error("invalid unicode escape"))?;
                            let ch = char::from_u32(code)
                                .ok_or_else(|| config_error("invalid unicode scalar"))?;
                            out.push(ch);
                            self.pos += 4;
                        }
                        other => {
                            return Err(config_error(format!(
                                "unsupported string escape `\\{}`",
                                other as char
                            )))
                        }
                    }
                }
                byte if byte < 0x20 => {
                    return Err(config_error("control character in string"));
                }
                byte => {
                    // Copy a UTF-8 sequence as written; the file is read as
                    // text beforehand so invalid UTF-8 cannot reach here.
                    let start = self.pos - 1;
                    let mut end = self.pos;
                    if byte >= 0x80 {
                        while end < self.bytes.len() && self.bytes[end] >= 0x80 {
                            end += 1;
                        }
                        self.pos = end;
                    }
                    let piece = std::str::from_utf8(&self.bytes[start..end])
                        .map_err(|_| config_error("invalid UTF-8 in string"))?;
                    out.push_str(piece);
                }
            }
        }
        Err(config_error("unterminated string"))
    }

    fn parse_number(&mut self) -> Result<i64, RunnerError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.pos == digits_start {
            return Err(config_error(format!(
                "expected an integer number at byte {}",
                start
            )));
        }
        if matches!(self.peek(), Some(b'.') | Some(b'e') | Some(b'E')) {
            return Err(config_error(
                "fractional or exponent numbers are not accepted; use an integer",
            ));
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| config_error("invalid number"))?;
        text.parse::<i64>()
            .map_err(|_| config_error(format!("integer `{}` is out of range", text)))
    }

    fn parse_value(&mut self) -> Result<ConfigValue, RunnerError> {
        self.skip_ws();
        match self.peek() {
            Some(b'"') => Ok(ConfigValue::Str(self.parse_string()?)),
            Some(b'-') | Some(b'0'..=b'9') => Ok(ConfigValue::Num(self.parse_number()?)),
            Some(b'n') => {
                self.expect_word("null")?;
                Ok(ConfigValue::Null)
            }
            Some(b't') | Some(b'f') => Err(config_error(
                "boolean values are not accepted in a resource config",
            )),
            Some(b'[') | Some(b'{') => Err(config_error(
                "nested objects and arrays are not accepted in a resource config",
            )),
            Some(other) => Err(config_error(format!(
                "unexpected character `{}` at byte {}",
                other as char, self.pos
            ))),
            None => Err(config_error("unexpected end of config file")),
        }
    }

    fn expect_word(&mut self, word: &str) -> Result<(), RunnerError> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Ok(())
        } else {
            Err(config_error(format!("expected `{}`", word)))
        }
    }
}

fn parse_flat_object(text: &str) -> Result<Vec<(String, ConfigValue)>, RunnerError> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    parser.expect(b'{')?;
    let mut entries = Vec::new();
    parser.skip_ws();
    if parser.peek() == Some(b'}') {
        parser.pos += 1;
        parser.skip_ws();
        if parser.pos != parser.bytes.len() {
            return Err(config_error("trailing characters after the config object"));
        }
        return Ok(entries);
    }
    loop {
        parser.skip_ws();
        let key = parser.parse_string()?;
        parser.expect(b':')?;
        let value = parser.parse_value()?;
        entries.push((key, value));
        parser.skip_ws();
        match parser.peek() {
            Some(b',') => {
                parser.pos += 1;
            }
            Some(b'}') => {
                parser.pos += 1;
                break;
            }
            _ => {
                return Err(config_error(format!(
                    "expected `,` or `}}` at byte {}",
                    parser.pos
                )))
            }
        }
    }
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(config_error("trailing characters after the config object"));
    }
    Ok(entries)
}

fn u32_from_text(key: &str, value: &str, code: &'static str) -> Result<Option<u32>, RunnerError> {
    let trimmed = value.trim();
    if trimmed.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    let parsed: u32 = trimmed.parse().map_err(|_| {
        RunnerError::usage(
            code,
            format!(
                "config key `{}` expects an integer or \"auto\", found `{}`",
                key, value
            ),
        )
    })?;
    Ok(Some(parsed))
}

/// Parse the text of a resource config file into a `Requested` value.
pub fn parse_requested(text: &str) -> Result<Requested, RunnerError> {
    let entries = parse_flat_object(text)?;
    let mut requested = Requested::default();
    for (key, value) in entries {
        match key.as_str() {
            "memory_limit" => match value {
                ConfigValue::Null => {}
                ConfigValue::Str(text) => {
                    if text.trim().eq_ignore_ascii_case("auto") {
                        requested.memory_limit_bytes = None;
                    } else {
                        requested.memory_limit_bytes = Some(parse_memory_limit(&text)?);
                    }
                }
                ConfigValue::Num(mib) => {
                    if mib <= 0 {
                        return Err(config_error(
                            "config key `memory_limit` must be a positive number of MiB",
                        ));
                    }
                    let bytes = (mib as u64)
                        .checked_mul(1024 * 1024)
                        .ok_or_else(|| config_error("config key `memory_limit` overflows bytes"))?;
                    requested.memory_limit_bytes = Some(bytes);
                }
            },
            "jobs" => {
                requested.jobs = match value {
                    ConfigValue::Num(number) => Some(u32::try_from(number).map_err(|_| {
                        config_error("config key `jobs` is out of range")
                    })?),
                    ConfigValue::Str(text) => {
                        u32_from_text("jobs", &text, "RES-E-JOBS-RANGE")?
                    }
                    ConfigValue::Null => None,
                }
            }
            "max_tasks" => {
                requested.max_tasks = match value {
                    ConfigValue::Num(number) => Some(u32::try_from(number).map_err(|_| {
                        config_error("config key `max_tasks` is out of range")
                    })?),
                    ConfigValue::Str(text) => {
                        u32_from_text("max_tasks", &text, "RES-E-TASKS-RANGE")?
                    }
                    ConfigValue::Null => None,
                }
            }
            "max_threads" => {
                requested.max_threads = match value {
                    ConfigValue::Num(number) => Some(u32::try_from(number).map_err(|_| {
                        config_error("config key `max_threads` is out of range")
                    })?),
                    ConfigValue::Str(text) => {
                        u32_from_text("max_threads", &text, "RES-E-THREADS-RANGE")?
                    }
                    ConfigValue::Null => None,
                }
            }
            "memory_metric" => match value {
                ConfigValue::Null => {}
                ConfigValue::Str(text) => {
                    if text.trim().eq_ignore_ascii_case("auto") {
                        requested.memory_metric = None;
                    } else {
                        requested.memory_metric = Some(MemoryMetric::parse(&text).ok_or_else(
                            || {
                                config_error(format!(
                                    "config key `memory_metric` expects \"rss\" or \"footprint\", found `{}`",
                                    text
                                ))
                            },
                        )?);
                    }
                }
                ConfigValue::Num(_) => {
                    return Err(config_error(
                        "config key `memory_metric` must be a string: \"rss\", \"footprint\" or \"auto\"",
                    ))
                }
            },
            "host_memory_preflight" => match value {
                ConfigValue::Null => {}
                ConfigValue::Str(text) => {
                    if text.trim().eq_ignore_ascii_case("auto") {
                        requested.host_memory_preflight = None;
                    } else {
                        requested.host_memory_preflight = Some(
                            MemoryPreflight::parse(&text).ok_or_else(|| {
                                config_error(format!(
                                    "config key `host_memory_preflight` expects \"off\", \"warn\", \"refuse\" or \"auto\", found `{}`",
                                    text
                                ))
                            })?,
                        );
                    }
                }
                ConfigValue::Num(_) => {
                    return Err(config_error(
                        "config key `host_memory_preflight` must be a string: \"off\", \"warn\", \"refuse\" or \"auto\"",
                    ))
                }
            },
            "cpu_budget" => match value {
                ConfigValue::Null => {}
                ConfigValue::Str(text) => {
                    if text.trim().eq_ignore_ascii_case("auto") {
                        requested.cpu_budget_us = None;
                    } else {
                        requested.cpu_budget_us = Some(parse_cpu_budget(&text)?);
                    }
                }
                ConfigValue::Num(_) => {
                    return Err(config_error(
                        "config key `cpu_budget` must be a duration string such as \"30s\" or \"auto\"",
                    ))
                }
            },
            "cpu_rate_percent" => {
                requested.cpu_rate_percent = match value {
                    ConfigValue::Num(number) => Some(u32::try_from(number).map_err(|_| {
                        config_error("config key `cpu_rate_percent` is out of range")
                    })?),
                    ConfigValue::Str(text) => {
                        u32_from_text("cpu_rate_percent", &text, "RES-E-CPU-RATE-RANGE")?
                    }
                    ConfigValue::Null => None,
                }
            }
            other => {
                return Err(config_error(format!(
                    "unknown config key `{}`; allowed keys are memory_limit, memory_metric, host_memory_preflight, jobs, max_tasks, max_threads, cpu_budget, cpu_rate_percent",
                    other
                )))
            }
        }
    }
    Ok(requested)
}

/// Read and parse a resource config file.
pub fn load(path: &Path) -> Result<Requested, RunnerError> {
    let text = std::fs::read_to_string(path).map_err(|error| {
        RunnerError::usage(
            "RES-E-CONFIG",
            format!("cannot read resource config {}: {}", path.display(), error),
        )
    })?;
    parse_requested(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_supported_key() {
        let text = r#"{
            "memory_limit": "2GiB",
            "memory_metric": "rss",
            "host_memory_preflight": "refuse",
            "jobs": 4,
            "max_tasks": 16,
            "max_threads": "auto",
            "cpu_budget": "30s",
            "cpu_rate_percent": 50
        }"#;
        let requested = parse_requested(text).expect("config");
        assert_eq!(requested.memory_limit_bytes, Some(2 * 1024 * 1024 * 1024));
        assert_eq!(requested.memory_metric, Some(MemoryMetric::Rss));
        assert_eq!(
            requested.host_memory_preflight,
            Some(MemoryPreflight::Refuse)
        );
        assert_eq!(requested.jobs, Some(4));
        assert_eq!(requested.max_tasks, Some(16));
        assert_eq!(requested.max_threads, None);
        assert_eq!(requested.cpu_budget_us, Some(30_000_000));
        assert_eq!(requested.cpu_rate_percent, Some(50));
    }

    #[test]
    fn integer_memory_is_mib_and_null_means_unset() {
        let requested = parse_requested(r#"{"memory_limit": 512, "jobs": null}"#).expect("config");
        assert_eq!(requested.memory_limit_bytes, Some(512 * 1024 * 1024));
        assert_eq!(requested.jobs, None);
    }

    #[test]
    fn rejects_unknown_keys_bad_values_and_nested_shapes() {
        for (text, code) in [
            (r#"{"bogus": 1}"#, "RES-E-CONFIG"),
            (r#"{"jobs": 1.5}"#, "RES-E-CONFIG"),
            (r#"{"jobs": [1,2]}"#, "RES-E-CONFIG"),
            (r#"{"jobs": true}"#, "RES-E-CONFIG"),
            (r#"{"memory_limit": "12XB"}"#, "RES-E-MEMORY-FORMAT"),
            (r#"{"memory_metric": "resident"}"#, "RES-E-CONFIG"),
            (r#"{"memory_metric": 1}"#, "RES-E-CONFIG"),
            (r#"{"host_memory_preflight": "block"}"#, "RES-E-CONFIG"),
            (r#"{"host_memory_preflight": 1}"#, "RES-E-CONFIG"),
            (r#"{"host_memory_preflight": true}"#, "RES-E-CONFIG"),
            (r#"{"cpu_budget": "-1s"}"#, "RES-E-CPU-BUDGET-FORMAT"),
            ("[]", "RES-E-CONFIG"),
            ("not json", "RES-E-CONFIG"),
        ] {
            let error = parse_requested(text).expect_err("error");
            assert_eq!(error.code, code, "text {:?}", text);
            assert_eq!(error.exit_code, 2, "text {:?}", text);
        }
    }

    #[test]
    fn accepts_an_empty_object() {
        assert_eq!(parse_requested("{}").expect("config"), Requested::default());
    }

    #[test]
    fn host_memory_preflight_accepts_three_modes_auto_and_null() {
        for (text, expected) in [
            ("off", Some(MemoryPreflight::Off)),
            ("warn", Some(MemoryPreflight::Warn)),
            ("REFUSE", Some(MemoryPreflight::Refuse)),
            ("auto", None),
        ] {
            let config = format!(r#"{{"host_memory_preflight": "{}"}}"#, text);
            let requested = parse_requested(&config).expect("config");
            assert_eq!(
                requested.host_memory_preflight, expected,
                "value {:?}",
                text
            );
        }
        let requested = parse_requested(r#"{"host_memory_preflight": null}"#).expect("null config");
        assert_eq!(requested.host_memory_preflight, None);
        // The preflight mode is not a resource limit.
        let requested = parse_requested(r#"{"host_memory_preflight": "refuse"}"#).expect("config");
        assert!(!requested.is_explicit());
    }
}
