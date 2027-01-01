// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Lexer-backed token helpers shared by the compiler-symbol path and the
//! tolerant (incomplete-source) scanner.

use themis_lexer::{lex, TokenKind};

/// Identifiers that the grammar also accepts in identifier position for the
/// pre-v1.1 compatibility corpus (mirrors `LEGACY_KEYWORD_IDENTS` in the
/// parser). The tolerant scanner treats them as name tokens.
pub const LEGACY_KEYWORD_IDENTS: [&str; 5] = ["arena", "task", "timeout", "seconds", "audit"];

/// Closed keyword allowlist of grammar v1.1 (mirrors `KEYWORDS` in the
/// lexer). Kept here for completion, since the lexer constant is private.
pub const KEYWORDS: [&str; 125] = [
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

/// Predeclared core functions of THEMIS-LANG-LDS-001 section 4.5. The type
/// checker keeps its lookup table private, so the editor-facing signature and
/// completion table mirrors the seventeen names for hover/completion only;
/// it carries no checking semantics.
pub const BUILTINS: [(&str, &str); 17] = [
    ("text_len", "fn text_len(Text) -> Int"),
    ("text_byte_at", "fn text_byte_at(Text, Int) -> Option<Int>"),
    (
        "text_slice",
        "fn text_slice(Text, Int, Int, Allocator) -> Option<Text>",
    ),
    (
        "text_concat",
        "fn text_concat(Text, Text, Allocator) -> Text",
    ),
    ("bytes_len", "fn bytes_len(Bytes) -> Int"),
    ("bytes_get", "fn bytes_get(Bytes, Int) -> Option<Int>"),
    (
        "bytes_slice",
        "fn bytes_slice(Bytes, Int, Int, Allocator) -> Option<Bytes>",
    ),
    (
        "bytes_concat",
        "fn bytes_concat(Bytes, Bytes, Allocator) -> Bytes",
    ),
    (
        "bytes_from_text",
        "fn bytes_from_text(Text, Allocator) -> Bytes",
    ),
    (
        "text_from_bytes",
        "fn text_from_bytes(Bytes, Allocator) -> Text",
    ),
    ("byte_text", "fn byte_text(Int, Allocator) -> Option<Text>"),
    ("int_xor", "fn int_xor(Int, Int) -> Int"),
    ("int_and", "fn int_and(Int, Int) -> Int"),
    ("int_or", "fn int_or(Int, Int) -> Int"),
    ("int_not", "fn int_not(Int) -> Int"),
    ("int_shl", "fn int_shl(Int, Int) -> Int"),
    ("int_shr", "fn int_shr(Int, Int) -> Int"),
];

#[derive(Debug, Clone)]
pub struct Tok {
    pub kind: TokenKind,
    pub text: String,
    pub start: usize,
    pub end: usize,
    pub line: u64,
}

impl Tok {
    pub fn is_keyword(&self, keyword: &str) -> bool {
        self.kind == TokenKind::Keyword && self.text == keyword
    }
}

/// Tokens with comments and newlines removed. Lexer diagnostics are ignored
/// here: the lexer still emits the surrounding tokens after a diagnostic,
/// which is what lets the tolerant scanner index incomplete or invalid text.
pub fn collect_tokens(text: &str, file: &str) -> Vec<Tok> {
    let output = lex(text.as_bytes(), file);
    output
        .tokens
        .into_iter()
        .filter(|token| !matches!(token.kind, TokenKind::Comment | TokenKind::Newline))
        .map(|token| Tok {
            kind: token.kind,
            text: token.text,
            start: token.span.start_byte as usize,
            end: token.span.end_byte as usize,
            line: token.span.start_line,
        })
        .collect()
}

/// True for tokens that can name a declaration or reference: identifiers plus
/// the legacy keyword identifiers accepted in identifier position.
pub fn name_like(tok: &Tok) -> bool {
    tok.kind == TokenKind::Ident
        || (tok.kind == TokenKind::Keyword && LEGACY_KEYWORD_IDENTS.contains(&tok.text.as_str()))
}

pub fn is_builtin(name: &str) -> Option<&'static str> {
    BUILTINS
        .iter()
        .find(|(builtin, _)| *builtin == name)
        .map(|(_, signature)| *signature)
}

/// Collapse runs of whitespace in `text[start..end]` to single spaces and cap
/// the result so hover text stays bounded.
pub fn normalized(text: &str, start: usize, end: usize) -> String {
    let start = start.min(text.len());
    let end = end.min(text.len()).max(start);
    let collapsed = text[start..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    truncate(&collapsed, 240)
}

pub fn truncate(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_string();
    }
    let mut out: String = value.chars().take(max_chars.saturating_sub(3)).collect();
    out.push_str("...");
    out
}

/// Byte offset of the first token at or after `from` whose text equals `text`.
/// `tokens` must be sorted by byte start.
pub fn token_index_at(tokens: &[Tok], start: usize) -> Option<usize> {
    tokens.iter().position(|tok| tok.start == start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyword_table_has_125_unique_entries() {
        let mut sorted = KEYWORDS.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(KEYWORDS.len(), 125);
        assert_eq!(sorted.len(), 125);
    }

    #[test]
    fn builtins_are_listed_once() {
        let mut names: Vec<&str> = BUILTINS.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 17);
        assert_eq!(is_builtin("text_len"), Some("fn text_len(Text) -> Int"));
        assert_eq!(is_builtin("nope"), None);
    }

    #[test]
    fn normalized_collapses_and_caps() {
        assert_eq!(normalized("fn  f ( )  ->  Int ", 0, 20), "fn f ( ) -> Int");
        assert!(normalized(&"x ".repeat(500), 0, 1000).ends_with("..."));
    }
}
