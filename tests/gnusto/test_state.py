"""Tests for gnusto game state serialization."""

import pytest
from gnusto.state import ObjectInfo, RoomInfo, ExitInfo, GameState


class TestObjectInfo:
    """Test ObjectInfo dataclass."""

    def test_basic_object(self):
        obj = ObjectInfo(
            id="@lantern",
            description="A brass lantern",
        )
        assert obj.id == "@lantern"
        assert obj.description == "A brass lantern"
        assert obj.ldesc == ""
        assert obj.behaviors == []
        assert obj.properties == {}
        assert obj.contents == []

    def test_object_with_behaviors(self):
        obj = ObjectInfo(
            id="@sword",
            description="A rusty sword",
            behaviors=["take", "drop", "attack <target>"],
        )
        assert obj.behaviors == ["take", "drop", "attack <target>"]

    def test_object_with_contents(self):
        coin = ObjectInfo(id="@coin", description="A gold coin")
        bag = ObjectInfo(
            id="@bag",
            description="A leather bag",
            contents=[coin],
        )
        assert len(bag.contents) == 1
        assert bag.contents[0].id == "@coin"

    def test_nested_contents(self):
        key = ObjectInfo(id="@key", description="A small key")
        box = ObjectInfo(id="@box", description="A wooden box", contents=[key])
        chest = ObjectInfo(id="@chest", description="A chest", contents=[box])

        assert chest.contents[0].id == "@box"
        assert chest.contents[0].contents[0].id == "@key"


class TestRoomInfo:
    """Test RoomInfo dataclass."""

    def test_room_info(self):
        room = RoomInfo(id="@kitchen", description="A small kitchen")
        assert room.id == "@kitchen"
        assert room.description == "A small kitchen"


class TestExitInfo:
    """Test ExitInfo dataclass."""

    def test_simple_exit(self):
        exit = ExitInfo(
            direction="north",
            destination_id="@hallway",
            destination_name="Hallway",
        )
        assert exit.direction == "north"
        assert exit.destination_id == "@hallway"
        assert exit.destination_name == "Hallway"
        assert exit.via is None

    def test_exit_with_via(self):
        exit = ExitInfo(
            direction="up",
            destination_id="@second-floor",
            destination_name="Second Floor",
            via="an old wooden staircase",
        )
        assert exit.via == "an old wooden staircase"


class TestGameState:
    """Test GameState dataclass and formatting."""

    def test_empty_state(self):
        state = GameState(
            room="@start",
            room_name="Starting Room",
            room_description="You are in a bare room.",
            visible_objects=[],
            inventory=[],
            exits=[],
        )
        assert state.room == "@start"
        assert state.room_name == "Starting Room"

    def test_to_context_string_basic(self):
        state = GameState(
            room="@kitchen",
            room_name="Kitchen",
            room_description="A cozy kitchen with a warm stove.",
            visible_objects=[],
            inventory=[],
            exits=[],
        )
        context = state.to_context_string()

        assert "## Current Location: @kitchen" in context
        assert "A cozy kitchen with a warm stove." in context
        assert "**Exits:** none" in context
        assert "**Visible objects:** none" in context
        assert "**Inventory:** empty" in context

    def test_to_context_string_with_exits(self):
        state = GameState(
            room="@kitchen",
            room_name="Kitchen",
            room_description="A kitchen.",
            visible_objects=[],
            inventory=[],
            exits=[
                ExitInfo("north", "@dining-room", "Dining Room"),
                ExitInfo("east", "@pantry", "Pantry"),
            ],
        )
        context = state.to_context_string()

        assert "north -> Dining Room" in context
        assert "east -> Pantry" in context

    def test_to_context_string_with_via(self):
        state = GameState(
            room="@lobby",
            room_name="Lobby",
            room_description="A hotel lobby.",
            visible_objects=[],
            inventory=[],
            exits=[
                ExitInfo("up", "@second-floor", "Second Floor", via="the elevator doors"),
            ],
        )
        context = state.to_context_string()

        assert "up -> Second Floor (via the elevator doors)" in context

    def test_to_context_string_with_objects(self):
        lantern = ObjectInfo(
            id="@lantern",
            description="A brass lantern",
            behaviors=["take", "light"],
        )
        state = GameState(
            room="@cellar",
            room_name="Cellar",
            room_description="A dark cellar.",
            visible_objects=[lantern],
            inventory=[],
            exits=[],
        )
        context = state.to_context_string()

        assert "**Visible objects:**" in context
        assert "@lantern: A brass lantern [actions: take, light]" in context

    def test_to_context_string_with_inventory(self):
        key = ObjectInfo(
            id="@key",
            description="A rusty key",
            behaviors=["drop"],
        )
        state = GameState(
            room="@hallway",
            room_name="Hallway",
            room_description="A long hallway.",
            visible_objects=[],
            inventory=[key],
            exits=[],
        )
        context = state.to_context_string()

        assert "**Inventory:**" in context
        assert "@key: A rusty key [actions: drop]" in context

    def test_to_context_string_nested_objects(self):
        coin = ObjectInfo(id="@coin", description="A gold coin", behaviors=["take"])
        bag = ObjectInfo(
            id="@bag",
            description="A leather bag",
            behaviors=["take", "open"],
            contents=[coin],
        )
        state = GameState(
            room="@room",
            room_name="Room",
            room_description="A room.",
            visible_objects=[bag],
            inventory=[],
            exits=[],
        )
        context = state.to_context_string()

        # Both bag and nested coin should appear
        assert "@bag:" in context
        assert "@coin:" in context

    def test_to_context_string_with_vehicle(self):
        state = GameState(
            room="@highway",
            room_name="Highway",
            room_description="A dusty highway.",
            visible_objects=[],
            inventory=[],
            exits=[],
            vehicle=("car", "in"),
        )
        context = state.to_context_string()

        assert "(You are in the car)" in context

    def test_nearby_rooms(self):
        state = GameState(
            room="@center",
            room_name="Center",
            room_description="The center.",
            visible_objects=[],
            inventory=[],
            exits=[],
            nearby_rooms=[
                RoomInfo("@north", "North Room"),
                RoomInfo("@south", "South Room"),
            ],
        )
        assert len(state.nearby_rooms) == 2
        assert state.nearby_rooms[0].id == "@north"

    def test_to_context_string_with_known_entities(self):
        state = GameState(
            room="@terminal-room",
            room_name="Terminal Room",
            room_description="A dark room.",
            visible_objects=[],
            inventory=[],
            exits=[],
            known_entities=[
                ObjectInfo(id="@students", description="missing students"),
                ObjectInfo(id="@food", description="food"),
            ],
        )
        context = state.to_context_string()

        assert "**Known references:**" in context
        assert "- @students: missing students" in context
        assert "- @food: food" in context

    def test_to_context_string_no_known_entities(self):
        state = GameState(
            room="@kitchen",
            room_name="Kitchen",
            room_description="A kitchen.",
            visible_objects=[],
            inventory=[],
            exits=[],
        )
        context = state.to_context_string()

        assert "Known references" not in context

    def test_player_not_listed_as_vehicle_contents(self):
        """Riding a vehicle must not surface the player as a visible object
        (gnusto-f16b)."""
        from grue import GrueRuntime, parse_grue
        from gnusto.state import get_game_state

        world = parse_grue(
            """
            (world :player PLAYER)
            (room GARAGE :description "A garage" :properties (:lit true))
            (object PLAYER :location CART :properties (:person true))
            (object CART :location GARAGE
              :properties (:vehicle true :container true :open true))
            (object CRATE :location GARAGE :properties (:takeable true))
            """
        )
        rt = GrueRuntime(world)
        state = get_game_state(rt)

        def ids(objs):
            out = []
            for o in objs:
                out.append(o.id)
                out.extend(ids(o.contents))
            return out

        shown = ids(state.visible_objects)
        assert "PLAYER" not in shown
        assert "CART" in shown


class TestFormatBehavior:
    """Test behavior formatting helper."""

    def test_format_no_params(self):
        from gnusto.state import _format_behavior

        assert _format_behavior("take", []) == "take"

    def test_format_single_param_default_entity(self):
        from gnusto.state import _format_behavior

        # Default type is entity, so params get @ prefix
        assert _format_behavior("give", ["recipient"]) == "give <@recipient>"

    def test_format_multiple_params_default_entity(self):
        from gnusto.state import _format_behavior

        assert _format_behavior("put", ["item", "container"]) == "put <@item> <@container>"

    def test_format_param_with_explicit_type(self):
        from gnusto.state import _format_behavior

        # Non-entity types don't get @ prefix
        assert _format_behavior(
            "set-timer", ["seconds"], {"seconds": "number"},
        ) == "set-timer <seconds>"

    def test_format_mixed_types(self):
        from gnusto.state import _format_behavior

        # Mix of entity (default) and explicit types
        assert _format_behavior(
            "trade", ["offer", "want"], {"offer": "entity"},
        ) == "trade <@offer> <@want>"


_ORDER_WORLD = """
(world :player PLAYER)
(room HALL :description "A hall" :properties (:lit true))
(object PLAYER :location HALL :properties (:person true))
{objects}
"""
_ORDER_NAMES = [
    "ZEBRA", "APPLE", "MANGO", "KIWI", "FIG", "PEAR", "LIME", "PLUM",
    "DATE", "GRAPE", "OLIVE", "QUINCE",
]
_ORDER_SCRIPT = f"""
from grue import GrueRuntime, parse_grue
from gnusto.state import get_game_state
objs = "\\n".join(
    f'(object {{n}} :location PLAYER :description "a {{n.lower()}}")'
    for n in {_ORDER_NAMES!r}
)
world = parse_grue({_ORDER_WORLD!r}.format(objects=objs))
state = get_game_state(GrueRuntime(world))
print(",".join(o.id for o in state.inventory))
"""


class TestInventoryOrder:
    """Inventory lists in definition order, independent of the hash seed
    (docs/grue-semantics.md section 7; gnusto-684c)."""

    @pytest.mark.parametrize("seed", ["1", "2", "3"])
    def test_definition_order_under_hash_seed(self, seed):
        import os
        import subprocess
        import sys

        env = {**os.environ, "PYTHONHASHSEED": seed}
        out = subprocess.run(
            [sys.executable, "-c", _ORDER_SCRIPT],
            env=env, capture_output=True, text=True, check=True,
        ).stdout.strip()
        assert out.split(",") == _ORDER_NAMES


class TestUndescribedObject:
    """An object with no :description has description "" (gnusto-684c)."""

    def _state(self):
        from grue import GrueRuntime, parse_grue
        from gnusto.state import get_game_state

        world = parse_grue(
            """
            (world :player PLAYER)
            (room HALL :description "A hall" :properties (:lit true))
            (object PLAYER :location HALL :properties (:person true))
            (object WIDGET :location PLAYER)
            (object GADGET :location HALL)
            """
        )
        return get_game_state(GrueRuntime(world))

    def test_description_is_empty_string(self):
        state = self._state()
        assert [o.description for o in state.inventory] == [""]
        assert [o.description for o in state.visible_objects] == [""]

    def test_context_does_not_print_none(self):
        assert "None" not in self._state().to_context_string()

    def test_knowledge_search_survives(self):
        from gnusto.knowledge import KnowledgeGraph

        kg = KnowledgeGraph()
        kg.observe_turn(self._state(), command=None, actions=[], results=[], blocks=[])
        assert isinstance(kg.search("widget"), str)
