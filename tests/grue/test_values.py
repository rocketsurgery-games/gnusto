"""Value types (docs/grue-semantics.md section 1): entities, symbols, strings,
and how action arguments get the type their parameter declares."""

from grue import GrueRuntime, parse_grue
from grue.expr import GrueOverflowError, GrueTypeError, ExprEvaluator
from grue.sexpr import Entity, Symbol, entity, parse
from grue.values import type_name, values_equal

import pytest

WORLD = """
(world :player @player)
(room @lab :description "Lab")
(object @player :location @lab)
(object @dial :location @lab
  :properties (:setting nil :seen nil :typed nil)
  :behaviors (
    :turn (fn (?level :symbol)
      (if (= ?level 'high)
          '((set @dial :setting "high") (success))
          '((set @dial :setting "other") (success))))
    :type (fn (?text :string)
      '((set @dial :typed ?text) (success)))
    :look-at (fn (?thing)
      '((set @dial :seen ?thing) (success)))))
(object @pc :location @lab)
"""


def runtime():
    return GrueRuntime(parse_grue(WORLD))


def test_entity_is_not_a_string_or_symbol():
    assert type_name(entity("@a")) == "entity"
    assert not values_equal(entity("@a"), "@a")
    assert not values_equal(entity("@a"), Symbol("@a"))
    assert values_equal(entity("@a"), entity("@a"))
    # Python equality on the str subclass is still the name's (internal tables).
    assert entity("@a") == "@a"
    assert {"@a": 1}[entity("@a")] == 1


def test_bool_and_int_are_distinct():
    assert type_name(True) == "boolean" and type_name(1) == "integer"
    assert not values_equal(True, 1)
    assert not values_equal(0, False)
    assert not values_equal(None, False)
    assert values_equal([1, [2]], [1, [2]])
    assert not values_equal([1], [True])


def test_world_names_are_entities():
    rt = runtime()
    assert isinstance(rt.get_player_location(), Entity)
    assert isinstance(rt.get_player_name(), Entity)
    assert all(isinstance(n, Entity) for n in rt.get_inventory() + rt.get_visible_objects())
    assert isinstance(rt.world.player, Entity)
    assert all(isinstance(o.location, Entity) for o in rt.state.objects.values() if o.location)


@pytest.mark.parametrize("arg", ["high", Symbol("high")])
def test_symbol_param_receives_a_symbol(arg):
    rt = runtime()
    assert rt.do("@dial", "turn", arg).outcome == "success"
    assert rt.state.objects["@dial"].properties["setting"] == "high"


def test_symbol_param_does_not_match_a_string_comparison():
    rt = runtime()
    rt.do("@dial", "turn", "low")
    assert rt.state.objects["@dial"].properties["setting"] == "other"


def test_string_param_receives_a_string_from_a_bare_word():
    rt = runtime()
    assert rt.do("@dial", "type", Symbol("xyzzy")).outcome == "success"
    assert rt.state.objects["@dial"].properties["typed"] == "xyzzy"
    assert type(rt.state.objects["@dial"].properties["typed"]) is str


def test_untyped_param_names_arrive_as_entities():
    rt = runtime()
    assert rt.do("@dial", "look-at", "@pc").outcome == "success"
    seen = rt.state.objects["@dial"].properties["seen"]
    assert isinstance(seen, Entity) and values_equal(seen, entity("@pc"))


class _Bare:
    def get_global(self, name):
        raise KeyError(name)


def ev(src):
    return ExprEvaluator(_Bare()).eval(parse(src))


def test_overflow_and_type_errors_have_their_own_classes():
    with pytest.raises(GrueOverflowError):
        ev("(+ 9223372036854775807 1)")
    with pytest.raises(GrueTypeError):
        ev("(< 1 \"a\")")
    with pytest.raises(GrueTypeError):
        ev("(+ true 1)")


def test_threading_and_condp_keep_symbol_values():
    assert ev("(-> 'a (= 'a))") is True
    assert ev("(condp = 'b a 1 b 2 3)") == 2
    assert ev("(condp = nil nil 1 2)") == 1
