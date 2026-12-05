#!/usr/bin/env python3
"""Cross-implementation fixtures for the `gnusto` crate (gnusto-375f).

For every game under ``games/`` this plays scripted scenarios through the real
Python runtime and the real ``gnusto`` agent code, and records, per step, what
the harness derived from it:

    state          ``GameState`` as JSON (``ObjectInfo.properties`` dropped)
    context        ``GameState.to_context_string()``
    room_block     ``block_to_dict(build_room_block(...))``
    scene          ``build_scene_context(...)``
    blocks         ``_blocks_from_results`` as ``block_to_dict`` JSON
    text           ``_blocks_to_text`` of those blocks
    result_text    the LLM-facing result string of ``_eval_and_format``
    knowledge      the ``KnowledgeGraph`` query outputs after ``observe_turn``

and writes ``crates/gnusto/tests/fixtures/<game>.json``, which the ``gnusto``
conformance test replays through the Rust crate and diffs. The directory is
gitignored; ``scripts/check`` regenerates it.

Scenarios, per game:

* one per ``(test ...)`` of every ``*.test.grue``: the test's setup effects and
  its ``do`` / ``go`` / ``wait`` steps, as the golden trace recorded them
  (``until`` loops and ``run`` lists included, as executed), replayed the way
  the agent plays: events fire after every action.
* a walkthrough (``walkthrough/complete.grue`` for the Lurking Horror, a short
  hand-written one for the other games), and the initial state.

After the steps of a scenario with examinable things, ``examine`` probes run on
what is visible (to reach the examine-focus rule), and a ``look`` is taken.

Two things in Python are unstable or broken and are normalised here, so the
fixtures are deterministic (the Rust crate does the normalised thing):

* ``get_game_state`` builds the inventory from a ``set``, whose order depends on
  the process's hash seed: the inventory is taken in definition order.
* ``get_object_description`` returns ``None`` for an object with no
  ``:description``, which the context prints as ``None`` and which crashes
  ``KnowledgeGraph.search``: it is taken as ``""``.
"""

from __future__ import annotations

import json
import os
import re
import sys
from dataclasses import asdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "src"))
os.chdir(ROOT)

import gnusto.state as gstate  # noqa: E402
from grue import load_grue  # noqa: E402
from grue.repl import ReplEvaluator  # noqa: E402
from grue.runtime import GrueRuntime  # noqa: E402
from grue.sexpr import Keyword, SList, Symbol, parse, parse_all, to_string  # noqa: E402
from grue.test.cli import find_test_files  # noqa: E402
from grue.test.dsl import run_tests  # noqa: E402
from gnusto.agent import GameSession  # noqa: E402
from gnusto.knowledge import KnowledgeGraph  # noqa: E402
from gnusto.llm import ActionRequest  # noqa: E402
from gnusto.render import build_room_block, build_scene_context  # noqa: E402
from gnusto.web import block_to_dict  # noqa: E402

FIXTURES = ROOT / "crates/gnusto/tests/fixtures"
MAX_WAIT = 10  # `(wait N)` becomes at most this many wait steps
MAX_PROBES = 3  # examine probes per scenario


# --- normalisation of unstable Python ----------------------------------------


class _OrderedSet(dict):
    """A `set` that keeps insertion order, for the state module's inventory."""

    def __init__(self, items=()):
        super().__init__((i, None) for i in items)

    def add(self, item):
        self[item] = None

    def __or__(self, other):
        return _OrderedSet([*self, *other])


gstate.set = _OrderedSet  # shadows the builtin inside gnusto.state only

_orig_description = GrueRuntime.get_object_description


def _description(self, obj_name):
    return _orig_description(self, obj_name) or ""


GrueRuntime.get_object_description = _description


# --- engine error text ----------------------------------------------------------

# The runtime's error messages are free text (Python's exception wording); the
# conformance contract compares error *kinds* (docs/conformance.md), so the
# message after `[game error] ` is masked in every compared string, here and in
# the Rust test.
_ERROR_TEXT = re.compile(r"\[game error\] [^\n]*?( \(error\))?(?=\n|$)")


def mask_errors(value):
    if isinstance(value, str):
        return _ERROR_TEXT.sub(lambda m: "[game error] <message>" + (m.group(1) or ""), value)
    if isinstance(value, list):
        return [mask_errors(v) for v in value]
    if isinstance(value, dict):
        return {k: mask_errors(v) for k, v in value.items()}
    return value


# --- steps --------------------------------------------------------------------


def _arg(item):
    """An action argument as the agent's string, or None if not representable."""
    if isinstance(item, Symbol):
        return item.name
    if isinstance(item, bool):
        return None
    if isinstance(item, int):
        return str(item)
    if isinstance(item, str):
        return item
    return None


def to_steps(kind: str, form) -> list[dict]:
    """The scenario steps for one recorded form (usually zero or one)."""
    if kind in ("setup", "effect"):
        return [{"op": "effect", "form": to_string(form)}]
    items = list(form.items)
    if kind == "do":
        if len(items) < 3 or not isinstance(items[1], Symbol) or not isinstance(
            items[2], Keyword
        ):
            return []
        args = [_arg(a) for a in items[3:]]
        if any(a is None for a in args):
            return []
        return [{"op": "do", "target": items[1].name, "verb": items[2].name, "args": args}]
    if kind == "go":
        direction = None
        rest = items[1:]
        if len(rest) == 1 and isinstance(rest[0], (Symbol, str)):
            direction = _arg(rest[0])
        else:
            for i, it in enumerate(rest[:-1]):
                if isinstance(it, Keyword) and it.name == "direction":
                    direction = _arg(rest[i + 1])
        return [{"op": "go", "direction": direction}] if direction else []
    if kind in ("wait", "advance"):
        n = items[1] if len(items) > 1 and isinstance(items[1], int) else 1
        return [{"op": "wait"}] * max(1, min(n, MAX_WAIT))
    return []


class Recorder:
    """Quacks like the test runner's tracer; collects each test's steps."""

    def __init__(self):
        self.tests: list[tuple[str, list[dict]]] = []
        self.current: list[dict] = []
        self.name = ""
        self.at = None
        self.iter = None

    def begin_test(self, name):
        self.name, self.current = name, []

    def attach(self, runtime):
        pass

    def record(self, kind, form=None, **fields):
        if kind in ("setup", "effect", "do", "go", "wait", "advance") and form is not None:
            self.current.extend(to_steps(kind, form))

    def end_test(self, passed, failures, error):
        self.tests.append((self.name, self.current))


def forms_to_steps(source: str) -> list[dict]:
    steps = []
    for form in parse_all(source):
        if isinstance(form, SList) and form.items and isinstance(form[0], Symbol):
            steps.extend(to_steps(form[0].name, form))
    return steps


WALKTHROUGHS = {
    "zork1": """
        (do @mailbox :open) (do @leaflet :take) (do @leaflet :read) (go south) (go east)
        (do @window :open) (go west) (go kitchen) (do @sack :take) (do @sack :open)
        (do @bottle :take) (go west) (do @lamp :take) (do @lamp :turn-on)
        (do @rug :move) (do @trap-door :open) (go down) (wait) (go north) (do @elvish-sword :take)
    """,
    "testgame": """
        (do @key :take) (do @cell-door :unlock @key) (do @cell-door :open) (go west)
        (go east) (go south) (do @guard :talk) (go north) (go up) (do @gloves :take)
        (do @hot-lever :pull) (go down) (go east) (go down) (do @orb :take) (go up) (go west)
        (go north) (go south)
    """,
    "mini": """
        (do @key :take) (do @door :open) (go east) (do @gem :take) (do @gem :drop) (go west)
    """,
}


# --- the Python side of a step ---------------------------------------------------


_worlds: dict[Path, object] = {}


def make_session(game_dir: Path):
    if game_dir not in _worlds:  # loading dominates; the world is not mutated
        _worlds[game_dir] = load_grue(str(game_dir))
    runtime = GrueRuntime(_worlds[game_dir])
    sess = GameSession.__new__(GameSession)
    sess.runtime = runtime
    sess.evaluator = ReplEvaluator(runtime)
    sess.game_dir = game_dir
    sess.knowledge = KnowledgeGraph()
    sess.debug = False
    return sess


def state_json(state) -> dict:
    d = asdict(state)

    def strip(objs):
        for o in objs:
            o.pop("properties", None)
            strip(o["contents"])

    for key in ("visible_objects", "inventory", "known_entities"):
        strip(d[key])
    return d


def summarize(action: ActionRequest) -> str:
    return GameSession._summarize_action(None, action)


def kg_outputs(kg: KnowledgeGraph, state, full: bool) -> dict:
    out = {
        "map": kg.map_summary(),
        "entities": kg.entities_summary(),
        "history": kg.history(),
        "recall_room": kg.recall(state.room),
        "history_room": kg.history(room_id=state.room),
        "search_room": kg.search(state.room_name.split()[0] if state.room_name else "x"),
        "search_the": kg.search("the"),
    }
    shown = [o.id for o in state.visible_objects[:2]] + [o.id for o in state.inventory[:1]]
    out["recall_entities"] = {e: kg.recall(e) for e in shown}
    if full:
        out["recall_all"] = {n: kg.recall(n) for n in kg.nodes}
        out["history_all"] = {n: kg.history(entity_id=n) for n in kg.nodes}
        out["history_rooms"] = {
            n: kg.history(room_id=n) for n, k in kg.nodes.items() if k.kind == "room"
        }
        out["search_all"] = {
            w: kg.search(w) for w in ("key", "door", "you", "turn", "@", "xyzzy-no-match")
        }
        out["recall_unknown"] = kg.recall("@nothing-here")
    return out


def observe(sess, command, summary, result, blocks, full=False) -> dict:
    """The expectation after a step: state, pictures, knowledge."""
    state = sess.get_state()
    room = build_room_block(state, sess.runtime, sess.game_dir)
    scene = build_scene_context(state, sess.runtime, sess.game_dir)
    sess.knowledge.observe_turn(
        state=state,
        command=command,
        actions=[summary] if summary is not None else [],
        results=[result] if summary is not None else [],
        blocks=blocks,
    )
    return {
        "state": state_json(state),
        "context": state.to_context_string(),
        "room_block": block_to_dict(room),
        "scene": scene,
        "knowledge": kg_outputs(sess.knowledge, state, full),
    }


def play(sess, step: dict) -> dict:
    """Plays one step; returns the step with its expectation."""
    op = step["op"]
    out = dict(step)
    if op == "effect":
        try:
            sess.evaluator.eval(parse(step["form"]))
            out["error"] = False
        except Exception:
            out["error"] = True
        return out
    if op == "observe":
        out["expect"] = observe(sess, None, None, None, [])
        return out
    if op == "look":
        action = ActionRequest(tool="look")
        summary = "look"
        blocks = [build_room_block(sess.get_state(), sess.runtime, sess.game_dir)]
        result = "You look around."
        out["command"], out["summary"] = "look", summary
        expect = observe(sess, "look", summary, result, blocks)
        expect["blocks"] = [block_to_dict(b) for b in blocks]
        out["expect"] = expect
        return out
    if op == "do":
        action = ActionRequest(
            tool="do_action", target=step["target"], verb=step["verb"], args=list(step["args"])
        )
    elif op == "go":
        action = ActionRequest(tool="move", direction=step["direction"])
    else:
        action = ActionRequest(tool="wait")
    summary = summarize(action)
    command = f"please {summary}"
    out["command"], out["summary"] = command, summary
    # As `process_input` does: execute, then derive blocks (so the focus rule
    # reads the state after the action).
    raw, result = sess._execute_action(action)
    blocks = sess._blocks_from_results(raw, action)
    expect = observe(sess, command, summary, result, blocks)
    expect["blocks"] = [block_to_dict(b) for b in blocks]
    expect["text"] = sess._blocks_to_text(blocks)
    expect["result_text"] = result
    out["expect"] = expect
    return out


def probes(sess) -> list[dict]:
    state = sess.get_state()
    things = [o.id for o in state.visible_objects[:MAX_PROBES]]
    things += [o.id for o in state.inventory[:1]]
    return [
        {"op": "do", "target": t, "verb": v, "args": []}
        for t in things
        for v in ("examine",)
    ]


def run_scenario(game_dir: Path, name: str, steps: list[dict]) -> dict:
    sess = make_session(game_dir)
    played = [play(sess, {"op": "observe"})]
    saw_action = False
    pending_observe = False
    for step in steps:
        if step["op"] != "effect" and pending_observe:
            played.append(play(sess, {"op": "observe"}))
            pending_observe = False
        if step["op"] == "effect":
            pending_observe = True
        else:
            saw_action = True
        played.append(play(sess, step))
    if pending_observe:
        played.append(play(sess, {"op": "observe"}))
    for probe in probes(sess):
        played.append(play(sess, probe))
    played.append(play(sess, {"op": "look"}))
    last = played[-1]
    # The final look also carries the full knowledge dump.
    state = sess.get_state()
    last["expect"]["knowledge"] = kg_outputs(sess.knowledge, state, True)
    for step in played:
        if "expect" in step:
            step["expect"] = mask_errors(step["expect"])
    return {"name": name, "steps": played}


# --- discovery ------------------------------------------------------------------


def game_dirs() -> list[Path]:
    return sorted(
        d for d in (ROOT / "games").iterdir() if d.is_dir() and list(d.glob("*.grue"))
    )


def scenarios_for(game_dir: Path) -> list[tuple[str, list[dict]]]:
    found: list[tuple[str, list[dict]]] = [("initial", [])]
    for world_path, test_path in sorted(find_test_files(["games"]), key=lambda p: str(p[1])):
        if Path(world_path).resolve() != game_dir:
            continue
        rec = Recorder()
        run_tests(world_path, test_path, tracer=rec)
        for name, steps in rec.tests:
            found.append((f"{Path(test_path).name}: {name}", steps))
    if game_dir.name == "lurkinghorror":
        source = (game_dir / "walkthrough/complete.grue").read_text()
        found.append(("walkthrough/complete.grue", forms_to_steps(source)))
    elif game_dir.name in WALKTHROUGHS:
        found.append(("walkthrough", forms_to_steps(WALKTHROUGHS[game_dir.name])))
    return found


def count_outputs(expect: dict) -> int:
    """Compared values: each field, with `knowledge` counted per query."""
    return len(expect) - 1 + len(expect["knowledge"])


def main() -> int:
    import shutil

    shutil.rmtree(FIXTURES, ignore_errors=True)
    FIXTURES.mkdir(parents=True)
    for game_dir in game_dirs():
        scenarios = [run_scenario(game_dir, n, s) for n, s in scenarios_for(game_dir)]
        outputs = sum(count_outputs(st["expect"]) for s in scenarios for st in s["steps"] if "expect" in st)
        doc = {"game": str(game_dir.relative_to(ROOT)), "outputs": outputs, "scenarios": scenarios}
        (FIXTURES / f"{game_dir.name}.json").write_text(
            json.dumps(doc, sort_keys=True, ensure_ascii=False, separators=(",", ":")) + "\n"
        )
        steps = sum(len(s["steps"]) for s in scenarios)
        expects = sum(1 for s in scenarios for st in s["steps"] if "expect" in st)
        print(
            f"{game_dir.name}: {len(scenarios)} scenarios, {steps} steps, "
            f"{expects} expectations, {outputs} outputs"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
