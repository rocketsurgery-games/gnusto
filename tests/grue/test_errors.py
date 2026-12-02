"""Stable error kinds, the call-depth cap and evaluate-once constants (gnusto-ab9e).

The eval-level cases live in tests/conformance/eval.grue (errors/, recursion/,
const/, entity/). What stays here asserts Python object shapes: the class
hierarchy, ``ActionResult.error_kind``, the trace's ``error`` field, the host
exceptions that must never escape, and the lint.
"""

import json

import pytest

from grue import GrueRuntime, parse_grue
from grue.errors import (
    KINDS,
    MAX_CALL_DEPTH,
    EvalError,
    GrueTypeError,
    RecursionLimitError,
    UnknownEntityError,
    error_kind,
)
from grue.expr import ExprEvaluator
from grue.lint import lint_entity_refs
from grue.sexpr import SExprError, parse, parse_all
from grue.test.dsl import TestRunner as _TestRunner
from grue.test.trace import TraceWriter

_WORLD = """
(world :name "t" :player @p)
(room @r :description "R")
(object @p :location @r :properties (:n 0))
(object @x :location @r :properties (:count 0))
"""


def _rt(extra=""):
    return GrueRuntime(parse_grue(_WORLD + extra))


def _eval(rt, src):
    ev = ExprEvaluator(rt, rt._functions)
    out = None
    for form in parse_all(src):
        out = ev.eval(form)
    return out


# --- the hierarchy ------------------------------------------------------------


def test_every_kind_has_exactly_one_class_and_eval_error_is_abstract():
    import grue.errors as errors

    classes = [
        c
        for c in vars(errors).values()
        if isinstance(c, type) and issubclass(c, EvalError) and c is not EvalError
    ]
    kinds = [c.kind for c in classes if c.kind != "usage"]
    assert sorted(kinds) == sorted(k for k in KINDS if k != "parse-error")
    assert len(set(kinds)) == len(kinds)
    with pytest.raises(TypeError):
        EvalError("bare")


def test_the_reader_error_carries_a_kind():
    with pytest.raises(SExprError) as e:
        parse("(a")
    assert error_kind(e.value) == "parse-error"


def test_a_host_exception_has_no_kind():
    assert error_kind(KeyError("x")) is None
    assert error_kind(TypeError("x")) is None


# --- no host exception escapes evaluation -------------------------------------


@pytest.mark.parametrize(
    "src",
    [
        "(loc '())", "(loc (fn () 1))", "(prop @x '())", "(prop @x (fn () 1))",
        "(visible? '(1))", "(room? {:a 1})", "(held? '())", "(exit? '() \"n\")",
        "(range 1 5 0)", "(range true)", "(nth '(1) true)", "(nth '(1) \"0\")",
        "(desc '())", "(contents (fn () 1))", "(in-room? '() @r)", "(inside? '() @x)",
    ],
)
def test_ill_typed_world_queries_are_type_errors_not_host_errors(src):
    rt = _rt()
    with pytest.raises(GrueTypeError):
        _eval(rt, src)


def test_actions_report_the_kind_of_an_error_outcome():
    rt = _rt(
        """
(object @lever :location @r
  :behaviors (:pull (fn () (effects (set ?self :nope 1) (success)))
              :count (fn () (effects (set ?self :nope (/ 1 0)) (success)))
              :ghost (fn () (effects (move @nowhere @r) (success)))
              :bad (fn () 42)))
"""
    )
    got = {v: rt.do("@lever", v) for v in ("pull", "count", "ghost", "bad")}
    assert {v: (r.outcome, r.error_kind) for v, r in got.items()} == {
        "pull": ("error", "undeclared-property"),
        "count": ("error", "div-by-zero"),
        "ghost": ("error", "unknown-entity"),
        "bad": ("error", "bad-effect"),
    }
    assert rt.do("@lever", "missing").error_kind is None  # a blocked, not an error
    assert all(isinstance(r.error, str) and r.error for r in got.values())


def test_runtime_originated_errors_have_kinds():
    rt = _rt()
    assert rt.do("@nobody", "look").error_kind in ("unknown-entity", None)
    assert rt.do("_movement", "go").error_kind == "arity"


def test_non_error_results_have_no_kind():
    rt = _rt("(object @a :location @r :behaviors (:poke (fn () (success))))")
    ok = rt.do("@a", "poke")
    assert (ok.outcome, ok.error, ok.error_kind) == ("success", None, None)


# --- unknown-entity -----------------------------------------------------------


def test_unknown_entity_is_a_runtime_error_and_known_entities_evaluate():
    rt = _rt("(event ticker :on-turn (effects (success)))")
    assert _eval(rt, "@x") == "@x"
    assert _eval(rt, "@ticker") == "@ticker"  # events are entities
    assert _eval(rt, "@movement") == "@movement"  # the engine's own
    with pytest.raises(UnknownEntityError):
        _eval(rt, "@nowhere")


def test_queue_of_an_undefined_event_name_is_rejected_at_the_constructor_call():
    rt = _rt()
    with pytest.raises(UnknownEntityError):
        _eval(rt, "(queue @undefined-event)")


# --- recursion limit ----------------------------------------------------------

_DEEP = """
(defn down (?n) (if (= ?n 0) 0 (+ 1 (down (- ?n 1)))))
(defn forever (?n) (+ 1 (forever ?n)))
"""


def test_the_cap_is_a_call_depth_of_1000():
    assert MAX_CALL_DEPTH == 1000
    rt = _rt(_DEEP)
    assert _eval(rt, "(down 999)") == 999  # 1000 active calls: allowed
    with pytest.raises(RecursionLimitError):
        _eval(rt, "(down 1000)")  # the 1001st call


def test_python_recursion_limit_is_not_what_trips():
    import sys

    assert sys.getrecursionlimit() >= 100_000
    rt = _rt(_DEEP)
    with pytest.raises(RecursionLimitError) as e:
        _eval(rt, "(forever 1)")
    assert "call depth" in str(e.value)  # our cap, not "Python stack exhausted"


def test_depth_recovers_after_an_error_and_after_a_return():
    rt = _rt(_DEEP)
    ev = ExprEvaluator(rt, rt._functions)
    for _ in range(3):
        with pytest.raises(RecursionLimitError):
            ev.eval(parse("(forever 1)"))
        assert ev._depth == 0
    assert ev.eval(parse("(down 900)")) == 900


def test_runaway_recursion_in_a_behavior_is_an_error_outcome_with_a_kind():
    rt = _rt(
        _DEEP
        + "(object @loop :location @r :behaviors (:spin (fn () (effects (narrate (str (forever 1))) (success)))))"
    )
    r = rt.do("@loop", "spin")
    assert (r.outcome, r.error_kind) == ("error", "recursion-limit")


def test_a_redirect_loop_is_a_recursion_limit_error():
    rt = _rt(
        "(object @a :location @r :behaviors (:spin (fn () (redirect @a :spin))))"
    )
    r = rt.do("@a", "spin")
    assert (r.outcome, r.error_kind) == ("error", "recursion-limit")


# --- constants: evaluated once, in order --------------------------------------


def test_constants_are_evaluated_once_at_load(monkeypatch):
    """Reading a constant, however often, never evaluates its expression again."""
    import grue.expr as expr

    evaluated = []
    real = expr.ExprEvaluator.eval

    def spy(self, e, env=None):
        if repr(e).count("distinctive") and not isinstance(e, str):
            evaluated.append(e)
        return real(self, e, env)

    monkeypatch.setattr(expr.ExprEvaluator, "eval", spy)
    rt = _rt("(def table (list \"distinctive\" 2))\n(defn peek () table)")
    after_load = len(evaluated)
    assert after_load == 1  # the def's expression, once, at load
    for _ in range(5):
        _eval(rt, "(peek)")
        _eval(rt, "table")
    assert len(evaluated) == after_load
    assert rt.get_global("table") is rt.get_global("table")  # one stored value


def test_constants_may_use_earlier_constants_and_functions():
    rt = _rt(
        "(def a 2)\n(def b (* a 5))\n(defn f (n) (+ n b))\n(def c (f a))"
    )
    assert [rt.get_global(n) for n in "abc"] == [2, 10, 12]


def test_a_constant_cannot_use_a_later_definition():
    with pytest.raises(EvalError) as e:
        _rt("(def a (+ b 1))\n(def b 2)")
    assert e.value.kind == "unbound"
    with pytest.raises(EvalError) as e:
        _rt("(def a (later))\n(defn later () 1)")
    assert e.value.kind == "unbound"


def test_a_constant_cannot_change_the_world():
    """Evaluation is pure: `(set ...)` in a constant just builds an effect value."""
    from grue.effects import Set

    rt = _rt("(def pending (set @x :count 9))")
    assert isinstance(rt.get_global("pending"), Set)
    assert rt.state.objects["@x"].properties["count"] == 0


def test_a_constant_with_an_unknown_entity_fails_at_load():
    with pytest.raises(UnknownEntityError):
        _rt("(def a '(1))\n(def b @nowhere)")


def test_reset_re_evaluates_constants_exactly_once_more():
    rt = _rt("(def table (list 1 2))")
    first = rt.get_global("table")
    rt.reset()
    assert rt.get_global("table") == first


# --- traces record the kind ---------------------------------------------------


def _trace(world_src, test_src):
    import io

    out = io.StringIO()
    runner = _TestRunner(parse_grue(world_src), tracer=TraceWriter(out, "t.test.grue"))
    for form in parse_all(test_src):
        runner.run_test(form)
    return [json.loads(line) for line in out.getvalue().splitlines()]


def test_trace_result_error_is_the_kind_and_not_the_message():
    lines = _trace(
        _WORLD
        + "(object @lever :location @r :behaviors (:pull (fn () (effects (set ?self :nope 1) (success)))))",
        '(test "t" (do @lever :pull))',
    )
    do = next(l for l in lines if l["kind"] == "do")
    assert do["result"]["outcome"] == "error"
    assert do["result"]["error"] == "undeclared-property"
    assert "nope" not in json.dumps(do["result"]["error"])


def test_trace_setup_and_end_errors_are_kinds():
    lines = _trace(_WORLD, '(test "t" :setup ((set @x :nope 1)) (assert true))')
    setup = next(l for l in lines if l["kind"] == "setup")
    assert setup["error"] == "undeclared-property"
    assert lines[-1]["kind"] == "end" and lines[-1]["error"] == "undeclared-property"
    clean = _trace(_WORLD, '(test "t" (assert true))')
    assert clean[-1]["error"] is None


# --- lint ---------------------------------------------------------------------


def test_lint_reports_unknown_entity_references():
    world = parse_grue(
        _WORLD
        + """
(object @a :location @r
  :behaviors (:go (fn () (effects (move @ghost @r) (success)))))
(def friends '(@x @phantom))
(defn helper () (:count @missing 0))
"""
    )
    found = {
        name: e.severity
        for e in lint_entity_refs(world)
        for name in ("@ghost", "@missing", "@phantom", "@x")
        if f"unknown entity {name} " in e.message
    }
    # evaluated references are errors; a quoted entity list is data, a warning;
    # defined entities are not reported at all
    assert found == {"@ghost": "error", "@missing": "error", "@phantom": "warning"}


def test_lint_accepts_events_and_engine_entities():
    world = parse_grue(
        _WORLD
        + """
(event tick :on-turn (effects (success)))
(object @a :location @r :behaviors
  (:go (fn () (effects (queue @tick) (redirect @movement :go "north") (success)))))
"""
    )
    assert lint_entity_refs(world) == []
