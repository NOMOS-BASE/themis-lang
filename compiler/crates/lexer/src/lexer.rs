// SPDX-License-Identifier: Apache-2.0

use crate::diagnostic::{Diagnostic, Remediation, RemediationSpan};
use crate::tokens::{LexOutput, Span, Token, TokenKind};

const KEYWORDS: [&str; 125] = [
    "module",
    "id",
    "generation",
    "aliasing",
    "tree_borrows",
    "low_level",
    "end",
    "export",
    "version",
    "fn",
    "record",
    "enum",
    "trait",
    "impl",
    "for",
    "capability",
    "grant",
    "at",
    "boundary",
    "requires",
    "attenuate",
    "audit",
    "read",
    "write",
    "call",
    "ffi",
    "const",
    "budget",
    "region",
    "arena",
    "alloc",
    "allocator",
    "let",
    "mut",
    "if",
    "then",
    "else",
    "match",
    "ret",
    "scope",
    "task",
    "join",
    "cancel",
    "checkpoint",
    "timeout",
    "milliseconds",
    "seconds",
    "fail_fast",
    "collect_all",
    "move",
    "borrow",
    "static",
    "linear",
    "atomic",
    "seq",
    "relaxed",
    "load",
    "store",
    "cas",
    "dispatch",
    "unload",
    "propagate",
    "convert_to",
    "panic",
    "invariant_violation",
    "resource_exhaustion",
    "explicit_abort",
    "termination",
    "abort",
    "unwind",
    "effects",
    "none",
    "memory_mutate",
    "filesystem",
    "network",
    "process_control",
    "clock",
    "random",
    "logging",
    "device",
    "environment",
    "task_control",
    "do",
    "true",
    "false",
    "unit",
    "not",
    "and",
    "or",
    "add",
    "sub",
    "mul",
    "div",
    "rem",
    "eq",
    "ne",
    "lt",
    "le",
    "gt",
    "ge",
    "array",
    "slice",
    "Int",
    "Float",
    "Bool",
    "Text",
    "Bytes",
    "Unit",
    "Allocator",
    "Region",
    "Result",
    "Option",
    "refine",
    "where",
    "secret",
    "dependent",
    "special",
    "detached",
    "handler",
    "declassify",
    "effect",
    "with",
    "perform",
    "resume",
    "return",
];

const EXCLUDED_KEYWORDS: [&str; 11] = [
    "macro",
    "implicit",
    "operator",
    "overload",
    "negative",
    "typelevel",
    "label",
    "taint",
    "spawn",
    "convert",
    "abbrev",
];

const INVALID_ESCAPE_EXPECTED: [&str; 2] = [
    "a valid u{HEX} escape (uppercase hex, 1-6 digits, no leading zeros, Unicode scalar value)",
    "the encoded literal u{75}{",
];

const INVALID_ESCAPE_CONSTRAINTS: [&str; 1] = [
    "string escape form DR-LDS-O03: printable ASCII 0x20..0x7E except double quote is literal; every other character is u{HEX} uppercase hex, 1-6 digits, no leading zeros, scalar value 0..10FFFF non-surrogate; literal u{ is u{75}{; no backslash escape",
];

const DISALLOWED_EXPECTED: [&str; 1] = ["( ) { } , : = -> . [ ] < >"];
const DISALLOWED_CONSTRAINTS: [&str; 1] =
    ["13-token punctuation allowlist; angle brackets only in type position"];

const NON_ASCII_EXPECTED: [&str; 1] = ["ASCII character (0x00 to 0x7F)"];
const NON_ASCII_CONSTRAINTS: [&str; 1] = ["source is ASCII-only"];

const EXCLUDED_EXPECTED: [&str; 1] = ["no production accepts this word; identifiers cannot use it"];
const EXCLUDED_CONSTRAINTS: [&str; 1] =
    ["reserved excluded-V1 word; excluded from IDENT and every keyword"];

const UNTERMINATED_EXPECTED: [&str; 1] = ["closing double quote before end of line"];
const UNTERMINATED_CONSTRAINTS: [&str; 1] = ["string literal has no newline inside"];

#[derive(Clone, Copy)]
struct Pos {
    byte: usize,
    line: u64,
    col: u64,
}

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    line: u64,
    col: u64,
    file: String,
    tokens: Vec<Token>,
    diagnostics: Vec<Diagnostic>,
}

pub fn lex(source: &[u8], file: &str) -> LexOutput {
    let mut lexer = Lexer {
        src: source,
        pos: 0,
        line: 1,
        col: 1,
        file: file.to_string(),
        tokens: Vec::new(),
        diagnostics: Vec::new(),
    };
    lexer.run();
    LexOutput {
        tokens: lexer.tokens,
        diagnostics: lexer.diagnostics,
    }
}

impl<'a> Lexer<'a> {
    fn run(&mut self) {
        while self.pos < self.src.len() {
            let byte = self.src[self.pos];
            match byte {
                b' ' | b'\t' | 0x0c => self.advance(),
                b'\n' => self.lex_newline(),
                b'\r' => {
                    if self.peek(1) == Some(b'\n') {
                        self.lex_newline();
                    } else {
                        self.lex_disallowed();
                    }
                }
                b'/' => {
                    if self.peek(1) == Some(b'/') {
                        self.lex_comment();
                    } else {
                        self.lex_disallowed();
                    }
                }
                b'"' => self.lex_string(),
                b'_' => {
                    let start = self.snapshot();
                    self.advance();
                    self.push_token(TokenKind::Wildcard, start);
                }
                b'A'..=b'Z' | b'a'..=b'z' => self.lex_word(),
                b'0'..=b'9' => self.lex_number(),
                b'(' => self.lex_punct(TokenKind::LParen, 1),
                b')' => self.lex_punct(TokenKind::RParen, 1),
                b'{' => self.lex_punct(TokenKind::LBrace, 1),
                b'}' => self.lex_punct(TokenKind::RBrace, 1),
                b',' => self.lex_punct(TokenKind::Comma, 1),
                b':' => self.lex_punct(TokenKind::Colon, 1),
                b'=' => self.lex_punct(TokenKind::Eq, 1),
                b'-' => {
                    if self.peek(1) == Some(b'>') {
                        self.lex_punct(TokenKind::Arrow, 2);
                    } else {
                        self.lex_disallowed();
                    }
                }
                b'.' => self.lex_punct(TokenKind::Dot, 1),
                b'[' => self.lex_punct(TokenKind::LBracket, 1),
                b']' => self.lex_punct(TokenKind::RBracket, 1),
                b'<' => self.lex_punct(TokenKind::Lt, 1),
                b'>' => self.lex_punct(TokenKind::Gt, 1),
                0x80..=0xff => self.lex_non_ascii(),
                _ => self.lex_disallowed(),
            }
        }
    }

    fn snapshot(&self) -> Pos {
        Pos {
            byte: self.pos,
            line: self.line,
            col: self.col,
        }
    }

    fn peek(&self, offset: usize) -> Option<u8> {
        self.src.get(self.pos + offset).copied()
    }

    fn advance(&mut self) {
        let byte = self.src[self.pos];
        self.pos += 1;
        if byte == b'\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
    }

    fn span_from(&self, start: Pos) -> Span {
        Span {
            file: self.file.clone(),
            start_byte: start.byte as u64,
            end_byte: self.pos as u64,
            start_line: start.line,
            start_col: start.col,
            end_line: self.line,
            end_col: self.col,
        }
    }

    fn slice_text(&self, start: usize, end: usize) -> String {
        String::from_utf8_lossy(&self.src[start..end]).into_owned()
    }

    fn push_token(&mut self, kind: TokenKind, start: Pos) {
        let span = self.span_from(start);
        let text = self.slice_text(start.byte, self.pos);
        self.tokens.push(Token { kind, text, span });
    }

    fn lex_punct(&mut self, kind: TokenKind, len: usize) {
        let start = self.snapshot();
        for _ in 0..len {
            self.advance();
        }
        self.push_token(kind, start);
    }

    fn lex_newline(&mut self) {
        let start = self.snapshot();
        if self.src[self.pos] == b'\r' {
            self.advance();
        }
        self.advance();
        self.push_token(TokenKind::Newline, start);
    }

    fn lex_comment(&mut self) {
        let start = self.snapshot();
        while self.pos < self.src.len() && self.src[self.pos] != b'\n' {
            self.advance();
        }
        self.push_token(TokenKind::Comment, start);
    }

    fn lex_word(&mut self) {
        let start = self.snapshot();
        while self.pos < self.src.len() && is_ident_continue(self.src[self.pos]) {
            self.advance();
        }
        let word = self.slice_text(start.byte, self.pos);
        let span = self.span_from(start);
        if KEYWORDS.contains(&word.as_str()) {
            self.tokens.push(Token {
                kind: TokenKind::Keyword,
                text: word,
                span,
            });
        } else if EXCLUDED_KEYWORDS.contains(&word.as_str()) {
            self.diagnostics.push(Diagnostic::new(
                "SYN-EXCLUDED-CONSTRUCT",
                span,
                strings(&EXCLUDED_EXPECTED),
                word,
                strings(&EXCLUDED_CONSTRAINTS),
                Vec::new(),
                None,
            ));
        } else {
            self.tokens.push(Token {
                kind: TokenKind::Ident,
                text: word,
                span,
            });
        }
    }

    fn lex_number(&mut self) {
        let start = self.snapshot();
        while self.pos < self.src.len()
            && (self.src[self.pos].is_ascii_digit() || self.src[self.pos] == b'_')
        {
            self.advance();
        }
        let is_float = self.pos + 1 < self.src.len()
            && self.src[self.pos] == b'.'
            && self.src[self.pos + 1].is_ascii_digit();
        if is_float {
            self.advance();
            while self.pos < self.src.len()
                && (self.src[self.pos].is_ascii_digit() || self.src[self.pos] == b'_')
            {
                self.advance();
            }
            self.push_token(TokenKind::Float, start);
        } else {
            self.push_token(TokenKind::Int, start);
        }
    }

    fn lex_string(&mut self) {
        let start = self.snapshot();
        self.advance();
        loop {
            if self.pos >= self.src.len() {
                let span = self.span_from(start);
                self.push_unterminated_string(span, "EOF");
                return;
            }
            let byte = self.src[self.pos];
            if byte == b'"' {
                self.advance();
                self.push_token(TokenKind::String, start);
                return;
            }
            if byte == b'\n' || byte == b'\r' {
                let span = self.span_from(start);
                self.push_unterminated_string(span, "end of line inside string");
                return;
            }
            if byte >= 0x80 {
                self.lex_non_ascii();
                continue;
            }
            if byte < 0x20 || byte == 0x7f {
                let cstart = self.snapshot();
                self.advance();
                let span = self.span_from(cstart);
                let actual = format!("byte 0x{:02X}", byte);
                self.push_invalid_escape(span, actual, false);
                continue;
            }
            if byte == b'u' && self.peek(1) == Some(b'{') {
                self.lex_escape();
                continue;
            }
            self.advance();
        }
    }

    fn lex_escape(&mut self) {
        let esc_start = self.snapshot();
        self.advance();
        self.advance();
        let inner_start = self.pos;
        let mut inner_end = self.pos;
        let mut closed = false;
        while self.pos < self.src.len() {
            let byte = self.src[self.pos];
            if byte == b'}' {
                inner_end = self.pos;
                self.advance();
                closed = true;
                break;
            }
            if byte == b'"' || byte == b'\n' || byte == b'\r' {
                inner_end = self.pos;
                break;
            }
            self.advance();
        }
        if !closed {
            inner_end = self.pos;
        }
        let inner = &self.src[inner_start..inner_end];
        if !closed || !valid_escape(inner) {
            let span = self.span_from(esc_start);
            let actual = self.slice_text(esc_start.byte, self.pos);
            let raw = actual == "u{";
            self.push_invalid_escape(span, actual, raw);
        }
    }

    fn lex_non_ascii(&mut self) {
        let start = self.snapshot();
        let byte = self.src[self.pos];
        self.advance();
        let span = self.span_from(start);
        let actual = format!("U+{:04X} byte 0x{:02X}", byte, byte);
        self.diagnostics.push(Diagnostic::new(
            "SYN-NON-ASCII-CHARACTER",
            span,
            strings(&NON_ASCII_EXPECTED),
            actual,
            strings(&NON_ASCII_CONSTRAINTS),
            Vec::new(),
            None,
        ));
    }

    fn lex_disallowed(&mut self) {
        let start = self.snapshot();
        let byte = self.src[self.pos];
        self.advance();
        let span = self.span_from(start);
        let actual = (byte as char).to_string();
        self.diagnostics.push(Diagnostic::new(
            "SYN-DISALLOWED-TOKEN",
            span,
            strings(&DISALLOWED_EXPECTED),
            actual,
            strings(&DISALLOWED_CONSTRAINTS),
            Vec::new(),
            None,
        ));
    }

    fn push_invalid_escape(&mut self, span: Span, actual: String, raw: bool) {
        let remediation = if raw {
            Some(Remediation {
                span: RemediationSpan {
                    start_byte: span.start_byte,
                    end_byte: span.end_byte,
                },
                replacement: "u{75}{".to_string(),
                applicability: "MaybeIncorrect".to_string(),
            })
        } else {
            None
        };
        self.diagnostics.push(Diagnostic::new(
            "SYN-INVALID-ESCAPE",
            span,
            strings(&INVALID_ESCAPE_EXPECTED),
            actual,
            strings(&INVALID_ESCAPE_CONSTRAINTS),
            Vec::new(),
            remediation,
        ));
    }

    fn push_unterminated_string(&mut self, span: Span, actual: &str) {
        let end = span.end_byte;
        let remediation = Some(Remediation {
            span: RemediationSpan {
                start_byte: end,
                end_byte: end,
            },
            replacement: "\"".to_string(),
            applicability: "MaybeIncorrect".to_string(),
        });
        self.diagnostics.push(Diagnostic::new(
            "SYN-UNTERMINATED-STRING",
            span,
            strings(&UNTERMINATED_EXPECTED),
            actual.to_string(),
            strings(&UNTERMINATED_CONSTRAINTS),
            Vec::new(),
            remediation,
        ));
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn is_ident_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn valid_escape(inner: &[u8]) -> bool {
    if inner == b"0" {
        return true;
    }
    if inner.is_empty() || inner.len() > 6 {
        return false;
    }
    let first = inner[0];
    if !((b'1'..=b'9').contains(&first) || (b'A'..=b'F').contains(&first)) {
        return false;
    }
    if !inner[1..]
        .iter()
        .all(|&b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
    {
        return false;
    }
    let mut value: u32 = 0;
    for &byte in inner {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'A'..=b'F' => byte - b'A' + 10,
            _ => return false,
        };
        value = value * 16 + u32::from(digit);
    }
    value <= 0x10FFFF && !(0xD800..=0xDFFF).contains(&value)
}
