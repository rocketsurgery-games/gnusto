"""One mutation path (gnusto-2fe7).

Evaluation is pure everywhere. Test ``:setup``, inline test setup and the REPL
evaluate ordinary constructor calls and hand the resulting effects to the same
``EffectInterpreter`` that applies behavior results.
"""

import pytest

from grue import GrueRuntime, parse_grue
from grue.errors import BadEffectError, GrueTypeError
from grue.expr import Environment, EffectInterpreter, ExprEvaluator
from grue.repl import EffectDone, ReplEvaluator
from grue.sexpr import parse
from grue.test.dsl import TestRunner as _TestRunner

_SRC = """
(world :name "t" :player @p)
(room @r :description "R")
(room @s :description "S"
  :behaviors (:on-enter (fn (?from) (effects (set @x :count 100) (success)))))
(object @p :location @r)
(object @x :location @r :properties (:count 0 :label nil))
(event tick :location @r :on-turn (effects (success)))
"""


def _runtime():
    return GrueRuntime(parse_grue(_SRC))


def test_evaluation_never_mutates():
    """A constructor call builds a value; the world is untouched."""
    rt = _runtime()
    ExprEvaluator(rt, rt._functions).eval(parse("(set @x :count 5)"))
    ExprEvaluator(rt, rt._functions).eval(parse("(move @x @s)"))
    assert rt.state.objects["@x"].properties["count"] == 0
    assert rt.state.objects["@x"].location == "@r"


def test_no_second_engine_is_importable():
    import grue
    import grue.expr

    assert not hasattr(grue.expr, "EffectExecutor")
    assert not hasattr(grue, "execute_effect")
    with pytest.raises(TypeError):
        ExprEvaluator(_runtime(), allow_mutations=True)  # type: ignore[call-arg]


def test_setup_uses_the_effect_interpreter(monkeypatch):
    applied = []
    real = EffectInterpreter._apply_mutation

    def spy(self, m):
        applied.append(m.name)
        return real(self, m)

    monkeypatch.setattr(EffectInterpreter, "_apply_mutation", spy)
    rt = _runtime()
    rt.apply_setup(ExprEvaluator(rt, rt._functions).eval(parse("(set @x :count 5)")))
    assert applied == ["set"]
    assert rt.state.objects["@x"].properties["count"] == 5


def test_setup_form_arguments_are_evaluated():
    rt = _runtime()
    ev = ExprEvaluator(rt, rt._functions)
    applied = rt.apply_setup(ev.eval(parse("(list (set @x :count (+ 40 2)) (queue @tick 3))")))
    assert rt.state.objects["@x"].properties["count"] == 42
    assert rt.state.queues["tick"] == 3
    assert len(applied) == 2


def test_setup_rejects_outcomes_and_output():
    rt = _runtime()
    ev = ExprEvaluator(rt, rt._functions)
    for src in ("(success)", '(narrate "hi")'):
        with pytest.raises(BadEffectError):
            rt.apply_setup(ev.eval(parse(src)))


def test_setup_move_player_runs_on_enter():
    rt = _runtime()
    rt.apply_setup(ExprEvaluator(rt, rt._functions).eval(parse("(move @p @s)")))
    assert rt.state.objects["@x"].properties["count"] == 100


def test_dsl_setup_and_inline_setup_share_the_engine():
    runner = _TestRunner(parse_grue(_SRC))
    result = runner.run_test(
        parse(
            "(test \"t\" :setup ((set @x :count (+ 1 1)) (queue @tick 2))"
            " (assert (= (:count @x) 2)) (assert (queued? @tick))"
            " (inc @x :count 3) (dec @x :count)"
            " (set-in @x '(:count) 9) (dequeue @tick)"
            " (assert (= (:count @x) 9)) (assert (not (queued? @tick))))"
        )
    )
    assert result.passed, (result.failures, result.error)


def test_dsl_setup_error_fails_the_test():
    runner = _TestRunner(parse_grue(_SRC))
    result = runner.run_test(parse('(test "t" (set @x :nope 1) (assert true))'))
    assert not result.passed


def test_repl_effect_commands_use_the_engine():
    rt = _runtime()
    repl = ReplEvaluator(rt)
    assert isinstance(repl.eval(parse("(set @x :count (+ 1 2))")), EffectDone)
    assert rt.state.objects["@x"].properties["count"] == 3
    repl.eval(parse("(inc @x :count 4)"))
    assert rt.state.objects["@x"].properties["count"] == 7
    repl.eval(parse("(queue @tick)"))
    assert "tick" in rt.state.queues
    repl.eval(parse("(move @p @s)"))
    assert rt.state.objects["@x"].properties["count"] == 100  # :on-enter ran


@pytest.mark.parametrize("op", ["inc", "dec"])
def test_inc_dec_require_an_integer(op):
    rt = _runtime()
    ev = ExprEvaluator(rt, rt._functions)
    for prop in (":label", ":count"):
        built = ev.eval(parse(f"({op} @x {prop})"))
        if prop == ":label":  # nil is not 0
            with pytest.raises(GrueTypeError):
                rt.apply_setup(built)
        else:
            rt.apply_setup(built)
    rt.state.objects["@x"].properties["count"] = "a"
    with pytest.raises(GrueTypeError):
        rt.apply_setup(ev.eval(parse(f"({op} @x :count)")))
    # false is not an integer either
    rt.state.objects["@x"].properties["count"] = False
    with pytest.raises(GrueTypeError):
        rt.apply_setup(ev.eval(parse(f"({op} @x :count)")))
    # a stored 0 is an integer
    rt.state.objects["@x"].properties["count"] = 0
    rt.apply_setup(ev.eval(parse(f"({op} @x :count)")))
    assert rt.state.objects["@x"].properties["count"] == (1 if op == "inc" else -1)
