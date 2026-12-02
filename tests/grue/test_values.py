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
          (effects (set @dial :setting "high") (success))
          (effects (set @dial :setting "other") (success))))
    :type (fn (?text :string)
      (effects (set @dial :typed ?text) (success)))
    :look-at (fn (?thing)
      (effects (set @dial :seen ?thing) (success)))))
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

    def has_entity(self, name):
        return False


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


# --- maps (gnusto-024c) ---------------------------------------------------------

from grue.gmap import GrueMap  # noqa: E402
from grue.sexpr import Keyword, SExprError, SMap, parse_all, to_string  # noqa: E402
from grue.values import display, readable  # noqa: E402


def test_map_literal_reads_to_an_smap_and_prints_back():
    (form,) = parse_all('{:a 1 :b "two"}')
    assert isinstance(form, SMap)
    assert to_string(form) == '{:a 1 :b "two"}'
    assert to_string(parse('{}')) == "{}"


@pytest.mark.parametrize("src", ["{:a}", "{:a 1 :b}", "{:a 1", "(a })", "{:a 1 )"])
def test_malformed_map_is_a_read_error(src):
    with pytest.raises(SExprError):
        parse_all(src)


def test_map_keeps_insertion_order_and_position_on_reassoc():
    m = GrueMap([("z", 1), ("a", 2)]).assoc("z", 9)
    assert m.keys() == ["z", "a"] and m.values() == [9, 2]


def test_map_keys_are_type_strict():
    m = GrueMap([(1, "int"), (True, "bool"), ("a", "str"), (Symbol("a"), "sym")])
    assert len(m) == 4
    assert m.get(1) == "int" and m.get(True) == "bool"
    assert m.get("a") == "str" and m.get(Symbol("a")) == "sym"


def test_map_is_immutable_and_hashable():
    m = GrueMap([("a", 1)])
    m.assoc("b", 2)
    m.dissoc("a")
    assert len(m) == 1
    assert hash(m) == hash(GrueMap([("a", 1)]))
    import copy

    assert copy.deepcopy(m) is m


def test_map_equality_ignores_order_and_is_type_strict():
    assert values_equal(GrueMap([("a", 1), ("b", 2)]), GrueMap([("b", 2), ("a", 1)]))
    assert not values_equal(GrueMap([("a", 1)]), GrueMap([("a", True)]))
    assert not values_equal(GrueMap(), None)
    assert not values_equal(GrueMap(), [])
    assert type_name(GrueMap()) == "map"


def test_map_printing():
    m = GrueMap([(Keyword("a"), "x"), (Keyword("b"), None)])
    assert readable(m) == '{:a "x" :b nil}'
    assert display(m) == '{:a "x" :b nil}'  # elements are always readable


def test_a_dict_is_not_a_grue_map():
    assert type_name({"a": 1}) == "dict"


def test_map_property_survives_runtime_state_copy_and_save(tmp_path, monkeypatch):
    from grue.save import get_save_path, load_game, save_game

    monkeypatch.setenv("HOME", str(tmp_path))
    rt = GrueRuntime(
        parse_grue(
            """(world :name "maptest" :player @p)
            (room @r :description "r")
            (object @p :location @r :properties (:m {:a 1 :b {:c (1 2)}} :n {}))"""
        )
    )
    original = dict(rt.state.objects["@p"].properties)
    snapshot = rt.state.copy()
    assert snapshot.objects["@p"].properties["m"] == original["m"]
    save_game(rt, "maptest")
    rt.state.objects["@p"].properties.update({"m": None, "n": None})
    load_game(rt, "maptest")
    props = rt.state.objects["@p"].properties
    assert values_equal(props["m"], original["m"]) and values_equal(props["n"], original["n"])
    assert isinstance(props["n"], GrueMap)


def test_context_takes_a_map_with_keyword_keys():
    rt = GrueRuntime(
        parse_grue(
            """(world :player @p)
            (room @r :description "r")
            (object @p :location @r)
            (object @o :location @r :behaviors (
              :a (fn () (success :context {:note "hi" :n (+ 1 2)}))
              :b (fn () (success :context ((note "hi"))))
              :c (fn () (success :context {"note" 1}))
              :d (fn () (success :context {:note ?self})))) """
        )
    )
    ok = rt.do("@o", "a")
    assert ok.outcome == "success" and ok.context == [("note", "hi"), ("n", 3)]
    assert rt.do("@o", "b").outcome == "error"  # the old ((k v)) form is gone
    assert rt.do("@o", "c").outcome == "error"  # keys must be keywords
    quoted = rt.do("@o", "d")
    assert quoted.context == [("note", entity("@o"))]
