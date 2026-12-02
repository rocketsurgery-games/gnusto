"""Tests for expression evaluator."""

import pytest

from grue.expr import (
    EffectExecutor,
    Environment,
    EvalError,
    ExprEvaluator,
    eval_predicate,
    execute_effect,
)
from grue.sexpr import Entity, Keyword, Symbol, entity, parse


def interpret(interp, effects):
    return interp.interpret([fx(e) for e in effects])


def interpret_setup(interp, effects):
    return interp.interpret_setup([fx(e) for e in effects])


def fx(x):
    """Quoted effect data as the evaluator produces it from ``'(...)``.

    The head of an effect (a list's first string) and ``?vars`` are symbols,
    ``@names`` are entities, and other strings are plain strings.
    """
    if isinstance(x, list):
        out = [fx(i) for i in x]
        if out and isinstance(x[0], str):
            out[0] = Symbol(x[0])
        return out
    if isinstance(x, str):
        if x.startswith("@"):
            return entity(x)
        if x.startswith("?"):
            return Symbol(x)
    return x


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
        execute_effect("(move @chair @player)", state)
        assert state.locations["@chair"] == "@player"

    def test_set_flag(self):
        state = MockWorldState()
        assert not state.properties.get("@door", {}).get("open")
        execute_effect("(set @door :open true)", state)
        assert state.properties["@door"]["open"] is True

    def test_clear_flag(self):
        state = MockWorldState()
        assert state.properties["@door"]["locked"] is True
        execute_effect("(set @door :locked false)", state)
        assert state.properties["@door"]["locked"] is False

    def test_inc(self):
        state = MockWorldState()
        execute_effect("(inc @player :score)", state)
        assert state.properties["@player"]["score"] == 1
        execute_effect("(inc @player :score 5)", state)
        assert state.properties["@player"]["score"] == 6

    def test_seq(self):
        state = MockWorldState()
        expr = """
        (seq
          (move @chair @player)
          (inc @player :score 5)
          (set @chair :touchbit true))
        """
        execute_effect(expr, state)
        assert state.locations["@chair"] == "@player"
        assert state.properties["@player"]["score"] == 5
        assert state.properties["@chair"]["touchbit"] is True

    def test_when_true(self):
        state = MockWorldState()
        state.properties["@player"]["score"] = 0
        execute_effect("(when (= (:score @player) 0) (inc @player :score 10))", state)
        assert state.properties["@player"]["score"] == 10

    def test_when_false(self):
        state = MockWorldState()
        state.properties["@player"]["score"] = 50
        execute_effect("(when (= (:score @player) 0) (inc @player :score 10))", state)
        assert state.properties["@player"]["score"] == 50  # unchanged


class TestRealWorldScenarios:
    """Test scenarios from Lurking Horror."""


    def test_take_effect(self):
        """TAKE action effect."""
        state = MockWorldState()

        # Execute take
        execute_effect("(move @chair @player)", state)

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
        execute_effect("(set @door :locked false)", state)

        # Now we can open
        open_pre = """
        (and
          (:door @door)
          (not (:locked @door)))
        """
        assert eval_predicate(open_pre, state) is True

        # Open the door
        execute_effect("(set @door :open true)", state)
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

    def test_shared_function_registry(self):
        """Executor and evaluator share function registry."""
        state = MockWorldState()
        functions = {}
        executor = EffectExecutor(state, functions)
        evaluator = ExprEvaluator(state, functions)

        # Define via executor
        executor.execute(parse("(defn test-fn () true)"))

        # Callable via evaluator
        assert evaluator.eval(parse("(test-fn)")) is True


class TestErrorHandling:
    """Test error conditions."""


    def test_invalid_effect_name(self):
        state = MockWorldState()
        with pytest.raises(EvalError):
            execute_effect("(frobnicate @door)", state)


# === EffectInterpreter Tests ===

from grue.expr import EffectInterpreter, EffectOutcome
from grue.sexpr import Keyword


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


class TestEffectInterpreterBasic:
    """Test basic EffectInterpreter functionality."""

    def test_success_simple(self):
        """Simple success terminator."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, [["success"]])
        assert result.outcome == "success"
        assert result.effects_applied == []

    def test_success_with_message(self):
        """Success with message context."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, [["success", Keyword("message"), "You got it!"]])
        assert result.outcome == "success"
        assert result.context["message"] == "You got it!"

    def test_success_carries_render_beat_tag(self):
        """(success :render :tag) lands the beat tag in context for the UI."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, 
            [["success", Keyword("render"), Keyword("stage5"), Keyword("message"), "m"]]
        )
        assert result.outcome == "success"
        # Beat tag preserved as a Keyword (resolves to <event>-stage5 downstream).
        assert result.context["render"] == Keyword("stage5")

    def test_blocked_with_reason(self):
        """Blocked with reason."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, [["blocked", Keyword("reason"), "locked"]])
        assert result.outcome == "blocked"
        assert result.reason == "locked"

    def test_blocked_with_message(self):
        """Blocked with reason and message."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, 
            [
                [
                    "blocked",
                    Keyword("reason"),
                    "no-key",
                    Keyword("message"),
                    "You need a key.",
                ]
            ]
        )
        assert result.outcome == "blocked"
        assert result.reason == "no-key"
        assert result.context["message"] == "You need a key."

    def test_default_terminator(self):
        """Default terminator."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, [["default"]])
        assert result.outcome == "default"

    def test_redirect_with_action(self):
        """Redirect with action."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, [["redirect", ["do", "@door", ":open"]]])
        assert result.outcome == "redirect"
        assert result.redirect_action == fx(["do", "@door", ":open"])


class TestEffectInterpreterMutations:
    """Test EffectInterpreter mutation effects."""

    def test_move_effect(self):
        """Move effect changes object location."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, [["move", "@key", "@hallway"], ["success"]])
        assert result.outcome == "success"
        assert state.locations["@key"] == "@hallway"
        assert "move @key to @hallway" in result.effects_applied

    def test_set_property_effect(self):
        """Set effect changes object property."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, 
            [["set", "@player", Keyword("score"), 100], ["success"]]
        )
        assert result.outcome == "success"
        assert state.properties["@player"]["score"] == 100
        assert "set @player score = 100" in result.effects_applied

    def test_inc_effect(self):
        """Inc effect increments object property."""
        state = MockStateWithQueues()
        state.properties["@player"] = {"score": 10}
        interp = EffectInterpreter(state)
        result = interpret(interp, [["inc", "@player", Keyword("score")], ["success"]])
        assert result.outcome == "success"
        assert state.properties["@player"]["score"] == 11

    def test_inc_effect_with_amount(self):
        """Inc effect with custom amount."""
        state = MockStateWithQueues()
        state.properties["@player"] = {"score": 10}
        interp = EffectInterpreter(state)
        result = interpret(interp, 
            [["inc", "@player", Keyword("score"), 5], ["success"]]
        )
        assert result.outcome == "success"
        assert state.properties["@player"]["score"] == 15

    def test_dec_effect(self):
        """Dec effect decrements object property."""
        state = MockStateWithQueues()
        state.properties["@player"] = {"score": 10}
        interp = EffectInterpreter(state)
        result = interpret(interp, [["dec", "@player", Keyword("score")], ["success"]])
        assert result.outcome == "success"
        assert state.properties["@player"]["score"] == 9

    def test_queue_effect(self):
        """Queue effect adds event to queue."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, [["queue", "@alarm"], ["success"]])
        assert result.outcome == "success"
        assert "@alarm" in state.queues
        assert state.queues["@alarm"] is None  # Indefinite

    def test_queue_effect_with_countdown(self):
        """Queue effect with countdown."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, [["queue", "@alarm", 5], ["success"]])
        assert result.outcome == "success"
        assert state.queues["@alarm"] == 5

    def test_dequeue_effect(self):
        """Dequeue effect removes event from queue."""
        state = MockStateWithQueues()
        state.queues["@alarm"] = 3
        interp = EffectInterpreter(state)
        result = interpret(interp, [["dequeue", "@alarm"], ["success"]])
        assert result.outcome == "success"
        assert "@alarm" not in state.queues

    def test_set_prop_effect(self):
        """Set-prop effect changes object property."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, 
            [["set-prop", "@flashlight", "battery_level", 50], ["success"]]
        )
        assert result.outcome == "success"
        assert state.properties["@flashlight"]["battery_level"] == 50

    def test_multiple_effects(self):
        """Multiple effects applied in order."""
        state = MockStateWithQueues()
        state.properties["@player"] = {"score": 0}
        interp = EffectInterpreter(state)
        result = interpret(interp, 
            [
                ["move", "@key", "@player"],
                ["set", "@key", Keyword("taken"), True],
                ["inc", "@player", Keyword("score"), 10],
                ["success", Keyword("message"), "You take the key."],
            ]
        )
        assert result.outcome == "success"
        assert state.locations["@key"] == "@player"
        assert state.properties["@key"]["taken"] is True
        assert state.properties["@player"]["score"] == 10
        assert len(result.effects_applied) == 3


class TestEffectInterpreterValidation:
    """Test EffectInterpreter validation."""

    def test_no_terminator_error(self):
        """Effect list without terminator raises error."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        with pytest.raises(EvalError) as excinfo:
            interpret(interp, [["move", "@key", "@hallway"]])
        assert "terminator" in str(excinfo.value).lower()

    def test_multiple_terminators_error(self):
        """Effect list with multiple terminators raises error."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        with pytest.raises(EvalError) as excinfo:
            interpret(interp, [["success"], ["blocked", Keyword("reason"), "test"]])
        assert "Multiple terminators" in str(excinfo.value)

    def test_empty_effect_error(self):
        """Empty effect raises error."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        with pytest.raises(EvalError) as excinfo:
            interpret(interp, [[], ["success"]])
        assert "non-empty list" in str(excinfo.value)

    def test_invalid_effect_type_error(self):
        """Non-list effect raises error."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        with pytest.raises(EvalError) as excinfo:
            interpret(interp, ["not-a-list", ["success"]])
        assert "non-empty list" in str(excinfo.value)

    def test_unknown_effect_error(self):
        """Unknown effect raises error."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        with pytest.raises(EvalError) as excinfo:
            interpret(interp, [["unknown-effect", "arg"], ["success"]])
        assert "Unknown effect" in str(excinfo.value)


class TestEffectInterpreterOutput:
    """Output-effect vocabulary -> ordered (type, entity, text) stream (gnusto-7256.2)."""

    def _out(self, *effects):
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        return interpret(interp, [*effects, ["success"]]).output

    def test_narrate(self):
        assert self._out(["narrate", "The door creaks."]) == [
            ("narrate", None, "The door creaks.")
        ]

    def test_say_carries_speaker(self):
        assert self._out(["say", "@hacker", "Losing, huh?"]) == [
            ("say", "@hacker", "Losing, huh?")
        ]

    def test_focus_and_reveal_carry_entity(self):
        assert self._out(["focus", "@idol", "A jade idol."]) == [
            ("focus", "@idol", "A jade idol.")
        ]
        assert self._out(["reveal", "@key", "A brass key glints."]) == [
            ("reveal", "@key", "A brass key glints.")
        ]

    def test_emphasize_and_sfx_are_text_only(self):
        assert self._out(["emphasize", "The walls close in."]) == [
            ("emphasize", None, "The walls close in.")
        ]
        assert self._out(["sfx", "KRA-KOOM"]) == [("sfx", None, "KRA-KOOM")]

    def test_splash_entity_optional(self):
        assert self._out(["splash", "You faint..."]) == [
            ("splash", None, "You faint...")
        ]
        assert self._out(["splash", "@photo", "A mouth, and what is in it?"]) == [
            ("splash", "@photo", "A mouth, and what is in it?")
        ]

    def test_output_stream_preserves_order(self):
        assert self._out(
            ["say", "@hacker", "Greetingage."],
            ["narrate", "He turns back to his hacking."],
        ) == [
            ("say", "@hacker", "Greetingage."),
            ("narrate", None, "He turns back to his hacking."),
        ]

    def test_arity_errors(self):
        with pytest.raises(EvalError):
            self._out(["focus", "@idol"])  # missing text
        with pytest.raises(EvalError):
            self._out(["narrate", "a", "b"])  # too many


class TestEffectInterpreterSetup:
    """Test EffectInterpreter.interpret_setup for test :setup."""

    def test_setup_mutations_only(self):
        """Setup processes mutations without terminator."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        effects_applied = interpret_setup(interp, 
            [["move", "@key", "@player"], ["set", "@door", Keyword("open"), True]]
        )
        assert state.locations["@key"] == "@player"
        assert state.properties["@door"]["open"] is True
        assert len(effects_applied) == 2

    def test_setup_rejects_terminators(self):
        """Setup rejects terminator effects."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        with pytest.raises(EvalError) as excinfo:
            interpret_setup(interp, [["move", "@key", "@player"], ["success"]])
        assert "not allowed in :setup" in str(excinfo.value)

    def test_setup_empty_list(self):
        """Setup with empty list works."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        effects_applied = interpret_setup(interp, [])
        assert effects_applied == []


class TestExposeEffect:
    """Test the (expose ...) effect."""

    def test_expose_sets_known(self):
        """(expose @entity) sets :known true on the entity."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        result = interpret(interp, [["expose", "@students"], ["success"]])
        assert result.outcome == "success"
        assert state.properties["@students"]["known"] is True
        assert "expose @students" in result.effects_applied

    def test_expose_in_setup(self):
        """(expose) works in test :setup context."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        effects_applied = interpret_setup(interp, 
            [
                ["expose", "@students"],
            ]
        )
        assert state.properties["@students"]["known"] is True
        assert len(effects_applied) == 1

    def test_expose_wrong_arg_count(self):
        """(expose) with wrong number of args raises error."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state)
        with pytest.raises(EvalError) as excinfo:
            interpret(interp, [["expose", "@a", "@b"], ["success"]])
        assert "'expose' expects 1 argument" in str(excinfo.value)

    def test_expose_with_variable(self):
        """(expose ?topic) resolves variable binding."""
        state = MockStateWithQueues()
        interp = EffectInterpreter(state, bindings={"?topic": entity("@lovecraft")})
        result = interpret(interp, [["expose", "?topic"], ["success"]])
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

