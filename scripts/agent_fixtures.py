#!/usr/bin/env python3
"""Cross-implementation fixtures for the parse-only agent loop (gnusto-f8c3).

For every game this plays scripted multi-turn sessions through the real Python
``GameSession`` and the real runtime, with only the model stubbed: the stub is
``litellm.completion`` itself, so what is recorded is exactly what the model
would have been sent (system prompt, messages, ``response_format``,
temperature, ``max_tokens``), and the scripted replies go through the real
``LLMClient`` parsing. Per player command it records:

    calls       every model call: its request, and the reply (or error)
    blocks      what ``on_blocks`` was called with, call by call (``block_to_dict``)
    text, results   what ``process_input`` returned
    last_turn, history_len, summaries   the session's memory
    context     the state the model would be shown next
    knowledge   the knowledge graph's query answers

and writes ``crates/gnusto/tests/session-fixtures/<game>.json``, which the
``gnusto`` ``sessions`` test replays through the Rust ``GameSession``: its
scripted backend answers each request with the recorded reply and requires the
request to equal Python's, byte for byte.

Sessions, per game:

* ``walkthrough``: the game's walkthrough (cycled to 48 actions), cut into
  commands of 1-4 actions, each answered in one of three styles (a batch then
  an empty ``needs_player_input`` reply, a final batch, one action per reply).
  48 actions overflow the 25-action memory, so the oldest turns are summarized
  (first by the model, then the model fails and the fallback is used).
* ``specials``: ``look`` in its three forms, a bare wait and a qualified wait,
  a blocked action the model repeats, the knowledge queries, an unknown tool, a
  reply in a code fence after a ``<think>`` block, non-JSON, a model that never
  yields (``max_iterations``), non-ASCII action arguments, then ``/hint``.
* ``ending``: a scenario of the game's tests that kills or wins (setup effects,
  then one batch with actions to spare after the fatal one), then a command
  that must be refused.
* ``local``: the first commands of the walkthrough with an ``api_base`` (json
  object mode, ``/no_think``), on the small games.

Two things differ on purpose and are normalised by the Rust test:

* engine error wording is masked, as in ``harness_fixtures.py``;
* a message with no text is sent as ``(no output)`` (the Rust side);
  everything else is byte-identical.

Run after ``harness_fixtures.py`` (it shares its normalisation of Python's
unstable inventory order and ``None`` descriptions).
"""

from __future__ import annotations

import json
import os
import sys
from dataclasses import asdict
from pathlib import Path
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "src"))
sys.path.insert(0, str(ROOT / "scripts"))
os.chdir(ROOT)
# The client reads the token at construction; the fixtures must not depend on it.
os.environ.pop("ANTHROPIC_OAUTH_TOKEN", None)
os.environ.pop("GRUE_HINT_MODEL", None)

import harness_fixtures as hf  # noqa: E402  (normalises Python's unstable bits)
import litellm  # noqa: E402
from grue.sexpr import parse  # noqa: E402
from gnusto.agent import GameSession  # noqa: E402
from gnusto.commands import handle_command  # noqa: E402
from gnusto.llm import AGENT_RESPONSE_SCHEMA, LLMConfig  # noqa: E402
from gnusto.web import block_to_dict  # noqa: E402

FIXTURES = ROOT / "crates/gnusto/tests/session-fixtures"
LOCAL_API_BASE = "http://localhost:8800/v1"
WALK_ACTIONS = 48
SMALL_GAMES = ("mini", "testgame")


# --- the stubbed model ---------------------------------------------------------


class StubModel:
    """``litellm.completion``: answers from a script and records the request."""

    def __init__(self):
        self.replies: list = []
        self.chat_replies: list = []
        self.calls: list[dict] = []
        self.summaries = 0

    def begin(self, replies):
        self.replies = list(replies)
        self.calls = []

    def __call__(self, **kwargs):
        structured = "response_format" in kwargs
        fmt = kwargs.get("response_format")
        if fmt is None:
            fmt_json = "text"
        elif fmt["type"] == "json_object":
            fmt_json = "json_object"
        else:
            js = fmt["json_schema"]
            assert js["strict"] is True and js["schema"] == AGENT_RESPONSE_SCHEMA
            fmt_json = "schema:" + js["name"]
        messages = kwargs["messages"]
        assert messages[0]["role"] == "system"
        call = {
            "kind": "structured" if structured else "chat",
            "request": {
                "messages": [{"role": m["role"], "content": m["content"]} for m in messages],
                "temperature": str(kwargs["temperature"]),
                "max_tokens": kwargs["max_tokens"],
                "format": fmt_json,
            },
        }
        assert set(kwargs) <= {
            "model", "messages", "temperature", "max_tokens", "response_format", "api_base",
        }, kwargs.keys()
        self.calls.append(call)
        if structured:
            # A model with nothing more to say hands back to the player.
            reply = self.replies.pop(0) if self.replies else R([], True)
        elif self.chat_replies:
            reply = self.chat_replies.pop(0)
        else:
            self.summaries += 1
            reply = f"Summary number {self.summaries}."
        if isinstance(reply, Exception):
            call["reply"] = {"error": str(reply)}
            raise reply
        call["reply"] = {"text": reply}
        return SimpleNamespace(choices=[SimpleNamespace(message=SimpleNamespace(content=reply))])


STUB = StubModel()
litellm.completion = STUB


def R(actions, needs=False) -> str:
    return json.dumps({"actions": actions, "needs_player_input": needs})


# --- plans ---------------------------------------------------------------------


def action_of(step: dict) -> dict:
    if step["op"] == "do":
        return {"tool": "do_action", "target": step["target"], "verb": step["verb"], "args": step["args"]}
    if step["op"] == "go":
        return {"tool": "move", "direction": step["direction"]}
    return {"tool": "wait"}


def words_of(step: dict) -> str:
    if step["op"] == "do":
        return f"{step['verb']} {step['target']}"
    if step["op"] == "go":
        return f"go {step['direction']}"
    return "wait"


def walk_steps(game_dir: Path) -> list[dict]:
    if game_dir.name == "lurkinghorror":
        source = (game_dir / "walkthrough/complete.grue").read_text()
    else:
        source = hf.WALKTHROUGHS[game_dir.name]
    return [s for s in hf.forms_to_steps(source) if s["op"] != "effect"]


def walkthrough_commands(steps: list[dict], n_actions: int) -> list[dict]:
    cycled = [steps[i % len(steps)] for i in range(n_actions)]
    sizes = [1, 3, 2, 1, 4, 2]
    styles = ["batch", "final", "stepwise"]
    commands, i, k = [], 0, 0
    while i < n_actions:
        chunk = cycled[i : i + sizes[k % len(sizes)]]
        actions = [action_of(s) for s in chunk]
        style = styles[k % 3]
        if style == "batch":
            replies = [R(actions, False), R([], True)]
        elif style == "final":
            replies = [R(actions, True)]
        else:
            replies = [R([a], False) for a in actions[:-1]] + [R([actions[-1]], True)]
        commands.append(
            {"input": "please " + " and ".join(words_of(s) for s in chunk), "replies": replies}
        )
        i += len(chunk)
        k += 1
    return commands


def specials_commands(state) -> list[dict]:
    room = state.room
    thing = state.visible_objects[0].id if state.visible_objects else "@nothing-here"
    do = lambda target, verb, args=(): {  # noqa: E731
        "tool": "do_action", "target": target, "verb": verb, "args": list(args)
    }
    c = lambda text, replies, **kw: {"input": text, "replies": replies, **kw}  # noqa: E731
    return [
        c("look around", [R([{"tool": "look"}])]),
        c("look at the room", [R([do(room, "examine")])]),
        c("look", [R([{"tool": "do_action", "verb": "Look"}, {"tool": "wait"}])]),
        c("wait", [R([{"tool": "wait"}]), R([{"tool": "wait"}])]),
        c(
            "wait until something happens",
            [R([{"tool": "wait"}]), R([{"tool": "wait"}]), R([{"tool": "wait"}], True)],
        ),
        c(
            "frobnicate the thing",
            [R([do(thing, "frobnicate-xyz"), do(thing, "examine")])] * 3,
        ),
        c(
            "what do I know",
            [
                R(
                    [
                        {"tool": "recall", "target": thing},
                        {"tool": "map"},
                        {"tool": "history"},
                        {"tool": "history", "target": room},
                        {"tool": "history", "target": thing},
                        {"tool": "search", "target": "the"},
                        {"tool": "recall"},
                    ],
                    True,
                )
            ],
        ),
        c(
            "do odd things",
            [
                R(
                    [
                        {"tool": "dance"},
                        {"tool": "move"},
                        {"tool": "do_action", "target": thing},
                        {"tool": "do_action", "target": thing, "verb": "examine", "args": None},
                    ],
                    True,
                )
            ],
        ),
        c(
            "fenced reply",
            [
                "<think>I should look.</think>\n```json\n"
                + R([{"tool": "look"}, do(thing, "examine")], True)
                + "\n```"
            ],
        ),
        c("garbled reply", ["I think you should go north."]),
        c("missing needs_player_input", ['{"actions": [{"tool": "wait"}]}']),
        c("say something odd", [R([do(thing, "say", ["héllo \"there\" 😀", "-5", "7", "x y"])])]),
        c("examine it forever", [R([do(thing, "examine")])] * 12),
        c("examine it a few times", [R([do(thing, "examine")])] * 5, max_iterations=3),
        {"hint": True},
    ]


def ending_plan(game_dir: Path):
    """(setup forms, actions, how) of the first test scenario that ends the game.

    Only scenarios whose setup comes before every action, so the setup can be
    applied once and the actions sent as one batch."""
    for name, steps in hf.scenarios_for(game_dir):
        lead = []
        while steps and steps[0]["op"] == "effect":
            lead.append(steps[0]["form"])
            steps = steps[1:]
        if not steps or any(s["op"] == "effect" for s in steps):
            continue
        sess = hf.make_session(game_dir)
        try:
            for form in lead:
                sess.evaluator.eval(parse(form))
        except Exception:
            continue
        for n, step in enumerate(steps, 1):
            from gnusto.llm import ActionRequest

            if step["op"] == "do":
                a = ActionRequest(tool="do_action", target=step["target"], verb=step["verb"], args=list(step["args"]))
            elif step["op"] == "go":
                a = ActionRequest(tool="move", direction=step["direction"])
            else:
                a = ActionRequest(tool="wait")
            sess._execute_action(a)
            how = sess._end_state()
            if how:
                return name, lead, steps[:n], how
    return None


# --- running a session -----------------------------------------------------------


def run_command(sess, spec: dict) -> dict:
    STUB.begin(spec["replies"])
    emitted: list = []
    max_iterations = spec.get("max_iterations", 10)
    text, results = sess.process_input(
        spec["input"],
        max_iterations=max_iterations,
        on_blocks=lambda bs: emitted.append([block_to_dict(b) for b in bs]),
    )
    state = sess.get_state()
    return {
        "command": spec["input"],
        "max_iterations": max_iterations,
        "calls": STUB.calls,
        "blocks": emitted,
        "text": text,
        "results": results,
        "last_turn": asdict(sess.turn_history[-1]) if sess.turn_history else None,
        "history_len": len(sess.turn_history),
        "summaries": list(sess.summaries),
        "context": state.to_context_string(),
        "knowledge": hf.kg_outputs(sess.knowledge, state, False),
    }


def run_hint(sess, game_dir: Path) -> dict:
    STUB.begin([])
    STUB.chat_replies = ["  1. Try the door.\n2. Look closer.  "]
    result = handle_command("/hint", sess, game_dir)
    return {
        "hint": [b.text for b in result.blocks],
        "calls": STUB.calls,
    }


def new_session(game_dir: Path, local: bool):
    config = (
        LLMConfig(model="openai/mlx-community/Qwen3-4B-4bit", api_base=LOCAL_API_BASE)
        if local
        else LLMConfig()
    )
    return GameSession.from_game_file(str(game_dir), llm_config=config)


def run_session(game_dir: Path, name: str, plan, setup=(), local=False, summaries=()) -> dict:
    sess = new_session(game_dir, local)
    STUB.chat_replies = list(summaries)
    STUB.summaries = 0
    for form in setup:
        sess.evaluator.eval(parse(form))
    events: list[dict] = []
    if setup:
        events.append({"setup": list(setup)})
    for spec in plan(sess):
        if spec.get("hint"):
            events.append(run_hint(sess, game_dir))
        else:
            events.append(run_command(sess, spec))
    # The last command also carries the full knowledge dump.
    last = next(e for e in reversed(events) if "command" in e)
    last["knowledge"] = hf.kg_outputs(sess.knowledge, sess.get_state(), True)
    return {"name": name, "local": local, "events": hf.mask_errors(events)}


def sessions_for(game_dir: Path) -> list[dict]:
    steps = walk_steps(game_dir)
    out = []
    walk = walkthrough_commands(steps, WALK_ACTIONS)
    # The model's first summary is padded (the client strips it); the second
    # summary call fails, so the memory falls back to the commands; later ones
    # get the stub's numbered default.
    summaries = ["  You explored a little.  ", RuntimeError("model down")]
    out.append(run_session(game_dir, "walkthrough", lambda sess: walk, summaries=summaries))
    out.append(run_session(game_dir, "specials", lambda sess: specials_commands(sess.get_state())))
    plan = ending_plan(game_dir)
    if plan:
        scenario, lead, actions, how = plan
        batch = [action_of(s) for s in actions] + [{"tool": "wait"}, {"tool": "wait"}]
        commands = [
            {"input": f"ending: {scenario}", "replies": [R(batch, False), R([{"tool": "look"}], True)]},
            {"input": "look", "replies": [R([{"tool": "look"}], True)]},
        ]
        out.append(run_session(game_dir, f"ending-{how}", lambda sess: commands, setup=lead))
    if game_dir.name in SMALL_GAMES:
        out.append(run_session(game_dir, "local", lambda sess: walkthrough_commands(steps, 8)[:3], local=True))
    return out


def count(doc: dict) -> dict:
    commands = prompts = 0
    for s in doc["sessions"]:
        for e in s["events"]:
            commands += "command" in e
            prompts += len(e.get("calls", []))
    return {"sessions": len(doc["sessions"]), "commands": commands, "prompts": prompts}


def main() -> int:
    import shutil

    shutil.rmtree(FIXTURES, ignore_errors=True)
    FIXTURES.mkdir(parents=True)
    for game_dir in hf.game_dirs():
        doc = {
            "game": str(game_dir.relative_to(ROOT)),
            "schema": AGENT_RESPONSE_SCHEMA,
            # As written, key order and all: the file is saved with sorted keys, but a model fills a
            # schema in the order it lists the properties (gnusto-7107).
            "schema_text": json.dumps(AGENT_RESPONSE_SCHEMA, separators=(",", ":"), ensure_ascii=False),
            "sessions": sessions_for(game_dir),
        }
        doc["counts"] = count(doc)
        (FIXTURES / f"{game_dir.name}.json").write_text(
            json.dumps(doc, sort_keys=True, ensure_ascii=False, separators=(",", ":")) + "\n"
        )
        print(f"{game_dir.name}: {doc['counts']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
