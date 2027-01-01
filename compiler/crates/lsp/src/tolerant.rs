// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Tolerant declaration scanner used when `themis_parser::parse_module`
//! rejects a document (incomplete source, missing `end`, lexical diagnostics
//! such as non-ASCII characters, ...).
//!
//! The scanner walks the lexer token stream and recovers the same declaration
//! hierarchy that `themis_parser::collect_symbols` would report for a complete
//! document: module, module items (export and `low_level` wrappers included),
//! record fields, enum variants, trait signatures, impl methods, generic
//! parameters, parameters and `let` locals. It is deliberately syntactic: a
//! block is bounded by matching `do`/`end` tokens, braces by matching
//! `{`/`}`, and statements without a closing block end at the logical line.
//! Recovered symbols carry `symbol_id = None`; `DocumentAnalysis::finish`
//! still assigns parent links and children in source order.

use std::collections::BTreeMap;

use themis_lexer::{Span, TokenKind};

use crate::analysis::{DocumentAnalysis, Origin, SymbolEntry};
use crate::position::{ByteRange, LineIndex};
use crate::tokens::{self, name_like, Tok};

const ITEM_KEYWORDS: [&str; 13] = [
    "module",
    "fn",
    "record",
    "enum",
    "trait",
    "impl",
    "capability",
    "grant",
    "const",
    "export",
    "low_level",
    "end",
    "effect",
];

const PARAM_MODIFIERS: [&str; 5] = ["move", "allocator", "grant", "region", "cancel"];

const CAPABILITY_CLASSES: [&str; 5] = ["filesystem", "network", "process_control", "ffi", "device"];

#[derive(Debug, Clone)]
struct Container {
    decl_start: usize,
    kind: &'static str,
    body_start: usize,
    end: usize,
    owner: Option<usize>,
}

struct Scanner<'a> {
    text: &'a str,
    tokens: &'a [Tok],
    symbols: Vec<SymbolEntry>,
    containers: Vec<Container>,
    do_end: BTreeMap<usize, usize>,
}

#[allow(clippy::too_many_arguments)]
fn push_symbol(
    symbols: &mut Vec<SymbolEntry>,
    name: &str,
    kind: &str,
    detail: String,
    name_range: ByteRange,
    full_range: ByteRange,
    parent: Option<usize>,
    type_name: Option<String>,
) -> usize {
    let index = symbols.len();
    symbols.push(SymbolEntry {
        name: name.to_string(),
        kind: kind.to_string(),
        detail: tokens::truncate(&detail, 240),
        name_range,
        full_range,
        parent,
        children: Vec::new(),
        symbol_id: None,
        type_name,
        record_fields: None,
    });
    index
}

pub fn build(
    uri: &str,
    file: &str,
    text: &str,
    lines: LineIndex,
    tokens: Vec<Tok>,
) -> DocumentAnalysis {
    let symbols = {
        let mut scanner = Scanner {
            text,
            tokens: &tokens,
            symbols: Vec::new(),
            containers: Vec::new(),
            do_end: BTreeMap::new(),
        };
        scanner.scan();
        scanner.symbols
    };
    DocumentAnalysis {
        uri: uri.to_string(),
        file: file.to_string(),
        text: text.to_string(),
        lines,
        origin: Origin::Tolerant,
        parsed: false,
        module_id: None,
        symbols,
        roots: Vec::new(),
        bindings: Vec::new(),
        tokens,
        decl_by_range: BTreeMap::new(),
    }
}

impl<'a> Scanner<'a> {
    fn token(&self, index: usize) -> Option<&'a Tok> {
        self.tokens.get(index)
    }

    fn is_keyword(&self, index: usize, keyword: &str) -> bool {
        self.token(index)
            .map(|token| token.is_keyword(keyword))
            .unwrap_or(false)
    }

    fn scan(&mut self) {
        // Match every `do` with its closing `end`.
        let mut stack: Vec<usize> = Vec::new();
        for (index, token) in self.tokens.iter().enumerate() {
            if token.is_keyword("do") {
                stack.push(index);
            } else if token.is_keyword("end") {
                if let Some(open) = stack.pop() {
                    self.do_end.insert(open, index);
                }
            }
        }
        // Discover block containers: module, trait, impl, low_level, fn.
        for (index, token) in self.tokens.iter().enumerate() {
            if token.kind != TokenKind::Keyword {
                continue;
            }
            let kind = match token.text.as_str() {
                "module" => "module",
                "trait" => "trait",
                "impl" => "impl",
                "low_level" => "low_level",
                "fn" => "fn",
                _ => continue,
            };
            // A `fn` that opens a trait signature has no `do`; find_do stops
            // at the signature boundary, so it never opens a container.
            let Some(do_index) = self.find_do(index + 1) else {
                continue;
            };
            let end = match self.do_end.get(&do_index) {
                Some(&end_index) => self.tokens[end_index].end,
                None => self.text.len(),
            };
            self.containers.push(Container {
                decl_start: token.start,
                kind,
                body_start: self.tokens[do_index].start,
                end,
                owner: None,
            });
        }
        // Emit symbols in source order.
        for index in 0..self.tokens.len() {
            let (kind, keyword, start) = {
                let token = &self.tokens[index];
                (token.kind, token.text.clone(), token.start)
            };
            if kind != TokenKind::Keyword {
                continue;
            }
            match keyword.as_str() {
                "module" => self.emit_module(index),
                "trait" => self.emit_trait(index),
                "impl" => self.emit_impl(index),
                "low_level" => {
                    if let Some(owner) = self.parent_for(start) {
                        self.set_owner(start, owner);
                    }
                }
                "fn" => self.emit_fn(index),
                "record" => self.emit_record(index),
                "enum" => self.emit_enum(index),
                "capability" => self.emit_capability(index),
                "grant" => self.emit_grant(index),
                "const" => self.emit_const(index),
                "let" => self.emit_let(index),
                _ => {}
            }
        }
    }

    // ----- token navigation ------------------------------------------------

    fn next_name(&self, from: usize) -> Option<usize> {
        let mut index = from;
        while index < self.tokens.len() {
            if name_like(&self.tokens[index]) {
                return Some(index);
            }
            if self.tokens[index].kind == TokenKind::Keyword
                && ITEM_KEYWORDS.contains(&self.tokens[index].text.as_str())
            {
                return None;
            }
            index += 1;
        }
        None
    }

    /// First `do` after `from` before the next item/signature boundary at
    /// bracket depth zero.
    fn find_do(&self, from: usize) -> Option<usize> {
        let mut depth = 0i32;
        for index in from..self.tokens.len() {
            let token = &self.tokens[index];
            match token.kind {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                    depth = (depth - 1).max(0)
                }
                TokenKind::Keyword if depth == 0 => {
                    if token.text == "do" {
                        return Some(index);
                    }
                    if ITEM_KEYWORDS.contains(&token.text.as_str())
                        || matches!(
                            token.text.as_str(),
                            "let" | "ret" | "scope" | "task" | "region"
                        )
                    {
                        return None;
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn matching(&self, open: usize, open_kind: TokenKind, close_kind: TokenKind) -> Option<usize> {
        let mut depth = 0i32;
        for index in open..self.tokens.len() {
            let kind = self.tokens[index].kind;
            if kind == open_kind {
                depth += 1;
            } else if kind == close_kind {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
        }
        None
    }

    /// Last token index of the logical line starting at `from`: continues
    /// while delimiters are open and stops at the first token on a later line
    /// at depth zero.
    fn logical_line_end(&self, from: usize) -> usize {
        let mut depth = 0i32;
        let mut last = from;
        for index in from..self.tokens.len() {
            let token = &self.tokens[index];
            if index > from && depth == 0 && token.line > self.tokens[index - 1].line {
                break;
            }
            match token.kind {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                    depth = (depth - 1).max(0)
                }
                _ => {}
            }
            last = index;
            if depth == 0 && token.kind == TokenKind::Keyword && token.text == "end" && index > from
            {
                break;
            }
        }
        last
    }

    fn first_eq(&self, from: usize, to: usize) -> Option<usize> {
        (from..=to.min(self.tokens.len().saturating_sub(1)))
            .find(|&index| self.tokens[index].kind == TokenKind::Eq)
            .map(|index| self.tokens[index].start)
    }

    fn parent_for(&self, offset: usize) -> Option<usize> {
        let mut best: Option<(usize, Option<usize>)> = None;
        for container in &self.containers {
            if container.decl_start < offset && offset < container.end {
                if best.map_or(true, |(start, _)| container.decl_start > start) {
                    best = Some((container.decl_start, container.owner));
                }
            }
        }
        best.and_then(|(_, owner)| owner)
    }

    fn container_at_start(&self, decl_start: usize) -> Option<&Container> {
        self.containers
            .iter()
            .find(|container| container.decl_start == decl_start)
    }

    fn container_end(&self, decl_start: usize, fallback: usize) -> usize {
        self.container_at_start(decl_start)
            .map(|container| container.end)
            .unwrap_or(fallback)
    }

    fn header_detail(&self, decl_start: usize, fallback_end: usize) -> String {
        match self.container_at_start(decl_start) {
            Some(container) => tokens::normalized(self.text, decl_start, container.body_start),
            None => tokens::normalized(self.text, decl_start, fallback_end),
        }
    }

    fn set_owner(&mut self, decl_start: usize, owner: usize) {
        if let Some(container) = self
            .containers
            .iter_mut()
            .find(|container| container.decl_start == decl_start)
        {
            container.owner = Some(owner);
        }
    }

    fn emit_generics(&mut self, mut index: usize, parent: usize) -> usize {
        // `index` points just after the declaration name. Handle one or more
        // adjacent `[...]` bracket groups.
        loop {
            let Some(tok) = self.token(index) else {
                break;
            };
            if tok.kind != TokenKind::LBracket || tok.start < self.tokens[index - 1].end {
                break;
            }
            // Only adjacent groups belong to the declaration header.
            if self.tokens[index - 1].line != tok.line
                && self.tokens[index - 1].kind != TokenKind::RBracket
            {
                break;
            }
            let close = self
                .matching(index, TokenKind::LBracket, TokenKind::RBracket)
                .unwrap_or(index);
            let is_region = self.is_keyword(index + 1, "region");
            if is_region {
                index = close + 1;
                continue;
            }
            for (start, end) in self.split_groups(index, close) {
                if let Some(name_index) = (start..=end).find(|&k| name_like(&self.tokens[k])) {
                    let name_token = self.tokens[name_index].clone();
                    let group_full = (self.tokens[start].start, self.tokens[end].end);
                    let detail = tokens::normalized(self.text, group_full.0, group_full.1);
                    push_symbol(
                        &mut self.symbols,
                        &name_token.text,
                        "generic_param",
                        detail,
                        (name_token.start, name_token.end),
                        group_full,
                        Some(parent),
                        None,
                    );
                }
            }
            index = close + 1;
        }
        index
    }

    fn split_groups(&self, open: usize, close: usize) -> Vec<(usize, usize)> {
        let mut groups = Vec::new();
        let mut depth = 0i32;
        let mut start: Option<usize> = None;
        let upper = close.min(self.tokens.len());
        for index in open + 1..upper {
            let kind = self.tokens[index].kind;
            match kind {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => {
                    if start.is_none() {
                        start = Some(index);
                    }
                    depth += 1;
                }
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                    depth = (depth - 1).max(0);
                }
                TokenKind::Comma if depth == 0 => {
                    if let Some(group_start) = start.take() {
                        if index > group_start {
                            groups.push((group_start, index - 1));
                        }
                    }
                    continue;
                }
                _ => {}
            }
            if start.is_none() {
                start = Some(index);
            }
        }
        if let Some(group_start) = start {
            if close > group_start {
                let last = close.saturating_sub(1).max(group_start);
                if last >= group_start {
                    groups.push((group_start, last));
                }
            }
        }
        groups
    }

    fn emit_params(&mut self, open: usize, close: usize, parent: usize) {
        for (start, end) in self.split_groups(open, close) {
            let group_full = (self.tokens[start].start, self.tokens[end].end);
            // Name is the last name-like token before the first depth-zero
            // colon; a group still being typed without a colon uses its first
            // non-modifier name-like token.
            let mut depth = 0i32;
            let mut colon: Option<usize> = None;
            for index in start..=end {
                match self.tokens[index].kind {
                    TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                    TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                        depth = (depth - 1).max(0)
                    }
                    TokenKind::Colon if depth == 0 => {
                        colon = Some(index);
                        break;
                    }
                    _ => {}
                }
            }
            let name_index = match colon {
                Some(colon_index) => (start..colon_index)
                    .rev()
                    .find(|&index| name_like(&self.tokens[index])),
                None => (start..=end).find(|&index| {
                    name_like(&self.tokens[index])
                        && !(self.tokens[index].kind == TokenKind::Keyword
                            && PARAM_MODIFIERS.contains(&self.tokens[index].text.as_str()))
                }),
            };
            let Some(name_index) = name_index else {
                continue;
            };
            let name_token = self.tokens[name_index].clone();
            let detail = tokens::normalized(self.text, group_full.0, group_full.1);
            push_symbol(
                &mut self.symbols,
                &name_token.text,
                "param",
                detail,
                (name_token.start, name_token.end),
                group_full,
                Some(parent),
                None,
            );
        }
    }

    fn param_range(&self, after_name: usize) -> Option<(usize, usize)> {
        // Skip declaration brackets, then expect `(`.
        let mut index = after_name;
        while let Some(tok) = self.token(index) {
            match tok.kind {
                TokenKind::LBracket => {
                    index = self
                        .matching(index, TokenKind::LBracket, TokenKind::RBracket)
                        .map(|close| close + 1)
                        .unwrap_or(index + 1);
                }
                TokenKind::LParen => {
                    let close = match self.matching(index, TokenKind::LParen, TokenKind::RParen) {
                        Some(close) => close,
                        None => {
                            let line = tok.line;
                            let mut last = index;
                            for k in index + 1..self.tokens.len() {
                                if self.tokens[k].line != line {
                                    break;
                                }
                                last = k;
                            }
                            last + 1
                        }
                    };
                    return Some((index, close));
                }
                TokenKind::Keyword
                    if matches!(tok.text.as_str(), "do" | "end" | "effects" | "fn") =>
                {
                    return None;
                }
                _ if tok.line > self.tokens[after_name - 1].line
                    && matches!(tok.text.as_str(), "let" | "ret") =>
                {
                    return None;
                }
                _ => index += 1,
            }
        }
        None
    }

    // ----- declarations ----------------------------------------------------

    fn emit_module(&mut self, index: usize) {
        let tok = self.tokens[index].clone();
        let Some(name_index) = self.next_name(index + 1) else {
            return;
        };
        let name_token = self.tokens[name_index].clone();
        let line_end = self.tokens[self.logical_line_end(index)].end;
        let end = self.container_end(tok.start, line_end);
        let detail = self.header_detail(tok.start, end);
        let symbol = push_symbol(
            &mut self.symbols,
            &name_token.text,
            "module",
            detail,
            (name_token.start, name_token.end),
            (tok.start, end),
            None,
            None,
        );
        self.set_owner(tok.start, symbol);
    }

    fn emit_trait(&mut self, index: usize) {
        let tok = self.tokens[index].clone();
        let Some(name_index) = self.next_name(index + 1) else {
            return;
        };
        let name_token = self.tokens[name_index].clone();
        let line_end = self.tokens[self.logical_line_end(index)].end;
        let end = self.container_end(tok.start, line_end);
        let detail = self.header_detail(tok.start, end);
        let parent = self.parent_for(tok.start);
        let symbol = push_symbol(
            &mut self.symbols,
            &name_token.text,
            "trait",
            detail,
            (name_token.start, name_token.end),
            (tok.start, end),
            parent,
            None,
        );
        self.set_owner(tok.start, symbol);
        self.emit_generics(name_index + 1, symbol);
    }

    fn impl_name(&self, index: usize) -> Option<usize> {
        let mut cursor = index + 1;
        while cursor < self.tokens.len() {
            let token = &self.tokens[cursor];
            match token.kind {
                TokenKind::LBracket => {
                    cursor = self
                        .matching(cursor, TokenKind::LBracket, TokenKind::RBracket)
                        .map(|close| close + 1)
                        .unwrap_or(cursor + 1);
                }
                _ if token.is_keyword("for") => return None,
                TokenKind::Keyword if ITEM_KEYWORDS.contains(&token.text.as_str()) => return None,
                _ if name_like(token) => return Some(cursor),
                _ => cursor += 1,
            }
        }
        None
    }

    fn emit_impl(&mut self, index: usize) {
        let tok = self.tokens[index].clone();
        let Some(name_index) = self.impl_name(index) else {
            return;
        };
        let name_token = self.tokens[name_index].clone();
        let line_end = self.tokens[self.logical_line_end(index)].end;
        let end = self.container_end(tok.start, line_end);
        let detail = self.header_detail(tok.start, end);
        let parent = self.parent_for(tok.start);
        let symbol = push_symbol(
            &mut self.symbols,
            &name_token.text,
            "impl",
            detail,
            (name_token.start, name_token.end),
            (tok.start, end),
            parent,
            None,
        );
        self.set_owner(tok.start, symbol);
        self.emit_generics(index + 1, symbol);
    }

    fn enclosing_fn_owner(&self, offset: usize) -> Option<usize> {
        let mut best: Option<(usize, Option<usize>)> = None;
        for container in &self.containers {
            if container.kind == "fn" && container.decl_start < offset && offset < container.end {
                if best.map_or(true, |(start, _)| container.decl_start > start) {
                    best = Some((container.decl_start, container.owner));
                }
            }
        }
        best.and_then(|(_, owner)| owner)
    }

    fn enclosing_container_kind(&self, offset: usize) -> Option<&'static str> {
        let mut best: Option<(usize, &'static str)> = None;
        for container in &self.containers {
            if container.decl_start < offset && offset < container.end {
                if best.map_or(true, |(start, _)| container.decl_start > start) {
                    best = Some((container.decl_start, container.kind));
                }
            }
        }
        best.map(|(_, kind)| kind)
    }

    fn emit_fn(&mut self, index: usize) {
        let tok = self.tokens[index].clone();
        let Some(name_index) = self.next_name(index + 1) else {
            return;
        };
        let name_token = self.tokens[name_index].clone();
        let in_trait = self.enclosing_container_kind(tok.start) == Some("trait");
        let line_end = self.tokens[self.logical_line_end(index)].end;
        let end = self.container_end(tok.start, line_end);
        let detail = if in_trait {
            tokens::normalized(self.text, tok.start, line_end)
        } else {
            self.header_detail(tok.start, end)
        };
        let parent = self.parent_for(tok.start);
        let symbol = push_symbol(
            &mut self.symbols,
            &name_token.text,
            "fn",
            detail,
            (name_token.start, name_token.end),
            (tok.start, end),
            parent,
            None,
        );
        if !in_trait {
            self.set_owner(tok.start, symbol);
        }
        let after = self.emit_generics(name_index + 1, symbol);
        if let Some((open, close)) = self.param_range(after) {
            self.emit_params(open, close, symbol);
        }
    }

    /// Find the `{` opening a record/enum body after the declaration name and
    /// any generic brackets; returns (open, close-or-last) indices.
    fn brace_range(&self, after_name: usize) -> Option<(usize, usize)> {
        let mut cursor = after_name;
        while let Some(token) = self.token(cursor) {
            match token.kind {
                TokenKind::LBracket => {
                    cursor = self
                        .matching(cursor, TokenKind::LBracket, TokenKind::RBracket)
                        .map(|close| close + 1)
                        .unwrap_or(cursor + 1);
                }
                TokenKind::LBrace => {
                    let close = match self.matching(cursor, TokenKind::LBrace, TokenKind::RBrace) {
                        Some(close) => close,
                        None => self.tokens.len(),
                    };
                    return Some((cursor, close));
                }
                TokenKind::Keyword
                    if ITEM_KEYWORDS.contains(&token.text.as_str()) && cursor > after_name =>
                {
                    return None;
                }
                _ if token.line > self.tokens[after_name - 1].line
                    && token.kind == TokenKind::Keyword =>
                {
                    return None
                }
                _ => cursor += 1,
            }
        }
        None
    }

    fn emit_record(&mut self, index: usize) {
        let tok = self.tokens[index].clone();
        let Some(name_index) = self.next_name(index + 1) else {
            return;
        };
        let name_token = self.tokens[name_index].clone();
        let line_end = self.tokens[self.logical_line_end(index)].end;
        let parent = self.parent_for(tok.start);
        let (open, close) = match self.brace_range(name_index + 1) {
            Some((open, close)) => (open, close),
            None => {
                let symbol = push_symbol(
                    &mut self.symbols,
                    &name_token.text,
                    "record",
                    tokens::normalized(self.text, tok.start, line_end),
                    (name_token.start, name_token.end),
                    (tok.start, line_end),
                    parent,
                    None,
                );
                self.emit_generics(name_index + 1, symbol);
                return;
            }
        };
        let full_end = if close < self.tokens.len() {
            self.tokens[close].end
        } else {
            self.tokens
                .last()
                .map(|token| token.end)
                .unwrap_or(tok.start)
        };
        let detail = tokens::normalized(self.text, tok.start, full_end);
        let symbol = push_symbol(
            &mut self.symbols,
            &name_token.text,
            "record",
            detail,
            (name_token.start, name_token.end),
            (tok.start, full_end),
            parent,
            None,
        );
        self.emit_generics(name_index + 1, symbol);
        for (start, end) in self.split_groups(open, close) {
            let Some(field_index) = (start..=end).find(|&k| name_like(&self.tokens[k])) else {
                continue;
            };
            let field_token = self.tokens[field_index].clone();
            let group_full = (self.tokens[start].start, self.tokens[end].end);
            let detail = tokens::normalized(self.text, group_full.0, group_full.1);
            push_symbol(
                &mut self.symbols,
                &field_token.text,
                "field",
                detail,
                (field_token.start, field_token.end),
                group_full,
                Some(symbol),
                None,
            );
        }
    }

    fn emit_enum(&mut self, index: usize) {
        let tok = self.tokens[index].clone();
        let Some(name_index) = self.next_name(index + 1) else {
            return;
        };
        let name_token = self.tokens[name_index].clone();
        let line_end = self.tokens[self.logical_line_end(index)].end;
        let parent = self.parent_for(tok.start);
        let (open, close) = match self.brace_range(name_index + 1) {
            Some((open, close)) => (open, close),
            None => {
                let symbol = push_symbol(
                    &mut self.symbols,
                    &name_token.text,
                    "enum",
                    tokens::normalized(self.text, tok.start, line_end),
                    (name_token.start, name_token.end),
                    (tok.start, line_end),
                    parent,
                    None,
                );
                self.emit_generics(name_index + 1, symbol);
                return;
            }
        };
        let full_end = if close < self.tokens.len() {
            self.tokens[close].end
        } else {
            self.tokens
                .last()
                .map(|token| token.end)
                .unwrap_or(tok.start)
        };
        let detail = tokens::normalized(self.text, tok.start, full_end);
        let symbol = push_symbol(
            &mut self.symbols,
            &name_token.text,
            "enum",
            detail,
            (name_token.start, name_token.end),
            (tok.start, full_end),
            parent,
            None,
        );
        self.emit_generics(name_index + 1, symbol);
        for (start, end) in self.split_groups(open, close) {
            let Some(variant_index) = (start..=end).find(|&k| name_like(&self.tokens[k])) else {
                continue;
            };
            let variant_token = self.tokens[variant_index].clone();
            let group_full = (self.tokens[start].start, self.tokens[end].end);
            let detail = tokens::normalized(self.text, group_full.0, group_full.1);
            push_symbol(
                &mut self.symbols,
                &variant_token.text,
                "variant",
                detail,
                (variant_token.start, variant_token.end),
                group_full,
                Some(symbol),
                None,
            );
        }
    }

    fn emit_capability(&mut self, index: usize) {
        let tok = self.tokens[index].clone();
        let Some(name_index) = self.next_name(index + 1) else {
            return;
        };
        let name_token = self.tokens[name_index].clone();
        let mut end = name_token.end;
        if let Some(next) = self.token(name_index + 1) {
            if next.kind == TokenKind::Keyword && CAPABILITY_CLASSES.contains(&next.text.as_str()) {
                end = next.end;
            }
        }
        let parent = self.parent_for(tok.start);
        let detail = tokens::normalized(self.text, tok.start, end);
        push_symbol(
            &mut self.symbols,
            &name_token.text,
            "capability",
            detail,
            (name_token.start, name_token.end),
            (tok.start, end),
            parent,
            None,
        );
    }

    fn emit_grant(&mut self, index: usize) {
        let tok = self.tokens[index].clone();
        let Some(name_index) = self.next_name(index + 1) else {
            return;
        };
        let name_token = self.tokens[name_index].clone();
        let line_end_index = self.logical_line_end(index);
        let mut end = name_token.end;
        let mut cursor = name_index + 1;
        while cursor <= line_end_index {
            if self.tokens[cursor].kind == TokenKind::Keyword
                && matches!(self.tokens[cursor].text.as_str(), "at" | "boundary")
            {
                cursor += 1;
                continue;
            }
            if name_like(&self.tokens[cursor]) || self.is_keyword(cursor, "audit") {
                end = self.tokens[cursor].end;
                cursor += 1;
                continue;
            }
            break;
        }
        let parent = self.parent_for(tok.start);
        let detail = tokens::normalized(self.text, tok.start, end);
        push_symbol(
            &mut self.symbols,
            &name_token.text,
            "grant",
            detail,
            (name_token.start, name_token.end),
            (tok.start, end),
            parent,
            None,
        );
    }

    fn emit_const(&mut self, index: usize) {
        let tok = self.tokens[index].clone();
        let Some(name_index) = self.next_name(index + 1) else {
            return;
        };
        let name_token = self.tokens[name_index].clone();
        let line_end_index = self.logical_line_end(index);
        let line_end = self.tokens[line_end_index].end;
        let eq = self.first_eq(index, line_end_index).unwrap_or(line_end);
        let parent = self.parent_for(tok.start);
        let detail = tokens::normalized(self.text, tok.start, eq);
        push_symbol(
            &mut self.symbols,
            &name_token.text,
            "const",
            detail,
            (name_token.start, name_token.end),
            (tok.start, line_end),
            parent,
            None,
        );
    }

    fn emit_let(&mut self, index: usize) {
        let tok = self.tokens[index].clone();
        let Some(fn_owner) = self.enclosing_fn_owner(tok.start) else {
            return;
        };
        let mut name_index = index + 1;
        if self.is_keyword(name_index, "mut") {
            name_index += 1;
        }
        let Some(name_token) = self.token(name_index).cloned() else {
            return;
        };
        if !name_like(&name_token) {
            return;
        }
        let line_end_index = self.logical_line_end(index);
        let line_end = self.tokens[line_end_index].end;
        let eq = self.first_eq(index, line_end_index).unwrap_or(line_end);
        let detail = tokens::normalized(self.text, tok.start, eq);
        let name_range = (name_token.start, name_token.end);
        push_symbol(
            &mut self.symbols,
            &name_token.text,
            "local",
            detail,
            name_range,
            (tok.start, line_end),
            Some(fn_owner),
            None,
        );
    }
}

#[allow(dead_code)]
fn unused_span(_span: &Span) {}
