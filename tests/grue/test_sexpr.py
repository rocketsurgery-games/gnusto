"""Tests for S-expression parser."""

import pytest

from grue.sexpr import (
    Keyword,
    SExprError,
    SList,
    Symbol,
    Tokenizer,
    TokenType,
    parse,
    parse_all,
    to_string,
)


class TestKeyword:
    """Keywords are self-denoting names, distinct from strings."""

    def test_value_equal_by_name(self):
        assert Keyword("open") == Keyword("open")
        assert Keyword("open") != Keyword("closed")

    def test_not_equal_to_same_named_string(self):
        assert Keyword("open") != "open"
        assert "open" != Keyword("open")

    def test_hashable_as_map_key_and_set_member(self):
        # Must be usable as a dict key / set member (e.g. variant tags).
        d = {Keyword("open"): 1}
        assert d[Keyword("open")] == 1
        assert {Keyword("open"), Keyword("open")} == {Keyword("open")}
        # And distinct from the same-named string key.
        assert Keyword("open") not in {"open": 1}


class TestTokenizer:
    """Test the tokenizer."""

    def test_simple_tokens(self):
        tokens = Tokenizer("( ) foo").tokenize()
        assert tokens[0].type == TokenType.LPAREN
        assert tokens[1].type == TokenType.RPAREN
        assert tokens[2].type == TokenType.SYMBOL
        assert tokens[2].value == "foo"

    def test_numbers(self):
        tokens = Tokenizer("42 -17 0").tokenize()
        assert tokens[0].type == TokenType.NUMBER
        assert tokens[0].value == 42
        assert tokens[1].type == TokenType.NUMBER
        assert tokens[1].value == -17
        assert tokens[2].type == TokenType.NUMBER
        assert tokens[2].value == 0

    def test_strings(self):
        tokens = Tokenizer('"hello" "world"').tokenize()
        assert tokens[0].type == TokenType.STRING
        assert tokens[0].value == "hello"
        assert tokens[1].type == TokenType.STRING
        assert tokens[1].value == "world"

    def test_string_escapes(self):
        tokens = Tokenizer(r'"hello\nworld" "quote\"here"').tokenize()
        assert tokens[0].value == "hello\nworld"
        assert tokens[1].value == 'quote"here'

    def test_keywords(self):
        tokens = Tokenizer(":locked :description").tokenize()
        assert tokens[0].type == TokenType.KEYWORD
        assert tokens[0].value == "locked"
        assert tokens[1].type == TokenType.KEYWORD
        assert tokens[1].value == "description"

    def test_booleans(self):
        tokens = Tokenizer("true false TRUE FALSE").tokenize()
        assert tokens[0].type == TokenType.BOOL_TRUE
        assert tokens[0].value is True
        assert tokens[1].type == TokenType.BOOL_FALSE
        assert tokens[1].value is False
        assert tokens[2].type == TokenType.BOOL_TRUE
        assert tokens[3].type == TokenType.BOOL_FALSE

    def test_symbols_with_special_chars(self):
        tokens = Tokenizer("has-flag? set! >= <=").tokenize()
        assert tokens[0].type == TokenType.SYMBOL
        assert tokens[0].value == "has-flag?"
        assert tokens[1].type == TokenType.SYMBOL
        assert tokens[1].value == "set!"

    def test_comments(self):
        tokens = Tokenizer("foo ; this is a comment\nbar").tokenize()
        assert tokens[0].type == TokenType.SYMBOL
        assert tokens[0].value == "foo"
        assert tokens[1].type == TokenType.SYMBOL
        assert tokens[1].value == "bar"

    def test_line_tracking(self):
        tokens = Tokenizer("foo\nbar\n  baz").tokenize()
        assert tokens[0].line == 1
        assert tokens[1].line == 2
        assert tokens[2].line == 3


class TestErrors:
    """Test error handling."""


    def test_error_includes_position(self):
        with pytest.raises(SExprError) as excinfo:
            parse("(foo\nbar\n(baz")
        # Should include line info
        assert "line" in str(excinfo.value)


class TestQuasiquoteParsing:
    """Test quasiquote/unquote/unquote-splicing parsing."""

    def test_tokenize_quasiquote(self):
        tokens = Tokenizer("`foo").tokenize()
        assert tokens[0].type == TokenType.QUASIQUOTE
        assert tokens[1].type == TokenType.SYMBOL

    def test_tokenize_unquote(self):
        tokens = Tokenizer(",foo").tokenize()
        assert tokens[0].type == TokenType.UNQUOTE
        assert tokens[1].type == TokenType.SYMBOL

    def test_tokenize_unquote_splicing(self):
        tokens = Tokenizer(",@foo").tokenize()
        assert tokens[0].type == TokenType.UNQUOTE_SPLICING
        assert tokens[1].type == TokenType.SYMBOL


