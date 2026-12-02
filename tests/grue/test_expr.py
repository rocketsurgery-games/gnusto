"""Tests for expression evaluator."""

import pytest

from grue.expr import (
    Environment,
    EvalError,
    ExprEvaluator,
    eval_predicate,
)
from grue.effects import Blocked, EffectList, as_effect_list
from grue.errors import BadEffectError
from grue.sexpr import Entity, Keyword, Symbol, entity, parse
from grue.values import readable


def build(interp, src, bindings=None):
    """Evaluate Grue source to a value, as a behavior body does."""
    env = Environment(bindings=dict(bindings or {}))
    return ExprEvaluator(interp.state).eval(parse(src), env)


def interpret(interp, src, bindings=None):
    """Build the effect list ``src`` and apply it."""
    return interp.interpret(as_effect_list(build(interp, src, bindings)))


def apply_setup_src(src, state):
    """Evaluate ``src`` (pure constructor calls) and apply its mutations."""
    return EffectInterpreter(state).interpret_setup(build(_holder(state), src))


def _holder(state):
    class _S:
        pass

    holder = _S()
    holder.state = state
    return holder


def interpret_setup(interp, src):
    """Build a Grue list of mutations and apply it as test setup."""
    return interp.interpret_setup(build(interp, f"(list {src})"))


class MockWorldState:
    """Mock world state for testing."""

    def __init__(self):
        # Bindings (for testing expression evaluation)
        self.bindings: dict[str, any] = {}

        # Object locations
        self.locations = {
            "@flashlight": "@player",
            "@key": "@player",
            "@door": "@terminal-room",
            "@hacker": "@terminal-room",
            "@chair": "@terminal-room",
            "@player": "@terminal-room",
        }

        # Object flags (legacy - kept for backward compatibility in some tests)
        self.flags = {
            "@flashlight": {"TAKEBIT", "LIGHTBIT", "ONBIT"},
            "@key": {"TAKEBIT"},
            "@door": {"DOORBIT", "LOCKED"},
            "@hacker": {"PERSONBIT"},
            "@chair": {"TAKEBIT"},
        }

        # Object properties (unified with flags using lowercase names)
        # score/moves are player properties, not globals
        self.properties = {
            "@flashlight": {
                "battery_level": 100,
                "DESC": "A sturdy flashlight",
                "takeable": True,
                "light": True,
                "on": True,
            },
            "@key": {"takeable": True},
            "@door": {"locked": True, "door": True},
            "@hacker": {"blocking": True, "personality": "antisocial", "person": True},
            "@chair": {"takeable": True},
            "@player": {"score": 0, "moves": 0},
        }

        # Rooms set
        self.rooms = {"@terminal-room", "@hallway", "@maintenance-closet"}
        # Names the effect tests mention that are not objects or rooms
        self.known_names = {
            "@alarm", "@lovecraft", "@students", "@idol", "@a", "@b", "@c", "@p",
            "@hall", "@photo", "@d",
        }

    def get_object_location(self, obj: str) -> str | None:
        loc = self.locations.get(obj)
        return entity(loc) if loc is not None else None

    def get_object_property(self, obj: str, prop: str):
        return self.properties.get(obj, {}).get(prop)

    def has_object_property(self, obj: str, prop: str) -> bool:
        return prop in self.properties.get(obj, {})

    def get_global(self, name: str):
        # Check bindings first (for test variables like ?x)
        if name in self.bindings:
            return self.bindings[name]
        raise KeyError(f"Unknown symbol: {name}")

    def get_player_location(self) -> str:
        return entity(self.locations["@player"])

    def get_player_name(self) -> str:
        return entity("@player")

    def get_inventory(self) -> list[str]:
        return [
            obj
            for obj, loc in self.locations.items()
            if loc == "@player" and obj != "@player"
        ]

    def is_visible(self, obj: str) -> bool:
        # Object is visible if in player's location or in inventory
        obj_loc = self.locations.get(obj)
        if obj_loc is None:
            return False
        if obj_loc == "@player":
            return True
        return obj_loc == self.get_player_location()

    def is_room(self, loc: str) -> bool:
        return loc in self.rooms

    def has_entity(self, name: str) -> bool:
        return (
            name in self.locations
            or name in self.properties
            or name in self.rooms
            or name in self.known_names
        )

    def get_contents(self, container: str) -> list[str]:
        return [obj for obj, loc in self.locations.items() if loc == container]

    # Mutable operations
    def set_object_property(self, obj: str, prop: str, value) -> None:
        if obj not in self.properties:
            self.properties[obj] = {}
        self.properties[obj][prop] = value

    def move_object(self, obj: str, dest: str) -> None:
        self.locations[obj] = dest


class TestEffects:
    """Test effect execution."""

    def test_move(self):
        state = MockWorldState()
        apply_setup_src("(move @chair @player)", state)
        assert state.locations["@chair"] == "@player"

    def test_set_flag(self):
        state = MockWorldState()
        assert not state.properties.get("@door", {}).get("open")
        apply_setup_src("(set @door :open true)", state)
        assert state.properties["@door"]["open"] is True

    def test_clear_flag(self):
        state = MockWorldState()
        assert state.properties["@door"]["locked"] is True
        apply_setup_src("(set @door :locked false)", state)
        assert state.properties["@door"]["locked"] is False

    def test_inc(self):
        state = MockWorldState()
        apply_setup_src("(inc @player :score)", state)
        assert state.properties["@player"]["score"] == 1
        apply_setup_src("(inc @player :score 5)", state)
        assert state.properties["@player"]["score"] == 6

    def test_seq(self):
        state = MockWorldState()
        expr = """
        (list
          (move @chair @player)
          (inc @player :score 5)
          (set @chair :touchbit true))
        """
        apply_setup_src(expr, state)
        assert state.locations["@chair"] == "@player"
        assert state.properties["@player"]["score"] == 5
        assert state.properties["@chair"]["touchbit"] is True

    def test_when_true(self):
        state = MockWorldState()
        state.properties["@player"]["score"] = 0
        apply_setup_src("(when (= (:score @player) 0) (inc @player :score 10))", state)
        assert state.properties["@player"]["score"] == 10

    def test_when_false(self):
        state = MockWorldState()
        state.properties["@player"]["score"] = 50
        apply_setup_src("(when (= (:score @player) 0) (inc @player :score 10))", state)
        assert state.properties["@player"]["score"] == 50  # unchanged


class TestRealWorldScenarios:
    """Test scenarios from Lurking Horror."""


    def test_take_effect(self):
        """TAKE action effect."""
        state = MockWorldState()

        # Execute take
        apply_setup_src("(move @chair @player)", state)

        # Verify post-conditions
        assert eval_predicate("(held? @chair)", state) is True
        assert eval_predicate("(= (loc @chair) @player)", state) is True

    def test_open_door_with_key(self):
        """UNLOCK then OPEN door scenario."""
        state = MockWorldState()
        # Door starts locked with door property
        state.properties["@door"]["locked"] = True
        state.properties["@door"]["door"] = True

        # Precondition: door is locked, we have key
        unlock_pre = """
        (and
          (:door @door)
          (:locked @door)
          (held? @key))
        """
        assert eval_predicate(unlock_pre, state) is True

        # Effect: clear locked flag
        apply_setup_src("(set @door :locked false)", state)

        # Now we can open
        open_pre = """
        (and
          (:door @door)
          (not (:locked @door)))
        """
        assert eval_predicate(open_pre, state) is True

        # Open the door
        apply_setup_src("(set @door :open true)", state)
        assert eval_predicate("(:open @door)", state) is True


class TestUserDefinedFunctions:
    """Test user-defined functions via defn."""


    def test_define_function_directly(self):
        """Test define_function method on ExprEvaluator."""
        state = MockWorldState()
        evaluator = ExprEvaluator(state)

        # Define function directly
        evaluator.define_function("always-true", [], parse("true"))
        evaluator.define_function("is-lit", ["obj"], parse("(:light obj nil)"))

        assert evaluator.eval(parse("(always-true)")) is True
        assert evaluator.eval(parse("(is-lit @flashlight)")) is True
        # @key has no light property: the default makes the read return nil
        assert not evaluator.eval(parse("(is-lit @key)"))


class TestErrorHandling:
    """Test error conditions."""


    def test_invalid_effect_name(self):
        state = MockWorldState()
        with pytest.raises(EvalError):
            apply_setup_src("(frobnicate @door)", state)


# === EffectInterpreter Tests ===

from grue.expr import EffectInterpreter, EffectOutcome


class MockStateWithQueues(MockWorldState):
    """Extended mock state with queue support for EffectInterpreter tests."""

    def __init__(self):
        super().__init__()
        self.queues: dict[str, int | None] = {}

    def queue_event(self, event: str, countdown: int | None = None) -> None:
        self.queues[event] = countdown

    def dequeue_event(self, event: str) -> None:
        self.queues.pop(event, None)

    def is_queued(self, event: str) -> bool:
        return event in self.queues


def _interp():
    state = MockStateWithQueues()
    return state, EffectInterpreter(state)


class TestEffectInterpreterBasic:
    """Outcomes as constructor calls."""

    def test_success_simple(self):
        state, interp = _interp()
        result = interpret(interp, "(success)")
        assert result.outcome == "success"
        assert result.effects_applied == []
        assert result.context == {}

    def test_success_with_message(self):
        state, interp = _interp()
        result = interpret(interp, '(success "You got it!")')
        assert result.outcome == "success"
        assert result.context["message"] == "You got it!"

    def test_success_with_context(self):
        state, interp = _interp()
        result = interpret(
            interp, '(success "m" :context {:render :stage5 :n (+ 1 2)})'
        )
        assert result.context == {"message": "m", "render": Keyword("stage5"), "n": 3}

    def test_victory_marks_the_win(self):
        state, interp = _interp()
        result = interpret(interp, '(victory "You win." :context {:ending "x"})')
        assert result.outcome == "success"
        assert result.context == {"victory": True, "message": "You win.", "ending": "x"}

    def test_blocked_with_message(self):
        state, interp = _interp()
        result = interpret(interp, '(blocked "You need a key.")')
        assert result.outcome == "blocked"
        assert result.context["message"] == "You need a key."

    def test_blocked_has_no_message_by_default(self):
        state, interp = _interp()
        assert interpret(interp, "(blocked)").context == {}

    def test_blocked_with_context(self):
        state, interp = _interp()
        result = interpret(interp, '(blocked "No." :context {:death true})')
        assert result.context == {"message": "No.", "death": True}

    def test_default_outcome(self):
        state, interp = _interp()
        assert interpret(interp, "(default)").outcome == "default"

    def test_redirect_builds_a_do_action(self):
        state, interp = _interp()
        result = interpret(interp, "(redirect @door :open)")
        assert result.outcome == "redirect"
        assert readable(result.redirect_action) == "(do @door :open)"

    def test_redirect_arguments_are_evaluated(self):
        state, interp = _interp()
        result = interpret(
            interp, '(redirect ?self :rub ?tool "x")',
            {"?self": entity("@door"), "?tool": entity("@key")},
        )
        assert readable(result.redirect_action) == '(do @door :rub @key "x")'

    def test_redirect_to_reroutes_a_movement(self):
        state, interp = _interp()
        result = interpret(interp, "(redirect :to @hall)")
        assert result.outcome == "redirect"
        assert result.context == {"redirect_to": "@hall"}


class TestEffectInterpreterMutations:
    """Mutations as constructor calls, applied in list order."""

    def test_move_effect(self):
        state, interp = _interp()
        result = interpret(interp, "(effects (move @key @hallway) (success))")
        assert result.outcome == "success"
        assert state.locations["@key"] == "@hallway"
        assert "move @key to @hallway" in result.effects_applied

    def test_set_property_effect(self):
        state, interp = _interp()
        result = interpret(interp, "(effects (set @player :score 100) (success))")
        assert state.properties["@player"]["score"] == 100
        assert "set @player score = 100" in result.effects_applied

    def test_set_value_is_evaluated(self):
        state, interp = _interp()
        interpret(interp, "(effects (set @player :score (+ 40 2)) (success))")
        assert state.properties["@player"]["score"] == 42

    def test_inc_effect(self):
        state, interp = _interp()
        state.properties["@player"] = {"score": 10}
        interpret(interp, "(effects (inc @player :score) (success))")
        assert state.properties["@player"]["score"] == 11

    def test_inc_effect_with_amount(self):
        state, interp = _interp()
        state.properties["@player"] = {"score": 10}
        interpret(interp, "(effects (inc @player :score 5) (success))")
        assert state.properties["@player"]["score"] == 15

    def test_dec_effect(self):
        state, interp = _interp()
        state.properties["@player"] = {"score": 10}
        interpret(interp, "(effects (dec @player :score) (success))")
        assert state.properties["@player"]["score"] == 9

    def test_queue_effect(self):
        state, interp = _interp()
        interpret(interp, "(effects (queue @alarm) (success))")
        assert state.queues == {"alarm": None}  # Indefinite

    def test_queue_effect_with_countdown(self):
        state, interp = _interp()
        interpret(interp, "(effects (queue @alarm 5) (success))")
        assert state.queues["alarm"] == 5

    def test_dequeue_effect(self):
        state, interp = _interp()
        state.queues["alarm"] = 3
        interpret(interp, "(effects (dequeue @alarm) (success))")
        assert "alarm" not in state.queues

    def test_take_effect(self):
        state, interp = _interp()
        state.player_name = "@player"
        state.locations["@key"] = "@hallway"
        result = interpret(interp, "(effects (take @key) (success))")
        assert state.locations["@key"] == "@player"
        assert "take @key" in result.effects_applied

    def test_expose_sets_known(self):
        state, interp = _interp()
        result = interpret(interp, "(effects (expose @students) (success))")
        assert state.properties["@students"]["known"] is True
        assert "expose @students" in result.effects_applied

    def test_multiple_effects(self):
        state, interp = _interp()
        state.properties["@player"] = {"score": 0}
        result = interpret(
            interp,
            """(effects (move @key @player)
                        (set @key :taken true)
                        (inc @player :score 10)
                        (success "You take the key."))""",
        )
        assert state.locations["@key"] == "@player"
        assert state.properties["@key"]["taken"] is True
        assert state.properties["@player"]["score"] == 10
        assert len(result.effects_applied) == 3


class TestEffectConstruction:
    """The constructors check their arguments; (effects ...) builds the list."""

    def _build(self, src):
        return build(_interp()[1], src)

    def test_effects_returns_an_effect_list(self):
        v = self._build("(effects (move @key @player) (success))")
        assert isinstance(v, EffectList)
        assert [e.name for e in v.items] == ["move", "success"]

    def test_a_lone_outcome_is_an_effect_list_body(self):
        v = self._build("(blocked \"no\")")
        assert isinstance(v, Blocked)
        assert as_effect_list(v).items == (v,)

    def test_nested_effect_lists_are_spliced(self):
        v = self._build(
            "(let ((?pre (effects (move @a @b) (success)))) (effects (set @a :x 1) ?pre))"
        )
        assert [e.name for e in v.items] == ["set", "move", "success"]

    def test_plain_lists_of_effects_are_spliced(self):
        v = self._build("(effects (list (move @a @b) (move @c @d)) (success))")
        assert [e.name for e in v.items] == ["move", "move", "success"]

    def test_nil_is_dropped(self):
        v = self._build("(effects (when false (move @a @b)) nil (success))")
        assert [e.name for e in v.items] == ["success"]

    def test_arguments_are_ordinary_expressions(self):
        v = self._build("(effects (inc @p :score (+ 1 2)) (success))")
        assert v.items[0].amount == 3

    def test_no_outcome_is_bad_effect(self):
        with pytest.raises(BadEffectError):
            self._build("(effects (move @key @hallway))")

    def test_two_outcomes_is_bad_effect(self):
        with pytest.raises(BadEffectError):
            self._build('(effects (success) (blocked "x"))')

    def test_non_effect_is_bad_effect(self):
        with pytest.raises(BadEffectError):
            self._build("(effects 42 (success))")
        with pytest.raises(BadEffectError):
            self._build("(effects '(move @a @b) (success))")

    def test_empty_effects_is_bad_effect(self):
        with pytest.raises(BadEffectError):
            self._build("(effects)")

    def test_quoted_lists_are_plain_data(self):
        # There is no quoting in effect lists: this is a list of symbols.
        v = self._build("'((move @a @b) (success))")
        assert as_effect_list(v) is None

    def test_wrong_argument_types(self):
        for src in [
            '(move "@key" @player)',  # a string is not an entity
            "(set @a prop 1)",  # a property is a keyword
            '(narrate 5)',
            "(queue 3)",
            "(inc @a :n \"x\")",
            "(say \"hacker\" \"hi\")",
        ]:
            with pytest.raises(EvalError):
                self._build(src)

    def test_wrong_arity(self):
        for src in ["(move @a)", "(expose @a @b)", "(narrate \"a\" \"b\")",
                    "(focus @idol)", "(set-in @a (:p) )"]:
            with pytest.raises(EvalError):
                self._build(src)

    def test_context_must_be_a_map_of_keywords(self):
        for src in ['(success :context ((a 1)))', '(success :context {"a" 1})',
                    '(success 5)', '(blocked :note 1)']:
            with pytest.raises(EvalError):
                self._build(src)

    def test_effect_values_print_as_constructor_calls(self):
        v = self._build('(effects (move @key @player) (narrate "hi") (success "ok"))')
        assert readable(v) == '(effects (move @key @player) (narrate "hi") (success "ok"))'

    def test_effect_equality_is_structural(self):
        a = self._build("(move @a @b)")
        assert a == self._build("(move @a @b)")
        assert a != self._build("(move @a @c)")


class TestEffectInterpreterOutput:
    """Output-effect vocabulary -> ordered (type, entity, text) stream (gnusto-7
256.2)."""

    def _out(self, *effects):
        state, interp = _interp()
        return interpret(interp, f"(effects {' '.join(effects)} (success))").output

    def test_narrate(self):
        assert self._out('(narrate "The door creaks.")') == [
            ("narrate", None, "The door creaks.")
        ]

    def test_say_carries_speaker(self):
        assert self._out('(say @hacker "Losing, huh?")') == [
            ("say", "@hacker", "Losing, huh?")
        ]

    def test_focus_and_reveal_carry_entity(self):
        assert self._out('(focus @idol "A jade idol.")') == [
            ("focus", "@idol", "A jade idol.")
        ]
        assert self._out('(reveal @key "A brass key glints.")') == [
            ("reveal", "@key", "A brass key glints.")
        ]

    def test_emphasize_and_sfx_are_text_only(self):
        assert self._out('(emphasize "The walls close in.")') == [
            ("emphasize", None, "The walls close in.")
        ]
        assert self._out('(sfx "KRA-KOOM")') == [("sfx", None, "KRA-KOOM")]

    def test_splash_entity_optional(self):
        assert self._out('(splash "You faint...")') == [
            ("splash", None, "You faint...")
        ]
        assert self._out('(splash @photo "A mouth, and what is in it?")') == [
            ("splash", "@photo", "A mouth, and what is in it?")
        ]

    def test_output_stream_preserves_order(self):
        assert self._out(
            '(say @hacker "Greetingage.")',
            '(narrate "He turns back to his hacking.")',
        ) == [
            ("say", "@hacker", "Greetingage."),
            ("narrate", None, "He turns back to his hacking."),
        ]

    def test_arity_errors(self):
        with pytest.raises(EvalError):
            self._out('(focus @idol)')  # missing text
        with pytest.raises(EvalError):
            self._out('(narrate "a" "b")')  # too many


class TestEffectInterpreterSetup:
    """Test EffectInterpreter.interpret_setup for test :setup."""

    def test_setup_mutations_only(self):
        state, interp = _interp()
        effects_applied = interpret_setup(
            interp, "(move @key @player) (set @door :open true)"
        )
        assert state.locations["@key"] == "@player"
        assert state.properties["@door"]["open"] is True
        assert len(effects_applied) == 2

    def test_setup_rejects_outcomes(self):
        state, interp = _interp()
        with pytest.raises(BadEffectError) as excinfo:
            interpret_setup(interp, "(move @key @player) (success)")
        assert "is not a mutation" in str(excinfo.value)

    def test_setup_empty_list(self):
        state, interp = _interp()
        assert interpret_setup(interp, "") == []

    def test_expose_in_setup(self):
        state, interp = _interp()
        effects_applied = interpret_setup(interp, "(expose @students)")
        assert state.properties["@students"]["known"] is True
        assert len(effects_applied) == 1

    def test_expose_with_variable(self):
        """(expose ?topic) is an ordinary variable reference."""
        state, interp = _interp()
        interpret(
            interp, "(effects (expose ?topic) (success))",
            {"?topic": entity("@lovecraft")},
        )
        assert state.properties["@lovecraft"]["known"] is True


class TestParamTypeAnnotations:
    """Test type annotations on fn parameters."""

    def test_parse_param_list_no_types(self):
        from grue.sexpr import SList, Symbol, parse_param_list

        params, types = parse_param_list(SList([Symbol("?x"), Symbol("?y")]))
        assert params == ["?x", "?y"]
        assert types == {}

    def test_parse_param_list_with_type(self):
        from grue.sexpr import Keyword, SList, Symbol, parse_param_list

        params, types = parse_param_list(SList([Symbol("?seconds"), Keyword("number")]))
        assert params == ["?seconds"]
        assert types == {"?seconds": "number"}

    def test_parse_param_list_mixed_types(self):
        from grue.sexpr import Keyword, SList, Symbol, parse_param_list

        params, types = parse_param_list(
            SList([Symbol("?target"), Symbol("?value"), Keyword("string")])
        )
        assert params == ["?target", "?value"]
        assert types == {"?value": "string"}

    def test_parse_param_list_all_types(self):
        from grue.sexpr import Keyword, SList, Symbol, parse_param_list

        params, types = parse_param_list(
            SList(
                [
                    Symbol("?a"),
                    Keyword("entity"),
                    Symbol("?b"),
                    Keyword("string"),
                    Symbol("?c"),
                    Keyword("number"),
                    Symbol("?d"),
                    Keyword("symbol"),
                ]
            )
        )
        assert params == ["?a", "?b", "?c", "?d"]
        assert types == {"?a": "entity", "?b": "string", "?c": "number", "?d": "symbol"}

    def test_parse_param_list_unknown_type(self):
        from grue.sexpr import Keyword, SList, Symbol, parse_param_list

        with pytest.raises(ValueError, match="Unknown parameter type"):
            parse_param_list(SList([Symbol("?x"), Keyword("bogus")]))

    def test_parse_param_list_require_question_mark(self):
        from grue.sexpr import SList, Symbol, parse_param_list

        with pytest.raises(ValueError, match="Expected \\?param"):
            parse_param_list(
                SList([Symbol("x")]),
                require_question_mark=True,
            )

    def test_fn_with_type_annotation(self):
        """fn form parses type annotations on parameters."""
        state = MockWorldState()
        evaluator = ExprEvaluator(state)

        fn = evaluator.eval(parse("(fn (?x :number) (+ ?x 1))"))
        assert fn.params == ["?x"]
        assert fn.param_types == {"?x": "number"}

    def test_fn_without_type_annotation(self):
        """fn form works without type annotations (backward compatible)."""
        state = MockWorldState()
        evaluator = ExprEvaluator(state)

        fn = evaluator.eval(parse("(fn (?x ?y) (+ ?x ?y))"))
        assert fn.params == ["?x", "?y"]
        assert fn.param_types == {}

