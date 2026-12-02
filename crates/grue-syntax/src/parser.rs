//! Parser: a port of `Parser` in `src/grue/sexpr.py`.

use crate::ast::{Expr, ExprKind, Interner};
use crate::error::ParseError;
use crate::lexer::{Token, TokenKind, tokenize};
use crate::span::Span;

/// How deeply lists and reader macros may nest. Python's recursion limit
/// stops it at roughly 480 levels; this keeps the Rust stack safe on any
/// thread.
const MAX_DEPTH: usize = 400;

/// Parse the first S-expression in `source`; anything after it is ignored.
///
/// The whole input is tokenized first, so a lexical error anywhere in
/// `source` is reported in preference to a parse error.
///
/// # Errors
/// Returns a [`ParseError`] for a lexical error, an empty input, an unbalanced
/// parenthesis, or nesting deeper than 400 levels.
pub fn parse(source: &str, interner: &mut Interner) -> Result<Expr, ParseError> {
    let mut parser = Parser::new(source, interner)?;
    parser.parse_expr(0)
}

/// Parse every top-level S-expression in `source`, in order.
///
/// # Errors
/// As for [`parse`], except that an empty input yields an empty vector.
pub fn parse_all(source: &str, interner: &mut Interner) -> Result<Vec<Expr>, ParseError> {
    let mut parser = Parser::new(source, interner)?;
    let mut exprs = Vec::new();
    while parser.peek().kind != TokenKind::Eof {
        exprs.push(parser.parse_expr(0)?);
    }
    Ok(exprs)
}

struct Parser<'a> {
    source: &'a str,
    interner: &'a mut Interner,
    tokens: Vec<Token>,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str, interner: &'a mut Interner) -> Result<Self, ParseError> {
        Ok(Self {
            source,
            interner,
            tokens: tokenize(source)?,
            pos: 0,
        })
    }

    /// The current token; the final `Eof` token repeats forever.
    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        self.pos += 1;
        token
    }

    fn parse_expr(&mut self, depth: usize) -> Result<Expr, ParseError> {
        if depth >= MAX_DEPTH {
            return Err(ParseError::new("Nesting too deep", self.peek().span));
        }
        let token = self.peek().clone();
        let macro_name = match token.kind {
            TokenKind::Quote => "quote",
            TokenKind::Quasiquote => "quasiquote",
            TokenKind::Unquote => "unquote",
            TokenKind::UnquoteSplicing => "unquote-splicing",
            TokenKind::LParen => return self.parse_list(depth),
            TokenKind::LBrace => return self.parse_map(depth),
            TokenKind::Symbol => {
                self.advance();
                let name = self.interner.intern(token.span.text(self.source));
                return Ok(Expr {
                    kind: ExprKind::Symbol(name),
                    span: token.span,
                });
            }
            TokenKind::Keyword => {
                self.advance();
                let name = self.interner.intern(&token.span.text(self.source)[1..]);
                return Ok(Expr {
                    kind: ExprKind::Keyword(name),
                    span: token.span,
                });
            }
            TokenKind::String(s) => {
                self.advance();
                return Ok(Expr {
                    kind: ExprKind::Str(s),
                    span: token.span,
                });
            }
            TokenKind::Int(n) => {
                self.advance();
                return Ok(Expr {
                    kind: ExprKind::Int(n),
                    span: token.span,
                });
            }
            TokenKind::Bool(b) => {
                self.advance();
                return Ok(Expr {
                    kind: ExprKind::Bool(b),
                    span: token.span,
                });
            }
            TokenKind::Eof => {
                return Err(ParseError::new("Unexpected end of input", token.span));
            }
            TokenKind::RParen => {
                return Err(ParseError::new("Unexpected token: ')'", token.span));
            }
            TokenKind::RBrace => {
                return Err(ParseError::new("Unexpected token: '}'", token.span));
            }
        };
        // Reader macro: `'x` reads as `(quote x)`, and so on.
        self.advance();
        let quoted = self.parse_expr(depth + 1)?;
        let head = Expr {
            kind: ExprKind::Symbol(self.interner.intern(macro_name)),
            span: token.span,
        };
        let span = token.span.cover(quoted.span);
        Ok(Expr {
            kind: ExprKind::List(vec![head, quoted]),
            span,
        })
    }

    fn parse_list(&mut self, depth: usize) -> Result<Expr, ParseError> {
        let lparen = self.advance();
        let mut items = Vec::new();
        loop {
            match self.peek().kind {
                TokenKind::RParen => break,
                TokenKind::Eof => {
                    return Err(ParseError::new("Unclosed list - expected ')'", lparen.span));
                }
                _ => items.push(self.parse_expr(depth + 1)?),
            }
        }
        let rparen = self.advance();
        Ok(Expr {
            kind: ExprKind::List(items),
            span: Span::new(lparen.span.start, rparen.span.end),
        })
    }
}

impl Parser<'_> {
    /// `{k v k v ...}`. An odd number of forms is an error spanning the whole map.
    fn parse_map(&mut self, depth: usize) -> Result<Expr, ParseError> {
        let lbrace = self.advance();
        let mut forms = Vec::new();
        loop {
            match self.peek().kind {
                TokenKind::RBrace => break,
                TokenKind::Eof => {
                    return Err(ParseError::new("Unclosed map - expected '}'", lbrace.span));
                }
                _ => forms.push(self.parse_expr(depth + 1)?),
            }
        }
        let rbrace = self.advance();
        let span = Span::new(lbrace.span.start, rbrace.span.end);
        if forms.len() % 2 != 0 {
            return Err(ParseError::new(
                "Map literal needs an even number of forms (key value pairs)",
                span,
            ));
        }
        let mut entries = Vec::with_capacity(forms.len() / 2);
        let mut forms = forms.into_iter();
        while let (Some(key), Some(value)) = (forms.next(), forms.next()) {
            entries.push((key, value));
        }
        Ok(Expr {
            kind: ExprKind::Map(entries),
            span,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::printer::to_string;

    /// Parse `source` and describe the result as a nested tree of
    /// `Sym(..)`, `Kw(..)`, `Str(..)`, `Int(..)`, `Bool(..)`, `(..)`.
    fn shape(source: &str) -> String {
        let mut interner = Interner::new();
        let expr = parse(source, &mut interner).unwrap();
        shape_of(&expr, &interner)
    }

    fn shape_of(expr: &Expr, interner: &Interner) -> String {
        match &expr.kind {
            ExprKind::Symbol(n) => format!("Sym({})", interner.resolve(*n)),
            ExprKind::Keyword(n) => format!("Kw({})", interner.resolve(*n)),
            ExprKind::Str(s) => format!("Str({s})"),
            ExprKind::Int(n) => format!("Int({n})"),
            ExprKind::Bool(b) => format!("Bool({b})"),
            ExprKind::List(items) => {
                let inner: Vec<String> = items.iter().map(|e| shape_of(e, interner)).collect();
                format!("[{}]", inner.join(" "))
            }
            ExprKind::Map(entries) => {
                let inner: Vec<String> = entries
                    .iter()
                    .map(|(k, v)| format!("{} => {}", shape_of(k, interner), shape_of(v, interner)))
                    .collect();
                format!("{{{}}}", inner.join(", "))
            }
        }
    }

    fn items(source: &str) -> Vec<String> {
        let mut interner = Interner::new();
        let expr = parse(source, &mut interner).unwrap();
        let ExprKind::List(items) = &expr.kind else {
            panic!("not a list: {source}");
        };
        items.iter().map(|e| shape_of(e, &interner)).collect()
    }

    fn error(source: &str) -> ParseError {
        parse(source, &mut Interner::new()).unwrap_err()
    }

    // Ported from TestKeyword in tests/grue/test_sexpr.py. Python needed
    // `__eq__`/`__hash__` to keep keywords distinct from strings; here the
    // kinds are distinct by construction and names are interned.

    #[test]
    fn keywords_equal_by_name() {
        let mut interner = Interner::new();
        let a = parse(":open", &mut interner).unwrap();
        let b = parse(":open", &mut interner).unwrap();
        let c = parse(":closed", &mut interner).unwrap();
        assert_eq!(a.kind, b.kind);
        assert_ne!(a.kind, c.kind);
    }

    #[test]
    fn keyword_is_not_equal_to_same_named_string_or_symbol() {
        let mut interner = Interner::new();
        let kw = parse(":open", &mut interner).unwrap();
        let s = parse("\"open\"", &mut interner).unwrap();
        let sym = parse("open", &mut interner).unwrap();
        assert_ne!(kw.kind, s.kind);
        assert_ne!(kw.kind, sym.kind);
        assert_ne!(sym.kind, s.kind);
    }

    #[test]
    fn interned_names_are_shared_across_parses() {
        let mut interner = Interner::new();
        let a = parse("foo", &mut interner).unwrap();
        let b = parse("(foo)", &mut interner).unwrap();
        let ExprKind::List(items) = &b.kind else {
            panic!()
        };
        assert_eq!(a.kind, items[0].kind);
    }

    // TestParser

    #[test]
    fn symbol() {
        assert_eq!(shape("foo"), "Sym(foo)");
    }

    #[test]
    fn number() {
        assert_eq!(shape("42"), "Int(42)");
        assert_eq!(shape("-17"), "Int(-17)");
    }

    #[test]
    fn string() {
        assert_eq!(shape("\"hello\""), "Str(hello)");
    }

    #[test]
    fn boolean() {
        assert_eq!(shape("true"), "Bool(true)");
        assert_eq!(shape("false"), "Bool(false)");
    }

    #[test]
    fn keyword() {
        assert_eq!(shape(":locked"), "Kw(locked)");
    }

    #[test]
    fn empty_list() {
        assert_eq!(shape("()"), "[]");
    }

    #[test]
    fn simple_list() {
        assert_eq!(items("(foo bar baz)"), ["Sym(foo)", "Sym(bar)", "Sym(baz)"]);
    }

    #[test]
    fn nested_list() {
        assert_eq!(
            items("(and (foo x) (bar y))"),
            ["Sym(and)", "[Sym(foo) Sym(x)]", "[Sym(bar) Sym(y)]"]
        );
    }

    #[test]
    fn mixed_types() {
        assert_eq!(
            items("(set obj :locked false)"),
            ["Sym(set)", "Sym(obj)", "Kw(locked)", "Bool(false)"]
        );
    }

    // TestRealWorldExamples

    #[test]
    fn predicate_property_lookup() {
        assert_eq!(items("(:takeable OBJ)"), ["Kw(takeable)", "Sym(OBJ)"]);
    }

    #[test]
    fn predicate_loc() {
        assert_eq!(
            items("(= (loc OBJ) PLAYER)"),
            ["Sym(=)", "[Sym(loc) Sym(OBJ)]", "Sym(PLAYER)"]
        );
    }

    #[test]
    fn boolean_and() {
        let i = items("(and (visible? obj) (not (held? obj)))");
        assert_eq!(i.len(), 3);
        assert_eq!(i[0], "Sym(and)");
    }

    #[test]
    fn effect_move() {
        assert_eq!(items("(move OBJ PLAYER)")[0], "Sym(move)");
    }

    #[test]
    fn effect_set_property() {
        assert_eq!(
            items("(set DOOR :open true)"),
            ["Sym(set)", "Sym(DOOR)", "Kw(open)", "Bool(true)"]
        );
    }

    #[test]
    fn effect_inc() {
        let i = items("(inc PLAYER :score 5)");
        assert_eq!(i[0], "Sym(inc)");
        assert_eq!(i[3], "Int(5)");
    }

    #[test]
    fn complex_precondition() {
        let source = "
        (and
          (:takeable object)
          (visible? object)
          (not (held? object)))
        ";
        let i = items(source);
        assert_eq!(i.len(), 4);
        assert_eq!(i[0], "Sym(and)");
    }

    #[test]
    fn conditional_effect() {
        assert_eq!(
            items("(when (= score 100) (set PLAYER :won true))")[0],
            "Sym(when)"
        );
    }

    #[test]
    fn quantifier() {
        assert_eq!(
            items("(some (fn (?obj) (:lightbit ?obj)) (inventory))")[0],
            "Sym(some)"
        );
    }

    // TestParseAll

    #[test]
    fn multiple_exprs() {
        let source = "
        (define foo 1)
        (define bar 2)
        (+ foo bar)
        ";
        assert_eq!(parse_all(source, &mut Interner::new()).unwrap().len(), 3);
    }

    #[test]
    fn with_comments() {
        let source = "
        ; first expression
        (foo)
        ; second expression
        (bar)
        ";
        assert_eq!(parse_all(source, &mut Interner::new()).unwrap().len(), 2);
    }

    // TestToString

    fn round_trip(original: &str) {
        let mut interner = Interner::new();
        let expr = parse(original, &mut interner).unwrap();
        assert_eq!(to_string(&expr, &interner), original);
    }

    #[test]
    fn roundtrip_symbol() {
        round_trip("foo");
    }

    #[test]
    fn roundtrip_number() {
        round_trip("42");
    }

    #[test]
    fn roundtrip_string() {
        round_trip("\"hello world\"");
    }

    #[test]
    fn roundtrip_list() {
        round_trip("(foo bar baz)");
    }

    #[test]
    fn roundtrip_nested() {
        round_trip("(and (foo x) (bar y))");
    }

    #[test]
    fn roundtrip_complex() {
        round_trip("(set obj :locked false)");
    }

    // TestErrors

    #[test]
    fn unclosed_list() {
        let e = error("(foo bar");
        assert!(e.to_string().contains("Unclosed list"));
        assert_eq!(e.span, Span::new(0, 1));
    }

    #[test]
    fn unterminated_string() {
        assert!(error("\"hello").to_string().contains("Unterminated string"));
    }

    #[test]
    fn unexpected_rparen() {
        assert_eq!(error(")").span, Span::new(0, 1));
    }

    #[test]
    fn error_includes_position() {
        // Python: "Unclosed list - expected ')' at line 1, col 1".
        // The innermost unclosed list is the one reported.
        let source = "(foo\nbar\n(baz";
        let e = error(source);
        assert_eq!(
            e.with_position(source),
            "Unclosed list - expected ')' at line 3, col 1"
        );
    }

    // TestQuasiquoteParsing

    #[test]
    fn parse_quasiquote() {
        assert_eq!(
            shape("`(a b c)"),
            "[Sym(quasiquote) [Sym(a) Sym(b) Sym(c)]]"
        );
    }

    #[test]
    fn parse_unquote() {
        assert_eq!(
            shape("`(a ,b c)"),
            "[Sym(quasiquote) [Sym(a) [Sym(unquote) Sym(b)] Sym(c)]]"
        );
    }

    #[test]
    fn parse_unquote_splicing() {
        assert_eq!(
            shape("`(a ,@b c)"),
            "[Sym(quasiquote) [Sym(a) [Sym(unquote-splicing) Sym(b)] Sym(c)]]"
        );
    }

    #[test]
    fn roundtrip_quasiquote() {
        round_trip("`(a b c)");
    }

    #[test]
    fn roundtrip_unquote() {
        round_trip("`(a ,b c)");
    }

    #[test]
    fn roundtrip_unquote_splicing() {
        round_trip("`(a ,@b c)");
    }

    #[test]
    fn roundtrip_complex_quasiquote() {
        round_trip("`((set foo ,(+ 1 2)) ,@effects (success))");
    }

    // Behaviour of sexpr.py not covered by its tests, checked against Python.

    #[test]
    fn quote_reads_as_quote_form() {
        assert_eq!(shape("'x"), "[Sym(quote) Sym(x)]");
        assert_eq!(shape("''x"), "[Sym(quote) [Sym(quote) Sym(x)]]");
    }

    #[test]
    fn macro_with_nothing_to_quote_is_an_error() {
        assert_eq!(error("'").message, "Unexpected end of input");
        assert_eq!(error("(a ')").message, "Unexpected token: ')'");
    }

    #[test]
    fn parse_ignores_trailing_input() {
        assert_eq!(shape("a b"), "Sym(a)");
        assert_eq!(shape("(a) )"), "[Sym(a)]");
    }

    #[test]
    fn empty_input() {
        assert_eq!(error("").message, "Unexpected end of input");
        assert_eq!(
            error("  ; only a comment").message,
            "Unexpected end of input"
        );
        assert!(parse_all("", &mut Interner::new()).unwrap().is_empty());
    }

    #[test]
    fn lexical_errors_win_over_parse_errors() {
        // Python tokenizes everything before parsing.
        assert_eq!(error(")  [").message, "Unexpected character: '['");
    }

    #[test]
    fn square_brackets_are_not_supported() {
        assert_eq!(error("[a b]").message, "Unexpected character: '['");
    }

    // Maps: an extension over Python (no `{` there), unit-tested only.

    #[test]
    fn map_literal() {
        assert_eq!(shape("{}"), "{}");
        assert_eq!(
            shape("{:a 1 :b (x y)}"),
            "{Kw(a) => Int(1), Kw(b) => [Sym(x) Sym(y)]}"
        );
        // Keys may be any form.
        assert_eq!(
            shape("{\"k\" 1 2 :v}"),
            "{Str(k) => Int(1), Int(2) => Kw(v)}"
        );
        assert_eq!(shape("'{:a 1}"), "[Sym(quote) {Kw(a) => Int(1)}]");
        assert_eq!(shape("({:a {:b 2}})"), "[{Kw(a) => {Kw(b) => Int(2)}}]");
    }

    #[test]
    fn map_span() {
        let source = "x {:a 1}";
        let exprs = parse_all(source, &mut Interner::new()).unwrap();
        assert_eq!(exprs[1].span.text(source), "{:a 1}");
        let ExprKind::Map(entries) = &exprs[1].kind else {
            panic!()
        };
        assert_eq!(entries[0].0.span.text(source), ":a");
        assert_eq!(entries[0].1.span.text(source), "1");
    }

    #[test]
    fn map_errors() {
        let e = error("{:a 1 :b}");
        assert!(e.message.starts_with("Map literal needs an even number"));
        assert_eq!(e.span, Span::new(0, 9));
        assert_eq!(error("{:a 1").message, "Unclosed map - expected '}'");
        assert_eq!(error("{:a )").message, "Unexpected token: ')'");
        assert_eq!(error("(a }").message, "Unexpected token: '}'");
        assert_eq!(error("}").message, "Unexpected token: '}'");
    }

    #[test]
    fn map_round_trips() {
        round_trip("{}");
        round_trip("{:a 1 :b \"two\" :c (x y)}");
        round_trip("'{:a 1}");
    }

    #[test]
    fn spans_cover_source_text() {
        let source = "(foo :bar \"baz\" 12)";
        let mut interner = Interner::new();
        let expr = parse(source, &mut interner).unwrap();
        assert_eq!(expr.span, Span::new(0, source.len()));
        let ExprKind::List(items) = &expr.kind else {
            panic!()
        };
        let texts: Vec<&str> = items.iter().map(|e| e.span.text(source)).collect();
        assert_eq!(texts, ["foo", ":bar", "\"baz\"", "12"]);
    }

    #[test]
    fn reader_macro_spans() {
        let source = "x  ,@(a b)";
        let mut interner = Interner::new();
        let exprs = parse_all(source, &mut interner).unwrap();
        let spliced = &exprs[1];
        assert_eq!(spliced.span.text(source), ",@(a b)");
        let ExprKind::List(items) = &spliced.kind else {
            panic!()
        };
        assert_eq!(items[0].span.text(source), ",@");
        assert_eq!(items[1].span.text(source), "(a b)");
    }

    #[test]
    fn line_and_column_are_in_characters() {
        let source = "é\n  (x";
        let e = parse_all(source, &mut Interner::new()).unwrap_err();
        let pos = e.span.start_line_col(source);
        assert_eq!((pos.line, pos.col), (2, 3));
    }

    #[test]
    fn deep_nesting_is_an_error_not_a_stack_overflow() {
        let source = "(".repeat(100_000);
        assert_eq!(error(&source).message, "Nesting too deep");
        let ok = format!("{}{}", "(".repeat(300), ")".repeat(300));
        assert!(parse(&ok, &mut Interner::new()).is_ok());
    }
}
