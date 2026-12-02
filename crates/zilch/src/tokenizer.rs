//! ZIL tokenizer (port of `src/zil/tokenizer.py`).
//!
//! ZIL syntax elements: `< >` forms, `( )` lists, `"..."` strings, `;`
//! comments, `\` escapes and section separators, atoms (including prefixed
//! ones such as `,HERE`, `.X`, `%FOO`, `!BAR`) and integers.
//!
//! Positions are 1-based and count characters, like Python's. The tokenizer
//! is pull-based ([`Tokenizer::next_token`]) so that errors surface in the
//! same order as in Python, where the parser drives a lazy generator.

use crate::error::ZilError;
use crate::pyfmt::python_int;

/// The kind of a [`Token`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    /// `<`
    FormOpen,
    /// `>`
    FormClose,
    /// `(`
    ListOpen,
    /// `)`
    ListClose,
    /// `"..."` (the value is the unescaped text).
    String,
    /// An integer literal (the value is the source text).
    Number,
    /// A symbol.
    Atom,
    /// `;` before a form or list: the parser skips the expression after it.
    Comment,
    /// End of input.
    Eof,
}

/// A single token with its starting position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenType,
    pub value: String,
    pub line: u32,
    pub column: u32,
}

impl Token {
    fn new(kind: TokenType, value: &str, line: u32, column: u32) -> Self {
        Self {
            kind,
            value: value.to_string(),
            line,
            column,
        }
    }
}

/// Characters that end an atom.
fn is_delimiter(c: char) -> bool {
    matches!(
        c,
        '<' | '>' | '(' | ')' | '"' | ' ' | '\t' | '\n' | '\r' | ';' | '\\'
    )
}

/// Tokenizer for ZIL source text.
pub struct Tokenizer<'a> {
    chars: Vec<char>,
    filename: &'a str,
    pos: usize,
    line: u32,
    column: u32,
}

impl<'a> Tokenizer<'a> {
    /// A tokenizer over `source`; `filename` only appears in error messages.
    pub fn new(source: &str, filename: &'a str) -> Self {
        Self {
            chars: source.chars().collect(),
            filename,
            pos: 0,
            line: 1,
            column: 1,
        }
    }

    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    /// Consume one character, keeping line and column up to date.
    fn advance(&mut self) -> Option<char> {
        let c = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(c)
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(0), Some(' ' | '\t' | '\n' | '\r')) {
            self.advance();
        }
    }

    /// The next token; [`TokenType::Eof`] forever once the input is used up.
    pub fn next_token(&mut self) -> Result<Token, ZilError> {
        loop {
            self.skip_whitespace();
            let (line, column) = (self.line, self.column);
            let Some(ch) = self.peek(0) else {
                return Ok(Token::new(TokenType::Eof, "", line, column));
            };

            // `\` before a newline, `^` or the end of input is a section
            // separator: skip the line. Anything else is an escape inside an
            // atom, handled below.
            if ch == '\\' && matches!(self.peek(1), None | Some('\n' | '\r' | '^')) {
                while self.peek(0).is_some_and(|c| c != '\n') {
                    self.advance();
                }
                self.advance(); // the newline, if any
                continue;
            }

            if ch == ';' {
                match self.peek(1) {
                    // `;"..."` comments out a string.
                    Some('"') => {
                        self.advance();
                        self.advance();
                        self.skip_string_contents();
                        continue;
                    }
                    // `;<form>` / `;(list)` (and `;` at end of input): the
                    // parser skips the expression that follows.
                    None | Some('<' | '(') => {
                        self.advance();
                        return Ok(Token::new(TokenType::Comment, ";", line, column));
                    }
                    // `;ATOM` comments out one atom.
                    Some(c) if !matches!(c, ' ' | '\t' | '\n' | '\r') => {
                        self.advance();
                        while self.peek(0).is_some_and(|c| !is_delimiter(c)) {
                            self.advance();
                        }
                        continue;
                    }
                    // `; ` is a line comment.
                    Some(_) => {
                        while self.peek(0).is_some_and(|c| c != '\n') {
                            self.advance();
                        }
                        continue;
                    }
                }
            }

            let single = match ch {
                '<' => Some(TokenType::FormOpen),
                '>' => Some(TokenType::FormClose),
                '(' => Some(TokenType::ListOpen),
                ')' => Some(TokenType::ListClose),
                _ => None,
            };
            if let Some(kind) = single {
                self.advance();
                let mut text = String::new();
                text.push(ch);
                return Ok(Token::new(kind, &text, line, column));
            }

            if ch == '"' {
                return self.read_string(line, column);
            }

            let start = self.pos;
            if let Some(token) = self.read_atom_or_number(line, column) {
                return Ok(token);
            }
            if self.pos == start {
                // Cannot happen (see `read_atom_or_number`), but never spin.
                self.advance();
            }
        }
    }

    /// Skip up to and including the closing quote, honouring `\` escapes.
    fn skip_string_contents(&mut self) {
        while let Some(c) = self.advance() {
            if c == '"' {
                return;
            }
            if c == '\\' && self.pos < self.chars.len() {
                self.advance();
            }
        }
    }

    fn read_string(&mut self, line: u32, column: u32) -> Result<Token, ZilError> {
        self.advance(); // opening quote
        let mut out = String::new();
        while let Some(c) = self.peek(0) {
            match c {
                '"' => {
                    self.advance();
                    return Ok(Token::new(TokenType::String, &out, line, column));
                }
                '\\' => {
                    self.advance();
                    if let Some(escaped) = self.advance() {
                        match escaped {
                            'n' => out.push('\n'),
                            't' => out.push('\t'),
                            '\\' => out.push('\\'),
                            '"' => out.push('"'),
                            // Line continuation: drop the newline.
                            '\n' => {}
                            other => {
                                out.push('\\');
                                out.push(other);
                            }
                        }
                    }
                }
                _ => {
                    out.push(c);
                    self.advance();
                }
            }
        }
        Err(ZilError::Syntax(format!(
            "Unterminated string starting at {}:{line}:{column}",
            self.filename
        )))
    }

    /// An atom or number; `None` for an empty atom (unreachable: every
    /// character that could start one is handled by the caller).
    fn read_atom_or_number(&mut self, line: u32, column: u32) -> Option<Token> {
        let mut value = String::new();
        while let Some(c) = self.peek(0) {
            if is_delimiter(c) {
                // `\.` and friends: an escaped character inside an atom.
                if c == '\\'
                    && let Some(next) = self.peek(1)
                    && !matches!(next, '\n' | '\r' | '^')
                {
                    self.advance();
                    value.extend(self.advance());
                    continue;
                }
                break;
            }
            value.push(c);
            self.advance();
        }
        if value.is_empty() {
            return None;
        }
        let kind = if python_int(&value).is_some() {
            TokenType::Number
        } else {
            TokenType::Atom
        };
        Some(Token::new(kind, &value, line, column))
    }
}

/// Tokenize `source` (excluding the final EOF token).
pub fn tokenize(source: &str, filename: &str) -> Result<Vec<Token>, ZilError> {
    let mut tokenizer = Tokenizer::new(source, filename);
    let mut tokens = Vec::new();
    loop {
        let token = tokenizer.next_token()?;
        if token.kind == TokenType::Eof {
            return Ok(tokens);
        }
        tokens.push(token);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(source: &str) -> Vec<Token> {
        tokenize(source, "<string>").unwrap()
    }

    fn values(tokens: &[Token]) -> Vec<&str> {
        tokens.iter().map(|t| t.value.as_str()).collect()
    }

    // --- TestBasicTokens ---

    #[test]
    fn empty_input() {
        assert!(toks("").is_empty());
    }

    #[test]
    fn whitespace_only() {
        assert!(toks("   \n\t  ").is_empty());
    }

    #[test]
    fn single_atom() {
        let t = toks("ROOM");
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].kind, TokenType::Atom);
        assert_eq!(t[0].value, "ROOM");
    }

    #[test]
    fn atom_with_prefix() {
        let t = toks(",HERE .X %FOO !BAR");
        assert_eq!(values(&t), [",HERE", ".X", "%FOO", "!BAR"]);
    }

    #[test]
    fn number() {
        let t = toks("42");
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].kind, TokenType::Number);
        assert_eq!(t[0].value, "42");
    }

    #[test]
    fn negative_number() {
        let t = toks("-1");
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].kind, TokenType::Number);
        assert_eq!(t[0].value, "-1");
    }

    #[test]
    fn string() {
        let t = toks("\"Hello, world!\"");
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].kind, TokenType::String);
        assert_eq!(t[0].value, "Hello, world!");
    }

    #[test]
    fn string_with_escapes() {
        assert_eq!(toks(r#""line1\nline2""#)[0].value, "line1\nline2");
    }

    #[test]
    fn string_with_quote_escape() {
        assert_eq!(toks(r#""He said \"hello\"""#)[0].value, "He said \"hello\"");
    }

    #[test]
    fn string_unknown_escape_and_continuation() {
        assert_eq!(toks(r#""a\qb""#)[0].value, "a\\qb");
        assert_eq!(toks("\"a\\\nb\"")[0].value, "ab");
    }

    // --- TestDelimiters ---

    #[test]
    fn form_delimiters() {
        let t = toks("<>");
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].kind, TokenType::FormOpen);
        assert_eq!(t[1].kind, TokenType::FormClose);
    }

    #[test]
    fn list_delimiters() {
        let t = toks("()");
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].kind, TokenType::ListOpen);
        assert_eq!(t[1].kind, TokenType::ListClose);
    }

    #[test]
    fn nested_delimiters() {
        let kinds: Vec<_> = toks("<()>").iter().map(|t| t.kind).collect();
        assert_eq!(
            kinds,
            [
                TokenType::FormOpen,
                TokenType::ListOpen,
                TokenType::ListClose,
                TokenType::FormClose
            ]
        );
    }

    // --- TestComments ---

    #[test]
    fn line_comment() {
        assert_eq!(
            values(&toks("ATOM ; this is a comment\nNEXT")),
            ["ATOM", "NEXT"]
        );
    }

    #[test]
    fn comment_string() {
        assert_eq!(
            values(&toks("BEFORE ;\"ignored comment\" AFTER")),
            ["BEFORE", "AFTER"]
        );
    }

    #[test]
    fn comment_form() {
        // The tokenizer returns a COMMENT token followed by the form's
        // tokens; the parser skips the expression after COMMENT.
        let t = toks("BEFORE ;<IGNORED STUFF> AFTER");
        assert_eq!(t[0].value, "BEFORE");
        assert_eq!(t[1].kind, TokenType::Comment);
        assert_eq!(t[2].kind, TokenType::FormOpen);
        assert_eq!(t.last().unwrap().value, "AFTER");
    }

    #[test]
    fn comment_atom() {
        assert_eq!(values(&toks("BEFORE ;IGNORED AFTER")), ["BEFORE", "AFTER"]);
    }

    #[test]
    fn comment_at_end_of_input_is_a_comment_token() {
        let t = toks("A ;");
        assert_eq!(t.len(), 2);
        assert_eq!(t[1].kind, TokenType::Comment);
    }

    // --- TestComplexExamples ---

    #[test]
    fn simple_form() {
        let t = toks("<TELL \"Hello\">");
        assert_eq!(t.len(), 4);
        assert_eq!(t[0].kind, TokenType::FormOpen);
        assert_eq!(t[1].value, "TELL");
        assert_eq!(t[2].value, "Hello");
        assert_eq!(t[3].kind, TokenType::FormClose);
    }

    #[test]
    fn room_definition() {
        let t = toks(
            "<ROOM KITCHEN\n            (IN ROOMS)\n            (DESC \"A kitchen\")\n            (FLAGS LIGHTBIT)>",
        );
        assert_eq!(t[0].kind, TokenType::FormOpen);
        assert_eq!(t[1].value, "ROOM");
        assert_eq!(t[2].value, "KITCHEN");
    }

    #[test]
    fn position_tracking() {
        let t = toks("LINE1\nLINE2");
        assert_eq!((t[0].line, t[0].column), (1, 1));
        assert_eq!((t[1].line, t[1].column), (2, 1));
    }

    #[test]
    fn columns_count_characters() {
        let t = toks("\"é\" X");
        assert_eq!(t[1].column, 5);
    }

    // --- TestEdgeCases ---

    #[test]
    fn unterminated_string_errors() {
        let e = tokenize("\"unclosed", "<string>").unwrap_err();
        assert_eq!(
            e,
            ZilError::Syntax("Unterminated string starting at <string>:1:1".into())
        );
    }

    #[test]
    fn section_separator() {
        // A backslash before a control character starts a section break.
        let t = toks("BEFORE\n\\SECTION\nAFTER");
        let atoms: Vec<_> = t
            .iter()
            .filter(|t| t.kind == TokenType::Atom)
            .map(|t| t.value.as_str())
            .collect();
        assert!(atoms.contains(&"BEFORE"));
        assert!(atoms.contains(&"AFTER"));
    }

    #[test]
    fn section_separator_skips_the_line() {
        assert_eq!(values(&toks("A\n\\^L junk\nB")), ["A", "B"]);
        assert_eq!(values(&toks("A\n\\\nB")), ["A", "B"]);
        assert_eq!(values(&toks("A \\")), ["A"]);
    }

    #[test]
    fn escaped_delimiter_in_atom() {
        // `\.` inside an atom keeps the period.
        let t = toks(r"P\.NORTH");
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].value, "P.NORTH");
    }

    #[test]
    fn form_feed_is_an_atom_character() {
        // Python's tokenizer only treats " \t\n\r" as whitespace.
        let t = toks("\u{c}\n<A>");
        assert_eq!(t[0].kind, TokenType::Atom);
        assert_eq!(t[0].value, "\u{c}");
    }
}
