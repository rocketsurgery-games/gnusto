//! Tokenizer: a port of `Tokenizer` in `src/grue/sexpr.py`.

use crate::error::ParseError;
use crate::span::Span;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TokenKind {
    LParen,
    RParen,
    LBrace,
    RBrace,
    Quote,
    Quasiquote,
    Unquote,
    UnquoteSplicing,
    /// Text is the token's span.
    Symbol,
    /// Text is the token's span minus the leading `:`.
    Keyword,
    String(String),
    Int(i64),
    Bool(bool),
    Eof,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

/// Tokenize all of `source`; the last token is always `Eof`.
pub(crate) fn tokenize(source: &str) -> Result<Vec<Token>, ParseError> {
    let mut lexer = Lexer {
        src: source,
        pos: 0,
    };
    let mut tokens = Vec::new();
    loop {
        let token = lexer.next_token()?;
        let done = token.kind == TokenKind::Eof;
        tokens.push(token);
        if done {
            return Ok(tokens);
        }
    }
}

/// Python's `str.isspace` (Rust's `is_whitespace` plus the four ASCII separators).
fn is_space(ch: char) -> bool {
    ch.is_whitespace() || ('\x1c'..='\x1f').contains(&ch)
}

fn is_symbol_start(ch: char) -> bool {
    ch.is_alphabetic() || ch.is_ascii_digit() || "_@=<>!?+-*/:".contains(ch)
}

fn is_symbol_char(ch: char) -> bool {
    ch.is_alphanumeric() || "_!?-+*/<>=@".contains(ch)
}

/// What Python's `int(text)` does with a symbol-character token. Python
/// accepts an optional `-` and digits with single underscores between them
/// (`1_000`); everything else is a symbol. Values beyond `i64` are reported
/// separately because Python's integers are unbounded and ours are not. Only
/// ASCII digits are recognised (Python also accepts e.g. Arabic-Indic digits).
enum IntText {
    NotAnInt,
    Value(i64),
    OutOfRange,
}

fn int_text(text: &str) -> IntText {
    let (sign, digits) = text
        .strip_prefix('-')
        .map_or(("", text), |rest| ("-", rest));
    let well_formed = digits.starts_with(|c: char| c.is_ascii_digit())
        && digits.ends_with(|c: char| c.is_ascii_digit())
        && digits.chars().all(|c| c.is_ascii_digit() || c == '_')
        && !digits.contains("__");
    if !well_formed {
        return IntText::NotAnInt;
    }
    let cleaned: String = digits.chars().filter(|&c| c != '_').collect();
    match format!("{sign}{cleaned}").parse::<i64>() {
        Ok(n) => IntText::Value(n),
        Err(_) => IntText::OutOfRange,
    }
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
}

impl Lexer<'_> {
    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_whitespace_and_comments(&mut self) {
        while let Some(ch) = self.peek() {
            if is_space(ch) {
                self.bump();
            } else if ch == ';' {
                while self.peek().is_some_and(|c| c != '\n') {
                    self.bump();
                }
            } else {
                break;
            }
        }
    }

    fn next_token(&mut self) -> Result<Token, ParseError> {
        self.skip_whitespace_and_comments();
        let start = self.pos;
        let Some(ch) = self.peek() else {
            return Ok(Token {
                kind: TokenKind::Eof,
                span: Span::new(start, start),
            });
        };
        let kind = match ch {
            '(' | ')' | '{' | '}' | '\'' | '`' => {
                self.bump();
                match ch {
                    '(' => TokenKind::LParen,
                    ')' => TokenKind::RParen,
                    '{' => TokenKind::LBrace,
                    '}' => TokenKind::RBrace,
                    '\'' => TokenKind::Quote,
                    _ => TokenKind::Quasiquote,
                }
            }
            ',' => {
                self.bump();
                if self.peek() == Some('@') {
                    self.bump();
                    TokenKind::UnquoteSplicing
                } else {
                    TokenKind::Unquote
                }
            }
            '"' => self.read_string(start)?,
            c if is_symbol_start(c) => self.read_symbol_or_number(start)?,
            c => {
                return Err(ParseError::new(
                    format!("Unexpected character: {c:?}"),
                    Span::new(start, start + c.len_utf8()),
                ));
            }
        };
        Ok(Token {
            kind,
            span: Span::new(start, self.pos),
        })
    }

    /// A double-quoted string, ZIL-style: a newline plus the whitespace around
    /// it collapses to one space, so prose can be wrapped in source. `\n`,
    /// `\t`, `\\` and `\"` are escapes; `\x` for any other `x` is just `x`.
    fn read_string(&mut self, start: usize) -> Result<TokenKind, ParseError> {
        self.bump(); // opening quote
        let mut out = String::new();
        loop {
            match self.peek() {
                None => {
                    // Python loops forever on a string that is cut off right
                    // after a newline; here every cut-off string is this error.
                    return Err(ParseError::new(
                        "Unterminated string",
                        Span::new(start, self.src.len()),
                    ));
                }
                Some('"') => {
                    self.bump();
                    return Ok(TokenKind::String(out));
                }
                Some(_) => {}
            }
            match self.bump() {
                Some('\\') => match self.bump() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(c) => out.push(c),
                    None => {}
                },
                Some('\n') => {
                    while out.ends_with([' ', '\t']) {
                        out.pop();
                    }
                    while matches!(self.peek(), Some(' ' | '\t')) {
                        self.bump();
                    }
                    if !out.is_empty() && self.peek() != Some('"') {
                        out.push(' ');
                    }
                }
                Some(c) => out.push(c),
                None => {}
            }
        }
    }

    fn read_symbol_or_number(&mut self, start: usize) -> Result<TokenKind, ParseError> {
        let is_keyword = self.peek() == Some(':');
        if is_keyword {
            self.bump();
        }
        let text_start = self.pos;
        while self.peek().is_some_and(is_symbol_char) {
            self.bump();
        }
        let text = &self.src[text_start..self.pos];
        if text.is_empty() {
            return Err(ParseError::new(
                "Expected symbol after ':'",
                Span::new(start, start + 1),
            ));
        }
        // Booleans come first, so `:true` is `true`, as in Python.
        if text.eq_ignore_ascii_case("true") {
            return Ok(TokenKind::Bool(true));
        }
        if text.eq_ignore_ascii_case("false") {
            return Ok(TokenKind::Bool(false));
        }
        if is_keyword {
            return Ok(TokenKind::Keyword);
        }
        let numeric = (text.starts_with('-') && text.len() > 1)
            || text.starts_with(|c: char| c.is_ascii_digit());
        if numeric {
            match int_text(text) {
                IntText::Value(n) => return Ok(TokenKind::Int(n)),
                IntText::OutOfRange => {
                    return Err(ParseError::new(
                        "Integer out of range",
                        Span::new(start, self.pos),
                    ));
                }
                IntText::NotAnInt => {}
            }
        }
        Ok(TokenKind::Symbol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<TokenKind> {
        tokenize(source)
            .unwrap()
            .into_iter()
            .map(|t| t.kind)
            .collect()
    }

    fn texts(source: &str) -> Vec<&str> {
        tokenize(source)
            .unwrap()
            .iter()
            .filter(|t| matches!(t.kind, TokenKind::Symbol))
            .map(|t| t.span.text(source))
            .collect()
    }

    fn err(source: &str) -> ParseError {
        tokenize(source).unwrap_err()
    }

    // Ported from TestTokenizer / TestQuasiquoteParsing in tests/grue/test_sexpr.py.

    #[test]
    fn simple_tokens() {
        let tokens = kinds("( ) foo");
        assert_eq!(
            tokens,
            [
                TokenKind::LParen,
                TokenKind::RParen,
                TokenKind::Symbol,
                TokenKind::Eof
            ]
        );
        assert_eq!(texts("( ) foo"), ["foo"]);
    }

    #[test]
    fn numbers() {
        assert_eq!(
            kinds("42 -17 0"),
            [
                TokenKind::Int(42),
                TokenKind::Int(-17),
                TokenKind::Int(0),
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn strings() {
        assert_eq!(
            kinds(r#""hello" "world""#),
            [
                TokenKind::String("hello".into()),
                TokenKind::String("world".into()),
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn string_escapes() {
        assert_eq!(
            kinds(r#""hello\nworld" "quote\"here""#),
            [
                TokenKind::String("hello\nworld".into()),
                TokenKind::String("quote\"here".into()),
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn keywords() {
        let source = ":locked :description";
        let tokens = tokenize(source).unwrap();
        assert_eq!(tokens[0].kind, TokenKind::Keyword);
        assert_eq!(tokens[0].span.text(source), ":locked");
        assert_eq!(tokens[1].kind, TokenKind::Keyword);
        assert_eq!(tokens[1].span.text(source), ":description");
    }

    #[test]
    fn booleans() {
        assert_eq!(
            kinds("true false TRUE FALSE"),
            [
                TokenKind::Bool(true),
                TokenKind::Bool(false),
                TokenKind::Bool(true),
                TokenKind::Bool(false),
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn symbols_with_special_chars() {
        assert_eq!(
            texts("has-flag? set! >= <="),
            ["has-flag?", "set!", ">=", "<="]
        );
    }

    #[test]
    fn comments() {
        assert_eq!(texts("foo ; this is a comment\nbar"), ["foo", "bar"]);
    }

    #[test]
    fn tokenize_quasiquote() {
        assert_eq!(
            kinds("`foo"),
            [TokenKind::Quasiquote, TokenKind::Symbol, TokenKind::Eof]
        );
    }

    #[test]
    fn tokenize_unquote() {
        assert_eq!(
            kinds(",foo"),
            [TokenKind::Unquote, TokenKind::Symbol, TokenKind::Eof]
        );
    }

    #[test]
    fn tokenize_unquote_splicing() {
        assert_eq!(
            kinds(",@foo"),
            [
                TokenKind::UnquoteSplicing,
                TokenKind::Symbol,
                TokenKind::Eof
            ]
        );
    }

    // Behaviour of sexpr.py not covered by its tests, checked against Python.

    #[test]
    fn line_tracking() {
        let source = "foo\nbar\n  baz";
        let lines: Vec<usize> = tokenize(source)
            .unwrap()
            .iter()
            .map(|t| t.span.start_line_col(source).line)
            .collect();
        assert_eq!(lines, [1, 2, 3, 3]);
    }

    #[test]
    fn variables_entities_and_nil_are_symbols() {
        assert_eq!(texts("?x @lamp nil"), ["?x", "@lamp", "nil"]);
    }

    #[test]
    fn keyword_true_is_a_boolean() {
        assert_eq!(kinds(":true"), [TokenKind::Bool(true), TokenKind::Eof]);
        assert_eq!(kinds(":FALSE"), [TokenKind::Bool(false), TokenKind::Eof]);
    }

    #[test]
    fn integer_text_follows_python_int() {
        assert_eq!(kinds("1_000")[0], TokenKind::Int(1000));
        assert_eq!(kinds("-1_0")[0], TokenKind::Int(-10));
        assert_eq!(kinds("007")[0], TokenKind::Int(7));
        for symbol in ["1__0", "0x10", "-", "+5", "-abc", "5-3", "1e5", "1.5"] {
            let source = format!("({symbol})");
            // "1.5" is a lexing error (`.`), everything else is one symbol.
            match tokenize(&source) {
                Ok(tokens) => assert_eq!(tokens[1].kind, TokenKind::Symbol, "{symbol}"),
                Err(e) => assert!(e.message.starts_with("Unexpected character"), "{symbol}"),
            }
        }
    }

    #[test]
    fn braces_are_tokens() {
        assert_eq!(
            kinds("{a}"),
            [
                TokenKind::LBrace,
                TokenKind::Symbol,
                TokenKind::RBrace,
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn keyword_may_start_with_digit() {
        assert_eq!(kinds(":5")[0], TokenKind::Keyword);
    }

    #[test]
    fn integer_beyond_i64_is_an_error() {
        let e = err("99999999999999999999");
        assert_eq!(e.message, "Integer out of range");
        assert_eq!(kinds("9223372036854775807")[0], TokenKind::Int(i64::MAX));
        assert_eq!(kinds("-9223372036854775808")[0], TokenKind::Int(i64::MIN));
    }

    #[test]
    fn string_whitespace_collapses() {
        let s = |src: &str| match &kinds(src)[0] {
            TokenKind::String(s) => s.clone(),
            other => panic!("not a string: {other:?}"),
        };
        assert_eq!(s("\"a b\n  c\""), "a b c");
        assert_eq!(s("\"a\\tb  \n x\""), "a\tb x");
        assert_eq!(s("\"a\n\""), "a");
        assert_eq!(s("\"\n a\""), "a");
        assert_eq!(s("\"a\n\n\nb\""), "a b");
        assert_eq!(s("\"a\\q\""), "aq");
    }

    #[test]
    fn errors() {
        assert_eq!(err("(foo ::a)").message, "Expected symbol after ':'");
        assert_eq!(err("[a]").message, "Unexpected character: '['");
        assert_eq!(err("a.b").span, Span::new(1, 2));
        assert_eq!(err("\"hello").message, "Unterminated string");
        assert_eq!(err("\"a\\").message, "Unterminated string");
    }

    #[test]
    fn unterminated_string_after_newline_is_an_error_not_a_hang() {
        // Python's tokenizer never returns on this input.
        assert_eq!(err("\"abc\n").message, "Unterminated string");
        assert_eq!(err("\"abc\n   ").message, "Unterminated string");
    }

    #[test]
    fn non_ascii_text() {
        assert_eq!(texts("café"), ["café"]);
        let e = err("«");
        assert_eq!(e.span, Span::new(0, 2));
    }
}
