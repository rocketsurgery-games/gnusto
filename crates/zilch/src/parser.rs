//! ZIL parser (port of `src/zil/parser.py`): tokens to an AST.
//!
//! Two compound structures: forms `<OP args...>` and lists `(items...)`,
//! nested recursively. `;<form>` and `;(list)` are skipped whole.
//!
//! Python's parser loops forever on a stray `>` or `)` and on a commented-out
//! form or list that is never closed; this port reports an error instead
//! (see the `Unexpected` and `Unterminated` messages).

use crate::ast::{Node, Pos};
use crate::error::ZilError;
use crate::pyfmt::python_int;
use crate::tokenizer::{Token, TokenType, Tokenizer};

/// Parser for one ZIL source text.
pub struct Parser<'a> {
    tokenizer: Tokenizer<'a>,
    current: Token,
}

fn error_at(message: &str, token: &Token) -> ZilError {
    ZilError::Parse(format!(
        "{message} at line {}, column {}",
        token.line, token.column
    ))
}

impl<'a> Parser<'a> {
    /// A parser over `source`; `filename` only appears in error messages.
    pub fn new(source: &str, filename: &'a str) -> Result<Self, ZilError> {
        let mut tokenizer = Tokenizer::new(source, filename);
        let current = tokenizer.next_token()?;
        Ok(Self { tokenizer, current })
    }

    fn advance(&mut self) -> Result<Token, ZilError> {
        let next = self.tokenizer.next_token()?;
        Ok(std::mem::replace(&mut self.current, next))
    }

    /// Parse the whole source into its top-level nodes.
    pub fn parse(&mut self) -> Result<Vec<Node>, ZilError> {
        let mut results = Vec::new();
        while self.current.kind != TokenType::Eof {
            match self.parse_expr()? {
                Some(node) => results.push(node),
                None => match self.current.kind {
                    TokenType::FormClose | TokenType::ListClose => {
                        return Err(self.stray_closer());
                    }
                    _ => {}
                },
            }
        }
        Ok(results)
    }

    fn stray_closer(&self) -> ZilError {
        let ch = if self.current.kind == TokenType::FormClose {
            '>'
        } else {
            ')'
        };
        error_at(&format!("Unexpected '{ch}'"), &self.current)
    }

    /// One expression, or `None` at a closing delimiter or end of input
    /// (neither is consumed).
    fn parse_expr(&mut self) -> Result<Option<Node>, ZilError> {
        loop {
            let token = &self.current;
            let pos = Pos {
                line: token.line,
                column: token.column,
            };
            match token.kind {
                TokenType::Comment => {
                    self.advance()?;
                    self.skip_commented_expr()?;
                }
                TokenType::FormOpen => return self.parse_form().map(Some),
                TokenType::ListOpen => return self.parse_list().map(Some),
                TokenType::String => {
                    let token = self.advance()?;
                    return Ok(Some(Node::String {
                        value: token.value,
                        pos,
                    }));
                }
                TokenType::Number => {
                    let token = self.advance()?;
                    let value = python_int(&token.value).unwrap_or_default();
                    return Ok(Some(Node::Number { value, pos }));
                }
                TokenType::Atom => {
                    let token = self.advance()?;
                    return Ok(Some(Node::Atom {
                        name: token.value,
                        pos,
                    }));
                }
                TokenType::FormClose | TokenType::ListClose | TokenType::Eof => return Ok(None),
            }
        }
    }

    /// Skip the expression after a `;` comment token.
    fn skip_commented_expr(&mut self) -> Result<(), ZilError> {
        loop {
            match self.current.kind {
                TokenType::FormOpen => return self.skip_compound(TokenType::FormOpen),
                TokenType::ListOpen => return self.skip_compound(TokenType::ListOpen),
                TokenType::Atom | TokenType::String | TokenType::Number => {
                    self.advance()?;
                    return Ok(());
                }
                TokenType::Comment => {
                    self.advance()?;
                }
                _ => return Ok(()),
            }
        }
    }

    /// Skip a form (`open` is `FormOpen`) or list (`ListOpen`) including all
    /// nested content. Like Python, only delimiters of its own kind count
    /// towards the depth; a nested compound of the other kind is skipped by
    /// a recursive call.
    fn skip_compound(&mut self, open: TokenType) -> Result<(), ZilError> {
        let (close, other, unterminated) = if open == TokenType::FormOpen {
            (
                TokenType::FormClose,
                TokenType::ListOpen,
                "Unterminated form",
            )
        } else {
            (
                TokenType::ListClose,
                TokenType::FormOpen,
                "Unterminated list",
            )
        };
        let opener = self.advance()?;
        let mut depth = 1;
        while depth > 0 {
            let kind = self.current.kind;
            if kind == TokenType::Eof {
                return Err(error_at(unterminated, &opener));
            } else if kind == open {
                depth += 1;
            } else if kind == close {
                depth -= 1;
            } else if kind == other {
                self.skip_compound(other)?;
                continue;
            }
            self.advance()?;
        }
        Ok(())
    }

    fn parse_form(&mut self) -> Result<Node, ZilError> {
        let (elements, pos) = self.parse_compound(
            TokenType::FormClose,
            TokenType::ListClose,
            "Unterminated form",
        )?;
        Ok(Node::Form { elements, pos })
    }

    fn parse_list(&mut self) -> Result<Node, ZilError> {
        let (elements, pos) = self.parse_compound(
            TokenType::ListClose,
            TokenType::FormClose,
            "Unterminated list",
        )?;
        Ok(Node::List { elements, pos })
    }

    /// Elements up to the matching `close` token. `wrong_close` is the other
    /// delimiter kind: meeting it here is a stray closer.
    fn parse_compound(
        &mut self,
        close: TokenType,
        wrong_close: TokenType,
        unterminated: &str,
    ) -> Result<(Vec<Node>, Pos), ZilError> {
        let open = self.advance()?;
        let pos = Pos {
            line: open.line,
            column: open.column,
        };
        let mut elements = Vec::new();
        loop {
            let kind = self.current.kind;
            if kind == close {
                break;
            }
            if kind == TokenType::Eof {
                return Err(error_at(unterminated, &open));
            }
            match self.parse_expr()? {
                Some(node) => elements.push(node),
                None => {
                    if self.current.kind == wrong_close {
                        return Err(self.stray_closer());
                    }
                }
            }
        }
        self.advance()?; // the closing delimiter
        Ok((elements, pos))
    }
}

/// Parse ZIL source into its top-level nodes (forms, lists, atoms, strings).
pub fn parse(source: &str, filename: &str) -> Result<Vec<Node>, ZilError> {
    Parser::new(source, filename)?.parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(source: &str) -> Vec<Node> {
        parse(source, "<string>").unwrap()
    }

    fn atom_names(nodes: &[Node]) -> Vec<&str> {
        nodes.iter().filter_map(Node::as_atom).collect()
    }

    // --- TestBasicParsing ---

    #[test]
    fn empty_input() {
        assert!(p("").is_empty());
    }

    #[test]
    fn single_atom() {
        let ast = p("ROOM");
        assert_eq!(ast.len(), 1);
        assert_eq!(ast[0].as_atom(), Some("ROOM"));
    }

    #[test]
    fn number() {
        let ast = p("42");
        assert_eq!(ast.len(), 1);
        assert!(matches!(ast[0], Node::Number { value: 42, .. }));
    }

    #[test]
    fn string() {
        let ast = p("\"Hello\"");
        assert_eq!(ast.len(), 1);
        assert!(matches!(&ast[0], Node::String { value, .. } if value == "Hello"));
    }

    #[test]
    fn multiple_atoms() {
        assert_eq!(atom_names(&p("ONE TWO THREE")), ["ONE", "TWO", "THREE"]);
    }

    // --- TestFormParsing ---

    #[test]
    fn empty_form() {
        let ast = p("<>");
        assert_eq!(ast.len(), 1);
        assert!(ast[0].is_form());
        assert_eq!(ast[0].elements().unwrap().len(), 0);
    }

    #[test]
    fn simple_form() {
        let ast = p("<TELL>");
        assert_eq!(ast.len(), 1);
        assert_eq!(ast[0].operator(), Some("TELL"));
    }

    #[test]
    fn form_with_args() {
        let ast = p("<TELL \"Hello\" 42>");
        assert_eq!(ast[0].operator(), Some("TELL"));
        let args = ast[0].args();
        assert_eq!(args.len(), 2);
        assert!(matches!(args[0], Node::String { .. }));
        assert!(matches!(args[1], Node::Number { .. }));
    }

    #[test]
    fn nested_forms() {
        let ast = p("<OUTER <INNER>>");
        assert_eq!(ast[0].operator(), Some("OUTER"));
        assert_eq!(ast[0].args().len(), 1);
        assert!(ast[0].args()[0].is_form());
        assert_eq!(ast[0].args()[0].operator(), Some("INNER"));
    }

    #[test]
    fn form_source_location() {
        let ast = p("<FORM>");
        assert_eq!(ast[0].pos(), Pos { line: 1, column: 1 });
    }

    // --- TestListParsing ---

    #[test]
    fn empty_list() {
        let ast = p("()");
        assert_eq!(ast.len(), 1);
        assert!(matches!(&ast[0], Node::List { elements, .. } if elements.is_empty()));
    }

    #[test]
    fn simple_list() {
        let ast = p("(IN ROOMS)");
        let els = ast[0].elements().unwrap();
        assert_eq!(els.len(), 2);
        assert_eq!(els[0].as_atom(), Some("IN"));
        assert_eq!(els[1].as_atom(), Some("ROOMS"));
    }

    #[test]
    fn list_with_mixed_types() {
        let ast = p("(DESC \"A room\" 42)");
        let els = ast[0].elements().unwrap();
        assert_eq!(els.len(), 3);
        assert!(matches!(els[0], Node::Atom { .. }));
        assert!(matches!(els[1], Node::String { .. }));
        assert!(matches!(els[2], Node::Number { .. }));
    }

    // --- TestNestedStructures ---

    #[test]
    fn form_containing_list() {
        let ast = p("<ROOM FOO (IN ROOMS)>");
        assert_eq!(ast[0].operator(), Some("ROOM"));
        assert!(matches!(ast[0].args()[0], Node::Atom { .. }));
        assert!(matches!(ast[0].args()[1], Node::List { .. }));
    }

    #[test]
    fn list_containing_form() {
        let ast = p("(<PLUS 1 2>)");
        let els = ast[0].elements().unwrap();
        assert_eq!(els.len(), 1);
        assert!(els[0].is_form());
    }

    #[test]
    fn deeply_nested() {
        let ast = p("<A (<B <C>>)>");
        assert_eq!(ast[0].operator(), Some("A"));
        let inner_form1 = &ast[0].args()[0].elements().unwrap()[0];
        assert_eq!(inner_form1.operator(), Some("B"));
        assert_eq!(inner_form1.args()[0].operator(), Some("C"));
    }

    // --- TestCommentSkipping ---

    #[test]
    fn commented_form_skipped() {
        assert_eq!(
            atom_names(&p("BEFORE ;<IGNORED> AFTER")),
            ["BEFORE", "AFTER"]
        );
    }

    #[test]
    fn commented_list_skipped() {
        assert_eq!(
            atom_names(&p("BEFORE ;(IGNORED) AFTER")),
            ["BEFORE", "AFTER"]
        );
    }

    #[test]
    fn nested_comment_form() {
        assert!(p(";<OUTER ;<INNER>>").is_empty());
    }

    #[test]
    fn comment_inside_a_form_before_the_closer() {
        let ast = p("<A ;(x) >");
        assert_eq!(ast[0].args().len(), 0);
    }

    #[test]
    fn commented_list_with_form_inside() {
        assert_eq!(atom_names(&p("A ;(X <Y (Z)> W) B")), ["A", "B"]);
    }

    // --- TestRealWorldExamples ---

    #[test]
    fn room_definition() {
        let ast = p("<ROOM KITCHEN
            (IN ROOMS)
            (DESC \"A kitchen with a window\")
            (NORTH TO HALLWAY)
            (FLAGS LIGHTBIT CONTBIT)>");
        let room = &ast[0];
        assert_eq!(room.operator(), Some("ROOM"));
        assert_eq!(room.args()[0].as_atom(), Some("KITCHEN"));
        let props = room
            .args()
            .iter()
            .filter(|a| matches!(a, Node::List { .. }))
            .count();
        assert_eq!(props, 4);
    }

    #[test]
    fn routine_definition() {
        let ast = p("<ROUTINE V-TAKE (\"AUX\" OBJ)
            <COND (<FSET? ,PRSO ,TAKEBIT>
                <MOVE ,PRSO ,WINNER>
                <TELL \"Taken.\">)>>");
        assert_eq!(ast[0].operator(), Some("ROUTINE"));
        assert_eq!(ast[0].args()[0].as_atom(), Some("V-TAKE"));
    }

    #[test]
    fn syntax_definition() {
        let ast = p("<SYNTAX TAKE OBJECT (HELD MANY HAVE) = V-TAKE PRE-TAKE>");
        assert_eq!(ast[0].operator(), Some("SYNTAX"));
    }

    // --- TestParseErrors ---

    #[test]
    fn unterminated_form() {
        let e = parse("<UNCLOSED", "<string>").unwrap_err();
        assert_eq!(
            e,
            ZilError::Parse("Unterminated form at line 1, column 1".into())
        );
    }

    #[test]
    fn unterminated_list() {
        let e = parse("(UNCLOSED", "<string>").unwrap_err();
        assert_eq!(
            e,
            ZilError::Parse("Unterminated list at line 1, column 1".into())
        );
    }

    #[test]
    fn nested_unterminated() {
        let e = parse("<OUTER <INNER>", "<string>").unwrap_err();
        assert_eq!(
            e,
            ZilError::Parse("Unterminated form at line 1, column 1".into())
        );
    }

    #[test]
    fn tokenizer_errors_pass_through() {
        assert!(matches!(
            parse("<A \"x", "f.zil"),
            Err(ZilError::Syntax(m)) if m == "Unterminated string starting at f.zil:1:4"
        ));
    }

    // Python loops forever on these; Rust reports them.

    #[test]
    fn stray_closers_are_errors() {
        for (src, msg) in [
            (">", "Unexpected '>' at line 1, column 1"),
            ("A )", "Unexpected ')' at line 1, column 3"),
            ("<A )>", "Unexpected ')' at line 1, column 4"),
            ("(A >)", "Unexpected '>' at line 1, column 4"),
        ] {
            assert_eq!(
                parse(src, "<s>").unwrap_err(),
                ZilError::Parse(msg.into()),
                "{src}"
            );
        }
    }

    #[test]
    fn unterminated_commented_expression_is_an_error() {
        assert_eq!(
            parse("A ;<B C", "<s>").unwrap_err(),
            ZilError::Parse("Unterminated form at line 1, column 4".into())
        );
        assert_eq!(
            parse(";(B", "<s>").unwrap_err(),
            ZilError::Parse("Unterminated list at line 1, column 2".into())
        );
    }
}
