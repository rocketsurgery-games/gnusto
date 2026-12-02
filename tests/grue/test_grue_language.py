"""
Tests for pure Grue language features.

These tests exercise the language constructs (fn, defn, if, let, cond)
independent of the game runtime, treating Grue as a general-purpose
functional language.

The eval-level cases ("evaluate this string, expect this value or error") live in
the language-neutral table tests/conformance/eval.grue (lang/ and arith/ cases).
What stays here asserts Python object shapes (GrueFn, the function registry,
world.functions).
"""

import pytest
from grue.sexpr import parse
from grue.expr import ExprEvaluator, EffectExecutor, GrueFn, EvalError
from grue.parser import parse_grue
from grue.runtime import GrueRuntime


# === Minimal state for pure language tests ===

class MinimalState:
    """Minimal state that provides just enough for expression evaluation."""

    def __init__(self):
        self._objects: dict = {}

    def get_global(self, name: str):
        raise KeyError(f"Unknown symbol: {name}")


# === Tests for (fn ...) anonymous functions ===

class TestAnonymousFunctions:
    """Test (fn (params) body) anonymous function creation and application."""

    def test_fn_creates_grue_fn(self):
        """(fn () body) should create a GrueFn value."""
        state = MinimalState()
        evaluator = ExprEvaluator(state)
        result = evaluator.eval(parse("(fn () 42)"))
        assert isinstance(result, GrueFn)
        assert result.params == []

    def test_fn_with_params(self):
        """(fn (x y) body) should capture parameter names."""
        state = MinimalState()
        evaluator = ExprEvaluator(state)
        result = evaluator.eval(parse("(fn (x y) (= x y))"))
        assert isinstance(result, GrueFn)
        assert result.params == ["x", "y"]

    def test_fn_with_question_mark_params(self):
        """The ? is part of the name: parameters are kept as written."""
        state = MinimalState()
        evaluator = ExprEvaluator(state)
        result = evaluator.eval(parse("(fn (?x ?y) (= ?x ?y))"))
        assert result.params == ["?x", "?y"]


# === Tests for (defn ...) named function definitions ===

class TestDefn:
    """Test (defn name (params) body) named function definitions."""

    def test_defn_registers_function(self):
        """(defn foo () ...) should register a callable function."""
        state = MinimalState()
        functions = {}
        evaluator = ExprEvaluator(state, functions)
        evaluator.eval(parse("(defn always-true () true)"))
        assert "always-true" in functions
        assert isinstance(functions["always-true"], GrueFn)


    def test_defn_via_effect_executor(self):
        """defn should also work via EffectExecutor."""
        state = MinimalState()
        functions = {}
        executor = EffectExecutor(state, functions)
        executor.execute(parse("(defn check () true)"))
        assert "check" in functions

        evaluator = ExprEvaluator(state, functions)
        result = evaluator.eval(parse("(check)"))
        assert result is True





# === Tests for world-level function definitions ===

class TestWorldLevelDefn:
    """Test functions defined at the world level in .grue files."""

    def test_defn_in_world_file(self):
        """Functions defined at world level should be available at runtime."""
        world = parse_grue("""
            (world :name "test" :player @PLAYER)

            (defn always-42 () 42)

            (room @LOBBY :desc "A lobby")

            (object @PLAYER :location @LOBBY :properties (:person true))
        """)

        assert "always-42" in world.functions
        assert world.functions["always-42"].params == []

        runtime = GrueRuntime(world)
        evaluator = ExprEvaluator(runtime, runtime._functions)
        result = evaluator.eval(parse("(always-42)"))
        assert result == 42


    def test_multiple_defns_in_world(self):
        """Multiple functions can be defined at world level."""
        world = parse_grue("""
            (world :name "test" :player @PLAYER)

            (defn first-fn () 1)
            (defn second-fn () 2)
            (defn third-fn () 3)

            (room @LOBBY :desc "A lobby")
            (object @PLAYER :location @LOBBY :properties (:person true))
        """)

        assert len(world.functions) == 3
        runtime = GrueRuntime(world)
        evaluator = ExprEvaluator(runtime, runtime._functions)
        assert evaluator.eval(parse("(first-fn)")) == 1
        assert evaluator.eval(parse("(second-fn)")) == 2
        assert evaluator.eval(parse("(third-fn)")) == 3
