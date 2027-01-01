// SPDX-License-Identifier: Apache-2.0

use crate::ast::*;
use crate::diag::{
    self, make_diagnostic, remediation, CONSTRAINT_GRAMMAR, EXPECTED_EXPR, EXPECTED_ITEM,
    EXPECTED_PATTERN, EXPECTED_TIER, EXPECTED_TYPE,
};
use crate::symbols::{collect_symbols, Symbol};
use themis_lexer::{lex, Diagnostic, Remediation, Span, Token, TokenKind};

const DISALLOWED_EXPECTED: &str =
    "the 13-token allowlist ( ) { } , : = -> . [ ] < >; angle brackets only in type position";
const DISALLOWED_CONSTRAINTS: &str =
    "angle brackets < and > are accepted only in type position (generic arguments)";
const MISSING_ANNOTATION_EXPECTED: &str =
    "colon and type annotation at a module or signature boundary";
const MISSING_ANNOTATION_CONSTRAINTS: &str =
    "annotations mandatory at module and signature boundaries; local let stays optional";
const MISSING_RETURN_EXPECTED: &str = "return type annotation after -> at a signature boundary";

/// Words that are language keywords in grammar v1.1 but also appeared as
/// identifiers in the pre-v1.1 golden corpus (stage A compatibility). They are
/// lexed as Keyword tokens (the 125-keyword allowlist of grammar v1.3) and accepted as IDENT
/// only in identifier positions the legacy corpus uses. Deliberate ponytail
/// compatibility shim: the new syntax never uses them in identifier position.
const LEGACY_KEYWORD_IDENTS: [&str; 5] = ["arena", "task", "timeout", "seconds", "audit"];

/// Closed effect keyword set of grammar v1.1 part 2. Grammar v1.3 additionally
/// accepts user effect names declared by `effect NAME do ... end` (collected by
/// the pre-scan below); any other effect name is rejected with
/// SYN-UNKNOWN-EFFECT.
const EFFECT_KEYWORDS: [&str; 11] = [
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
    "cancel",
];

/// Post-V1 user-effect pre-scan: every `effect NAME` declaration anywhere in
/// the token stream makes `NAME` a legal effect reference in `effects` lists
/// and `perform EFFECT.OP(...)` expressions. Declaring an effect does not
/// require a production: the keyword pair is unambiguous (both are reserved
/// words) and the parser still validates the full declaration shape when it
/// reaches the module item. Unknown effect names still report
/// SYN-UNKNOWN-EFFECT.
fn scan_declared_effects(tokens: &[Token]) -> Vec<String> {
    let mut names = Vec::new();
    for window in tokens.windows(2) {
        let effect = &window[0];
        let name = &window[1];
        if effect.kind == TokenKind::Keyword
            && effect.text == "effect"
            && name.kind == TokenKind::Ident
            && !names.contains(&name.text)
        {
            names.push(name.text.clone());
        }
    }
    names
}

const CAPABILITY_CLASSES: [&str; 5] = ["filesystem", "network", "process_control", "ffi", "device"];

const CAPABILITY_RIGHTS: [&str; 4] = ["read", "write", "call", "attenuate"];

const PANIC_CLASSES: [&str; 3] = [
    "invariant_violation",
    "resource_exhaustion",
    "explicit_abort",
];

/// Declared maximum nesting depth for expressions, types, patterns and blocks.
///
/// Decision (techlead, card A6): measured corpus C2 (135 modules: 96 full x2 T4
/// files + 12 pilot + samples) has maximum delimiter depth 3 on the goldens,
/// so 128 keeps a margin >40x; wide enough for reasonable hand-written code and
/// small enough to stay far below the ~996 nesting that overflows the 8 MiB
/// main-thread stack in the unguarded parser (VT-05, exit 134).
pub const MAX_NESTING_DEPTH: usize = 128;

/// Constraint text of the `SYN-NESTING-DEPTH` template (additive code; the
/// template row is added to `spec/grammar/diagnostics.md` by A7).
const NESTING_DEPTH_TRIGGER: &str =
    "Expression, type, pattern or block nesting exceeds the parser's declared maximum nesting depth.";

#[derive(Debug, Clone)]
pub struct ParseResult {
    pub ok: bool,
    pub module: Option<Module>,
    pub diagnostics: Vec<Diagnostic>,
    pub symbols: Vec<Symbol>,
}

type PResult<T> = Result<T, ()>;

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    eof_span: Span,
    last_span: Option<Span>,
    type_depth: usize,
    /// Shared nesting depth counter for one parse_module call; starts at 0 and
    /// is incremented by every recursive construct (parenthesised/tuple/record
    /// /array/if/match/atomic/store/cas/dispatch/call expressions, type
    /// wrappers and generics, variant/record pattern payloads, and do-blocks).
    depth: usize,
    diagnostics: Vec<Diagnostic>,
    /// Cancel token stack of the enclosing structured scopes (grammar v1.1).
    scope_cancels: Vec<String>,
    /// `cancel` parameter names in scope for checkpoint validation.
    cancel_params: Vec<String>,
    /// Capability declarations seen so far and their optional class, used to
    /// enforce the root-grant audit marker on non-attenuable classes.
    capability_classes: Vec<(String, Option<CapabilityClass>)>,
    /// User-defined effect names discovered by the pre-scan of `effect NAME`
    /// declarations; accepted in `effects` lists alongside EFFECT_KEYWORDS.
    declared_effects: Vec<String>,
}

pub fn parse_module(source: &[u8], file: &str) -> ParseResult {
    let out = lex(source, file);
    if !out.diagnostics.is_empty() {
        // Lexical errors pass through verbatim with no parser cascade.
        return ParseResult {
            ok: false,
            module: None,
            diagnostics: out.diagnostics,
            symbols: Vec::new(),
        };
    }
    let tokens: Vec<Token> = out
        .tokens
        .into_iter()
        .filter(|token| token.kind != TokenKind::Comment)
        .collect();
    let declared_effects = scan_declared_effects(&tokens);
    let eof_span = compute_eof_span(source, file);
    let mut parser = Parser {
        tokens,
        index: 0,
        eof_span,
        last_span: None,
        type_depth: 0,
        depth: 0,
        diagnostics: Vec::new(),
        scope_cancels: Vec::new(),
        cancel_params: Vec::new(),
        capability_classes: Vec::new(),
        declared_effects,
    };
    match parser.parse_top() {
        Ok(module) => {
            let symbols = collect_symbols(&module);
            ParseResult {
                ok: true,
                module: Some(module),
                diagnostics: Vec::new(),
                symbols,
            }
        }
        Err(()) => {
            // Fail fast: exactly one diagnostic on the first syntax error, no
            // recovery and no silent truncation.
            ParseResult {
                ok: false,
                module: None,
                diagnostics: parser.diagnostics,
                symbols: Vec::new(),
            }
        }
    }
}

fn compute_eof_span(source: &[u8], file: &str) -> Span {
    let len = source.len();
    let line = 1 + source.iter().filter(|&&byte| byte == b'\n').count() as u64;
    let col = match source.iter().rposition(|&byte| byte == b'\n') {
        Some(position) => (len - (position + 1)) as u64 + 1,
        None => len as u64 + 1,
    };
    Span {
        file: file.to_string(),
        start_byte: len as u64,
        end_byte: len as u64,
        start_line: line,
        start_col: col,
        end_line: line,
        end_col: col,
    }
}

fn zero_at_start(span: &Span) -> Span {
    Span {
        file: span.file.clone(),
        start_byte: span.start_byte,
        end_byte: span.start_byte,
        start_line: span.start_line,
        start_col: span.start_col,
        end_line: span.start_line,
        end_col: span.start_col,
    }
}

fn zero_at_end(span: &Span) -> Span {
    Span {
        file: span.file.clone(),
        start_byte: span.end_byte,
        end_byte: span.end_byte,
        start_line: span.end_line,
        start_col: span.end_col,
        end_line: span.end_line,
        end_col: span.end_col,
    }
}

fn combine(start: &Span, end: &Span) -> Span {
    Span {
        file: start.file.clone(),
        start_byte: start.start_byte,
        end_byte: end.end_byte,
        start_line: start.start_line,
        start_col: start.start_col,
        end_line: end.end_line,
        end_col: end.end_col,
    }
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.index)
    }

    fn peek_kind(&self) -> Option<TokenKind> {
        self.peek().map(|token| token.kind)
    }

    fn peek_token_cloned(&self) -> Option<(TokenKind, String, Span)> {
        self.peek()
            .map(|token| (token.kind, token.text.clone(), token.span.clone()))
    }

    fn peek_next_kind(&self) -> Option<TokenKind> {
        self.tokens.get(self.index + 1).map(|token| token.kind)
    }

    fn is_eof(&self) -> bool {
        self.index >= self.tokens.len()
    }

    fn at_keyword(&self, keyword: &str) -> bool {
        match self.peek() {
            Some(token) => token.kind == TokenKind::Keyword && token.text == keyword,
            None => false,
        }
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.index].clone();
        self.index += 1;
        self.last_span = Some(token.span.clone());
        token
    }

    fn prev_span(&self) -> Span {
        self.last_span.clone().unwrap_or_else(|| {
            self.peek()
                .map(|token| token.span.clone())
                .unwrap_or_else(|| self.eof_span.clone())
        })
    }

    fn current_span(&self) -> Span {
        self.peek()
            .map(|token| token.span.clone())
            .unwrap_or_else(|| self.eof_span.clone())
    }

    fn missing_span(&self) -> Span {
        match self.peek() {
            Some(token) => zero_at_start(&token.span),
            None => self.eof_span.clone(),
        }
    }

    fn actual_current(&self) -> String {
        match self.peek() {
            Some(token) => actual_token(token),
            None => "EOF".to_string(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fail<T>(
        &mut self,
        code: &str,
        mut span: Span,
        mut expected: Vec<String>,
        mut actual: String,
        mut constraints: Vec<String>,
        mut related: Vec<Span>,
        mut remediation: Option<Remediation>,
    ) -> PResult<T> {
        if self.type_depth == 0 {
            let disallowed = match self.peek() {
                Some(token) if token.kind == TokenKind::Lt || token.kind == TokenKind::Gt => {
                    Some((token.text.clone(), token.span.clone()))
                }
                _ => None,
            };
            if let Some((text, token_span)) = disallowed {
                span = token_span;
                expected = vec![DISALLOWED_EXPECTED.to_string()];
                actual = text;
                constraints = vec![DISALLOWED_CONSTRAINTS.to_string()];
                related = Vec::new();
                remediation = None;
                self.diagnostics.push(make_diagnostic(
                    "SYN-DISALLOWED-TOKEN",
                    span,
                    expected,
                    actual,
                    constraints,
                    related,
                    remediation,
                ));
                return Err(());
            }
        }
        self.diagnostics.push(make_diagnostic(
            code,
            span,
            expected,
            actual,
            constraints,
            related,
            remediation,
        ));
        Err(())
    }

    fn unexpected_eof<T>(&mut self, expected: Vec<String>, constraints: &[&str]) -> PResult<T> {
        let span = self.eof_span.clone();
        let replacement = expected
            .first()
            .cloned()
            .unwrap_or_else(|| "<token>".to_string());
        let rem = remediation(&span, &replacement, "HasPlaceholders");
        self.fail(
            "SYN-UNEXPECTED-EOF",
            span,
            expected,
            "EOF".to_string(),
            diag::strings(constraints),
            Vec::new(),
            Some(rem),
        )
    }

    fn fail_expected_token<T>(
        &mut self,
        expected: Vec<String>,
        constraints: &[&str],
    ) -> PResult<T> {
        if self.is_eof() {
            return self.unexpected_eof(expected, constraints);
        }
        let span = self.missing_span();
        let actual = self.actual_current();
        let rem = if expected.len() == 1 {
            Some(remediation(&span, &expected[0], "MachineApplicable"))
        } else {
            None
        };
        self.fail(
            "SYN-EXPECTED-TOKEN",
            span,
            expected,
            actual,
            diag::strings(constraints),
            Vec::new(),
            rem,
        )
    }

    fn expect_kind(&mut self, kind: TokenKind, name: &str) -> PResult<Token> {
        if self.peek_kind() == Some(kind) {
            return Ok(self.advance());
        }
        self.fail_expected_token(vec![name.to_string()], &[CONSTRAINT_GRAMMAR])
    }

    fn expect_keyword_plain(&mut self, keyword: &str) -> PResult<Token> {
        if self.at_keyword(keyword) {
            return Ok(self.advance());
        }
        self.fail_expected_token(vec![keyword.to_string()], &[CONSTRAINT_GRAMMAR])
    }

    fn expect_special_keyword(&mut self, keyword: &str) -> PResult<Token> {
        if self.at_keyword(keyword) {
            return Ok(self.advance());
        }
        if self.is_eof() {
            return self
                .unexpected_eof(vec![keyword.to_string()], &["mandatory structural keyword"]);
        }
        let span = self.missing_span();
        let actual = self.actual_current();
        let rem = remediation(&span, keyword, "MachineApplicable");
        self.fail(
            "SYN-EXPECTED-KEYWORD",
            span,
            vec![keyword.to_string()],
            actual,
            vec!["mandatory structural keyword; grammar C2 kw-record-delimited".to_string()],
            Vec::new(),
            Some(rem),
        )
    }

    fn unterminated_block<T>(&mut self, do_span: &Span) -> PResult<T> {
        let span = Span {
            file: self.eof_span.file.clone(),
            start_byte: do_span.start_byte,
            end_byte: self.eof_span.end_byte,
            start_line: do_span.start_line,
            start_col: do_span.start_col,
            end_line: self.eof_span.end_line,
            end_col: self.eof_span.end_col,
        };
        let rem = remediation(&self.eof_span, "end", "MachineApplicable");
        self.fail(
            "SYN-UNTERMINATED-BLOCK",
            span,
            vec!["the keyword \"end\" on its own line".to_string()],
            "EOF".to_string(),
            vec!["block opened with do is never closed by end".to_string()],
            Vec::new(),
            Some(rem),
        )
    }

    fn require_sep(&mut self, block_do: &Span, unexpected_if_token: bool) -> PResult<()> {
        if self.peek_kind() == Some(TokenKind::Newline) {
            while self.peek_kind() == Some(TokenKind::Newline) {
                self.advance();
            }
            return Ok(());
        }
        if self.is_eof() {
            return self.unterminated_block(block_do);
        }
        if unexpected_if_token {
            let span = self.current_span();
            let actual = self.actual_current();
            self.fail(
                "SYN-UNEXPECTED-TOKEN",
                span,
                vec!["newline".to_string()],
                actual,
                diag::strings(&[CONSTRAINT_GRAMMAR]),
                Vec::new(),
                None,
            )
        } else {
            self.fail_expected_token(vec!["newline".to_string()], &[CONSTRAINT_GRAMMAR])
        }
    }

    /// Nesting depth guard (VT-05): every recursive construct enters here with
    /// the span of the token that opens the nesting. Once MAX_NESTING_DEPTH is
    /// reached the parser emits one SYN-NESTING-DEPTH diagnostic at that token
    /// and returns Err without recursing further (fail fast, no stack overflow).
    /// Depth is only unwound on the success path: an Err aborts the whole parse,
    /// so the counter dies with the parser.
    fn enter_depth(&mut self, span: &Span) -> PResult<()> {
        if self.depth >= MAX_NESTING_DEPTH {
            let depth = self.depth + 1;
            let actual = format!("nesting depth {} at {}", depth, self.actual_current());
            return self.fail(
                "SYN-NESTING-DEPTH",
                span.clone(),
                vec![format!("nesting depth at most {}", MAX_NESTING_DEPTH)],
                actual,
                vec![NESTING_DEPTH_TRIGGER.to_string()],
                Vec::new(),
                None,
            );
        }
        self.depth += 1;
        Ok(())
    }

    /// Guard a recursive construct anchored at the current token.
    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        let span = self.current_span();
        self.nested_at(&span, f)
    }

    /// Guard a recursive construct anchored at an already captured opener span.
    fn nested_at<T>(&mut self, span: &Span, f: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        self.enter_depth(span)?;
        let result = f(self);
        self.depth -= 1;
        result
    }

    fn parse_top(&mut self) -> PResult<Module> {
        let module = self.parse_module_decl()?;
        if let Some((_, text, span)) = self.peek_token_cloned() {
            let expected = vec!["end of input".to_string()];
            return self.fail(
                "SYN-UNEXPECTED-TOKEN",
                span,
                expected,
                text,
                diag::strings(&[CONSTRAINT_GRAMMAR]),
                Vec::new(),
                None,
            );
        }
        Ok(module)
    }

    fn parse_module_decl(&mut self) -> PResult<Module> {
        let module_token = self.expect_keyword_plain("module")?;
        let name = self.parse_ident()?;
        self.expect_keyword_plain("id")?;
        let id_token = self.expect_kind(TokenKind::String, "STRING")?;
        let id = Ident {
            name: id_token.text,
            span: id_token.span,
        };
        self.expect_keyword_plain("generation")?;
        let generation_token = self.expect_kind(TokenKind::Int, "INT")?;
        let generation = Ident {
            name: generation_token.text,
            span: generation_token.span,
        };
        self.expect_special_keyword("aliasing")?;
        self.expect_special_keyword("tree_borrows")?;
        let termination = if self.at_keyword("termination") {
            self.advance();
            if self.at_keyword("abort") {
                self.advance();
                Some(Termination::Abort)
            } else if self.at_keyword("unwind") {
                self.advance();
                Some(Termination::Unwind)
            } else {
                return self.fail_expected_token(
                    vec!["abort".to_string(), "unwind".to_string()],
                    &[CONSTRAINT_GRAMMAR],
                );
            }
        } else {
            None
        };
        let do_token = self.expect_special_keyword("do")?;
        self.require_sep(&do_token.span, false)?;
        // Contextual import declarations: `import` and `as` stay ordinary
        // identifiers everywhere else, so V1 sources that use them as names
        // keep parsing. Imports are only recognized at the top of the module
        // body before any item.
        let mut imports = Vec::new();
        while self.at_contextual("import") {
            let import = self.parse_import_decl()?;
            self.require_sep(&do_token.span, false)?;
            imports.push(import);
        }
        let mut items = Vec::new();
        loop {
            if self.at_keyword("end") {
                break;
            }
            if self.is_eof() {
                return self.unterminated_block(&do_token.span);
            }
            if self.at_contextual("import") {
                let span = self.current_span();
                return self.fail(
                    "SYN-UNEXPECTED-TOKEN",
                    span,
                    diag::strings(&EXPECTED_ITEM),
                    "import".to_string(),
                    diag::strings(&[
                        "import declarations must appear at the top of the module body before any item",
                    ]),
                    Vec::new(),
                    None,
                );
            }
            let item = self.parse_module_item(&do_token.span, true)?;
            self.require_sep(&do_token.span, false)?;
            items.push(item);
        }
        let end_token = self.advance();
        while self.peek_kind() == Some(TokenKind::Newline) {
            self.advance();
        }
        let span = combine(&module_token.span, &end_token.span);
        Ok(Module {
            name,
            id,
            generation,
            termination,
            imports,
            items,
            span,
        })
    }

    /// True when the current token is a plain identifier with the given text
    /// (contextual keyword recognition; the lexer keeps `import` and `as` as
    /// ordinary identifiers).
    fn at_contextual(&self, text: &str) -> bool {
        match self.peek() {
            Some(token) => token.kind == TokenKind::Ident && token.text == text,
            None => false,
        }
    }

    /// Parse `import "STABLE.MODULE.ID" as alias`. `import` and `as` are
    /// contextual identifiers, not reserved keywords.
    fn parse_import_decl(&mut self) -> PResult<ImportDecl> {
        let import_token = self.advance();
        let module_id = match self.peek_token_cloned() {
            Some((TokenKind::String, text, span)) => {
                self.advance();
                Ident { name: text, span }
            }
            Some(_) => {
                return self.fail_expected_token(
                    vec!["STRING".to_string()],
                    &[CONSTRAINT_GRAMMAR],
                );
            }
            None => {
                return self.unexpected_eof(
                    vec!["STRING".to_string()],
                    &[CONSTRAINT_GRAMMAR],
                );
            }
        };
        if !self.at_contextual("as") {
            let span = self.current_span();
            let actual = self.actual_current();
            return self.fail(
                "SYN-EXPECTED-KEYWORD",
                span,
                vec!["as".to_string()],
                actual,
                diag::strings(&["an import declaration requires `as` followed by an alias identifier"]),
                Vec::new(),
                None,
            );
        }
        self.advance();
        // An alias must be an ordinary identifier. Legacy keywords accepted as
        // V1 identifiers (`arena`, `task`, `timeout`, `seconds`, `audit`) are
        // not accepted here because they cannot name a type/expression in
        // every qualified position.
        if self.peek_kind() != Some(TokenKind::Ident) {
            return self.fail_expected_token(
                vec!["IDENT".to_string()],
                &[CONSTRAINT_GRAMMAR],
            );
        }
        let alias = self.parse_ident()?;
        let end = self.prev_span();
        let span = combine(&import_token.span, &end);
        Ok(ImportDecl {
            module_id,
            alias,
            span,
        })
    }

    fn parse_module_item(&mut self, module_do: &Span, allow_low_level: bool) -> PResult<Item> {
        let (kind, text) = match self.peek_token_cloned() {
            Some((kind, text, _)) => (kind, text),
            None => return self.unterminated_block(module_do),
        };
        if kind == TokenKind::Keyword {
            match text.as_str() {
                "fn" | "dependent" => return self.parse_fn_decl().map(Item::Fn),
                "record" => return self.parse_record_decl().map(Item::Record),
                "enum" => return self.parse_enum_decl().map(Item::Enum),
                "trait" => return self.parse_trait_decl().map(Item::Trait),
                "impl" => return self.parse_impl_decl().map(Item::Impl),
                "capability" => return self.parse_capability_decl().map(Item::Capability),
                "grant" => return self.parse_grant_decl().map(Item::Grant),
                "const" => return self.parse_const_decl().map(Item::Const),
                "export" => return self.parse_export_decl().map(Item::Export),
                "effect" => return self.parse_effect_decl().map(Item::Effect),
                "low_level" => {
                    if allow_low_level {
                        return self.parse_low_level_decl();
                    }
                    return self.low_level_misplaced();
                }
                "unwind" => return self.unwind_misplaced(),
                _ => {}
            }
        }
        let span = self.current_span();
        let actual = self.actual_current();
        self.fail(
            "SYN-UNEXPECTED-TOKEN",
            span,
            diag::strings(&EXPECTED_ITEM),
            actual,
            diag::strings(&[CONSTRAINT_GRAMMAR]),
            Vec::new(),
            None,
        )
    }

    fn low_level_misplaced<T>(&mut self) -> PResult<T> {
        let span = self.current_span();
        let actual = self.actual_current();
        self.fail(
            "SYN-LOW-LEVEL-MISPLACED",
            span,
            vec!["\"low_level do ... end\" as a module item at module top level".to_string()],
            actual,
            vec!["low_level marker is module-level only; nested low_level is rejected".to_string()],
            Vec::new(),
            None,
        )
    }

    fn unwind_misplaced<T>(&mut self) -> PResult<T> {
        let span = self.current_span();
        self.fail(
            "SYN-UNWIND-MISPLACED",
            span,
            vec![
                "\"termination unwind\" in the module header after \"aliasing tree_borrows\" and before \"do\""
                    .to_string(),
            ],
            "unwind".to_string(),
            vec![
                "unwind is only an explicit opt-in module boundary termination clause".to_string(),
            ],
            Vec::new(),
            None,
        )
    }

    fn parse_low_level_decl(&mut self) -> PResult<Item> {
        let low_token = self.expect_keyword_plain("low_level")?;
        let do_token = self.expect_special_keyword("do")?;
        self.require_sep(&do_token.span, false)?;
        let mut items = Vec::new();
        loop {
            if self.at_keyword("end") {
                break;
            }
            if self.is_eof() {
                return self.unterminated_block(&do_token.span);
            }
            let item = self.parse_module_item(&do_token.span, false)?;
            self.require_sep(&do_token.span, false)?;
            items.push(item);
        }
        let end_token = self.advance();
        let span = combine(&low_token.span, &end_token.span);
        Ok(Item::LowLevel { items, span })
    }

    fn parse_ident(&mut self) -> PResult<Ident> {
        let (kind, text, span) = match self.peek_token_cloned() {
            Some(info) => info,
            None => {
                return self.unexpected_eof(vec!["IDENT".to_string()], &["identifier required"]);
            }
        };
        match kind {
            TokenKind::Ident => {
                self.advance();
                Ok(Ident { name: text, span })
            }
            TokenKind::Keyword if text == "unwind" => self.unwind_misplaced(),
            TokenKind::Keyword if LEGACY_KEYWORD_IDENTS.contains(&text.as_str()) => {
                self.advance();
                Ok(Ident { name: text, span })
            }
            TokenKind::Keyword => self.fail(
                "SYN-RESERVED-KEYWORD",
                span,
                vec!["IDENT".to_string()],
                text,
                vec!["language keyword is reserved and cannot be an identifier".to_string()],
                Vec::new(),
                None,
            ),
            _ => {
                let missing = self.missing_span();
                let actual = self.actual_current();
                self.fail(
                    "SYN-EXPECTED-IDENT",
                    missing,
                    vec!["IDENT".to_string()],
                    actual,
                    vec!["identifier required".to_string()],
                    Vec::new(),
                    None,
                )
            }
        }
    }

    /// Extend an already-parsed identifier with `.IDENT` segments into a
    /// qualified name. A qualified name is represented as one `Ident` whose
    /// `name` contains dots (for example `core.widget`); the type checker never
    /// sees the dotted spelling because the workspace driver resolves imports
    /// before checking. The lexer needs no new token or keyword.
    fn parse_qualified_ident_path(&mut self, first: Ident) -> PResult<Ident> {
        let mut name = first.name;
        let mut span = first.span;
        while self.peek_kind() == Some(TokenKind::Dot) {
            self.advance();
            let (kind, text, seg_span) = match self.peek_token_cloned() {
                Some(info) => info,
                None => {
                    return self.unexpected_eof(
                        vec!["IDENT".to_string()],
                        &["identifier required after `.`"],
                    );
                }
            };
            let segment_ok = kind == TokenKind::Ident
                || (kind == TokenKind::Keyword && LEGACY_KEYWORD_IDENTS.contains(&text.as_str()));
            if !segment_ok {
                return self.fail_expected_token(
                    vec!["IDENT".to_string()],
                    &[CONSTRAINT_GRAMMAR],
                );
            }
            self.advance();
            name.push('.');
            name.push_str(&text);
            span = combine(&span, &seg_span);
        }
        Ok(Ident { name, span })
    }

    fn missing_annotation<T>(&mut self, name: &Ident) -> PResult<T> {
        let span = name.span.clone();
        let zero = zero_at_end(&span);
        let rem = remediation(&zero, ": <type>", "HasPlaceholders");
        self.fail(
            "SYN-MISSING-TYPE-ANNOTATION",
            span,
            vec![MISSING_ANNOTATION_EXPECTED.to_string()],
            name.name.clone(),
            vec![MISSING_ANNOTATION_CONSTRAINTS.to_string()],
            Vec::new(),
            Some(rem),
        )
    }

    fn missing_return_annotation<T>(&mut self, name: &Ident) -> PResult<T> {
        let span = name.span.clone();
        let zero = zero_at_end(&span);
        let rem = remediation(&zero, "-> <type>", "HasPlaceholders");
        self.fail(
            "SYN-MISSING-TYPE-ANNOTATION",
            span,
            vec![MISSING_RETURN_EXPECTED.to_string()],
            name.name.clone(),
            vec![MISSING_ANNOTATION_CONSTRAINTS.to_string()],
            Vec::new(),
            Some(rem),
        )
    }

    fn parse_decl_params(&mut self) -> PResult<(Vec<GenericParam>, Vec<LifetimeParam>)> {
        let mut generic_params = Vec::new();
        let mut lifetime_params = Vec::new();
        while self.peek_kind() == Some(TokenKind::LBracket) {
            let next_is_region = matches!(
                self.tokens.get(self.index + 1),
                Some(token) if token.kind == TokenKind::Keyword && token.text == "region"
            );
            if next_is_region {
                lifetime_params.extend(self.parse_lifetime_params()?);
            } else {
                generic_params.extend(self.parse_generic_params()?);
            }
        }
        Ok((generic_params, lifetime_params))
    }

    fn parse_lifetime_params(&mut self) -> PResult<Vec<LifetimeParam>> {
        self.expect_kind(TokenKind::LBracket, "[")?;
        let mut params = Vec::new();
        loop {
            let region_token = self.expect_keyword_plain("region")?;
            let name = self.parse_ident()?;
            let span = combine(&region_token.span, &name.span);
            params.push(LifetimeParam { name, span });
            if self.peek_kind() == Some(TokenKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        self.expect_kind(TokenKind::RBracket, "]")?;
        Ok(params)
    }

    fn parse_lifetime_ref(&mut self) -> PResult<Ident> {
        if self.at_keyword("static") {
            let token = self.advance();
            return Ok(Ident {
                name: token.text,
                span: token.span,
            });
        }
        self.parse_ident()
    }

    fn parse_generic_params(&mut self) -> PResult<Vec<GenericParam>> {
        self.expect_kind(TokenKind::LBracket, "[")?;
        let mut params = Vec::new();
        loop {
            params.push(self.parse_generic_param()?);
            if self.peek_kind() == Some(TokenKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        self.expect_kind(TokenKind::RBracket, "]")?;
        Ok(params)
    }

    fn parse_generic_param(&mut self) -> PResult<GenericParam> {
        let name = self.parse_ident()?;
        if self.peek_kind() == Some(TokenKind::Colon) {
            self.advance();
            let bound = self.parse_ident()?;
            let span = combine(&name.span, &bound.span);
            Ok(GenericParam {
                name,
                bound: Some(bound),
                span,
            })
        } else {
            let span = name.span.clone();
            Ok(GenericParam {
                name,
                bound: None,
                span,
            })
        }
    }

    fn parse_params(&mut self) -> PResult<Vec<Param>> {
        let mut params = Vec::new();
        loop {
            params.push(self.parse_param()?);
            if self.peek_kind() == Some(TokenKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        Ok(params)
    }

    fn parse_param(&mut self) -> PResult<Param> {
        let start = self.current_span();
        let modifier = if self.at_keyword("move") {
            self.advance();
            Some(ParamMod::Move)
        } else if self.at_keyword("allocator") {
            self.advance();
            Some(ParamMod::Allocator)
        } else if self.at_keyword("grant") {
            self.advance();
            Some(ParamMod::Grant)
        } else if self.at_keyword("region") {
            self.advance();
            Some(ParamMod::Region)
        } else if self.at_keyword("cancel") {
            self.advance();
            Some(ParamMod::Cancel)
        } else {
            None
        };
        let name = self.parse_ident()?;
        if self.peek_kind() == Some(TokenKind::Colon) {
            self.advance();
            let ty = self.parse_type()?;
            let mut requires = Vec::new();
            if self.at_keyword("requires") {
                let requires_token = self.advance();
                let is_grant_capability = modifier == Some(ParamMod::Grant)
                    && matches!(
                        &ty,
                        Type::Named { name, args, .. }
                            if name.name == "capability" && args.len() == 1
                    );
                if !is_grant_capability {
                    return self.fail(
                        "SYN-UNEXPECTED-TOKEN",
                        requires_token.span,
                        vec!["a grant capability parameter `grant NAME: capability CAP`".to_string()],
                        "requires".to_string(),
                        vec![
                            "the requires annotation is allowed only on a grant capability parameter".to_string(),
                        ],
                        Vec::new(),
                        None,
                    );
                }
                let mut seen: Vec<(Right, Span)> = Vec::new();
                loop {
                    let (right, right_span) = self.parse_right()?;
                    if let Some((_, first_span)) =
                        seen.iter().find(|(seen_right, _)| *seen_right == right)
                    {
                        let related = vec![first_span.clone()];
                        let actual = right.as_str().to_string();
                        return self.fail(
                            "SYN-DUPLICATE-RIGHT",
                            right_span,
                            vec!["each right at most once in one rights set".to_string()],
                            actual,
                            vec!["rights in one requires list are unique".to_string()],
                            related,
                            None,
                        );
                    }
                    seen.push((right, right_span));
                    requires.push(right);
                    // A comma continues the requires list only when the next
                    // token is another right keyword; otherwise it separates
                    // the next parameter of the enclosing parameter list.
                    if self.peek_kind() == Some(TokenKind::Comma) {
                        let next_is_right = matches!(
                            self.tokens.get(self.index + 1),
                            Some(token)
                                if token.kind == TokenKind::Keyword
                                    && matches!(
                                        token.text.as_str(),
                                        "read" | "write" | "call" | "attenuate"
                                    )
                        );
                        if next_is_right {
                            self.advance();
                            continue;
                        }
                    }
                    break;
                }
                // Canonical order of the closed rights set: read, write, call,
                // attenuate (the attenuation canonical order).
                requires.sort_by_key(|right| match right {
                    Right::Read => 0,
                    Right::Write => 1,
                    Right::Call => 2,
                    Right::Attenuate => 3,
                });
            }
            let end = self.prev_span();
            let span = combine(&start, &end);
            Ok(Param {
                modifier,
                name,
                ty,
                requires,
                span,
            })
        } else if matches!(
            self.peek_kind(),
            Some(TokenKind::Comma) | Some(TokenKind::RParen)
        ) {
            self.missing_annotation(&name)
        } else if self.is_eof() {
            self.unexpected_eof(vec![":".to_string()], &[CONSTRAINT_GRAMMAR])
        } else {
            self.fail_expected_token(vec![":".to_string()], &[CONSTRAINT_GRAMMAR])
        }
    }

    fn parse_effects_clause(&mut self) -> PResult<Effects> {
        if self.is_eof() {
            return self.unexpected_eof(
                vec!["effects".to_string()],
                &["function signature requires an explicit effects clause"],
            );
        }
        if !self.at_keyword("effects") {
            let span = self.missing_span();
            let actual = self.actual_current();
            let rem = remediation(&span, "effects none", "MachineApplicable");
            return self.fail(
                "SYN-MISSING-EFFECTS",
                span,
                vec!["effects clause (effects none for the empty set)".to_string()],
                actual,
                vec!["function signature omits the mandatory explicit effect set".to_string()],
                Vec::new(),
                Some(rem),
            );
        }
        let effects_token = self.advance();
        if self.at_keyword("none") {
            let none_token = self.advance();
            let span = combine(&effects_token.span, &none_token.span);
            Ok(Effects::None { span })
        } else {
            let mut refs = Vec::new();
            refs.push(self.parse_effect_name()?);
            while self.peek_kind() == Some(TokenKind::Comma) {
                self.advance();
                refs.push(self.parse_effect_name()?);
            }
            let mut seen: Vec<(String, Span)> = Vec::new();
            for effect in &refs {
                if let Some((_, first_span)) = seen.iter().find(|(name, _)| name == &effect.name) {
                    let related = vec![first_span.clone()];
                    let span = effect.span.clone();
                    let actual = effect.name.clone();
                    return self.fail(
                        "SYN-DUPLICATE-EFFECT",
                        span,
                        vec!["each effect name at most once in one effects list".to_string()],
                        actual,
                        vec!["effect names in one effects list are unique".to_string()],
                        related,
                        None,
                    );
                }
                seen.push((effect.name.clone(), effect.span.clone()));
            }
            let end = self.prev_span();
            let span = combine(&effects_token.span, &end);
            Ok(Effects::Set { refs, span })
        }
    }

    fn parse_effect_name(&mut self) -> PResult<Ident> {
        let mut expected = diag::strings(&EFFECT_KEYWORDS);
        expected.extend(self.declared_effects.iter().cloned());
        match self.peek_token_cloned() {
            Some((TokenKind::Keyword, text, span)) if EFFECT_KEYWORDS.contains(&text.as_str()) => {
                self.advance();
                Ok(Ident { name: text, span })
            }
            Some((TokenKind::Ident, text, span)) if self.declared_effects.contains(&text) => {
                self.advance();
                Ok(Ident { name: text, span })
            }
            Some((_, text, span)) => {
                let actual = match self.peek() {
                    Some(token) => actual_token(token),
                    None => "EOF".to_string(),
                };
                let _ = text;
                let rem = remediation(&span, "memory_mutate", "MaybeIncorrect");
                self.fail(
                    "SYN-UNKNOWN-EFFECT",
                    span,
                    expected,
                    actual,
                    vec![
                        "effect names are the closed effect keyword set or a user-defined effect declared with effect NAME do ... end".to_string(),
                    ],
                    Vec::new(),
                    Some(rem),
                )
            }
            None => {
                let span = self.eof_span.clone();
                self.fail(
                    "SYN-UNKNOWN-EFFECT",
                    span,
                    expected,
                    "EOF".to_string(),
                    vec![
                        "effect names are the closed effect keyword set or a user-defined effect declared with effect NAME do ... end".to_string(),
                    ],
                    Vec::new(),
                    None,
                )
            }
        }
    }

    fn parse_fn_decl(&mut self) -> PResult<FnDecl> {
        let dependent = if self.at_keyword("dependent") {
            self.advance();
            true
        } else {
            false
        };
        let fn_token = self.expect_keyword_plain("fn")?;
        let name = self.parse_ident()?;
        let (generic_params, lifetime_params) = self.parse_decl_params()?;
        self.expect_kind(TokenKind::LParen, "(")?;
        let params = if self.peek_kind() == Some(TokenKind::RParen) {
            Vec::new()
        } else {
            self.parse_params()?
        };
        self.expect_kind(TokenKind::RParen, ")")?;
        let ret = if self.peek_kind() == Some(TokenKind::Arrow) {
            self.advance();
            self.parse_type()?
        } else if self.is_eof()
            || self.peek_kind() == Some(TokenKind::Newline)
            || self.at_keyword("effects")
            || self.at_keyword("do")
        {
            return self.missing_return_annotation(&name);
        } else {
            return self.fail_expected_token(vec!["->".to_string()], &[CONSTRAINT_GRAMMAR]);
        };
        let effects = self.parse_effects_clause()?;
        let do_token = self.expect_special_keyword("do")?;
        self.require_sep(&do_token.span, false)?;
        let cancel_params: Vec<String> = params
            .iter()
            .filter(|p| p.modifier == Some(ParamMod::Cancel))
            .map(|p| p.name.name.clone())
            .collect();
        let saved_cancel_params = std::mem::replace(&mut self.cancel_params, cancel_params);
        let body = self.parse_stmt_block(&do_token.span)?;
        self.cancel_params = saved_cancel_params;
        let end = self.prev_span();
        let span = combine(&fn_token.span, &end);
        Ok(FnDecl {
            name,
            generic_params,
            lifetime_params,
            params,
            ret,
            effects,
            body,
            dependent,
            span,
        })
    }

    fn parse_trait_sig(&mut self) -> PResult<TraitSig> {
        let dependent = if self.at_keyword("dependent") {
            self.advance();
            true
        } else {
            false
        };
        let fn_token = self.expect_keyword_plain("fn")?;
        let name = self.parse_ident()?;
        let (generic_params, lifetime_params) = self.parse_decl_params()?;
        self.expect_kind(TokenKind::LParen, "(")?;
        let params = if self.peek_kind() == Some(TokenKind::RParen) {
            Vec::new()
        } else {
            self.parse_params()?
        };
        self.expect_kind(TokenKind::RParen, ")")?;
        let ret = if self.peek_kind() == Some(TokenKind::Arrow) {
            self.advance();
            self.parse_type()?
        } else if self.is_eof()
            || self.peek_kind() == Some(TokenKind::Newline)
            || self.at_keyword("effects")
            || self.at_keyword("do")
        {
            return self.missing_return_annotation(&name);
        } else {
            return self.fail_expected_token(vec!["->".to_string()], &[CONSTRAINT_GRAMMAR]);
        };
        let effects = self.parse_effects_clause()?;
        let end = self.prev_span();
        let span = combine(&fn_token.span, &end);
        Ok(TraitSig {
            name,
            generic_params,
            lifetime_params,
            params,
            ret,
            effects,
            dependent,
            span,
        })
    }

    /// Post-V1 user-defined effect declaration:
    /// `effect NAME do fn OP(params) -> T effects ... end ... end`.
    fn parse_effect_decl(&mut self) -> PResult<EffectDecl> {
        let effect_token = self.expect_keyword_plain("effect")?;
        let name = self.parse_ident()?;
        let do_token = self.expect_special_keyword("do")?;
        self.require_sep(&do_token.span, false)?;
        let mut ops = Vec::new();
        loop {
            if self.at_keyword("end") {
                break;
            }
            if self.is_eof() {
                return self.unterminated_block(&do_token.span);
            }
            let op = self.parse_trait_sig()?;
            self.require_sep(&do_token.span, false)?;
            ops.push(op);
        }
        let end_token = self.advance();
        let span = combine(&effect_token.span, &end_token.span);
        Ok(EffectDecl { name, ops, span })
    }

    fn parse_record_decl(&mut self) -> PResult<RecordDecl> {
        let record_token = self.expect_keyword_plain("record")?;
        let name = self.parse_ident()?;
        let (generic_params, lifetime_params) = self.parse_decl_params()?;
        self.expect_kind(TokenKind::LBrace, "{")?;
        let fields = if self.peek_kind() == Some(TokenKind::RBrace) {
            Vec::new()
        } else {
            self.parse_field_decls(true)?
        };
        let rbrace = self.expect_kind(TokenKind::RBrace, "}")?;
        let span = combine(&record_token.span, &rbrace.span);
        Ok(RecordDecl {
            name,
            generic_params,
            lifetime_params,
            fields,
            span,
        })
    }

    fn parse_field_decls(&mut self, check_duplicates: bool) -> PResult<Vec<FieldDecl>> {
        let mut fields = Vec::new();
        let mut seen: Vec<(String, Span)> = Vec::new();
        loop {
            let field = self.parse_field_decl()?;
            if check_duplicates {
                if let Some((_, first_span)) =
                    seen.iter().find(|(name, _)| name == &field.name.name)
                {
                    let related = vec![first_span.clone()];
                    let span = field.name.span.clone();
                    let actual = field.name.name.clone();
                    return self.fail(
                        "SYN-DUPLICATE-FIELD",
                        span,
                        vec!["unique field names inside one record".to_string()],
                        actual,
                        vec![
                            "record declaration and record literal field names are unique"
                                .to_string(),
                        ],
                        related,
                        None,
                    );
                }
                seen.push((field.name.name.clone(), field.name.span.clone()));
            }
            fields.push(field);
            if self.peek_kind() == Some(TokenKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        Ok(fields)
    }

    fn parse_field_decl(&mut self) -> PResult<FieldDecl> {
        let name = self.parse_ident()?;
        if self.peek_kind() == Some(TokenKind::Colon) {
            self.advance();
            let ty = self.parse_type()?;
            let end = self.prev_span();
            let span = combine(&name.span, &end);
            Ok(FieldDecl { name, ty, span })
        } else if matches!(
            self.peek_kind(),
            Some(TokenKind::Comma) | Some(TokenKind::RBrace)
        ) {
            self.missing_annotation(&name)
        } else if self.is_eof() {
            self.unexpected_eof(vec![":".to_string()], &[CONSTRAINT_GRAMMAR])
        } else {
            self.fail_expected_token(vec![":".to_string()], &[CONSTRAINT_GRAMMAR])
        }
    }

    fn parse_enum_decl(&mut self) -> PResult<EnumDecl> {
        let enum_token = self.expect_keyword_plain("enum")?;
        let name = self.parse_ident()?;
        let (generic_params, lifetime_params) = self.parse_decl_params()?;
        self.expect_kind(TokenKind::LBrace, "{")?;
        let variants = if self.peek_kind() == Some(TokenKind::RBrace) {
            Vec::new()
        } else {
            self.parse_variants()?
        };
        let rbrace = self.expect_kind(TokenKind::RBrace, "}")?;
        let span = combine(&enum_token.span, &rbrace.span);
        Ok(EnumDecl {
            name,
            generic_params,
            lifetime_params,
            variants,
            span,
        })
    }

    fn parse_variants(&mut self) -> PResult<Vec<Variant>> {
        let mut variants = Vec::new();
        loop {
            variants.push(self.parse_variant()?);
            if self.peek_kind() == Some(TokenKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        Ok(variants)
    }

    fn parse_variant(&mut self) -> PResult<Variant> {
        let name = self.parse_ident()?;
        if self.peek_kind() == Some(TokenKind::LParen) {
            self.advance();
            let payload = if self.peek_kind() == Some(TokenKind::RParen) {
                Vec::new()
            } else {
                self.parse_type_list()?
            };
            let rparen = self.expect_kind(TokenKind::RParen, ")")?;
            let span = combine(&name.span, &rparen.span);
            Ok(Variant {
                name,
                payload,
                span,
            })
        } else {
            let span = name.span.clone();
            Ok(Variant {
                name,
                payload: Vec::new(),
                span,
            })
        }
    }

    fn parse_type_list(&mut self) -> PResult<Vec<Type>> {
        let mut types = Vec::new();
        loop {
            types.push(self.parse_type()?);
            if self.peek_kind() == Some(TokenKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        Ok(types)
    }

    fn parse_trait_decl(&mut self) -> PResult<TraitDecl> {
        let trait_token = self.expect_keyword_plain("trait")?;
        let name = self.parse_ident()?;
        let (generic_params, lifetime_params) = self.parse_decl_params()?;
        let do_token = self.expect_special_keyword("do")?;
        self.require_sep(&do_token.span, false)?;
        let mut sigs = Vec::new();
        loop {
            if self.at_keyword("end") {
                break;
            }
            if self.is_eof() {
                return self.unterminated_block(&do_token.span);
            }
            let sig = self.parse_trait_sig()?;
            self.require_sep(&do_token.span, false)?;
            sigs.push(sig);
        }
        let end_token = self.advance();
        let span = combine(&trait_token.span, &end_token.span);
        Ok(TraitDecl {
            name,
            generic_params,
            lifetime_params,
            sigs,
            span,
        })
    }

    fn parse_impl_decl(&mut self) -> PResult<ImplDecl> {
        let impl_token = self.expect_keyword_plain("impl")?;
        let special = if self.at_keyword("special") {
            self.advance();
            true
        } else {
            false
        };
        let (generic_params, lifetime_params) = self.parse_decl_params()?;
        let trait_name = self.parse_ident()?;
        self.expect_keyword_plain("for")?;
        let for_type = self.parse_type()?;
        let do_token = self.expect_special_keyword("do")?;
        self.require_sep(&do_token.span, false)?;
        let mut items = Vec::new();
        loop {
            if self.at_keyword("end") {
                break;
            }
            if self.is_eof() {
                return self.unterminated_block(&do_token.span);
            }
            let item = self.parse_fn_decl()?;
            self.require_sep(&do_token.span, false)?;
            items.push(item);
        }
        let end_token = self.advance();
        let span = combine(&impl_token.span, &end_token.span);
        Ok(ImplDecl {
            generic_params,
            lifetime_params,
            trait_name,
            for_type,
            items,
            special,
            span,
        })
    }

    fn parse_capability_decl(&mut self) -> PResult<CapabilityDecl> {
        let capability_token = self.expect_keyword_plain("capability")?;
        let name = self.parse_ident()?;
        let mut span = combine(&capability_token.span, &name.span);
        let class = match self.peek_token_cloned() {
            Some((TokenKind::Keyword, text, tok_span)) => match text.as_str() {
                "filesystem" => {
                    self.advance();
                    span = combine(&capability_token.span, &tok_span);
                    Some(CapabilityClass::Filesystem)
                }
                "network" => {
                    self.advance();
                    span = combine(&capability_token.span, &tok_span);
                    Some(CapabilityClass::Network)
                }
                "process_control" => {
                    self.advance();
                    span = combine(&capability_token.span, &tok_span);
                    Some(CapabilityClass::ProcessControl)
                }
                "ffi" => {
                    self.advance();
                    span = combine(&capability_token.span, &tok_span);
                    Some(CapabilityClass::Ffi)
                }
                "device" => {
                    self.advance();
                    span = combine(&capability_token.span, &tok_span);
                    Some(CapabilityClass::Device)
                }
                _ => return self.invalid_capability_class(tok_span, text),
            },
            Some((TokenKind::Ident, text, tok_span)) => {
                return self.invalid_capability_class(tok_span, text)
            }
            _ => None,
        };
        self.capability_classes.push((name.name.clone(), class));
        Ok(CapabilityDecl { name, class, span })
    }

    fn invalid_capability_class<T>(&mut self, span: Span, actual: String) -> PResult<T> {
        let mut expected: Vec<String> = diag::strings(&CAPABILITY_CLASSES);
        expected.push("omitted class for the default attenuable generic class".to_string());
        self.fail(
            "SYN-INVALID-CAPABILITY-CLASS",
            span,
            expected,
            actual,
            vec![
                "closed capability class set; omitted class is the default attenuable generic class"
                    .to_string(),
            ],
            Vec::new(),
            None,
        )
    }

    fn parse_grant_decl(&mut self) -> PResult<GrantDecl> {
        let grant_token = self.expect_keyword_plain("grant")?;
        let capability = self.parse_ident()?;
        // Post-V1 qualified capability name (`grant core.audit_cap at boundary
        // main`); a plain capability name is unchanged.
        let capability = self.parse_qualified_ident_path(capability)?;
        self.expect_keyword_plain("at")?;
        self.expect_keyword_plain("boundary")?;
        let boundary = self.parse_ident()?;
        let audit = if self.at_keyword("audit") {
            let audit_token = self.advance();
            let _ = &audit_token;
            true
        } else {
            false
        };
        let span = if audit {
            combine(&grant_token.span, &self.prev_span())
        } else {
            combine(&grant_token.span, &boundary.span)
        };
        if !audit {
            // A forward-declared or unknown capability is accepted here; a
            // capability declared earlier with a non-attenuable class requires
            // the audit marker.
            if let Some((_, Some(class))) = self
                .capability_classes
                .iter()
                .rev()
                .find(|(name, _)| name == &capability.name)
            {
                if matches!(
                    class,
                    CapabilityClass::ProcessControl
                        | CapabilityClass::Ffi
                        | CapabilityClass::Device
                ) {
                    let span = self.missing_span();
                    let actual = self.actual_current();
                    let rem =
                        remediation(&zero_at_end(&boundary.span), " audit", "MachineApplicable");
                    return self.fail(
                        "SYN-MISSING-AUDIT-MARKER",
                        span,
                        vec!["the keyword \"audit\" after the boundary name".to_string()],
                        actual,
                        vec![
                            "grant for a non-attenuable capability class requires the audit marker"
                                .to_string(),
                        ],
                        Vec::new(),
                        Some(rem),
                    );
                }
            }
        }
        Ok(GrantDecl {
            capability,
            boundary,
            audit,
            span,
        })
    }

    fn parse_const_decl(&mut self) -> PResult<ConstDecl> {
        let const_token = self.expect_keyword_plain("const")?;
        let name = self.parse_ident()?;
        let ty = if self.peek_kind() == Some(TokenKind::Colon) {
            self.advance();
            self.parse_type()?
        } else if self.peek_kind() == Some(TokenKind::Eq) {
            return self.missing_annotation(&name);
        } else if self.is_eof() {
            return self.unexpected_eof(vec![":".to_string()], &[CONSTRAINT_GRAMMAR]);
        } else {
            return self.fail_expected_token(vec![":".to_string()], &[CONSTRAINT_GRAMMAR]);
        };
        self.expect_kind(TokenKind::Eq, "=")?;
        let value = self.parse_expr()?;
        self.expect_keyword_plain("budget")?;
        let budget_token = self.expect_kind(TokenKind::Int, "INT")?;
        let budget = Ident {
            name: budget_token.text,
            span: budget_token.span,
        };
        let end = self.prev_span();
        let span = combine(&const_token.span, &end);
        Ok(ConstDecl {
            name,
            ty,
            value,
            budget,
            span,
        })
    }

    fn parse_export_decl(&mut self) -> PResult<ExportDecl> {
        let export_token = self.expect_keyword_plain("export")?;
        self.expect_keyword_plain("version")?;
        let version_token = self.expect_kind(TokenKind::Int, "INT")?;
        let version = Ident {
            name: version_token.text,
            span: version_token.span,
        };
        let declaration = match self.peek_token_cloned() {
            Some((TokenKind::Keyword, text, _)) if text == "fn" || text == "dependent" => {
                Exportable::Fn(self.parse_fn_decl()?)
            }
            Some((TokenKind::Keyword, text, _)) if text == "capability" => {
                Exportable::Capability(self.parse_capability_decl()?)
            }
            Some((TokenKind::Keyword, text, _)) if text == "const" => {
                Exportable::Const(self.parse_const_decl()?)
            }
            Some((TokenKind::Keyword, text, _)) if text == "record" => {
                Exportable::Record(self.parse_record_decl()?)
            }
            Some((TokenKind::Keyword, text, _)) if text == "enum" => {
                Exportable::Enum(self.parse_enum_decl()?)
            }
            Some(_) => {
                return self.fail_expected_token(
                    vec![
                        "fn".to_string(),
                        "capability".to_string(),
                        "const".to_string(),
                        "record".to_string(),
                        "enum".to_string(),
                    ],
                    &[CONSTRAINT_GRAMMAR],
                );
            }
            None => {
                return self.unexpected_eof(
                    vec![
                        "fn".to_string(),
                        "capability".to_string(),
                        "const".to_string(),
                        "record".to_string(),
                        "enum".to_string(),
                    ],
                    &[CONSTRAINT_GRAMMAR],
                );
            }
        };
        let end = self.prev_span();
        let span = combine(&export_token.span, &end);
        Ok(ExportDecl {
            version,
            declaration,
            span,
        })
    }

    fn parse_type(&mut self) -> PResult<Type> {
        let (kind, text, span) = match self.peek_token_cloned() {
            Some(info) => info,
            None => {
                return self.unexpected_eof(diag::strings(&EXPECTED_TYPE), &[CONSTRAINT_GRAMMAR])
            }
        };
        if kind == TokenKind::Keyword {
            if text == "dependent" {
                self.advance();
                if !self.at_keyword("fn") {
                    return self.fail_expected_token(vec!["fn".to_string()], &[CONSTRAINT_GRAMMAR]);
                }
                return self.parse_fn_type(&span, true);
            }
            match text.as_str() {
                "linear" => {
                    self.advance();
                    let inner = self.parse_base_type()?;
                    let end = self.prev_span();
                    let full = combine(&span, &end);
                    return Ok(Type::Linear {
                        inner: Box::new(inner),
                        span: full,
                    });
                }
                "atomic" => {
                    self.advance();
                    let inner = self.parse_base_type()?;
                    let end = self.prev_span();
                    let full = combine(&span, &end);
                    return Ok(Type::Atomic {
                        inner: Box::new(inner),
                        span: full,
                    });
                }
                "borrow" => {
                    // depth: nested borrow targets.
                    self.enter_depth(&span)?;
                    self.advance();
                    let region = self.parse_lifetime_ref()?;
                    let mutable = if self.at_keyword("mut") {
                        self.advance();
                        true
                    } else {
                        false
                    };
                    let target = self.parse_type()?;
                    self.depth -= 1;
                    let end = self.prev_span();
                    let full = combine(&span, &end);
                    return Ok(Type::Borrow {
                        region,
                        mutable,
                        target: Box::new(target),
                        span: full,
                    });
                }
                "fn" => return self.parse_fn_type(&span, false),
                "secret" => {
                    // Post-V1 IFC type prefix: `secret T`; the inner type is a
                    // full type so `secret linear T` / `secret array T n` work.
                    self.enter_depth(&span)?;
                    self.advance();
                    let inner = self.parse_type()?;
                    self.depth -= 1;
                    let end = self.prev_span();
                    let full = combine(&span, &end);
                    return Ok(Type::Secret {
                        inner: Box::new(inner),
                        span: full,
                    });
                }
                "refine" => {
                    // Post-V1 refinement type: `refine T where <expr>`. The
                    // predicate is an ordinary expression whose `it` identifier
                    // denotes the refined value.
                    self.enter_depth(&span)?;
                    self.advance();
                    let base = self.parse_type()?;
                    self.expect_keyword_plain("where")?;
                    let predicate = self.parse_expr()?;
                    self.depth -= 1;
                    let end = self.prev_span();
                    let full = combine(&span, &end);
                    return Ok(Type::Refined {
                        base: Box::new(base),
                        predicate: Box::new(predicate),
                        span: full,
                    });
                }
                "unwind" => return self.unwind_misplaced(),
                _ => {}
            }
        }
        self.parse_base_type()
    }

    /// Function type: `fn (T, ...) -> T` or post-V1 `dependent fn (T, ...) -> T`.
    /// `start` is the span of the leading `fn` or `dependent` token.
    fn parse_fn_type(&mut self, start: &Span, dependent: bool) -> PResult<Type> {
        // depth: nested function types (through params or return).
        self.enter_depth(start)?;
        self.expect_keyword_plain("fn")?;
        self.expect_kind(TokenKind::LParen, "(")?;
        let params = if self.peek_kind() == Some(TokenKind::RParen) {
            Vec::new()
        } else {
            self.parse_type_list()?
        };
        self.expect_kind(TokenKind::RParen, ")")?;
        self.expect_kind(TokenKind::Arrow, "->")?;
        let ret = self.parse_type()?;
        self.depth -= 1;
        let end = self.prev_span();
        let full = combine(start, &end);
        Ok(Type::Fn {
            params,
            ret: Box::new(ret),
            dependent,
            span: full,
        })
    }

    fn parse_base_type(&mut self) -> PResult<Type> {
        let (kind, text, span) = match self.peek_token_cloned() {
            Some(info) => info,
            None => {
                return self.unexpected_eof(diag::strings(&EXPECTED_TYPE), &[CONSTRAINT_GRAMMAR])
            }
        };
        if kind == TokenKind::Keyword {
            let prim = match text.as_str() {
                "Int" => Some(Prim::Int),
                "Float" => Some(Prim::Float),
                "Bool" => Some(Prim::Bool),
                "Text" => Some(Prim::Text),
                "Bytes" => Some(Prim::Bytes),
                "Unit" => Some(Prim::Unit),
                "Allocator" => Some(Prim::Allocator),
                _ => None,
            };
            if let Some(prim) = prim {
                self.advance();
                return Ok(Type::Prim { kind: prim, span });
            }
            if text == "Region" {
                self.advance();
                let name = Ident {
                    name: text,
                    span: span.clone(),
                };
                return Ok(Type::Named {
                    name,
                    args: Vec::new(),
                    span,
                });
            }
            match text.as_str() {
                "record" => {
                    self.advance();
                    self.expect_kind(TokenKind::LBrace, "{")?;
                    // depth: nested record types through field types.
                    let fields = if self.peek_kind() == Some(TokenKind::RBrace) {
                        Vec::new()
                    } else {
                        self.nested_at(&span, |p| p.parse_field_decls(false))?
                    };
                    let rbrace = self.expect_kind(TokenKind::RBrace, "}")?;
                    let full = combine(&span, &rbrace.span);
                    return Ok(Type::Record { fields, span: full });
                }
                "array" => {
                    self.advance();
                    // depth: nested element types.
                    let elem = self.nested_at(&span, |p| p.parse_type())?;
                    // Grammar v1 size is an integer literal; post-V1 indexed
                    // arrays also accept an identifier bound (`array T n`).
                    let size = match self.peek_token_cloned() {
                        Some((TokenKind::Int | TokenKind::Ident, text, size_span)) => {
                            self.advance();
                            Ident {
                                name: text,
                                span: size_span,
                            }
                        }
                        Some(_) => {
                            return self.fail_expected_token(
                                vec!["INT".to_string(), "IDENT".to_string()],
                                &[CONSTRAINT_GRAMMAR],
                            );
                        }
                        None => {
                            return self.unexpected_eof(
                                vec!["INT".to_string(), "IDENT".to_string()],
                                &[CONSTRAINT_GRAMMAR],
                            );
                        }
                    };
                    let full = combine(&span, &size.span);
                    return Ok(Type::Array {
                        elem: Box::new(elem),
                        size,
                        span: full,
                    });
                }
                "slice" => {
                    self.advance();
                    // depth: nested element types.
                    let elem = self.nested_at(&span, |p| p.parse_type())?;
                    let end = self.prev_span();
                    let full = combine(&span, &end);
                    return Ok(Type::Slice {
                        elem: Box::new(elem),
                        span: full,
                    });
                }
                "capability" => {
                    self.advance();
                    let cap_name = self.parse_ident()?;
                    let cap_name = self.parse_qualified_ident_path(cap_name)?;
                    let cap_span = cap_name.span.clone();
                    let full = combine(&span, &cap_span);
                    let inner = Type::Named {
                        name: cap_name,
                        args: Vec::new(),
                        span: cap_span,
                    };
                    return Ok(Type::Named {
                        name: Ident {
                            name: "capability".to_string(),
                            span: span.clone(),
                        },
                        args: vec![inner],
                        span: full,
                    });
                }
                "Result" | "Option" => {
                    self.advance();
                    if self.peek_kind() != Some(TokenKind::Lt) {
                        return self
                            .fail_expected_token(vec!["<".to_string()], &[CONSTRAINT_GRAMMAR]);
                    }
                    let args = self.parse_generic_args()?;
                    let end = self.prev_span();
                    let full = combine(&span, &end);
                    return Ok(Type::Named {
                        name: Ident {
                            name: text.to_string(),
                            span: span.clone(),
                        },
                        args,
                        span: full,
                    });
                }
                "unwind" => return self.unwind_misplaced(),
                _ => {}
            }
            return self.fail(
                "SYN-EXPECTED-TYPE",
                self.missing_span(),
                diag::strings(&EXPECTED_TYPE),
                self.actual_current(),
                diag::strings(&[CONSTRAINT_GRAMMAR]),
                Vec::new(),
                None,
            );
        }
        if kind == TokenKind::Ident {
            self.advance();
            let first = Ident {
                name: text,
                span: span.clone(),
            };
            let name = self.parse_qualified_ident_path(first)?;
            if self.peek_kind() == Some(TokenKind::Lt) {
                let args = self.parse_generic_args()?;
                let end = self.prev_span();
                let full = combine(&span, &end);
                Ok(Type::Named {
                    name,
                    args,
                    span: full,
                })
            } else {
                Ok(Type::Named {
                    name,
                    args: Vec::new(),
                    span,
                })
            }
        } else if kind == TokenKind::LParen {
            self.advance();
            // depth: nested tuple element types.
            let (elems, rparen) = self.nested_at(&span, |p| {
                let first = p.parse_type()?;
                p.expect_kind(TokenKind::Comma, ",")?;
                let mut elems = vec![first];
                elems.push(p.parse_type()?);
                while p.peek_kind() == Some(TokenKind::Comma) {
                    p.advance();
                    elems.push(p.parse_type()?);
                }
                let rparen = p.expect_kind(TokenKind::RParen, ")")?;
                Ok((elems, rparen))
            })?;
            let full = combine(&span, &rparen.span);
            Ok(Type::Tuple { elems, span: full })
        } else {
            self.fail(
                "SYN-EXPECTED-TYPE",
                self.missing_span(),
                diag::strings(&EXPECTED_TYPE),
                self.actual_current(),
                diag::strings(&[CONSTRAINT_GRAMMAR]),
                Vec::new(),
                None,
            )
        }
    }

    fn parse_generic_args(&mut self) -> PResult<Vec<Type>> {
        // depth: nested generic arguments, anchored at the opening "<".
        let lt_span = self.current_span();
        self.nested_at(&lt_span, |p| {
            p.advance();
            p.type_depth += 1;
            let mut args = Vec::new();
            loop {
                args.push(p.parse_type()?);
                if p.peek_kind() == Some(TokenKind::Comma) {
                    p.advance();
                    continue;
                }
                break;
            }
            match p.peek_kind() {
                Some(TokenKind::Gt) => {
                    p.advance();
                }
                None => {
                    return p.unexpected_eof(vec![">".to_string()], &[CONSTRAINT_GRAMMAR]);
                }
                Some(_) => {
                    return p.fail_expected_token(vec![">".to_string()], &[CONSTRAINT_GRAMMAR]);
                }
            }
            p.type_depth -= 1;
            Ok(args)
        })
    }

    fn parse_stmt_block(&mut self, do_span: &Span) -> PResult<Vec<Stmt>> {
        // Top-level do-blocks (a fn body): NOT counted as nesting, so the
        // statements and expressions inside a fn start at depth 0. This keeps
        // 128 nested parens inside a fn body at depth exactly 128 (card A6).
        self.parse_stmt_block_inner(do_span)
    }

    fn parse_nested_stmt_block(&mut self, do_span: &Span) -> PResult<Vec<Stmt>> {
        // depth: every nested do-block (scope, region) counts one nesting
        // level, anchored at its `do` keyword.
        self.nested_at(do_span, |p| p.parse_stmt_block_inner(do_span))
    }

    fn parse_stmt_block_inner(&mut self, do_span: &Span) -> PResult<Vec<Stmt>> {
        let mut stmts = Vec::new();
        loop {
            if self.at_keyword("end") {
                break;
            }
            if self.is_eof() {
                return self.unterminated_block(do_span);
            }
            let stmt = self.parse_stmt()?;
            self.require_sep(do_span, true)?;
            stmts.push(stmt);
        }
        self.advance();
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> PResult<Stmt> {
        if self.at_keyword("let") {
            return self.parse_let_stmt();
        }
        if self.at_keyword("ret") {
            return self.parse_ret_stmt();
        }
        if self.at_keyword("scope") {
            return self.parse_scope_stmt();
        }
        if self.at_keyword("region") || self.at_keyword("arena") {
            if self.at_keyword("region") || self.looks_like_arena_stmt() {
                return self.parse_region_stmt();
            }
        }
        if self.at_keyword("detached") {
            return self.parse_detached_task_stmt();
        }
        if self.at_keyword("task") {
            let span = self.current_span();
            let actual = self.actual_current();
            return self.fail(
                "SYN-TASK-OUTSIDE-SCOPE",
                span,
                vec!["a \"scope ... do ... join ... end\" block enclosing the task".to_string()],
                actual,
                vec!["scope is the only task-creation form; no detached task exists".to_string()],
                Vec::new(),
                None,
            );
        }
        if self.at_keyword("checkpoint") {
            return self.parse_checkpoint_stmt();
        }
        if self.at_keyword("low_level") {
            return self.low_level_misplaced();
        }
        if self.at_keyword("unload") {
            return self.parse_unload_stmt();
        }
        if self.at_keyword("load") && self.peek_next_kind() == Some(TokenKind::String) {
            return self.parse_load_stmt();
        }
        if self.looks_like_assignment() {
            return self.parse_assign_stmt();
        }
        let expr = self.parse_expr()?;
        let span = expr.span.clone();
        Ok(Stmt::Expr { expr, span })
    }

    /// `arena NAME alloc ALLOCATOR do` versus an identifier expression that
    /// starts with the legacy identifier `arena` (golden corpus compatibility).
    fn looks_like_arena_stmt(&self) -> bool {
        let first = self.tokens.get(self.index + 1);
        matches!(
            first.map(|t| t.kind),
            Some(TokenKind::Ident) | Some(TokenKind::Keyword)
        ) && first.map(|t| t.text.as_str()) != Some("do")
            && first.map(|t| t.text.as_str()) != Some("end")
    }

    fn looks_like_assignment(&self) -> bool {
        if self.tokens.get(self.index).map(|token| token.kind) != Some(TokenKind::Ident) {
            return false;
        }
        let mut cursor = self.index + 1;
        while self.tokens.get(cursor).map(|token| token.kind) == Some(TokenKind::Dot) {
            if self.tokens.get(cursor + 1).map(|token| token.kind) != Some(TokenKind::Ident) {
                return false;
            }
            cursor += 2;
        }
        self.tokens.get(cursor).map(|token| token.kind) == Some(TokenKind::Eq)
    }

    fn parse_let_stmt(&mut self) -> PResult<Stmt> {
        let let_token = self.advance();
        let mutable = if self.at_keyword("mut") {
            self.advance();
            true
        } else {
            false
        };
        let name = self.parse_ident()?;
        let ty = if self.peek_kind() == Some(TokenKind::Colon) {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };
        if self.peek_kind() != Some(TokenKind::Eq) {
            return self.fail_expected_token(vec!["=".to_string()], &[CONSTRAINT_GRAMMAR]);
        }
        self.advance();
        let value = self.parse_expr()?;
        let end = self.prev_span();
        let span = combine(&let_token.span, &end);
        Ok(Stmt::Let {
            mutable,
            name,
            ty,
            value,
            span,
        })
    }

    fn parse_assign_stmt(&mut self) -> PResult<Stmt> {
        let start = self.current_span();
        let target = self.parse_lvalue()?;
        self.expect_kind(TokenKind::Eq, "=")?;
        let value = self.parse_expr()?;
        let end = self.prev_span();
        let span = combine(&start, &end);
        Ok(Stmt::Assign {
            target,
            value,
            span,
        })
    }

    fn parse_lvalue(&mut self) -> PResult<LValue> {
        let start = self.current_span();
        let first = self.parse_ident()?;
        let mut parts = vec![first];
        while self.peek_kind() == Some(TokenKind::Dot) {
            self.advance();
            parts.push(self.parse_ident()?);
        }
        let end = self.prev_span();
        let span = combine(&start, &end);
        Ok(LValue { parts, span })
    }

    fn parse_ret_stmt(&mut self) -> PResult<Stmt> {
        let ret_token = self.advance();
        let value = self.parse_expr()?;
        let end = self.prev_span();
        let span = combine(&ret_token.span, &end);
        Ok(Stmt::Ret { value, span })
    }

    fn parse_scope_stmt(&mut self) -> PResult<Stmt> {
        let scope_token = self.advance();
        let name = self.parse_ident()?;
        if self.at_keyword("do") {
            // Legacy `scope NAME do ... end` compatibility form (golden corpus).
            let do_token = self.expect_special_keyword("do")?;
            self.require_sep(&do_token.span, false)?;
            let body = self.parse_nested_stmt_block(&do_token.span)?;
            let end = self.prev_span();
            let span = combine(&scope_token.span, &end);
            return Ok(Stmt::Scope {
                name,
                policy: None,
                timeout: None,
                cancel: None,
                body,
                span,
            });
        }
        let policy = if self.at_keyword("fail_fast") {
            self.advance();
            ScopePolicy::FailFast
        } else if self.at_keyword("collect_all") {
            self.advance();
            ScopePolicy::CollectAll
        } else {
            let span = self.missing_span();
            let actual = self.actual_current();
            let remediation = if self.at_keyword("timeout") {
                Some(remediation(&span, "fail_fast", "MachineApplicable"))
            } else {
                Some(remediation(
                    &span,
                    "<fail_fast|collect_all>",
                    "HasPlaceholders",
                ))
            };
            return self.fail(
                "SYN-MISSING-SCOPE-POLICY",
                span,
                vec!["fail_fast".to_string(), "collect_all".to_string()],
                actual,
                vec!["scope header requires an explicit failure policy".to_string()],
                Vec::new(),
                remediation,
            );
        };
        let timeout = if self.at_keyword("timeout") {
            self.parse_timeout_clause()?
        } else {
            let span = self.missing_span();
            let actual = self.actual_current();
            let remediation = remediation(&span, "timeout <duration>", "HasPlaceholders");
            return self.fail(
                "SYN-MISSING-SCOPE-TIMEOUT",
                span,
                vec![
                    "timeout followed by a positive decimal integer and milliseconds or seconds"
                        .to_string(),
                ],
                actual,
                vec!["scope header requires an explicit bounded timeout".to_string()],
                Vec::new(),
                Some(remediation),
            );
        };
        self.expect_special_keyword("cancel")?;
        let cancel = self.parse_ident()?;
        let do_token = self.expect_special_keyword("do")?;
        self.require_sep(&do_token.span, false)?;
        self.scope_cancels.push(cancel.name.clone());
        let body = self.parse_scope_body(&do_token.span)?;
        self.scope_cancels.pop();
        let end = self.prev_span();
        let span = combine(&scope_token.span, &end);
        Ok(Stmt::Scope {
            name,
            policy: Some(policy),
            timeout: Some(timeout),
            cancel: Some(cancel),
            body,
            span,
        })
    }

    fn parse_timeout_clause(&mut self) -> PResult<TimeoutClause> {
        let timeout_token = self.advance();
        let value = match self.peek_token_cloned() {
            Some((TokenKind::Int, text, span)) => {
                let digits = text.replace('_', "");
                if digits.is_empty() || digits == "0" || digits.chars().any(|c| !c.is_ascii_digit())
                {
                    return self.timeout_invalid(span, text);
                }
                self.advance();
                Ident { name: text, span }
            }
            Some((_, text, span)) => return self.timeout_invalid(span, text),
            None => {
                return self.unexpected_eof(
                    vec!["positive decimal integer".to_string()],
                    &["scope timeout requires a positive integer duration"],
                )
            }
        };
        let unit = if self.at_keyword("milliseconds") {
            self.advance();
            TimeUnit::Milliseconds
        } else if self.at_keyword("seconds") {
            self.advance();
            TimeUnit::Seconds
        } else {
            let span = self.missing_span();
            let actual = self.actual_current();
            return self.timeout_invalid(span, actual);
        };
        let span = combine(&timeout_token.span, &self.prev_span());
        Ok(TimeoutClause { value, unit, span })
    }

    fn timeout_invalid<T>(&mut self, span: Span, actual: String) -> PResult<T> {
        let remediation = remediation(&span, "milliseconds", "MaybeIncorrect");
        self.fail(
            "SYN-SCOPE-TIMEOUT-INVALID",
            span,
            vec![
                "milliseconds".to_string(),
                "seconds".to_string(),
                "a positive decimal integer duration".to_string(),
            ],
            actual,
            vec!["scope timeout uses a positive integer and the closed time unit set".to_string()],
            Vec::new(),
            Some(remediation),
        )
    }

    fn parse_scope_body(&mut self, do_span: &Span) -> PResult<Vec<Stmt>> {
        self.nested_at(do_span, |p| {
            let mut stmts = Vec::new();
            loop {
                if p.at_keyword("join") {
                    break;
                }
                if p.at_keyword("end") {
                    let span = p.current_span();
                    let actual = p.actual_current();
                    let rem = remediation(&p.missing_span(), "join", "MachineApplicable");
                    return p.fail(
                        "SYN-MISSING-SCOPE-JOIN",
                        span,
                        vec!["the keyword \"join\" on its own line before \"end\"".to_string()],
                        actual,
                        vec!["scope exit joins every child task".to_string()],
                        Vec::new(),
                        Some(rem),
                    );
                }
                if p.is_eof() {
                    return p.unterminated_block(do_span);
                }
                let stmt = if p.at_keyword("task") {
                    p.parse_task_stmt()?
                } else {
                    p.parse_stmt()?
                };
                p.require_sep(do_span, true)?;
                stmts.push(stmt);
            }
            let join_token = p.advance();
            // join is alone on its own line before end.
            p.require_sep(do_span, false)?;
            if !p.at_keyword("end") {
                if p.is_eof() {
                    return p.unterminated_block(do_span);
                }
                return p.fail_expected_token(vec!["end".to_string()], &[CONSTRAINT_GRAMMAR]);
            }
            let _ = join_token;
            p.advance();
            Ok(stmts)
        })
    }

    fn parse_task_stmt(&mut self) -> PResult<Stmt> {
        let task_token = self.advance();
        let name = self.parse_ident()?;
        let do_token = self.expect_special_keyword("do")?;
        self.require_sep(&do_token.span, false)?;
        let body = self.parse_nested_stmt_block(&do_token.span)?;
        let end = self.prev_span();
        let span = combine(&task_token.span, &end);
        Ok(Stmt::Task { name, body, span })
    }

    /// Post-V1 detached task: `detached task NAME do ... end`.
    fn parse_detached_task_stmt(&mut self) -> PResult<Stmt> {
        let detached_token = self.advance();
        self.expect_keyword_plain("task")?;
        let name = self.parse_ident()?;
        let do_token = self.expect_special_keyword("do")?;
        self.require_sep(&do_token.span, false)?;
        let body = self.parse_nested_stmt_block(&do_token.span)?;
        let end = self.prev_span();
        let span = combine(&detached_token.span, &end);
        Ok(Stmt::DetachedTask { name, body, span })
    }

    fn parse_checkpoint_stmt(&mut self) -> PResult<Stmt> {
        let checkpoint_token = self.advance();
        let token = self.parse_ident()?;
        if !self.scope_cancels.contains(&token.name) && !self.cancel_params.contains(&token.name) {
            let span = token.span.clone();
            let actual = token.name.clone();
            return self.fail(
                "SYN-CANCEL-TOKEN-UNDECLARED",
                span,
                vec![
                    "the enclosing scope's declared cancel token name or a \"cancel\" parameter name in scope"
                        .to_string(),
                ],
                actual,
                vec!["checkpoint must name a declared cancel token".to_string()],
                Vec::new(),
                None,
            );
        }
        let span = combine(&checkpoint_token.span, &token.span);
        Ok(Stmt::Checkpoint { token, span })
    }

    fn parse_region_stmt(&mut self) -> PResult<Stmt> {
        let region_token = self.advance();
        let arena = region_token.text == "arena";
        let name = self.parse_ident()?;
        self.expect_keyword_plain("alloc")?;
        let alloc = self.parse_ident()?;
        let do_token = self.expect_special_keyword("do")?;
        self.require_sep(&do_token.span, false)?;
        let body = self.parse_nested_stmt_block(&do_token.span)?;
        let end = self.prev_span();
        let span = combine(&region_token.span, &end);
        Ok(Stmt::Region {
            name,
            alloc,
            arena,
            body,
            span,
        })
    }

    fn parse_load_stmt(&mut self) -> PResult<Stmt> {
        let load_token = self.advance();
        let string_token = self.expect_kind(TokenKind::String, "STRING")?;
        let path = Ident {
            name: string_token.text,
            span: string_token.span.clone(),
        };
        let span = combine(&load_token.span, &string_token.span);
        Ok(Stmt::Load { path, span })
    }

    fn parse_unload_stmt(&mut self) -> PResult<Stmt> {
        let unload_token = self.advance();
        let name = self.parse_ident()?;
        let span = combine(&unload_token.span, &name.span);
        Ok(Stmt::Unload { name, span })
    }

    fn parse_expr(&mut self) -> PResult<Expr> {
        self.parse_or_expr()
    }

    fn parse_or_expr(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_and_expr()?;
        while self.at_keyword("or") {
            self.advance();
            let rhs = self.parse_and_expr()?;
            let end = self.prev_span();
            let span = combine(&lhs.span, &end);
            lhs = Expr {
                kind: ExprKind::BinOp {
                    op: BinOp::Or,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                ext: None,
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_and_expr(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_cmp_expr()?;
        while self.at_keyword("and") {
            self.advance();
            let rhs = self.parse_cmp_expr()?;
            let end = self.prev_span();
            let span = combine(&lhs.span, &end);
            lhs = Expr {
                kind: ExprKind::BinOp {
                    op: BinOp::And,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                ext: None,
                span,
            };
        }
        Ok(lhs)
    }

    fn peek_cmp_op(&self) -> Option<BinOp> {
        let token = self.peek()?;
        if token.kind != TokenKind::Keyword {
            return None;
        }
        match token.text.as_str() {
            "eq" => Some(BinOp::Eq),
            "ne" => Some(BinOp::Ne),
            "lt" => Some(BinOp::Lt),
            "le" => Some(BinOp::Le),
            "gt" => Some(BinOp::Gt),
            "ge" => Some(BinOp::Ge),
            _ => None,
        }
    }

    fn parse_cmp_expr(&mut self) -> PResult<Expr> {
        let lhs = self.parse_add_expr()?;
        if let Some(op) = self.peek_cmp_op() {
            self.advance();
            let rhs = self.parse_add_expr()?;
            let end = self.prev_span();
            let span = combine(&lhs.span, &end);
            return Ok(Expr {
                kind: ExprKind::BinOp {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                ext: None,
                span,
            });
        }
        Ok(lhs)
    }

    fn parse_add_expr(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_mul_expr()?;
        loop {
            let op = if self.at_keyword("add") {
                BinOp::Add
            } else if self.at_keyword("sub") {
                BinOp::Sub
            } else {
                break;
            };
            self.advance();
            let rhs = self.parse_mul_expr()?;
            let end = self.prev_span();
            let span = combine(&lhs.span, &end);
            lhs = Expr {
                kind: ExprKind::BinOp {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                ext: None,
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_mul_expr(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_unary()?;
        loop {
            let op = if self.at_keyword("mul") {
                BinOp::Mul
            } else if self.at_keyword("div") {
                BinOp::Div
            } else if self.at_keyword("rem") {
                BinOp::Rem
            } else {
                break;
            };
            self.advance();
            let rhs = self.parse_unary()?;
            let end = self.prev_span();
            let span = combine(&lhs.span, &end);
            lhs = Expr {
                kind: ExprKind::BinOp {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                ext: None,
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> PResult<Expr> {
        // depth: nested prefix operators (not / move / borrow / declassify).
        if self.at_keyword("not")
            || self.at_keyword("move")
            || self.at_keyword("borrow")
            || self.at_keyword("declassify")
        {
            return self.nested(|p| p.parse_unary_prefix());
        }
        self.parse_postfix()
    }

    fn parse_unary_prefix(&mut self) -> PResult<Expr> {
        if self.at_keyword("not") {
            let token = self.advance();
            let expr = self.parse_unary()?;
            let end = self.prev_span();
            let span = combine(&token.span, &end);
            return Ok(Expr {
                kind: ExprKind::Not {
                    expr: Box::new(expr),
                },
                ext: None,
                span,
            });
        }
        if self.at_keyword("move") {
            let token = self.advance();
            let expr = self.parse_unary()?;
            let end = self.prev_span();
            let span = combine(&token.span, &end);
            return Ok(Expr {
                kind: ExprKind::Move {
                    expr: Box::new(expr),
                },
                ext: None,
                span,
            });
        }
        if self.at_keyword("borrow") {
            let token = self.advance();
            let region = self.parse_lifetime_ref()?;
            let mutable = if self.at_keyword("mut") {
                self.advance();
                true
            } else {
                false
            };
            let target = self.parse_unary()?;
            let end = self.prev_span();
            let span = combine(&token.span, &end);
            return Ok(Expr {
                kind: ExprKind::Borrow {
                    region,
                    mutable,
                    target: Box::new(target),
                },
                ext: None,
                span,
            });
        }
        if self.at_keyword("declassify") {
            let token = self.advance();
            let expr = self.parse_unary()?;
            let end = self.prev_span();
            let span = combine(&token.span, &end);
            return Ok(Expr {
                kind: ExprKind::Declassify {
                    expr: Box::new(expr),
                },
                ext: None,
                span,
            });
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> PResult<Expr> {
        let mut base = self.parse_atom()?;
        loop {
            if self.peek_kind() == Some(TokenKind::Dot) {
                self.advance();
                let field = self.parse_ident()?;
                let span = combine(&base.span, &field.span);
                base = Expr {
                    kind: ExprKind::Field {
                        base: Box::new(base),
                        field,
                    },
                    ext: None,
                    span,
                };
            } else if self.peek_kind() == Some(TokenKind::LParen) {
                // depth: recursive call arguments such as f(f(f(...))).
                let lp_span = self.current_span();
                let args = self.nested_at(&lp_span, |p| {
                    p.advance();
                    if p.peek_kind() == Some(TokenKind::RParen) {
                        Ok(Vec::new())
                    } else {
                        p.parse_args()
                    }
                })?;
                let rparen = self.expect_kind(TokenKind::RParen, ")")?;
                let span = combine(&base.span, &rparen.span);
                base = Expr {
                    kind: ExprKind::Call {
                        callee: Box::new(base),
                        args,
                    },
                    ext: None,
                    span,
                };
            } else if self.at_keyword("propagate") {
                let token = self.advance();
                let span = combine(&base.span, &token.span);
                base = Expr {
                    kind: ExprKind::Unit,
                    ext: Some(ExprExt::Propagate {
                        operand: Box::new(base),
                    }),
                    span,
                };
            } else {
                break;
            }
        }
        Ok(base)
    }

    fn parse_args(&mut self) -> PResult<Vec<Expr>> {
        let mut args = Vec::new();
        loop {
            args.push(self.parse_expr()?);
            if self.peek_kind() == Some(TokenKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        Ok(args)
    }

    fn expected_expr<T>(&mut self) -> PResult<T> {
        if self.is_eof() {
            return self.unexpected_eof(vec!["<expr>".to_string()], &[CONSTRAINT_GRAMMAR]);
        }
        let span = self.missing_span();
        let actual = self.actual_current();
        let rem = remediation(&span, "<expr>", "MaybeIncorrect");
        self.fail(
            "SYN-EXPECTED-EXPR",
            span,
            diag::strings(&EXPECTED_EXPR),
            actual,
            diag::strings(&[CONSTRAINT_GRAMMAR]),
            Vec::new(),
            Some(rem),
        )
    }

    fn parse_atom(&mut self) -> PResult<Expr> {
        let (kind, text, span) = match self.peek_token_cloned() {
            Some(info) => info,
            None => return self.expected_expr(),
        };
        match kind {
            TokenKind::Int => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::Int { text },
                    ext: None,
                    span,
                })
            }
            TokenKind::Float => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::Float { text },
                    ext: None,
                    span,
                })
            }
            TokenKind::String => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::String { text },
                    ext: None,
                    span,
                })
            }
            TokenKind::Ident => {
                self.advance();
                let ident = Ident {
                    name: text,
                    span: span.clone(),
                };
                Ok(Expr {
                    kind: ExprKind::Ident(ident),
                    ext: None,
                    span,
                })
            }
            TokenKind::Keyword => match text.as_str() {
                "true" => {
                    self.advance();
                    Ok(Expr {
                        kind: ExprKind::Bool(true),
                        ext: None,
                        span,
                    })
                }
                "false" => {
                    self.advance();
                    Ok(Expr {
                        kind: ExprKind::Bool(false),
                        ext: None,
                        span,
                    })
                }
                "unit" => {
                    self.advance();
                    Ok(Expr {
                        kind: ExprKind::Unit,
                        ext: None,
                        span,
                    })
                }
                "none" => {
                    self.advance();
                    let ident = Ident {
                        name: "none".to_string(),
                        span: span.clone(),
                    };
                    Ok(Expr {
                        kind: ExprKind::Ident(ident),
                        ext: None,
                        span,
                    })
                }
                "propagate" => {
                    let rem = vec!["expr propagate".to_string()];
                    self.fail(
                        "SYN-PROPAGATE-MISPLACED",
                        span,
                        rem,
                        "propagate".to_string(),
                        vec![
                            "propagation is postfix only; write the propagated operand before propagate"
                                .to_string(),
                        ],
                        Vec::new(),
                        None,
                    )
                }
                "attenuate" => self.nested(|p| p.parse_attenuate_expr()),
                "convert_to" => self.nested(|p| p.parse_convert_expr()),
                "panic" => self.nested(|p| p.parse_panic_expr()),
                "handler" => self.nested(|p| p.parse_handler_expr()),
                "perform" => self.nested(|p| p.parse_perform_expr()),
                "resume" => self.nested(|p| p.parse_resume_expr()),
                "unwind" => self.unwind_misplaced(),
                "if" => self.nested(|p| p.parse_if_expr()),
                "match" => self.nested(|p| p.parse_match_expr()),
                "atomic" => self.nested(|p| p.parse_atomic_expr()),
                "alloc" => self.parse_alloc_expr(),
                "load" => self.parse_load_expr(),
                "store" => self.nested(|p| p.parse_store_expr()),
                "cas" => self.nested(|p| p.parse_cas_expr()),
                "dispatch" => self.nested(|p| p.parse_dispatch_expr()),
                "array" => self.nested(|p| p.parse_array_expr()),
                other if LEGACY_KEYWORD_IDENTS.contains(&other) => {
                    let text = other.to_string();
                    self.advance();
                    let ident = Ident {
                        name: text,
                        span: span.clone(),
                    };
                    Ok(Expr {
                        kind: ExprKind::Ident(ident),
                        ext: None,
                        span,
                    })
                }
                _ => self.expected_expr(),
            },
            TokenKind::LParen => self.nested(|p| p.parse_paren_or_tuple()),
            TokenKind::LBrace => self.nested(|p| p.parse_record_expr()),
            _ => self.expected_expr(),
        }
    }

    fn parse_paren_or_tuple(&mut self) -> PResult<Expr> {
        let lparen = self.advance();
        let first = self.parse_expr()?;
        if self.peek_kind() == Some(TokenKind::Comma) {
            self.advance();
            let mut elems = vec![first];
            elems.push(self.parse_expr()?);
            while self.peek_kind() == Some(TokenKind::Comma) {
                self.advance();
                elems.push(self.parse_expr()?);
            }
            let rparen = self.expect_kind(TokenKind::RParen, ")")?;
            let span = combine(&lparen.span, &rparen.span);
            Ok(Expr {
                kind: ExprKind::Tuple(elems),
                ext: None,
                span,
            })
        } else {
            let rparen = self.expect_kind(TokenKind::RParen, ")")?;
            let span = combine(&lparen.span, &rparen.span);
            Ok(Expr {
                kind: ExprKind::Paren {
                    inner: Box::new(first),
                },
                ext: None,
                span,
            })
        }
    }

    fn parse_record_expr(&mut self) -> PResult<Expr> {
        let lbrace = self.advance();
        let mut fields = Vec::new();
        if self.peek_kind() == Some(TokenKind::RBrace) {
            let rbrace = self.advance();
            let span = combine(&lbrace.span, &rbrace.span);
            return Ok(Expr {
                kind: ExprKind::RecordLit(fields),
                ext: None,
                span,
            });
        }
        let mut seen: Vec<(String, Span)> = Vec::new();
        loop {
            let field = self.parse_field_init()?;
            if let Some((_, first_span)) = seen.iter().find(|(name, _)| name == &field.name.name) {
                let related = vec![first_span.clone()];
                let span = field.name.span.clone();
                let actual = field.name.name.clone();
                return self.fail(
                    "SYN-DUPLICATE-FIELD",
                    span,
                    vec!["unique field names inside one record".to_string()],
                    actual,
                    vec![
                        "record declaration and record literal field names are unique".to_string(),
                    ],
                    related,
                    None,
                );
            }
            seen.push((field.name.name.clone(), field.name.span.clone()));
            fields.push(field);
            if self.peek_kind() == Some(TokenKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        let rbrace = self.expect_kind(TokenKind::RBrace, "}")?;
        let span = combine(&lbrace.span, &rbrace.span);
        Ok(Expr {
            kind: ExprKind::RecordLit(fields),
            ext: None,
            span,
        })
    }

    fn parse_field_init(&mut self) -> PResult<FieldInit> {
        let name = self.parse_ident()?;
        self.expect_kind(TokenKind::Colon, ":")?;
        let value = self.parse_expr()?;
        let end = self.prev_span();
        let span = combine(&name.span, &end);
        Ok(FieldInit { name, value, span })
    }

    fn parse_array_expr(&mut self) -> PResult<Expr> {
        let array_token = self.advance();
        self.expect_kind(TokenKind::LParen, "(")?;
        let elems = if self.peek_kind() == Some(TokenKind::RParen) {
            Vec::new()
        } else {
            self.parse_args()?
        };
        let rparen = self.expect_kind(TokenKind::RParen, ")")?;
        let span = combine(&array_token.span, &rparen.span);
        Ok(Expr {
            kind: ExprKind::ArrayLit(elems),
            ext: None,
            span,
        })
    }

    fn parse_if_expr(&mut self) -> PResult<Expr> {
        let if_token = self.advance();
        let cond = self.parse_expr()?;
        self.expect_special_keyword("then")?;
        let then_branch = self.parse_expr()?;
        self.expect_special_keyword("else")?;
        let else_branch = self.parse_expr()?;
        let end = self.prev_span();
        let span = combine(&if_token.span, &end);
        Ok(Expr {
            kind: ExprKind::If {
                cond: Box::new(cond),
                then_branch: Box::new(then_branch),
                else_branch: Box::new(else_branch),
            },
            ext: None,
            span,
        })
    }

    fn parse_match_expr(&mut self) -> PResult<Expr> {
        let match_token = self.advance();
        let scrutinee = self.parse_expr()?;
        self.expect_kind(TokenKind::LBrace, "{")?;
        let mut arms = Vec::new();
        loop {
            arms.push(self.parse_arm()?);
            match self.peek_kind() {
                Some(TokenKind::Comma) => {
                    self.advance();
                    continue;
                }
                Some(TokenKind::RBrace) => break,
                None => {
                    return self.unexpected_eof(vec!["}".to_string()], &[CONSTRAINT_GRAMMAR]);
                }
                Some(_) => {
                    return self.fail_expected_token(
                        vec![",".to_string(), "}".to_string()],
                        &[CONSTRAINT_GRAMMAR],
                    );
                }
            }
        }
        let rbrace = self.advance();
        let span = combine(&match_token.span, &rbrace.span);
        Ok(Expr {
            kind: ExprKind::Match {
                scrutinee: Box::new(scrutinee),
                arms,
            },
            ext: None,
            span,
        })
    }

    fn parse_arm(&mut self) -> PResult<Arm> {
        let start = self.current_span();
        let pattern = self.parse_pattern()?;
        self.expect_kind(TokenKind::Arrow, "->")?;
        let body = self.parse_expr()?;
        let end = self.prev_span();
        let span = combine(&start, &end);
        Ok(Arm {
            pattern,
            body,
            span,
        })
    }

    fn parse_pattern(&mut self) -> PResult<Pattern> {
        let (kind, text, span) = match self.peek_token_cloned() {
            Some(info) => info,
            None => {
                return self.unexpected_eof(diag::strings(&EXPECTED_PATTERN), &[CONSTRAINT_GRAMMAR])
            }
        };
        match kind {
            TokenKind::Wildcard => {
                self.advance();
                Ok(Pattern::Wildcard { span })
            }
            TokenKind::Int => {
                self.advance();
                Ok(Pattern::Int { text, span })
            }
            TokenKind::String => {
                self.advance();
                Ok(Pattern::String { text, span })
            }
            TokenKind::Keyword if text == "true" => {
                self.advance();
                Ok(Pattern::Bool { value: true, span })
            }
            TokenKind::Keyword if text == "false" => {
                self.advance();
                Ok(Pattern::Bool { value: false, span })
            }
            TokenKind::Keyword if text == "none" => {
                self.advance();
                Ok(Pattern::Ident {
                    name: Ident {
                        name: "none".to_string(),
                        span,
                    },
                })
            }
            TokenKind::Keyword if text == "unwind" => self.unwind_misplaced(),
            TokenKind::Keyword if LEGACY_KEYWORD_IDENTS.contains(&text.as_str()) => {
                self.advance();
                let name = Ident {
                    name: text,
                    span: span.clone(),
                };
                let name = self.parse_qualified_ident_path(name)?;
                match self.peek_kind() {
                    Some(TokenKind::LParen) => {
                        let lp_span = self.current_span();
                        self.enter_depth(&lp_span)?;
                        self.advance();
                        let mut payload = Vec::new();
                        if self.peek_kind() != Some(TokenKind::RParen) {
                            loop {
                                payload.push(self.parse_pattern()?);
                                if self.peek_kind() == Some(TokenKind::Comma) {
                                    self.advance();
                                    continue;
                                }
                                break;
                            }
                        }
                        let rparen = self.expect_kind(TokenKind::RParen, ")")?;
                        self.depth -= 1;
                        let full = combine(&span, &rparen.span);
                        Ok(Pattern::Variant {
                            name,
                            payload,
                            span: full,
                        })
                    }
                    Some(TokenKind::LBrace) => {
                        let lb_span = self.current_span();
                        self.enter_depth(&lb_span)?;
                        self.advance();
                        let mut fields = Vec::new();
                        loop {
                            fields.push(self.parse_field_pattern()?);
                            if self.peek_kind() == Some(TokenKind::Comma) {
                                self.advance();
                                continue;
                            }
                            break;
                        }
                        let rbrace = self.expect_kind(TokenKind::RBrace, "}")?;
                        self.depth -= 1;
                        let full = combine(&span, &rbrace.span);
                        Ok(Pattern::Record {
                            name,
                            fields,
                            span: full,
                        })
                    }
                    _ => Ok(Pattern::Ident { name }),
                }
            }
            TokenKind::Keyword => self.fail(
                "SYN-RESERVED-KEYWORD",
                span,
                vec!["IDENT".to_string()],
                text,
                vec!["language keyword is reserved and cannot be an identifier".to_string()],
                Vec::new(),
                None,
            ),
            TokenKind::Ident => {
                self.advance();
                let first = Ident {
                    name: text,
                    span: span.clone(),
                };
                let name = self.parse_qualified_ident_path(first)?;
                match self.peek_kind() {
                    Some(TokenKind::LParen) => {
                        // depth: nested variant pattern payloads.
                        let lp_span = self.current_span();
                        self.enter_depth(&lp_span)?;
                        self.advance();
                        let mut payload = Vec::new();
                        if self.peek_kind() != Some(TokenKind::RParen) {
                            loop {
                                payload.push(self.parse_pattern()?);
                                if self.peek_kind() == Some(TokenKind::Comma) {
                                    self.advance();
                                    continue;
                                }
                                break;
                            }
                        }
                        let rparen = self.expect_kind(TokenKind::RParen, ")")?;
                        self.depth -= 1;
                        let full = combine(&span, &rparen.span);
                        Ok(Pattern::Variant {
                            name,
                            payload,
                            span: full,
                        })
                    }
                    Some(TokenKind::LBrace) => {
                        // depth: nested record pattern fields.
                        let lb_span = self.current_span();
                        self.enter_depth(&lb_span)?;
                        self.advance();
                        let mut fields = Vec::new();
                        loop {
                            fields.push(self.parse_field_pattern()?);
                            if self.peek_kind() == Some(TokenKind::Comma) {
                                self.advance();
                                continue;
                            }
                            break;
                        }
                        let rbrace = self.expect_kind(TokenKind::RBrace, "}")?;
                        self.depth -= 1;
                        let full = combine(&span, &rbrace.span);
                        Ok(Pattern::Record {
                            name,
                            fields,
                            span: full,
                        })
                    }
                    _ => Ok(Pattern::Ident { name }),
                }
            }
            _ => {
                let missing = self.missing_span();
                let actual = self.actual_current();
                self.fail(
                    "SYN-EXPECTED-TOKEN",
                    missing,
                    diag::strings(&EXPECTED_PATTERN),
                    actual,
                    diag::strings(&[CONSTRAINT_GRAMMAR]),
                    Vec::new(),
                    None,
                )
            }
        }
    }

    fn parse_field_pattern(&mut self) -> PResult<FieldPattern> {
        let name = self.parse_ident()?;
        self.expect_kind(TokenKind::Colon, ":")?;
        let pattern = self.parse_pattern()?;
        let end = self.prev_span();
        let span = combine(&name.span, &end);
        Ok(FieldPattern {
            name,
            pattern,
            span,
        })
    }

    fn parse_tier(&mut self) -> PResult<(Tier, Span)> {
        let (kind, text, span) = match self.peek_token_cloned() {
            Some(info) => info,
            None => {
                return self.unexpected_eof(diag::strings(&EXPECTED_TIER), &[CONSTRAINT_GRAMMAR]);
            }
        };
        if kind == TokenKind::Keyword {
            if text == "seq" {
                self.advance();
                return Ok((Tier::Seq, span));
            }
            if text == "relaxed" {
                self.advance();
                return Ok((Tier::Relaxed, span));
            }
            return self.atomic_tier_error(span, text);
        }
        if kind == TokenKind::Ident {
            return self.atomic_tier_error(span, text);
        }
        self.fail_expected_token(diag::strings(&EXPECTED_TIER), &[CONSTRAINT_GRAMMAR])
    }

    fn atomic_tier_error<T>(&mut self, span: Span, actual: String) -> PResult<T> {
        let rem = remediation(&span, "relaxed", "MaybeIncorrect");
        self.fail(
            "SYN-ATOMIC-TIER-INVALID",
            span,
            diag::strings(&EXPECTED_TIER),
            actual,
            vec!["two-tier atomics: seq or relaxed only".to_string()],
            Vec::new(),
            Some(rem),
        )
    }

    fn parse_place(&mut self) -> PResult<Place> {
        let start = self.current_span();
        let first = self.parse_ident()?;
        let mut parts = vec![first];
        while self.peek_kind() == Some(TokenKind::Dot) {
            self.advance();
            parts.push(self.parse_ident()?);
        }
        let end = self.prev_span();
        let span = combine(&start, &end);
        Ok(Place { parts, span })
    }

    fn parse_load_expr(&mut self) -> PResult<Expr> {
        let load_token = self.advance();
        let (tier, tier_span) = self.parse_tier()?;
        let place = self.parse_place()?;
        let end = self.prev_span();
        let span = combine(&load_token.span, &end);
        Ok(Expr {
            kind: ExprKind::Load {
                tier,
                tier_span,
                place,
                atomic_prefix: false,
            },
            ext: None,
            span,
        })
    }

    fn parse_store_expr(&mut self) -> PResult<Expr> {
        let store_token = self.advance();
        let (tier, tier_span) = self.parse_tier()?;
        let place = self.parse_place()?;
        let value = self.parse_atom()?;
        let end = self.prev_span();
        let span = combine(&store_token.span, &end);
        Ok(Expr {
            kind: ExprKind::Store {
                tier,
                tier_span,
                place,
                value: Box::new(value),
                atomic_prefix: false,
            },
            ext: None,
            span,
        })
    }

    fn parse_cas_expr(&mut self) -> PResult<Expr> {
        let cas_token = self.advance();
        let (tier, tier_span) = self.parse_tier()?;
        let place = self.parse_place()?;
        let expected = self.parse_atom()?;
        let desired = self.parse_atom()?;
        let end = self.prev_span();
        let span = combine(&cas_token.span, &end);
        Ok(Expr {
            kind: ExprKind::Cas {
                tier,
                tier_span,
                place,
                expected: Box::new(expected),
                desired: Box::new(desired),
                atomic_prefix: false,
            },
            ext: None,
            span,
        })
    }

    fn parse_alloc_expr(&mut self) -> PResult<Expr> {
        let alloc_token = self.advance();
        let allocator = match self.peek_token_cloned() {
            Some((TokenKind::Ident, text, span)) => {
                self.advance();
                Ident { name: text, span }
            }
            Some((TokenKind::Keyword, text, span))
                if LEGACY_KEYWORD_IDENTS.contains(&text.as_str()) =>
            {
                self.advance();
                Ident { name: text, span }
            }
            Some((_, _text, _)) => {
                let span = self.missing_span();
                let actual = self.actual_current();
                let rem = remediation(&span, "<allocator>", "HasPlaceholders");
                return self.fail(
                    "SYN-MISSING-ALLOCATOR",
                    span,
                    vec!["alloc followed by an allocator value and a type: alloc ALLOCATOR Type"
                        .to_string()],
                    actual,
                    vec!["allocating operation requires an explicit allocator argument; no implicit default allocator"
                        .to_string()],
                    Vec::new(),
                    Some(rem),
                );
            }
            None => {
                let span = self.eof_span.clone();
                let rem = remediation(&span, "<allocator>", "HasPlaceholders");
                return self.fail(
                    "SYN-MISSING-ALLOCATOR",
                    span,
                    vec!["alloc followed by an allocator value and a type: alloc ALLOCATOR Type"
                        .to_string()],
                    "EOF".to_string(),
                    vec!["allocating operation requires an explicit allocator argument; no implicit default allocator"
                        .to_string()],
                    Vec::new(),
                    Some(rem),
                );
            }
        };
        let ty = self.parse_type()?;
        let end = self.prev_span();
        let span = combine(&alloc_token.span, &end);
        Ok(Expr {
            kind: ExprKind::Alloc { allocator, ty },
            ext: None,
            span,
        })
    }

    fn parse_dispatch_expr(&mut self) -> PResult<Expr> {
        let dispatch_token = self.advance();
        let name = self.parse_ident()?;
        self.expect_kind(TokenKind::LParen, "(")?;
        let args = if self.peek_kind() == Some(TokenKind::RParen) {
            Vec::new()
        } else {
            self.parse_args()?
        };
        let rparen = self.expect_kind(TokenKind::RParen, ")")?;
        let span = combine(&dispatch_token.span, &rparen.span);
        Ok(Expr {
            kind: ExprKind::Dispatch { name, args },
            ext: None,
            span,
        })
    }

    fn parse_atomic_expr(&mut self) -> PResult<Expr> {
        let atomic_token = self.advance();
        if self.peek_kind() != Some(TokenKind::LParen) {
            // Grammar v1.1 two-tier form: atomic TIER load|store|cas ...
            let (tier, tier_span) = self.parse_tier()?;
            if self.at_keyword("load") {
                self.advance();
                let place = self.parse_place()?;
                let end = self.prev_span();
                let span = combine(&atomic_token.span, &end);
                return Ok(Expr {
                    kind: ExprKind::Load {
                        tier,
                        tier_span,
                        place,
                        atomic_prefix: true,
                    },
                    ext: None,
                    span,
                });
            }
            if self.at_keyword("store") {
                self.advance();
                let place = self.parse_place()?;
                if self.peek_kind() != Some(TokenKind::Eq) {
                    return self.fail_expected_token(vec!["=".to_string()], &[CONSTRAINT_GRAMMAR]);
                }
                self.advance();
                let value = self.parse_atom()?;
                let end = self.prev_span();
                let span = combine(&atomic_token.span, &end);
                return Ok(Expr {
                    kind: ExprKind::Store {
                        tier,
                        tier_span,
                        place,
                        value: Box::new(value),
                        atomic_prefix: true,
                    },
                    ext: None,
                    span,
                });
            }
            if self.at_keyword("cas") {
                self.advance();
                let place = self.parse_place()?;
                let expected = self.parse_atom()?;
                let desired = self.parse_atom()?;
                let end = self.prev_span();
                let span = combine(&atomic_token.span, &end);
                return Ok(Expr {
                    kind: ExprKind::Cas {
                        tier,
                        tier_span,
                        place,
                        expected: Box::new(expected),
                        desired: Box::new(desired),
                        atomic_prefix: true,
                    },
                    ext: None,
                    span,
                });
            }
            return self.fail_expected_token(
                vec!["load".to_string(), "store".to_string(), "cas".to_string()],
                &[CONSTRAINT_GRAMMAR],
            );
        }
        self.expect_kind(TokenKind::LParen, "(")?;
        let inner = self.parse_expr()?;
        let rparen = self.expect_kind(TokenKind::RParen, ")")?;
        let span = combine(&atomic_token.span, &rparen.span);
        Ok(Expr {
            kind: ExprKind::Atomic {
                inner: Box::new(inner),
            },
            ext: None,
            span,
        })
    }

    fn parse_attenuate_expr(&mut self) -> PResult<Expr> {
        let attenuate_token = self.advance();
        let capability = self.parse_ident()?;
        self.expect_kind(TokenKind::LBrace, "{")?;
        let mut rights = Vec::new();
        let mut seen: Vec<(Right, Span)> = Vec::new();
        loop {
            let (right, right_span) = self.parse_right()?;
            if let Some((_, first_span)) = seen.iter().find(|(seen_right, _)| *seen_right == right)
            {
                let related = vec![first_span.clone()];
                let actual = right.as_str().to_string();
                return self.fail(
                    "SYN-DUPLICATE-RIGHT",
                    right_span,
                    vec!["each right at most once in one rights set".to_string()],
                    actual,
                    vec!["rights in one attenuation rights set are unique".to_string()],
                    related,
                    None,
                );
            }
            seen.push((right, right_span));
            rights.push(right);
            if self.peek_kind() == Some(TokenKind::Comma) {
                self.advance();
                continue;
            }
            break;
        }
        let rbrace = self.expect_kind(TokenKind::RBrace, "}")?;
        let span = combine(&attenuate_token.span, &rbrace.span);
        Ok(Expr {
            kind: ExprKind::Unit,
            ext: Some(ExprExt::Attenuate { capability, rights }),
            span,
        })
    }

    fn parse_right(&mut self) -> PResult<(Right, Span)> {
        if let Some((TokenKind::Keyword, text, span)) = self.peek_token_cloned() {
            let right = match text.as_str() {
                "read" => Some(Right::Read),
                "write" => Some(Right::Write),
                "call" => Some(Right::Call),
                "attenuate" => Some(Right::Attenuate),
                _ => None,
            };
            if let Some(right) = right {
                self.advance();
                return Ok((right, span));
            }
        }
        let span = self.current_span();
        let actual = self.actual_current();
        self.fail(
            "SYN-INVALID-CAPABILITY-RIGHT",
            span,
            diag::strings(&CAPABILITY_RIGHTS),
            actual,
            vec!["closed attenuation rights set".to_string()],
            Vec::new(),
            None,
        )
    }

    fn parse_convert_expr(&mut self) -> PResult<Expr> {
        let convert_token = self.advance();
        let target = self.parse_type()?;
        self.expect_kind(TokenKind::LParen, "(")?;
        let operand = self.parse_expr()?;
        let rparen = self.expect_kind(TokenKind::RParen, ")")?;
        let span = combine(&convert_token.span, &rparen.span);
        Ok(Expr {
            kind: ExprKind::Unit,
            ext: Some(ExprExt::ConvertTo {
                target,
                operand: Box::new(operand),
            }),
            span,
        })
    }

    fn parse_panic_expr(&mut self) -> PResult<Expr> {
        let panic_token = self.advance();
        let class = match self.peek_token_cloned() {
            Some((TokenKind::Keyword, text, _)) => match text.as_str() {
                "invariant_violation" => {
                    self.advance();
                    PanicClass::InvariantViolation
                }
                "resource_exhaustion" => {
                    self.advance();
                    PanicClass::ResourceExhaustion
                }
                "explicit_abort" => {
                    self.advance();
                    PanicClass::ExplicitAbort
                }
                _ => return self.invalid_panic_class(),
            },
            _ => return self.invalid_panic_class(),
        };
        let operand = self.parse_expr()?;
        let end = self.prev_span();
        let span = combine(&panic_token.span, &end);
        Ok(Expr {
            kind: ExprKind::Unit,
            ext: Some(ExprExt::Panic {
                class,
                operand: Box::new(operand),
            }),
            span,
        })
    }

    fn invalid_panic_class<T>(&mut self) -> PResult<T> {
        let span = self.current_span();
        let actual = self.actual_current();
        self.fail(
            "SYN-INVALID-PANIC-CLASS",
            span,
            diag::strings(&PANIC_CLASSES),
            actual,
            vec!["closed three-member panic classification".to_string()],
            Vec::new(),
            None,
        )
    }

    /// Post-V1 handler expression:
    /// `handler EXPR with { return IDENT -> EXPR, OP(params) -> EXPR }`.
    fn parse_handler_expr(&mut self) -> PResult<Expr> {
        let handler_token = self.advance();
        let body = self.parse_expr()?;
        self.expect_keyword_plain("with")?;
        self.expect_kind(TokenKind::LBrace, "{")?;
        if self.peek_kind() == Some(TokenKind::RBrace) {
            return self
                .fail_expected_token(vec!["handler clause".to_string()], &[CONSTRAINT_GRAMMAR]);
        }
        let mut clauses = Vec::new();
        let mut seen_return = false;
        loop {
            let clause = self.parse_handler_clause()?;
            if matches!(clause, HandlerClause::Return { .. }) {
                if seen_return {
                    let span = clause.span().clone();
                    return self.fail(
                        "SYN-UNEXPECTED-TOKEN",
                        span,
                        vec!["at most one return clause in one handler".to_string()],
                        "return".to_string(),
                        vec!["a handler expression has at most one return clause".to_string()],
                        Vec::new(),
                        None,
                    );
                }
                seen_return = true;
            }
            clauses.push(clause);
            match self.peek_kind() {
                Some(TokenKind::Comma) => {
                    self.advance();
                }
                Some(TokenKind::RBrace) => break,
                None => {
                    return self.unexpected_eof(
                        vec![",".to_string(), "}".to_string()],
                        &[CONSTRAINT_GRAMMAR],
                    );
                }
                Some(_) => {
                    return self.fail_expected_token(
                        vec![",".to_string(), "}".to_string()],
                        &[CONSTRAINT_GRAMMAR],
                    );
                }
            }
        }
        let rbrace = self.expect_kind(TokenKind::RBrace, "}")?;
        let span = combine(&handler_token.span, &rbrace.span);
        Ok(Expr {
            kind: ExprKind::Handler {
                body: Box::new(body),
                clauses,
            },
            ext: None,
            span,
        })
    }

    fn parse_handler_clause(&mut self) -> PResult<HandlerClause> {
        if self.at_keyword("return") {
            let return_token = self.advance();
            let binding = self.parse_ident()?;
            self.expect_kind(TokenKind::Arrow, "->")?;
            let body = self.parse_expr()?;
            let end = self.prev_span();
            let span = combine(&return_token.span, &end);
            return Ok(HandlerClause::Return {
                binding,
                body,
                span,
            });
        }
        let op = self.parse_ident()?;
        self.expect_kind(TokenKind::LParen, "(")?;
        let mut params = Vec::new();
        if self.peek_kind() != Some(TokenKind::RParen) {
            loop {
                params.push(self.parse_ident()?);
                if self.peek_kind() == Some(TokenKind::Comma) {
                    self.advance();
                    continue;
                }
                break;
            }
        }
        self.expect_kind(TokenKind::RParen, ")")?;
        self.expect_kind(TokenKind::Arrow, "->")?;
        let body = self.parse_expr()?;
        let end = self.prev_span();
        let span = combine(&op.span, &end);
        Ok(HandlerClause::Op {
            op,
            params,
            body,
            span,
        })
    }

    /// Post-V1 effect operation invocation:
    /// `perform OP(args)` or `perform EFFECT.OP(args)`.
    fn parse_perform_expr(&mut self) -> PResult<Expr> {
        let perform_token = self.advance();
        let first = self.parse_ident()?;
        let (effect, op) = if self.peek_kind() == Some(TokenKind::Dot) {
            self.advance();
            let op = self.parse_ident()?;
            (Some(first), op)
        } else {
            (None, first)
        };
        self.expect_kind(TokenKind::LParen, "(")?;
        let args = if self.peek_kind() == Some(TokenKind::RParen) {
            Vec::new()
        } else {
            self.parse_args()?
        };
        let rparen = self.expect_kind(TokenKind::RParen, ")")?;
        let span = combine(&perform_token.span, &rparen.span);
        Ok(Expr {
            kind: ExprKind::Perform { effect, op, args },
            ext: None,
            span,
        })
    }

    /// Post-V1 handler resumption: `resume(EXPR)`.
    fn parse_resume_expr(&mut self) -> PResult<Expr> {
        let resume_token = self.advance();
        self.expect_kind(TokenKind::LParen, "(")?;
        let value = self.parse_expr()?;
        let rparen = self.expect_kind(TokenKind::RParen, ")")?;
        let span = combine(&resume_token.span, &rparen.span);
        Ok(Expr {
            kind: ExprKind::Resume {
                value: Box::new(value),
            },
            ext: None,
            span,
        })
    }
}

fn actual_token(token: &Token) -> String {
    if token.kind == TokenKind::Newline {
        "newline".to_string()
    } else {
        token.text.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ok(source: &str) -> Module {
        let result = parse_module(source.as_bytes(), "test");
        assert!(
            result.ok,
            "expected parse ok, diagnostics: {:?}",
            result.diagnostics
        );
        result.module.expect("module")
    }

    #[test]
    fn accepts_minimal_module() {
        let module =
            parse_ok("module m id \"m.core\" generation 1 aliasing tree_borrows do\nend\n");
        assert_eq!(module.name.name, "m");
        assert_eq!(module.id.name, "\"m.core\"");
        assert_eq!(module.generation.name, "1");
        assert!(module.items.is_empty());
    }

    #[test]
    fn let_without_annotation() {
        let module = parse_ok(
            "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n    let x = 1\n    ret x\n  end\nend\n",
        );
        match &module.items[0] {
            Item::Fn(f) => match &f.body[0] {
                Stmt::Let { ty, .. } => assert!(ty.is_none()),
                other => panic!("unexpected stmt {:?}", other),
            },
            other => panic!("unexpected item {:?}", other),
        }
    }

    #[test]
    fn function_type_param() {
        let module = parse_ok(
            "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn apply (f: fn (Int) -> Int, x: Int) -> Int effects none do\n    ret f(x)\n  end\nend\n",
        );
        match &module.items[0] {
            Item::Fn(f) => match &f.params[0].ty {
                Type::Fn { params, .. } => assert_eq!(params.len(), 1),
                other => panic!("unexpected type {:?}", other),
            },
            other => panic!("unexpected item {:?}", other),
        }
    }

    #[test]
    fn tuple_expr_and_record_pattern() {
        let module = parse_ok(
            "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f (p: record { x: Int, y: Int }) -> (Int, Int) effects none do\n    ret match p { pt { x: a, y: b } -> (a, b) }\n  end\nend\n",
        );
        match &module.items[0] {
            Item::Fn(f) => {
                assert!(matches!(f.ret, Type::Tuple { .. }));
                match &f.body[0] {
                    Stmt::Ret { value, .. } => match &value.kind {
                        ExprKind::Match { arms, .. } => {
                            assert!(matches!(arms[0].pattern, Pattern::Record { .. }));
                        }
                        other => panic!("unexpected expr {:?}", other),
                    },
                    other => panic!("unexpected stmt {:?}", other),
                }
            }
            other => panic!("unexpected item {:?}", other),
        }
    }

    #[test]
    fn generic_params_and_args_parse() {
        let module = parse_ok(
            "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f (p: Map<Text, Int>) -> Int effects none do\n    ret 1\n  end\nend\n",
        );
        assert!(module.items.len() == 1);
        let source = "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f [t: Show] (p: pair <t>) -> pair <Int> effects none do\n    ret p\n  end\nend\n";
        let module = parse_ok(source);
        match &module.items[0] {
            Item::Fn(f) => {
                assert_eq!(f.generic_params.len(), 1);
                assert!(f.generic_params[0].bound.is_some());
            }
            other => panic!("unexpected item {:?}", other),
        }
    }

    #[test]
    fn const_and_export_with_capability() {
        let module = parse_ok(
            "module m id \"m\" generation 1 aliasing tree_borrows do\n  const k: Int = 1 budget 10\n  export version 1 capability cap\n  export version 1 fn f () -> Int effects none do\n    ret k\n  end\nend\n",
        );
        assert_eq!(module.items.len(), 3);
    }

    #[test]
    fn tiers_and_store_atom_boundaries() {
        let module = parse_ok(
            "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f (h: Int) -> Int effects none do\n    let a = store relaxed h (1 add 2)\n    ret a\n  end\nend\n",
        );
        match &module.items[0] {
            Item::Fn(f) => match &f.body[0] {
                Stmt::Let { value, .. } => match &value.kind {
                    ExprKind::Store { tier, value, .. } => {
                        assert_eq!(tier.as_str(), "relaxed");
                        assert!(matches!(value.kind, ExprKind::Paren { .. }));
                    }
                    other => panic!("unexpected expr {:?}", other),
                },
                other => panic!("unexpected stmt {:?}", other),
            },
            other => panic!("unexpected item {:?}", other),
        }
    }

    #[test]
    fn expected_keyword_diagnostic_shape() {
        let result = parse_module(
            b"module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none\n    ret 1\n  end\nend\n",
            "test",
        );
        assert!(!result.ok);
        assert_eq!(result.diagnostics.len(), 1);
        let diag = &result.diagnostics[0];
        assert_eq!(diag.code, "SYN-EXPECTED-KEYWORD");
        assert_eq!(diag.expected, vec!["do"]);
        assert_eq!(diag.actual, "newline");
        assert_eq!(
            diag.rendered,
            format!(
                "line {}:{}: SYN-EXPECTED-KEYWORD: expected do, found newline",
                diag.span.start_line, diag.span.start_col
            )
        );
    }

    #[test]
    fn missing_annotation_in_param_and_return() {
        let get = |source: &str| {
            let result = parse_module(source.as_bytes(), "test");
            assert!(!result.ok);
            result.diagnostics[0].clone()
        };
        let param = get(
            "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f (x) -> Int effects none do\n    ret x\n  end\nend\n",
        );
        assert_eq!(param.code, "SYN-MISSING-TYPE-ANNOTATION");
        assert_eq!(param.actual, "x");
        let ret = get(
            "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f (x: Int) effects none do\n    ret x\n  end\nend\n",
        );
        assert_eq!(ret.code, "SYN-MISSING-TYPE-ANNOTATION");
        assert_eq!(ret.actual, "f");
    }

    #[test]
    fn lexer_error_passes_through_verbatim() {
        let result = parse_module(
            b"module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n    let x = 1;\n    ret x\n  end\nend\n",
            "test",
        );
        assert!(!result.ok);
        assert_eq!(result.diagnostics.len(), 1);
        assert_eq!(result.diagnostics[0].code, "SYN-DISALLOWED-TOKEN");
    }

    fn fn_body_source(body: &str) -> String {
        format!(
            "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n{}  end\nend\n",
            body
        )
    }

    /// Run parse_module on a thread with the same 8 MiB stack as the Rust main
    /// thread. `cargo test` threads default to 2 MiB, which is below the
    /// declared 128-level budget in an unoptimized debug build; the parser's
    /// depth bound is specified against the 8 MiB main-thread stack (VT-05).
    fn parse_on_main_stack(source: &[u8]) -> ParseResult {
        let owned = source.to_vec();
        std::thread::Builder::new()
            .stack_size(
                std::env::var("STACK_MB")
                    .ok()
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(64)
                    * 1024
                    * 1024,
            )
            .spawn(move || parse_module(&owned, "test"))
            .expect("spawn parser thread")
            .join()
            .expect("parser thread must not panic")
    }

    fn parse_ok_on_main_stack(source: &str) -> Module {
        let result = parse_on_main_stack(source.as_bytes());
        assert!(
            result.ok,
            "expected parse ok, diagnostics: {:?}",
            result.diagnostics
        );
        result.module.expect("module")
    }

    /// Card A6: depth overflow must yield exactly one SYN-NESTING-DEPTH
    /// diagnostic (D-12 shape, span at the offending opener token), never an
    /// abort and never a half-parsed result.
    fn nesting_diag(source: &str) -> Diagnostic {
        let result = parse_on_main_stack(source.as_bytes());
        assert!(!result.ok, "expected a nesting-depth diagnostic");
        assert!(result.module.is_none());
        assert!(result.symbols.is_empty());
        assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
        let diag = result.diagnostics[0].clone();
        assert_eq!(diag.code, "SYN-NESTING-DEPTH");
        assert_eq!(diag.schema_version, "1.2");
        assert_eq!(diag.severity, "error");
        assert_eq!(diag.category, "syntax");
        assert_eq!(diag.expected, vec!["nesting depth at most 128".to_string()]);
        assert!(
            diag.actual.starts_with("nesting depth 129 at "),
            "actual was {:?}",
            diag.actual
        );
        assert_eq!(diag.constraints.len(), 1);
        assert!(diag.remediation.is_none());
        assert!(diag.rendered.contains(&format!(
            "line {}:{}",
            diag.span.start_line, diag.span.start_col
        )));
        diag
    }

    #[test]
    fn nesting_depth_parens_128_ok_129_diagnostic() {
        assert_eq!(MAX_NESTING_DEPTH, 128);
        let source = |n: usize| {
            fn_body_source(&format!(
                "    let x = {}1{}\n    ret x\n",
                "(".repeat(n),
                ")".repeat(n)
            ))
        };
        parse_ok_on_main_stack(&source(MAX_NESTING_DEPTH));
        let diag = nesting_diag(&source(MAX_NESTING_DEPTH + 1));
        assert_eq!(diag.actual, "nesting depth 129 at (");
    }

    #[test]
    fn nesting_depth_repro_996_parens_reports_diagnostic() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../tests/grammar/fuzz/repro/minimal-nesting-996-crash.themis");
        let source = std::fs::read(&path).expect("read VT-05 repro input");
        let result = parse_on_main_stack(&source);
        assert!(!result.ok);
        assert!(result.module.is_none());
        assert!(result.symbols.is_empty());
        assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
        assert_eq!(result.diagnostics[0].code, "SYN-NESTING-DEPTH");
        assert!(result.diagnostics[0]
            .actual
            .starts_with("nesting depth 129 at ("));
    }

    #[test]
    fn nesting_depth_generics_128_ok_129_diagnostic() {
        let source = |n: usize| {
            format!(
                "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f () -> {}Int{} effects none do\n    ret 1\n  end\nend\n",
                "Box<".repeat(n),
                ">".repeat(n)
            )
        };
        parse_ok_on_main_stack(&source(MAX_NESTING_DEPTH));
        let diag = nesting_diag(&source(MAX_NESTING_DEPTH + 1));
        assert_eq!(diag.actual, "nesting depth 129 at <");
    }

    #[test]
    fn nesting_depth_blocks_128_ok_129_diagnostic() {
        // Every nested `scope s do ... end` counts one block nesting level
        // (the fn body is depth 0), so 128 scopes reach depth 128.
        let source = |scopes: usize| {
            let mut text = String::from(
                "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n",
            );
            for level in 0..scopes {
                text.push_str(&format!("{}scope s do\n", "  ".repeat(level + 2)));
            }
            text.push_str(&format!("{}ret 1\n", "  ".repeat(scopes + 2)));
            for level in (0..scopes).rev() {
                text.push_str(&format!("{}end\n", "  ".repeat(level + 2)));
            }
            text.push_str("  end\nend\n");
            text
        };
        parse_ok_on_main_stack(&source(MAX_NESTING_DEPTH));
        let diag = nesting_diag(&source(MAX_NESTING_DEPTH + 1));
        assert!(diag.actual.starts_with("nesting depth 129 at "));
    }

    #[test]
    fn nesting_depth_call_and_unary_chains() {
        let call_source = |n: usize| {
            fn_body_source(&format!(
                "    let x = {}1{}\n    ret x\n",
                "f(".repeat(n),
                ")".repeat(n)
            ))
        };
        parse_ok_on_main_stack(&call_source(MAX_NESTING_DEPTH));
        let diag = nesting_diag(&call_source(MAX_NESTING_DEPTH + 1));
        assert_eq!(diag.actual, "nesting depth 129 at (");

        let unary_source = |n: usize| {
            fn_body_source(&format!(
                "    let x = {}true\n    ret x\n",
                "not ".repeat(n)
            ))
        };
        parse_ok_on_main_stack(&unary_source(MAX_NESTING_DEPTH));
        let diag = nesting_diag(&unary_source(MAX_NESTING_DEPTH + 1));
        assert_eq!(diag.actual, "nesting depth 129 at not");
    }

    #[test]
    fn truncated_and_mutated_inputs_never_panic() {
        let source = "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f (x: Int) -> Int effects none do\n    let r = { a: 1 }\n    store seq x 1\n    ret x\n  end\nend\n";
        let bytes = source.as_bytes();
        for end in 0..=bytes.len() {
            let result = parse_module(&bytes[..end], "test");
            if result.ok {
                assert!(result.module.is_some());
            } else {
                assert!(!result.diagnostics.is_empty());
                assert!(result.module.is_none());
            }
        }
        for bad in [b';', b'<', b'>', b'!', b'&', b'%', b'\\', b'@', b'0', b'_'] {
            for position in [0usize, 7, 20, 60, 90, bytes.len() - 3] {
                let mut mutated = bytes.to_vec();
                mutated.insert(position, bad);
                let result = parse_module(&mutated, "test");
                // The invariant is never a half-parsed state: ok matches an
                // empty diagnostic list, a present module and root symbols.
                assert_eq!(result.ok, result.diagnostics.is_empty());
                assert_eq!(result.ok, result.module.is_some());
                assert_eq!(result.ok, !result.symbols.is_empty());
            }
        }
    }

    // ------------------------------------------------------------------
    // Post-V1 language syntax surface: positive AST/canonical tests and
    // negative malformed-form tests. All negative diagnostics reuse the
    // existing registry SYN-* templates.
    // ------------------------------------------------------------------

    fn parse_fail(source: &str) -> Diagnostic {
        let result = parse_module(source.as_bytes(), "test");
        assert!(!result.ok, "expected parse failure for:\n{source}");
        assert!(result.module.is_none());
        assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
        result.diagnostics[0].clone()
    }

    fn module_with_items(items: &str) -> String {
        format!("module m id \"m\" generation 1 aliasing tree_borrows do\n{items}end\n")
    }

    #[test]
    fn post_v1_secret_type_prefix_and_declassify() {
        let module = parse_ok(&module_with_items(
            "  fn f (x: secret Int) -> secret Int effects none do\n    let y: secret linear Int = declassify x\n    ret y\n  end\n",
        ));
        match &module.items[0] {
            Item::Fn(f) => {
                assert!(!f.dependent);
                match &f.params[0].ty {
                    Type::Secret { inner, .. } => {
                        assert!(matches!(
                            inner.as_ref(),
                            Type::Prim {
                                kind: Prim::Int,
                                ..
                            }
                        ));
                    }
                    other => panic!("expected Type::Secret, got {:?}", other),
                }
                assert!(matches!(f.ret, Type::Secret { .. }));
                match &f.body[0] {
                    Stmt::Let {
                        ty: Some(Type::Secret { inner, .. }),
                        value,
                        ..
                    } => {
                        assert!(matches!(inner.as_ref(), Type::Linear { .. }));
                        assert!(matches!(value.kind, ExprKind::Declassify { .. }));
                    }
                    other => panic!("unexpected let stmt {:?}", other),
                }
            }
            other => panic!("unexpected item {:?}", other),
        }
    }

    #[test]
    fn post_v1_refined_type_with_it_predicate() {
        let module = parse_ok(&module_with_items(
            "  fn f (x: refine Int where it ge 0) -> Int effects none do\n    ret x\n  end\n",
        ));
        match &module.items[0] {
            Item::Fn(f) => match &f.params[0].ty {
                Type::Refined {
                    base, predicate, ..
                } => {
                    assert!(matches!(
                        base.as_ref(),
                        Type::Prim {
                            kind: Prim::Int,
                            ..
                        }
                    ));
                    match &predicate.kind {
                        ExprKind::BinOp {
                            op: BinOp::Ge,
                            lhs,
                            rhs,
                        } => {
                            match &lhs.kind {
                                ExprKind::Ident(ident) => assert_eq!(ident.name, "it"),
                                other => panic!("expected `it`, got {:?}", other),
                            }
                            assert!(matches!(&rhs.kind, ExprKind::Int { text } if text == "0"));
                        }
                        other => panic!("unexpected predicate {:?}", other),
                    }
                }
                other => panic!("expected Type::Refined, got {:?}", other),
            },
            other => panic!("unexpected item {:?}", other),
        }
    }

    #[test]
    fn post_v1_indexed_array_size_identifier_and_dependent_markers() {
        let module = parse_ok(&module_with_items(
            "  dependent fn keep (n: Int, xs: array Int n) -> array Int n effects none do\n    ret xs\n  end\n  fn apply (f: dependent fn (Int) -> Int) -> Int effects none do\n    ret f(1)\n  end\n  fn plain (f: fn (Int) -> Int) -> Int effects none do\n    ret f(1)\n  end\n",
        ));
        match &module.items[0] {
            Item::Fn(f) => {
                assert!(f.dependent);
                match &f.params[1].ty {
                    Type::Array { elem, size, .. } => {
                        assert!(matches!(
                            elem.as_ref(),
                            Type::Prim {
                                kind: Prim::Int,
                                ..
                            }
                        ));
                        assert_eq!(size.name, "n");
                    }
                    other => panic!("expected Type::Array, got {:?}", other),
                }
                assert!(matches!(&f.ret, Type::Array { size, .. } if size.name == "n"));
            }
            other => panic!("unexpected item {:?}", other),
        }
        match &module.items[1] {
            Item::Fn(f) => match &f.params[0].ty {
                Type::Fn {
                    dependent, params, ..
                } => {
                    assert!(*dependent);
                    assert_eq!(params.len(), 1);
                }
                other => panic!("expected Type::Fn, got {:?}", other),
            },
            other => panic!("unexpected item {:?}", other),
        }
        match &module.items[2] {
            Item::Fn(f) => match &f.params[0].ty {
                Type::Fn { dependent, .. } => assert!(!*dependent),
                other => panic!("expected Type::Fn, got {:?}", other),
            },
            other => panic!("unexpected item {:?}", other),
        }
    }

    #[test]
    fn post_v1_dependent_export_fn_and_trait_sig() {
        let module = parse_ok(&module_with_items(
            "  trait Show [t] do\n    fn show (x: t) -> Int effects none\n    dependent fn depend_show [t] (x: t) -> Int effects none\n  end\n  export version 1 dependent fn exported (n: Int, xs: array Int n) -> array Int n effects none do\n    ret xs\n  end\n",
        ));
        match &module.items[0] {
            Item::Trait(trait_decl) => {
                assert!(!trait_decl.sigs[0].dependent);
                assert!(trait_decl.sigs[1].dependent);
                assert_eq!(trait_decl.sigs[1].generic_params.len(), 1);
            }
            other => panic!("unexpected item {:?}", other),
        }
        match &module.items[1] {
            Item::Export(export) => match &export.declaration {
                Exportable::Fn(f) => {
                    assert!(f.dependent);
                    assert_eq!(f.name.name, "exported");
                    assert_eq!(f.generic_params.len(), 0);
                }
                other => panic!("unexpected exportable {:?}", other),
            },
            other => panic!("unexpected item {:?}", other),
        }
    }

    #[test]
    fn post_v1_special_impl_with_generics() {
        let module = parse_ok(&module_with_items(
            "  trait Show [t] do\n    fn show (x: t) -> Int effects none\n  end\n  impl special [t] Show for t do\n    fn show (x: t) -> Int effects none do\n      ret 1\n    end\n  end\n  impl Show for Int do\n    fn show (x: Int) -> Int effects none do\n      ret x\n    end\n  end\n",
        ));
        match &module.items[1] {
            Item::Impl(decl) => {
                assert!(decl.special);
                assert_eq!(decl.generic_params.len(), 1);
                assert_eq!(decl.trait_name.name, "Show");
                assert_eq!(decl.items.len(), 1);
            }
            other => panic!("unexpected item {:?}", other),
        }
        match &module.items[2] {
            Item::Impl(decl) => assert!(!decl.special),
            other => panic!("unexpected item {:?}", other),
        }
    }

    #[test]
    fn post_v1_detached_task_statement() {
        let module = parse_ok(&module_with_items(
            "  fn f () -> Unit effects none do\n    detached task bg do\n      ret unit\n    end\n    ret unit\n  end\n",
        ));
        match &module.items[0] {
            Item::Fn(f) => match &f.body[0] {
                Stmt::DetachedTask { name, body, .. } => {
                    assert_eq!(name.name, "bg");
                    assert_eq!(body.len(), 1);
                    assert!(matches!(body[0], Stmt::Ret { .. }));
                }
                other => panic!("unexpected stmt {:?}", other),
            },
            other => panic!("unexpected item {:?}", other),
        }
    }

    #[test]
    fn post_v1_effect_decl_handlers_perform_resume() {
        let module = parse_ok(&module_with_items(
            "  effect State do\n    fn get () -> Int effects none\n    fn put (v: Int) -> Unit effects none\n  end\n  fn run (x: Int) -> Int effects State do\n    let r: Int = handler perform State.get() with { return v -> v, get() -> resume(42) }\n    let s: Int = perform get()\n    ret r\n  end\n",
        ));
        match &module.items[0] {
            Item::Effect(effect) => {
                assert_eq!(effect.name.name, "State");
                assert_eq!(effect.ops.len(), 2);
                assert_eq!(effect.ops[0].name.name, "get");
                assert_eq!(effect.ops[1].name.name, "put");
                assert_eq!(effect.ops[1].params.len(), 1);
            }
            other => panic!("unexpected item {:?}", other),
        }
        match &module.items[1] {
            Item::Fn(f) => {
                match &f.effects {
                    Effects::Set { refs, .. } => {
                        assert_eq!(refs.len(), 1);
                        assert_eq!(refs[0].name, "State");
                    }
                    other => panic!("expected user effect set, got {:?}", other),
                }
                match &f.body[0] {
                    Stmt::Let { value, .. } => match &value.kind {
                        ExprKind::Handler { body, clauses } => {
                            assert!(matches!(
                                body.kind,
                                ExprKind::Perform {
                                    effect: Some(_),
                                    ..
                                }
                            ));
                            assert_eq!(clauses.len(), 2);
                            match &clauses[0] {
                                HandlerClause::Return { binding, .. } => {
                                    assert_eq!(binding.name, "v");
                                }
                                other => panic!("expected return clause, got {:?}", other),
                            }
                            match &clauses[1] {
                                HandlerClause::Op {
                                    op, params, body, ..
                                } => {
                                    assert_eq!(op.name, "get");
                                    assert!(params.is_empty());
                                    assert!(matches!(body.kind, ExprKind::Resume { .. }));
                                }
                                other => panic!("expected op clause, got {:?}", other),
                            }
                        }
                        other => panic!("unexpected handler value {:?}", other),
                    },
                    other => panic!("unexpected stmt {:?}", other),
                }
                match &f.body[1] {
                    Stmt::Let { value, .. } => match &value.kind {
                        ExprKind::Perform { effect, op, args } => {
                            assert!(effect.is_none());
                            assert_eq!(op.name, "get");
                            assert!(args.is_empty());
                        }
                        other => panic!("unexpected perform value {:?}", other),
                    },
                    other => panic!("unexpected stmt {:?}", other),
                }
            }
            other => panic!("unexpected item {:?}", other),
        }
    }

    #[test]
    fn post_v1_canonical_roundtrip_for_all_new_constructs() {
        let source = module_with_items(
            "  effect State do\n    fn get () -> Int effects none\n    fn put (v: Int) -> Unit effects none\n  end\n  trait Show [t] do\n    fn show (x: t) -> Int effects none\n  end\n  impl special [t] Show for t do\n    fn show (x: t) -> Int effects none do\n      ret 1\n    end\n  end\n  dependent fn keep (n: Int, xs: array Int n) -> array Int n effects none do\n    ret xs\n  end\n  fn run (x: secret Int, y: refine Int where it ge 0) -> Int effects State do\n    let plain: Int = declassify x\n    let r: Int = handler perform State.get() with { return v -> v, get() -> resume(42) }\n    detached task bg do\n      ret unit\n    end\n    ret r\n  end\n",
        );
        let module = parse_ok(&source);
        let printed = crate::canonical_text(&module);
        let expected_snippets = [
            "effect State do",
            "  fn get () -> Int effects none",
            "impl special [t] Show for t do",
            "dependent fn keep (n: Int, xs: array Int n) -> array Int n effects none do",
            "fn run (x: secret Int, y: refine Int where it ge 0) -> Int effects State do",
            "let plain: Int = declassify x",
            "let r: Int = handler perform State.get() with { return v -> v, get() -> resume(42) }",
            "detached task bg do",
            "ret unit",
        ];
        for snippet in expected_snippets {
            assert!(
                printed.contains(snippet),
                "canonical text missing {snippet:?}:\n{printed}"
            );
        }
        let reparsed = parse_ok(&printed);
        let printed_again = crate::canonical_text(&reparsed);
        assert_eq!(printed, printed_again, "canonical text must be idempotent");
    }

    #[test]
    fn post_v1_declared_effects_accepted_and_unknown_still_rejected() {
        let module = parse_ok(&module_with_items(
            "  effect State do\n    fn get () -> Int effects none\n  end\n  fn f () -> Int effects State do\n    ret 1\n  end\n",
        ));
        assert_eq!(module.items.len(), 2);
        // A later declaration is visible to an earlier signature: the parser
        // pre-scans `effect NAME` declarations before parsing.
        let module = parse_ok(&module_with_items(
            "  fn f () -> Int effects Later do\n    ret 1\n  end\n  effect Later do\n    fn op () -> Int effects none\n  end\n",
        ));
        assert_eq!(module.items.len(), 2);
        let diag = parse_fail(&module_with_items(
            "  effect State do\n    fn get () -> Int effects none\n  end\n  fn f () -> Int effects Missing do\n    ret 1\n  end\n",
        ));
        assert_eq!(diag.code, "SYN-UNKNOWN-EFFECT");
        assert_eq!(diag.actual, "Missing");
        let expected = diag.expected.join(", ");
        assert!(expected.contains("memory_mutate"));
        assert!(expected.contains("State"));
        assert!(!expected.contains("Missing"));
        assert!(diag.constraints[0].contains("user-defined effect declared with effect NAME do"));
    }

    #[test]
    fn post_v1_negative_missing_where_and_missing_with() {
        let diag = parse_fail(&module_with_items(
            "  fn f (x: refine Int) -> Int effects none do\n    ret x\n  end\n",
        ));
        assert_eq!(diag.code, "SYN-EXPECTED-TOKEN");
        assert_eq!(diag.expected, vec!["where"]);
        assert_eq!(diag.actual, ")");

        let diag = parse_fail(&module_with_items(
            "  fn f () -> Int effects none do\n    let r: Int = handler 1 { return v -> v }\n    ret r\n  end\n",
        ));
        assert_eq!(diag.code, "SYN-EXPECTED-TOKEN");
        assert_eq!(diag.expected, vec!["with"]);
        assert_eq!(diag.actual, "{");
    }

    #[test]
    fn post_v1_negative_handler_clause_shapes() {
        // Operation clause without parentheses.
        let source = module_with_items(
            "  fn f () -> Int effects none do\n    let r: Int = handler 1 with { get -> 1 }\n    ret r\n  end\n",
        );
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-EXPECTED-TOKEN");
        assert_eq!(diag.expected, vec!["("]);
        assert_eq!(diag.actual, "->");

        // Return clause without a binding identifier.
        let source = module_with_items(
            "  fn f () -> Int effects none do\n    let r: Int = handler 1 with { return -> 1 }\n    ret r\n  end\n",
        );
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-EXPECTED-IDENT");
        assert_eq!(diag.actual, "->");

        // Missing `->` between the operation clause head and body.
        let source = module_with_items(
            "  fn f () -> Int effects none do\n    let r: Int = handler 1 with { get() 1 }\n    ret r\n  end\n",
        );
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-EXPECTED-TOKEN");
        assert_eq!(diag.expected, vec!["->"]);
        assert_eq!(diag.actual, "1");

        // Empty clause list.
        let source = module_with_items(
            "  fn f () -> Int effects none do\n    let r: Int = handler 1 with { }\n    ret r\n  end\n",
        );
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-EXPECTED-TOKEN");
        assert_eq!(diag.expected, vec!["handler clause"]);
        assert_eq!(diag.actual, "}");

        // Trailing comma is not allowed.
        let source = module_with_items(
            "  fn f () -> Int effects none do\n    let r: Int = handler 1 with { get() -> 1, }\n    ret r\n  end\n",
        );
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-EXPECTED-IDENT");
        assert_eq!(diag.actual, "}");

        // At most one return clause.
        let source = module_with_items(
            "  fn f () -> Int effects none do\n    let r: Int = handler 1 with { return a -> a, return b -> b }\n    ret r\n  end\n",
        );
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-UNEXPECTED-TOKEN");
        assert_eq!(diag.actual, "return");
        assert_eq!(
            diag.expected,
            vec!["at most one return clause in one handler"]
        );
    }

    #[test]
    fn post_v1_negative_new_keyword_misuse_and_malformed_forms() {
        // `handler` is a reserved keyword now, even in identifier position.
        let source = module_with_items(
            "  fn f () -> Int effects none do\n    let handler = 1\n    ret handler\n  end\n",
        );
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-RESERVED-KEYWORD");
        assert_eq!(diag.actual, "handler");

        // `handler h = 1` at module level is no longer an excluded construct;
        // it is an unexpected module item.
        let diag = parse_fail(&module_with_items("  handler h = 1\n"));
        assert_eq!(diag.code, "SYN-UNEXPECTED-TOKEN");
        assert_eq!(diag.actual, "handler");

        // Detached task statement requires `task`.
        let source = module_with_items(
            "  fn f () -> Unit effects none do\n    detached do\n      ret unit\n    end\n    ret unit\n  end\n",
        );
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-EXPECTED-TOKEN");
        assert_eq!(diag.expected, vec!["task"]);
        assert_eq!(diag.actual, "do");

        // Effect declaration requires `do`.
        let source = module_with_items("  effect State fn get () -> Int effects none end\n");
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-EXPECTED-KEYWORD");
        assert_eq!(diag.expected, vec!["do"]);
        assert_eq!(diag.actual, "fn");

        // `dependent` type prefix requires `fn`.
        let source = module_with_items(
            "  fn f (x: dependent Int) -> Int effects none do\n    ret x\n  end\n",
        );
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-EXPECTED-TOKEN");
        assert_eq!(diag.expected, vec!["fn"]);
        assert_eq!(diag.actual, "Int");

        // `special` is only accepted immediately after `impl`.
        let source = module_with_items(
            "  trait Show [t] do\n    fn show (x: t) -> Int effects none\n  end\n  impl [t] special Show for t do\n    fn show (x: t) -> Int effects none do\n      ret 1\n    end\n  end\n",
        );
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-RESERVED-KEYWORD");
        assert_eq!(diag.actual, "special");

        // `perform` requires a parenthesized argument list.
        let source = module_with_items(
            "  fn f () -> Int effects none do\n    let r: Int = perform get\n    ret r\n  end\n",
        );
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-EXPECTED-TOKEN");
        assert_eq!(diag.expected, vec!["("]);
        assert_eq!(diag.actual, "newline");

        // `resume` requires its parenthesized operand.
        let source = module_with_items(
            "  fn f () -> Int effects none do\n    let r: Int = resume 1\n    ret r\n  end\n",
        );
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-EXPECTED-TOKEN");
        assert_eq!(diag.expected, vec!["("]);
        assert_eq!(diag.actual, "1");

        // Array size must be an integer literal or a size identifier.
        let source =
            module_with_items("  fn f (xs: array Int) -> Int effects none do\n    ret 1\n  end\n");
        let diag = parse_fail(&source);
        assert_eq!(diag.code, "SYN-EXPECTED-TOKEN");
        assert_eq!(diag.expected, vec!["INT", "IDENT"]);
        assert_eq!(diag.actual, ")");
    }
}
