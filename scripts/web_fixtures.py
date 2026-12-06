#!/usr/bin/env python3
"""Cross-implementation fixtures for the web server (gnusto-54d5).

Drives Python's FastAPI app (`gnusto.web.create_app`, through Starlette's
``TestClient``) with the model stubbed (``litellm.completion``, as in
``agent_fixtures.py``) and records, per case:

    http        every response of a list of GET requests: status,
                content-type, the redirect target, and the body (or its length
                and hash when it is large)
    sessions    scripted WebSocket sessions: each client message, the model
                requests the turn made (and the scripted replies), and every
                text frame the server sent back, in order, byte for byte

and writes ``crates/gnusto/tests/web-fixtures/<case>.json`` (plus the fake
``dist/`` and the temporary games the cases use), which the ``gnusto`` ``web``
test replays against the axum app: same requests, same model replies, and the
frames must be identical.

Cases: one per game (``lurkinghorror``, ``mini``, ``testgame``, ``zork1``),
and ``temp-games`` (the worlds of ``test_web.py``: swatches, ui-font, theme.css,
assets, and an app whose UI was never built).

Sessions, per game:

* ``protocol``: every client message and slash command (help, look, state,
  history, kg, debug, saves, save, load, hint, clear, reset, quit), unknown
  and empty messages;
* ``walkthrough``: 16 actions of the game's walkthrough as web commands, so
  rooms change (``room_enter``) and stay the same (``state_update``);
* ``specials``: the agent-loop specials (look, waits, repeated blocks,
  knowledge tools, odd replies, non-ASCII arguments) over the socket;
* ``ending``: a command that kills or wins, then refused, then ``/reset``.

Normalised, on both sides (see the Rust test): the saves directory
(``<saves>``), save timestamps (``<ts>``), and the engine's error wording.

Run after ``agent_fixtures.py`` (it shares its stubbed model and plans).
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "src"))
sys.path.insert(0, str(ROOT / "scripts"))
os.chdir(ROOT)

import agent_fixtures as af  # noqa: E402  (the stubbed model and the plans)
import harness_fixtures as hf  # noqa: E402
from grue.sexpr import parse  # noqa: E402
from gnusto.agent import GameSession  # noqa: E402
from starlette.testclient import TestClient  # noqa: E402

import gnusto.web as web  # noqa: E402

FIXTURES = ROOT / "crates/gnusto/tests/web-fixtures"
STUB = af.STUB
R = af.R
SMALL_BODY = 4096
WALK_ACTIONS = 16


# --- normalisation (mirrored by the Rust test) --------------------------------

TIMESTAMP = re.compile(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d")


def mask_errors_text(frame: str) -> str:
    """Mask the wording of engine errors in a raw JSON frame: from
    ``[game error] `` to the end of the JSON string or of its line (``\\n``),
    keeping a trailing `` (error)``."""
    tag = "[game error] "
    out, i = [], 0
    while True:
        j = frame.find(tag, i)
        if j < 0:
            out.append(frame[i:])
            return "".join(out)
        out.append(frame[i : j + len(tag)])
        k = j + len(tag)
        while k < len(frame) and frame[k] != '"' and not frame.startswith("\\n", k):
            k += 2 if frame[k] == "\\" else 1
        message = frame[j + len(tag) : k]
        out.append("<message>" + (" (error)" if message.endswith(" (error)") else ""))
        i = k


def sort_saves(frame: str) -> str:
    """Saves written within a second have no order (Python sorts on the
    timestamp text, whole seconds): put them in slot order."""
    head = '"type": "saves-list", "saves": ['
    if frame.startswith("{" + head):
        start = len(head) + 2  # past `[{`
        end = frame.rindex("]") - 1  # before `}]`
        if start >= end:
            return frame  # no saves
        entries = sorted(frame[start:end].split("}, {"))
        return frame[:start] + "}, {".join(entries) + frame[end:]
    tag = "Available saves:\\n"
    if tag in frame:
        start = frame.index(tag) + len(tag)
        end = frame.index('"', start)
        lines = sorted(frame[start:end].split("\\n"))
        return frame[:start] + "\\n".join(lines) + frame[end:]
    return frame


def normalise(frame: str, home: Path) -> str:
    saves = str(home / ".gnusto" / "saves")
    frame = frame.replace(saves, "<saves>")
    frame = TIMESTAMP.sub("<ts>", frame)
    return sort_saves(mask_errors_text(frame))


# --- HTTP ---------------------------------------------------------------------


def record_http(client: TestClient, paths: list[str]) -> list[dict]:
    out = []
    for path in paths:
        resp = client.get(path, follow_redirects=False)
        entry = {
            "path": path,
            "status": resp.status_code,
            "content_type": resp.headers.get("content-type"),
        }
        if "location" in resp.headers:
            entry["location"] = re.sub(r"^https?://[^/]+", "", resp.headers["location"])
        body = resp.content
        try:
            if len(body) > SMALL_BODY:
                raise UnicodeDecodeError("utf-8", b"", 0, 1, "large")
            entry["body"] = body.decode("utf-8")
        except UnicodeDecodeError:  # a large or binary body: its length and hash
            entry["body_len"] = len(body)
            entry["body_sha256"] = hashlib.sha256(body).hexdigest()
        out.append(entry)
    return out


HTTP_PATHS = [
    "/",
    "/index.html",
    "/game/theme.css",
    "/assets/access-panel.jpg",
    "/assets/a.txt",
    "/assets/pic.png",
    "/assets/missing.png",
    "/assets/",
    "/assets",
    "/missing",
    "/_app/immutable/app.js",
    "/_app/style.css",
    "/favicon.png",
    "/data.json",
    "/plain",
    "/big.bin",
    "/sub",
    "/sub/",
    "/sub/page.html",
    "/nothing/here/at/all",
]


def make_dist() -> Path:
    dist = FIXTURES / "dist"
    (dist / "_app/immutable").mkdir(parents=True)
    (dist / "sub").mkdir()
    (dist / "index.html").write_text("<html><body>Gnusto</body></html>")
    (dist / "_app/immutable/app.js").write_text("console.log('gnusto');\n")
    (dist / "_app/style.css").write_text("body { margin: 0; }\n")
    (dist / "favicon.png").write_bytes(bytes(range(256)) * 2)
    (dist / "data.json").write_text('{"a": 1}\n')
    (dist / "plain").write_text("no extension\n")
    (dist / "big.bin").write_bytes(bytes((i * 7) % 251 for i in range(SMALL_BODY * 3)))
    (dist / "sub/index.html").write_text("<html>sub index</html>")
    (dist / "sub/page.html").write_text("<html>sub page</html>")
    return dist


def temp_game(name: str, world: str, theme: str | None = None, assets: bool = False) -> Path:
    game = FIXTURES / "games" / name
    game.mkdir(parents=True)
    (game / "game.grue").write_text(world)
    if theme is not None:
        (game / "theme.css").write_text(theme)
    if assets:
        (game / "assets").mkdir()
        (game / "assets/a.txt").write_text("asset text\n")
        (game / "assets/pic.png").write_bytes(bytes(range(200)))
    return game


def styled_world(visual_style: str) -> str:
    return (
        f'(world :name "Font Game" :player @player :visual-style {visual_style})\n'
        '(room @r :description "R" :ldesc "A plain room." :properties (:lit true))\n'
        '(object @player :location @r :description "yourself" '
        ":properties (:person true :dead false))\n"
    )


# --- WebSocket sessions ---------------------------------------------------------


def recv_until(ws, until) -> list[str]:
    """Text frames up to and including the message types of `until`, in order.
    ``"load"`` is a load-result, then (if it succeeded) the turn's end."""
    out: list[str] = []

    def read_to(wanted: str) -> dict:
        while True:
            text = ws.receive_text()
            out.append(text)
            assert len(out) < 500, f"no {wanted}"
            msg = json.loads(text)
            if msg["type"] == wanted:
                return msg

    for wanted in until:
        if wanted == "load":
            if read_to("load-result")["success"]:
                read_to("turn_complete")
        else:
            read_to(wanted)
    return out


def S(send, until=("turn_complete",), replies=(), chat=()):
    return {"send": send, "until": list(until), "replies": list(replies), "chat": list(chat)}


def cmd(text, replies=()):
    return S({"type": "command", "text": text}, replies=replies)


def slash(text, until=("turn_complete",), chat=()):
    return S({"type": "command", "text": text}, until=until, chat=chat)


def run_ws(game: str, name: str, steps: list[dict], setup=(), dist: Path | None = None) -> dict:
    """One scripted connection."""
    home = Path(tempfile.mkdtemp(prefix="gnusto-web-home-"))
    old_home = os.environ.get("HOME")
    os.environ["HOME"] = str(home)
    pending = list(setup)
    orig = GameSession.from_game_file.__func__

    def from_game_file(cls, *a, **kw):
        session = orig(cls, *a, **kw)
        # The test hook: effects applied once, after the session starts.
        while pending:
            session.evaluator.eval(parse(pending.pop(0)))
        return session

    GameSession.from_game_file = classmethod(from_game_file)
    web.WEBUI_DIR = dist or (FIXTURES / "dist")
    frames = []
    try:
        client = TestClient(web.create_app(game))
        with client.websocket_connect("/ws") as ws:
            frames.append(
                {"send": None, "recv": [normalise(f, home) for f in recv_until(ws, ["turn_complete"])]}
            )
            for step in steps:
                STUB.begin(step["replies"])
                STUB.chat_replies = list(step["chat"])
                ws.send_text(json.dumps(step["send"]))
                entry = {"send": step["send"], "calls": [], "recv": []}
                # After `quit` the app just returns; TestClient never sees a
                # close (uvicorn closes with 1000), so there is nothing to record.
                entry["recv"] = recv_until(ws, step["until"])
                entry["recv"] = [normalise(f, home) for f in entry["recv"]]
                entry["calls"] = hf.mask_errors(list(STUB.calls))
                frames.append(entry)
            if not any(f["recv"] and json.loads(f["recv"][-1])["type"] == "quit" for f in frames[1:]):
                # A sentinel: anything the last step left behind comes first.
                ws.send_text(json.dumps({"type": "get-state"}))
                frames.append(
                    {
                        "send": {"type": "get-state"},
                        "calls": [],
                        "recv": [normalise(f, home) for f in recv_until(ws, ["state-context"])],
                    }
                )
    finally:
        GameSession.from_game_file = classmethod(orig)
        if old_home is None:
            del os.environ["HOME"]
        else:
            os.environ["HOME"] = old_home
        shutil.rmtree(home, ignore_errors=True)
    return {"name": name, "setup": list(setup), "frames": frames}


# --- plans --------------------------------------------------------------------


def protocol_steps(thing: str, room: str) -> list[dict]:
    look = R([{"tool": "look"}])
    return [
        cmd("look", [look]),
        S({"type": "get-state"}, ["state-context"]),
        S({"type": "get-kg"}, ["kg-context"]),
        S({"type": "get-kg", "arg": "  map "}, ["kg-context"]),
        S({"type": "get-kg", "arg": "@" + thing.lstrip("@")}, ["kg-context"]),
        S({"type": "get-kg", "arg": "the"}, ["kg-context"]),
        S({"type": "list-saves"}, ["saves-list"]),
        cmd("examine it", [R([af_do(thing, "examine")], True)]),
        S({"type": "get-state"}, ["state-context"]),
        slash("/help"),
        slash("/h"),
        slash("/look"),
        slash("/L"),
        slash("/state"),
        slash("/history"),
        slash("/kg"),
        slash("/kg map"),
        slash("/kg @" + thing.lstrip("@")),
        slash("/kg the"),
        slash("/debug"),
        slash("/debug on"),
        slash("/debug OFF"),
        slash("/debug maybe"),
        slash("/d"),
        slash("/saves"),
        slash("/save slot1"),
        slash("/save"),
        slash("/saves"),
        slash("/load nope"),
        slash("/load slot1"),
        slash("/load"),
        slash("/hint", chat=["  1. Try the door.\n2. Look closer.  "]),
        slash("/frobnicate"),
        slash("/"),
        slash("/eval"),
        slash("/  look"),
        S({"type": "save", "slot": "web1"}, ["save-result"]),
        S({"type": "save"}, ["save-result"]),
        S({"type": "save", "slot": "../odd slot!"}, ["save-result"]),
        S({"type": "list-saves"}, ["saves-list"]),
        S({"type": "load", "slot": "web1"}, ["load"]),
        S({"type": "load", "slot": "missing"}, ["load"]),
        S({"type": "load"}, ["load"]),
        S({"type": "nonsense"}, []),
        S({"type": "command", "text": "   "}, []),
        S({"type": "command"}, []),
        slash("/clear"),
        slash("/reset", until=["turn_complete"]),
        cmd("look again", [look]),
        slash("/quit", until=["quit"]),
    ]


def af_do(target, verb, args=()):
    return {"tool": "do_action", "target": target, "verb": verb, "args": list(args)}


def walkthrough_steps(game_dir: Path) -> list[dict]:
    steps = af.walk_steps(game_dir)
    out = []
    for spec in af.walkthrough_commands(steps, WALK_ACTIONS):
        out.append(cmd(spec["input"], spec["replies"]))
    out.append(S({"type": "get-state"}, ["state-context"]))
    out.append(S({"type": "get-kg", "arg": ""}, ["kg-context"]))
    return out


def specials_steps(state) -> list[dict]:
    out = []
    for spec in af.specials_commands(state):
        if spec.get("hint"):
            out.append(slash("/hint", chat=["  1. Try the door.\n2. Look closer.  "]))
        elif "max_iterations" in spec:
            continue  # the web server always allows ten calls
        else:
            out.append(cmd(spec["input"], spec["replies"]))
    return out


def ending_steps(game_dir: Path):
    plan = af.ending_plan(game_dir)
    if plan is None:
        return None
    scenario, lead, actions, how = plan
    batch = [af.action_of(s) for s in actions] + [{"tool": "wait"}, {"tool": "wait"}]
    steps = [
        cmd(f"ending: {scenario}", [R(batch, False), R([{"tool": "look"}], True)]),
        cmd("look", [R([{"tool": "look"}], True)]),
        S({"type": "get-state"}, ["state-context"]),
        slash("/reset"),
        cmd("look after reset", [R([{"tool": "look"}], True)]),
    ]
    return lead, steps, how


# --- cases ----------------------------------------------------------------------


def count(doc: dict) -> dict:
    frames = sum(len(f["recv"]) for s in doc["sessions"] for f in s["frames"])
    return {"sessions": len(doc["sessions"]), "http": len(doc["http"]), "frames": frames}


def game_case(game_dir: Path) -> dict:
    rel = str(game_dir.relative_to(ROOT))
    state = hf.make_session(game_dir).get_state()
    thing = state.visible_objects[0].id if state.visible_objects else "@nothing-here"
    http_client = TestClient(web.create_app(rel))
    web.WEBUI_DIR = FIXTURES / "dist"
    http_client = TestClient(web.create_app(rel))
    sessions = [
        run_ws(rel, "protocol", protocol_steps(thing, state.room)),
        run_ws(rel, "walkthrough", walkthrough_steps(game_dir)),
        run_ws(rel, "specials", specials_steps(state)),
    ]
    ending = ending_steps(game_dir)
    if ending:
        lead, steps, how = ending
        sessions.append(run_ws(rel, f"ending-{how}", steps, setup=lead))
    doc = {
        "name": game_dir.name,
        "game": rel,
        "webui": "dist",
        "http": record_http(http_client, HTTP_PATHS),
        "sessions": sessions,
    }
    doc["counts"] = count(doc)
    return doc


def temp_games_case() -> dict:
    """The worlds of test_web.py, and an app with no built UI."""
    games = {
        "font-game": temp_game(
            "font-game", styled_world('(:swatches (:bg "#080d10") :ui-font "comic-neue")')
        ),
        "swatch-game": temp_game("swatch-game", styled_world('(:swatches (:bg "#080d10"))')),
        "font-only-game": temp_game("font-only-game", styled_world('(:ui-font "comic-neue")')),
        "theme-game": temp_game(
            "theme-game",
            '(world :start @r)\n(room @r :name "R")\n',
            theme=":root { --font-letter: 'Spooky'; }",
            assets=True,
        ),
    }
    out = []
    for name, game in games.items():
        rel = str(game.relative_to(ROOT))
        web.WEBUI_DIR = FIXTURES / "dist"
        entry = {
            "name": name,
            "game": rel,
            "webui": "dist",
            "http": record_http(TestClient(web.create_app(rel)), HTTP_PATHS),
            "sessions": [],
        }
        if name != "theme-game":  # that world has no player: no game to start
            entry["sessions"] = [run_ws(rel, "initial", [])]
        out.append(entry)
    # An app whose UI was never built: `/` explains, nothing else is served.
    rel = str(games["font-game"].relative_to(ROOT))
    web.WEBUI_DIR = FIXTURES / "no-dist"
    out.append(
        {
            "name": "no-ui",
            "game": rel,
            "webui": "missing",
            "http": record_http(TestClient(web.create_app(rel)), HTTP_PATHS),
            "sessions": [run_ws(rel, "initial", [], dist=FIXTURES / "no-dist")],
        }
    )
    for entry in out:
        entry["counts"] = count(entry)
    return {"cases": out}


def main() -> int:
    shutil.rmtree(FIXTURES, ignore_errors=True)
    FIXTURES.mkdir(parents=True)
    make_dist()
    for game_dir in hf.game_dirs():
        doc = game_case(game_dir)
        (FIXTURES / f"{game_dir.name}.json").write_text(
            json.dumps(doc, sort_keys=True, ensure_ascii=False, separators=(",", ":")) + "\n"
        )
        print(f"{game_dir.name}: {doc['counts']}")
    temp = temp_games_case()
    (FIXTURES / "temp-games.json").write_text(
        json.dumps(temp, sort_keys=True, ensure_ascii=False, separators=(",", ":")) + "\n"
    )
    for case in temp["cases"]:
        print(f"{case['name']}: {case['counts']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
