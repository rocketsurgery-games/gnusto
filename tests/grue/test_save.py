"""Tests for save/restore (grue.save) and its REPL wiring (gnusto-1e9a).

Save/restore already existed and was wired into the gnusto CLI/web; these
tests lock in the round-trip contract and cover the new grue-repl commands
((save)/(load)/(saves)).
"""

from dataclasses import dataclass
from pathlib import Path

import pytest

from grue import GrueRuntime, parse_grue
from grue.repl import LoadResult, ReplEvaluator, SaveResult, SavesResult
from grue.save import list_saves, load_game, save_game
from grue.sexpr import parse
from grue.values import readable

SOURCE = """
(world :player @PLAYER :name "SaveTestGame")
(room @LOBBY :description "A lobby" :properties (:lit true))
(room @VAULT :description "A vault" :properties (:lit true))
(object @PLAYER :location @LOBBY :properties (:person true))
(object @COIN :location @LOBBY :properties (:takeable true :shiny false))
(event tick :on-turn (effects (dequeue @tick) (success)))
"""


def _runtime():
    return GrueRuntime(parse_grue(SOURCE))


@pytest.fixture(autouse=True)
def _isolated_home(tmp_path, monkeypatch):
    """Redirect ~/.gnusto to a temp dir so tests never touch the real home."""
    monkeypatch.setattr(Path, "home", classmethod(lambda cls: tmp_path))


def test_save_load_roundtrip():
    rt = _runtime()
    # Mutate state: move the coin, flip a property, queue an event.
    rt.state.objects["@COIN"].location = "@VAULT"
    rt.state.objects["@COIN"].properties["shiny"] = True
    rt.state.objects["@PLAYER"].location = "@VAULT"
    rt.state.queues["tick"] = 3

    save_game(rt, "slot1")

    # Fresh runtime from the same world starts at defaults...
    rt2 = _runtime()
    assert rt2.state.objects["@COIN"].location == "@LOBBY"
    assert rt2.state.objects["@COIN"].properties.get("shiny") is False
    assert "tick" not in rt2.state.queues

    # ...and load restores the saved state.
    _history, _summaries, warnings = load_game(rt2, "slot1")
    assert warnings == []
    assert rt2.state.objects["@COIN"].location == "@VAULT"
    assert rt2.state.objects["@COIN"].properties["shiny"] is True
    assert rt2.state.objects["@PLAYER"].location == "@VAULT"
    assert rt2.state.queues.get("tick") == 3


def test_load_missing_slot_raises():
    rt = _runtime()
    with pytest.raises(FileNotFoundError):
        load_game(rt, "does-not-exist")


def test_list_saves_reports_slots():
    rt = _runtime()
    save_game(rt, "alpha")
    save_game(rt, "beta")
    slots = {slot for slot, _ts, _path in list_saves("SaveTestGame")}
    assert slots == {"alpha", "beta"}


def test_repl_save_load_commands():
    rt = _runtime()
    repl = ReplEvaluator(rt)

    # Mutate, then (save reptest) through the REPL.
    rt.state.objects["@COIN"].location = "@VAULT"
    save_res = repl.eval(parse("(save reptest)"))
    assert isinstance(save_res, SaveResult)
    assert "reptest" in save_res.path

    # (saves) lists it.
    saves_res = repl.eval(parse("(saves)"))
    assert isinstance(saves_res, SavesResult)
    assert any(slot == "reptest" for slot, _ts, _p in saves_res.saves)

    # A fresh runtime/REPL restores via (load reptest).
    rt2 = _runtime()
    repl2 = ReplEvaluator(rt2)
    assert rt2.state.objects["@COIN"].location == "@LOBBY"
    load_res = repl2.eval(parse("(load reptest)"))
    assert isinstance(load_res, LoadResult)
    assert rt2.state.objects["@COIN"].location == "@VAULT"


def test_repl_load_missing_reports_error():
    from grue.expr import EvalError

    repl = ReplEvaluator(_runtime())
    with pytest.raises(EvalError):
        repl.eval(parse("(load nope)"))


# --- Lossless round trip (docs/grue-semantics.md section 9, gnusto-24cf) -------

from grue.gmap import GrueMap
from grue.save import SAVE_VERSION, SaveError, decode_save, render_save
from grue.sexpr import Keyword, Symbol, entity
from grue.values import I64_MAX, I64_MIN, type_name, values_equal

GAMES = Path(__file__).parent.parent.parent / "games"


def same_value(a, b) -> bool:
    """Grue ``=``, plus the container type Python's ``==`` would blur."""
    return type_name(a) == type_name(b) and values_equal(a, b)


def assert_same_state(a: GrueRuntime, b: GrueRuntime) -> None:
    """Every location, every property value and the ordered queue are equal."""
    assert list(a.state.objects) == list(b.state.objects)
    for name, obj in a.state.objects.items():
        other = b.state.objects[name]
        assert same_value(obj.location, other.location), f"{name} location"
        assert list(obj.properties) == list(other.properties), f"{name} property keys"
        for key, value in obj.properties.items():
            assert same_value(value, other.properties[key]), f"{name} :{key}"
    # Queue order is semantic: it is the order events fire in.
    assert list(a.state.queues.items()) == list(b.state.queues.items())


def saved(rt: GrueRuntime, slot: str = "rt", **kw) -> str:
    return save_game(rt, slot, **kw).read_bytes().decode("utf-8")


# Property values of every type and edge case. Each is stored in a property of
# @zoo and must come back with the same Grue type and value.
ZOO = {
    "nothing": None,
    "yes": True,
    "no": False,
    "zero": 0,
    "neg": -7,
    "i64max": I64_MAX,
    "i64min": I64_MIN,
    "empty-str": "",
    "quoted": 'she said "hi" \\ bye',
    "multiline": "line one\nline two\n\nline four\n",
    "tabs": "a\tb\r\nc",
    "unicode": "caf\u00e9 \u2603 \u65e5\u672c\u8a9e \U0001f600",
    "semi": "; not a comment (nor a list) {nor a map}",
    "ws": "  leading and trailing  ",
    "kw": Keyword("open"),
    "kw-dashed": Keyword("on-turn?"),
    "sym": Symbol("high"),
    "sym-dashed": Symbol("set-timer!"),
    "ent": entity("@lamp"),
    "empty-list": [],
    "empty-map": GrueMap(),
    "kw-in-list": [Keyword("a"), Keyword("b")],
    "kw-led-list": [Keyword("a"), 1, Keyword("b"), 2],
    "kw-string-list": [Keyword("a"), ":a", "a", Symbol("a")],
    "nested": [1, [2, [None, [True, []]]], "x", GrueMap()],
    "map": GrueMap([(Keyword("a"), 1), (Keyword("b"), GrueMap([(Keyword("c"), [1, 2])]))]),
    "map-odd-keys": GrueMap(
        [
            (1, "int key"),
            ("s", "string key"),
            (Keyword("k"), "keyword key"),
            (Symbol("q"), "symbol key"),
            (entity("@lamp"), "entity key"),
            (None, "nil key"),
            (True, "bool key"),
            ([1, Keyword("x")], "list key"),
            (GrueMap([(Keyword("a"), 1)]), "map key"),
        ]
    ),
    "map-of-empties": GrueMap([(Keyword("l"), []), (Keyword("m"), GrueMap()), (Keyword("n"), None)]),
    "list-of-maps": [GrueMap([(Keyword("a"), None)]), GrueMap()],
}

ZOO_SOURCE = """
(world :player @player :name "Zoo")
(room @hall :description "Hall" :properties (:lit true))
(room @attic :description "Attic")
(object @player :location @hall :properties (:score 0 :moves 0))
(object @lamp :location @hall)
(object @zoo :location @attic :properties ({props}))
(object @limbo)
(event first :on-turn (effects (success)))
(event second :on-turn (effects (success)))
(event third :on-turn (effects (success)))
""".format(props=" ".join(f":{k} nil" for k in ZOO))


def zoo_runtime() -> GrueRuntime:
    rt = GrueRuntime(parse_grue(ZOO_SOURCE))
    rt.state.objects["@zoo"].properties.update(ZOO)
    return rt


def test_value_zoo_round_trips_exactly():
    rt = zoo_runtime()
    saved(rt, "zoo")
    rt2 = GrueRuntime(parse_grue(ZOO_SOURCE))
    _h, _s, warnings = load_game(rt2, "zoo")
    assert warnings == []
    loaded = rt2.state.objects["@zoo"].properties
    for key, value in ZOO.items():
        assert same_value(value, loaded[key]), key
    assert_same_state(rt, rt2)


def test_value_zoo_types_survive_not_just_equality():
    rt = zoo_runtime()
    saved(rt, "zoo")
    rt2 = GrueRuntime(parse_grue(ZOO_SOURCE))
    load_game(rt2, "zoo")
    p = rt2.state.objects["@zoo"].properties
    # The three known-lossy cases from the audit.
    assert p["kw-in-list"] == [Keyword("a"), Keyword("b")]
    assert all(isinstance(x, Keyword) for x in p["kw-in-list"])
    assert isinstance(p["empty-map"], GrueMap) and len(p["empty-map"]) == 0
    assert p["empty-list"] == [] and isinstance(p["empty-list"], list)
    assert isinstance(p["kw-led-list"], list) and not isinstance(p["kw-led-list"], GrueMap)
    # Keyword, string, symbol and entity with the same text stay four values.
    kinds = p["kw-string-list"]
    assert [type_name(x) for x in kinds] == ["keyword", "string", "string", "symbol"]
    assert type_name(p["ent"]) == "entity" and type_name(p["sym"]) == "symbol"
    # Booleans are not integers and zero is not nil.
    assert p["no"] is False and p["zero"] == 0 and type(p["zero"]) is int
    assert p["nothing"] is None
    assert p["i64max"] == I64_MAX and p["i64min"] == I64_MIN
    # Map insertion order is kept.
    assert [readable_key for readable_key in p["map"].keys()] == [Keyword("a"), Keyword("b")]
    assert rt2.state.objects["@limbo"].location is None
    assert type_name(rt2.state.objects["@lamp"].location) == "entity"


def test_save_load_save_is_byte_identical_for_the_zoo():
    rt = zoo_runtime()
    first = saved(rt, "one")
    rt2 = GrueRuntime(parse_grue(ZOO_SOURCE))
    load_game(rt2, "one")
    assert saved(rt2, "two") == first


def test_queue_order_and_countdowns_round_trip():
    rt = zoo_runtime()
    rt.state.queues.clear()
    rt.state.queues["third"] = None
    rt.state.queues["first"] = 5
    rt.state.queues["second"] = 1
    first = saved(rt, "q")
    rt2 = GrueRuntime(parse_grue(ZOO_SOURCE))
    rt2.state.queues["second"] = 9  # stale state is replaced, not merged
    load_game(rt2, "q")
    assert list(rt2.state.queues.items()) == [("third", None), ("first", 5), ("second", 1)]
    assert saved(rt2, "q2") == first


def test_score_and_moves_round_trip():
    rt = zoo_runtime()
    rt.state.objects["@player"].properties.update({"score": -12, "moves": 40})
    saved(rt, "sm")
    rt2 = GrueRuntime(parse_grue(ZOO_SOURCE))
    load_game(rt2, "sm")
    props = rt2.state.objects["@player"].properties
    assert props["score"] == -12 and props["moves"] == 40


def test_loading_replaces_state_rather_than_merging():
    rt = zoo_runtime()
    saved(rt, "r")
    rt2 = zoo_runtime()
    rt2.state.objects["@zoo"].properties["map"] = None
    rt2.state.objects["@lamp"].location = entity("@attic")
    load_game(rt2, "r")
    assert_same_state(rt, rt2)


@dataclass
class Turn:
    room: str
    player_command: str
    actions: list
    results: list
    narrative: str


def test_agent_history_and_summaries_round_trip():
    rt = zoo_runtime()
    turns = [
        Turn("@hall", 'say "hi"\nthere', ["examine @lamp", "go north"], ["Done.", "Blocked: ; {x}"], "You \u2603 see\nit."),
        Turn("@attic", "", [], [], ""),
    ]
    summaries = ['You found a "lamp".\n\nThen more.', "caf\u00e9"]
    first = saved(rt, "h", turn_history=turns, summaries=summaries)
    rt2 = GrueRuntime(parse_grue(ZOO_SOURCE))
    history, got_summaries, warnings = load_game(rt2, "h")
    assert warnings == []
    assert got_summaries == summaries
    assert len(history) == 2
    for turn, got in zip(turns, history):
        assert got == {
            "room": turn.room,
            "command": turn.player_command,
            "actions": turn.actions,
            "results": turn.results,
            "narrative": turn.narrative,
        }
    # Re-saving what came back gives the same bytes.
    again = [Turn(h["room"], h["command"], h["actions"], h["results"], h["narrative"]) for h in history]
    assert saved(rt2, "h2", turn_history=again, summaries=got_summaries) == first


def test_empty_agent_payload_is_omitted_and_loads_empty():
    rt = zoo_runtime()
    text = saved(rt, "e")
    assert ":history" not in text and ":summaries" not in text
    assert load_game(GrueRuntime(parse_grue(ZOO_SOURCE)), "e")[:2] == ([], [])


def test_save_file_is_a_single_readable_form_with_a_version():
    rt = zoo_runtime()
    text = saved(rt, "v")
    assert text.startswith("; Grue save file\n(save\n  :version %d\n" % SAVE_VERSION)
    data = decode_save(text)
    assert data.version == SAVE_VERSION and data.game == "Zoo"
    assert list(data.objects) == sorted(rt.state.objects)
    # The text depends only on the state: no timestamps.
    assert saved(rt, "v2") == text


def test_save_is_utf8_whatever_the_locale(tmp_path):
    rt = zoo_runtime()
    path = save_game(rt, "u")
    raw = path.read_bytes()
    assert "caf\u00e9".encode("utf-8") in raw and b"\r\n" not in raw


@pytest.mark.parametrize(
    "bad, fragment",
    [
        (1.5, "float"),
        (2**63, "64-bit"),
        (-(2**63) - 1, "64-bit"),
        (Symbol("nil"), "does not read back"),
        (Symbol("has space"), "does not read back"),
        (Keyword("has space"), "does not read back"),
        (entity("@has space"), "does not read back"),
        ([1, 2.5], "float"),
        (GrueMap([(Keyword("a"), object())]), "object"),
    ],
)
def test_an_unstorable_value_is_refused_and_nothing_is_written(bad, fragment):
    rt = zoo_runtime()
    rt.state.objects["@zoo"].properties["nothing"] = bad
    with pytest.raises(SaveError, match=fragment):
        save_game(rt, "bad")
    assert not any(slot == "bad" for slot, _t, _p in list_saves("Zoo"))


def test_functions_and_effects_are_refused():
    from grue.effects import Move

    rt = zoo_runtime()
    rt.state.objects["@zoo"].properties["nothing"] = Move(entity("@lamp"), entity("@attic"))
    with pytest.raises(SaveError, match="effect"):
        save_game(rt, "bad")


def _write(rt, slot, text):
    from grue.save import get_save_path

    get_save_path(rt.world.name, slot).write_bytes(text.encode("utf-8"))


@pytest.mark.parametrize(
    "text, fragment",
    [
        ("(save :version 1 :game \"Zoo\" :objects () :queues ())", "version"),
        ("(save :game \"Zoo\" :objects () :queues ())", "missing field :version"),
        ("(world)", r"expected \(save"),
        ("(save :version 2 :game \"Zoo\" :objects () :queues () :bogus 1)", "unknown field"),
        ("(save :version 2 :game \"Zoo\" :objects ((@lamp :location @hall)) :queues ())", "missing field :properties"),
        ("(save :version 2 :game \"Zoo\" :objects ((@lamp :location \"x\" :properties {})) :queues ())", "entity"),
        ("(save :version 2 :game \"Zoo\" :objects ((@lamp :location nil :properties (:a 1))) :queues ())", "map"),
        ("(save :version 2 :game \"Zoo\" :objects () :queues ((\"first\" 1.5)))", "Invalid save file"),
        ("(save :version 2 :game \"Zoo\" :objects () :queues ((\"first\" \"soon\")))", "integer"),
        ("(save :version 2 :game \"Zoo\" :objects () :queues ()) (save)", "exactly one"),
        ("(save :version 2", "Invalid save file"),
    ],
)
def test_bad_save_files_are_rejected_without_touching_the_game(text, fragment):
    rt = zoo_runtime()
    _write(rt, "bad", text)
    rt.state.objects["@lamp"].location = entity("@attic")
    with pytest.raises(SaveError, match=fragment):
        load_game(rt, "bad")
    assert rt.state.objects["@lamp"].location == "@attic"


def test_unknown_objects_and_events_load_with_warnings():
    rt = zoo_runtime()
    text = render_save(rt).replace("(@lamp ", "(@ghost :location nil :properties {})\n    (@lamp ", 1)
    text = text.replace("  :queues (\n", '  :queues (\n    ("nope" 2)\n', 1)
    _write(rt, "w", text)
    _h, _s, warnings = load_game(rt, "w")
    assert any("@ghost" in w for w in warnings) and any("nope" in w for w in warnings)


# --- A played state of every game with tests -----------------------------------

# Each script is a few real actions: (do ...) / (go ...) in the REPL's own
# syntax, and (wait N) which runs the event loop N turns.
PLAYED = {
    "mini": ["(do @key :take)", "(do @door :open)", "(go east)", "(do @gem :take)"],
    "testgame": [
        "(do @key :take)",
        "(do @cell-door :unlock)",
        "(do @cell-door :open)",
        "(go north)",
        "(wait 2)",
    ],
    "zork1": [
        "(do @mailbox :open)",
        "(do @leaflet :take)",
        "(do @leaflet :read)",
        "(go north)",
        "(go east)",
        "(wait 3)",
    ],
    "lurkinghorror": [
        "(do @pc :turn-on)",
        '(do @pc :login "xyzzy")',
        '(do @pc :password "plugh")',
        "(do @menu-box :click)",
        "(wait 2)",
        "(go south)",
        "(go west)",
        "(do @refrigerator :open)",
        "(do @carton :take)",
        "(do @microwave :open)",
        "(do @carton :put @microwave)",
        "(do @microwave :set-timer 300)",
        "(do @microwave :close)",
        "(do @microwave :start)",
        "(wait 4)",
    ],
}


def play(game: str):
    """A runtime after the real actions of PLAYED[game], and how many succeeded."""
    from grue.parser import load_grue
    from grue.repl import ActionDone, WaitResult

    rt = GrueRuntime(load_grue(GAMES / game))
    repl = ReplEvaluator(rt)
    done = 0
    for line in PLAYED[game]:
        result = repl.eval(parse(line))
        if isinstance(result, WaitResult):
            for _ in range(result.turns):
                rt.process_events()
        elif isinstance(result, ActionDone):
            done += 1
            rt.process_events()
    return rt, done


@pytest.mark.parametrize("game", sorted(PLAYED))
def test_played_state_round_trips_byte_identically(game):
    from grue.parser import load_grue

    rt, done = play(game)
    assert done >= 3, "the script should really play"
    pristine = GrueRuntime(load_grue(GAMES / game))
    assert render_save(rt) != render_save(pristine), "playing must change the state"

    first = saved(rt, "played")
    rt2 = GrueRuntime(load_grue(GAMES / game))
    _h, _s, warnings = load_game(rt2, "played")
    assert warnings == []
    assert_same_state(rt, rt2)
    assert saved(rt2, "played2") == first


@pytest.mark.parametrize("game", sorted(PLAYED))
def test_played_state_loads_into_a_dirty_runtime(game):
    """Loading into a runtime that has moved on gives the saved state."""
    from grue.parser import load_grue

    rt, _ = play(game)
    saved(rt, "played")
    other = GrueRuntime(load_grue(GAMES / game))
    other.state.objects[other.player_name].properties["moves"] = 999
    load_game(other, "played")
    assert_same_state(rt, other)


def test_zork1_played_state_keeps_the_event_queue():
    rt, _ = play("zork1")
    assert list(rt.state.queues) == ["grue-lurks", "endgame-watch"]
    rt2 = GrueRuntime(rt.world)
    rt2.state.queues.clear()
    saved(rt, "z")
    load_game(rt2, "z")
    assert list(rt2.state.queues.items()) == list(rt.state.queues.items())


def test_repl_load_of_a_bad_save_is_an_eval_error():
    from grue.expr import EvalError

    rt = zoo_runtime()
    _write(rt, "old", '(save :version 1 :game "Zoo")')
    with pytest.raises(EvalError, match="version"):
        ReplEvaluator(rt).eval(parse("(load old)"))
