#!/usr/bin/env python3
"""Cross-implementation fixtures for the terminal front end (gnusto-58ef).

Writes ``crates/gnusto/tests/tui-fixtures/`` (gitignored), which three Rust
tests compare against:

``render.json``      ``tests/tui_render.rs``. Python's ``SimpleTUI.render_block`` for
                     a case of every block type, on a Rich console of a given width
                     that forces ANSI colors, parsed back into lines of styled runs
                     (``[text, {bold, dim, italic, color}]``, adjacent runs of one
                     style merged). Plus Rich's ``Rule`` (``Rule("Game Start")``,
                     ``console.rule(style=...)``) at many widths. This checks the
                     style table, the word wrapping and the rule layout at once.
``images.json``     ``tests/terminal_images.rs``. ``detect_protocol`` for
                     environments, and the bytes ``terminal_images`` writes for
                     image data (kitty chunking, iTerm2 parameters) and for files.
``commands.json``    ``tests/commands.rs``. A real Python ``GameSession`` on testgame, the
                     model stubbed as in ``agent_fixtures.py``: turns (the blocks and, with
                     ``/debug on``, the debug view, in the order they were emitted) and
                     slash commands in between (``handle_command``'s blocks and action).
``transcripts/``     ``tests/transcripts.rs``. ``NAME.in`` (stdin), ``NAME.out``
                     (stdout of ``python -m gnusto GAME --plain`` on it, scrubbed)
                     and ``index.json`` (game, columns, extra flags). Slash commands
                     only: no model is called.

The Rust side differs from Python on purpose in one place the tests mask:
``Splash`` is centered in Rust (``tui.py`` asks for ``justify="center"`` but Rich
drops it when ``console.print`` joins the text, so Python prints it flush left).

The fixtures directory is gitignored; ``scripts/check`` regenerates it.
"""

from __future__ import annotations

import base64
import io
import json
import os
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "src"))
os.chdir(ROOT)

from PIL import Image as PILImage  # noqa: E402
from rich.console import Console  # noqa: E402
from rich.rule import Rule  # noqa: E402

from gnusto import terminal_images as ti  # noqa: E402
from gnusto.render import (  # noqa: E402
    ActionResult,
    Ambient,
    Caption,
    DebugInfo,
    EntityInfo,
    ExitDetail,
    Focus,
    Image,
    Narrate,
    Reveal,
    RoomEnter,
    Sfx,
    Speak,
    Splash,
    SystemMessage,
    Think,
)
from gnusto.tui import SimpleTUI  # noqa: E402

FIXTURES = ROOT / "crates/gnusto/tests/tui-fixtures"

# --- render -------------------------------------------------------------------

WIDTHS = [80, 40, 20, 120]

LONG = (
    "The old man peers at you over his spectacles and considers the question for "
    "a long moment before answering, as though the answer itself were a heavy "
    "thing that had to be lifted carefully from the floor and set down."
)

NARRATIVE_TEXTS = {
    "plain": "prose",
    "empty": "",
    "long": LONG,
    "quotes_refs": (
        'You see @key on the table. "Take it," says @old-man. '
        '@old-man: "Careful now." Then more text goes on, long enough to wrap '
        'around the edge of the terminal, with "quoted speech that also spans a '
        'wrap boundary" and trailing words after it.'
    ),
    "speaker_first": '@hacker: "hi" he said, and then @hacker: "bye" too',
    "speaker_glued": 'x@b: "y" and x @b:"y" and x   @c-d:   "z" end',
    "speaker_no_quote": "x @b: nothing here",
    "newlines": "one\n\ntwo  spaces\n   indented line that is long enough to wrap around the edge\n",
    "trailing": "trailing spaces   ",
    "tabs": "a\tb\tcccccccc\td",
    "unicode": "café – naïve 日本語 wide characters need two cells each " + "日本語" * 12,
    "long_word": "short x" + "averyveryverylongword" * 6 + " tail",
    "open_quote": 'He said "and never closed it @key',
    "at_signs": "@ alone, @@x, a@b.com and @key-1_x!",
}


def cases() -> list[dict]:
    """The block cases: a name and the block as JSON (the Rust serde shape)."""
    out: list[dict] = []

    def add(name: str, block: dict) -> None:
        out.append({"name": name, "block": block})

    def room(**kw) -> dict:
        room = {
            "type": "room_enter",
            "room_id": "@lab",
            "name": "Lab",
            "description": "A dim lab.",
            "exits": [],
            "objects": [],
            "inventory": [],
            "image": None,
        }
        room.update(kw)
        return room

    def entity(i: str, name: str) -> dict:
        return {"id": i, "name": name, "behaviors": []}

    add("room_full", room(
        exits=[{"direction": "south", "destination": "Hall"},
               {"direction": "north", "destination": "Vault"}],
        objects=[entity("@chair", "chair"), entity("@pc", "PC")],
        inventory=[entity("@key", "brass key")],
    ))
    add("room_empty", room(name="Void", description="Nothing here."))
    add("room_no_description", room(description=""))
    add("room_long", room(
        description=LONG + "\n\n" + LONG,
        exits=[{"direction": d, "destination": "X"} for d in
               ("north", "south", "east", "west", "up", "down", "northeast", "southwest")],
        objects=[entity(f"@o{i}", f"object number {i}") for i in range(12)],
    ))
    add("room_image", room(image="/assets/lab.jpg"))
    add("room_image_nested", room(image="/assets/rooms/deep/lab-2.png"))
    add("action_result", {"type": "action_result", "text": "You take the key."})
    add("action_result_long", {"type": "action_result", "text": LONG})
    add("action_result_empty", {"type": "action_result", "text": ""})

    for name, text in NARRATIVE_TEXTS.items():
        for kind in ("narrate", "reveal", "focus"):
            block = {"type": kind, "text": text}
            if kind != "narrate":
                block["entity"] = "@key"
            add(f"{kind}_{name}", block)
        add(f"think_{name}", {"type": "think", "text": text})
        add(f"ambient_{name}", {"type": "ambient", "text": text})
        add(f"caption_{name}", {"type": "caption", "text": text})
        add(f"splash_{name}", {"type": "splash", "text": text})
        add(f"sfx_{name}", {"type": "sfx", "text": text})
        add(f"speak_{name}", {"type": "speak", "speaker": "@hacker", "text": text, "manner": None})

    for speaker in ("@hacker", "@old-man", "@o'neil", "@mr-x2y", "hacker", "@élodie-du-pont"):
        add(f"speak_name_{speaker}", {"type": "speak", "speaker": speaker, "text": "hi", "manner": None})
    for manner in ("whispering", "", "shouting loudly in a voice that carries"):
        add(f"speak_manner_{len(manner)}", {"type": "speak", "speaker": "@hacker", "text": LONG, "manner": manner})
    add("sfx_sharp_s", {"type": "sfx", "text": "straße kaboom"})

    add("image", {"type": "image", "src": "/assets/pic.png", "alt": "a pic", "layout": "inline", "size": "medium"})
    add("image_relative", {"type": "image", "src": "assets/sub/pic.png", "alt": "", "layout": "inline", "size": "medium"})
    for level in ("info", "warning", "error"):
        add(f"system_{level}", {"type": "system", "text": f"A {level} message", "level": level})
    add("system_long", {"type": "system", "text": LONG + "\nsecond line", "level": "info"})
    add("debug", {"type": "debug", "label": "(do @door :open)", "content": "description: ok\n\neffects: (set ...)\n         (move ...)\n"})
    add("debug_empty", {"type": "debug", "label": "(look ...)", "content": ""})
    add("debug_long", {"type": "debug", "label": "(do @x :y)", "content": "message: " + LONG})
    return out


def py_block(d: dict):
    """The Python block for a case."""
    kind = d["type"]
    if kind == "room_enter":
        return RoomEnter(
            room_id=d["room_id"],
            name=d["name"],
            description=d["description"],
            exits=[ExitDetail(**e) for e in d["exits"]],
            objects=[EntityInfo(id=e["id"], name=e["name"]) for e in d["objects"]],
            inventory=[EntityInfo(id=e["id"], name=e["name"]) for e in d["inventory"]],
            image=d["image"],
        )
    if kind == "action_result":
        return ActionResult(text=d["text"])
    if kind == "narrate":
        return Narrate(text=d["text"])
    if kind == "speak":
        return Speak(speaker=d["speaker"], text=d["text"], manner=d["manner"])
    if kind in ("think", "ambient", "caption", "sfx"):
        cls = {"think": Think, "ambient": Ambient, "caption": Caption, "sfx": Sfx}[kind]
        return cls(text=d["text"])
    if kind in ("reveal", "focus"):
        return (Reveal if kind == "reveal" else Focus)(text=d["text"], entity=d["entity"])
    if kind == "splash":
        return Splash(text=d["text"])
    if kind == "image":
        return Image(src=d["src"], alt=d["alt"])
    if kind == "system":
        return SystemMessage(text=d["text"], level=d["level"])
    if kind == "debug":
        return DebugInfo(label=d["label"], content=d["content"])
    raise SystemExit(f"no Python block for {kind}")


SGR = re.compile(r"\x1b\[([0-9;]*)m")
COLORS = {31: "red", 32: "green", 33: "yellow", 35: "magenta", 36: "cyan", 92: "bright_green"}


def plain_style() -> dict:
    return {"bold": False, "dim": False, "italic": False, "color": None}


def parse_ansi(text: str) -> list[list]:
    """Rich's ANSI output as lines of ``[text, style]`` runs."""
    lines = []
    assert text.endswith("\n") or text == "", repr(text)
    for raw in text.split("\n")[:-1]:
        runs: list[list] = []
        style = plain_style()
        pos = 0
        for m in SGR.finditer(raw):
            add_run(runs, raw[pos : m.start()], style)
            pos = m.end()
            codes = [int(c) for c in m.group(1).split(";") if c] or [0]
            for code in codes:
                if code == 0:
                    style = plain_style()
                elif code == 1:
                    style = {**style, "bold": True}
                elif code == 2:
                    style = {**style, "dim": True}
                elif code == 3:
                    style = {**style, "italic": True}
                elif code in COLORS:
                    style = {**style, "color": COLORS[code]}
                else:
                    raise SystemExit(f"unexpected SGR code {code} in {raw!r}")
        add_run(runs, raw[pos:], style)
        lines.append(runs)
    return lines


def add_run(runs: list[list], text: str, style: dict) -> None:
    if not text:
        return
    if runs and runs[-1][1] == style:
        runs[-1][0] += text
    else:
        runs.append([text, dict(style)])


def ansi_console(width: int) -> tuple[Console, io.StringIO]:
    buf = io.StringIO()
    console = Console(
        file=buf, force_terminal=True, color_system="standard", width=width, highlight=False
    )
    return console, buf


def render_fixtures() -> list[dict]:
    out = []
    for case in cases():
        for width in WIDTHS:
            tui = SimpleTUI("games/testgame", plain=True)
            tui.console, buf = ansi_console(width)
            tui._can_display_images = False
            tui.render_block(py_block(case["block"]))
            out.append({
                "name": case["name"],
                "block": case["block"],
                "width": width,
                "lines": parse_ansi(buf.getvalue()),
            })
    # Rules: the Game Start rule, and a rule of each style the TUI uses.
    for width in [1, 2, 3, 4, 5, 6, 10, 11, 12, 13, 14, 15, 16, 20, 21, 40, 41, 79, 80, 81, 120]:
        for title, style in (("Game Start", None), (None, "dim"), (None, "red"),
                             ("A title that is much too long for a narrow rule", None)):
            console, buf = ansi_console(width)
            if title is None:
                console.rule(style=style)
            else:
                console.print(Rule(title))
            out.append({
                "name": f"rule-{title}-{style}",
                "rule": {"title": title, "style": style or "bright_green"},
                "width": width,
                "lines": parse_ansi(buf.getvalue()),
            })
    return out


# --- images -------------------------------------------------------------------

ENVS = [
    {},
    {"TERM": "xterm"},
    {"TERM": "xterm-256color", "TERM_PROGRAM": "Apple_Terminal"},
    {"KITTY_WINDOW_ID": "123"},
    {"TERM": "xterm-kitty"},
    {"TERM": "XTERM-KITTY"},
    {"WEZTERM_PANE": "1"},
    {"TERM_PROGRAM": "WezTerm"},
    {"TERM": "ghostty"},
    {"TERM_PROGRAM": "ghostty"},
    {"TERM_PROGRAM": "Ghostty", "TERM": "xterm-ghostty"},
    {"TERM_PROGRAM": "iTerm.app", "TERM": "xterm"},
    {"TERM_PROGRAM": "ITERM.APP"},
    {"TERM_PROGRAM": "iterm"},
    # The first match wins: kitty before WezTerm before Ghostty before iTerm2.
    {"KITTY_WINDOW_ID": "1", "TERM_PROGRAM": "iTerm.app"},
    {"WEZTERM_PANE": "0", "TERM_PROGRAM": "iTerm.app"},
    {"TERM": "ghostty", "TERM_PROGRAM": "iTerm.app"},
    {"TERM_PROGRAM": "vscode", "TERM": "xterm-256color"},
]

PLACEMENTS = [
    (None, None, True),
    (40, None, True),
    (None, 12, True),
    (40, 12, False),
    (0, 0, True),
    (80, None, False),
]


def detect(env: dict) -> str:
    """``detect_protocol`` for ``env`` (it reads module globals set at import)."""
    saved = (ti._TERM, ti._TERM_PROGRAM, ti._KITTY_WINDOW_ID, ti._WEZTERM_PANE)
    ti._TERM = env.get("TERM", "")
    ti._TERM_PROGRAM = env.get("TERM_PROGRAM", "")
    ti._KITTY_WINDOW_ID = env.get("KITTY_WINDOW_ID", "")
    ti._WEZTERM_PANE = env.get("WEZTERM_PANE", "")
    try:
        return ti.detect_protocol()
    finally:
        ti._TERM, ti._TERM_PROGRAM, ti._KITTY_WINDOW_ID, ti._WEZTERM_PANE = saved


def image_fixtures() -> dict:
    out: dict = {"detect": [], "data": [], "files": []}
    for env in ENVS:
        out["detect"].append({"env": env, "protocol": detect(env)})

    rng = random.Random(58)
    sizes = [0, 1, 10, 3071, 3072, 3073, 6144, 6145, 10000]
    for size in sizes:
        data = bytes(rng.randrange(256) for _ in range(size))
        for width, height, preserve in PLACEMENTS:
            for protocol, fn in (("kitty", ti._display_kitty_data), ("iterm2", ti._display_iterm2_data)):
                buf = io.StringIO()
                fn(data, width, height, preserve, buf)
                out["data"].append({
                    "protocol": protocol,
                    "data": base64.b64encode(data).decode(),
                    "width": width,
                    "height": height,
                    "preserve_aspect": preserve,
                    "output": buf.getvalue(),
                })

    # Files: a PNG and a JPEG, through display_image (kitty converts to PNG).
    images = FIXTURES / "images"
    images.mkdir(parents=True, exist_ok=True)
    png = images / "red.png"
    jpg = images / "photo.jpg"
    PILImage.new("RGB", (10, 10), color="red").save(png)
    photo = PILImage.new("RGB", (64, 48))
    photo.putdata([(x * 4 % 256, y * 5 % 256, (x + y) * 2 % 256) for y in range(48) for x in range(64)])
    photo.save(jpg, quality=90)
    for rel in ("images/red.png", "images/photo.jpg"):
        for protocol in ("kitty", "iterm2"):
            for width, height, preserve in PLACEMENTS[:4]:
                buf = io.StringIO()
                saved = ti.detect_protocol
                ti.detect_protocol = lambda p=protocol: p  # type: ignore[assignment]
                try:
                    shown = ti.display_image(FIXTURES / rel, width=width, height=height,
                                             preserve_aspect=preserve, file=buf)
                finally:
                    ti.detect_protocol = saved
                out["files"].append({
                    "path": rel,
                    "protocol": protocol,
                    "width": width,
                    "height": height,
                    "preserve_aspect": preserve,
                    "shown": shown,
                    "output": buf.getvalue(),
                })
    return out


# --- slash commands on a played session -----------------------------------------


def command_fixtures() -> dict:
    """Slash commands around turns of a stubbed model, as Python answers them."""
    sys.path.insert(0, str(ROOT / "scripts"))
    import agent_fixtures as af  # patches litellm.completion with the stub
    import harness_fixtures as hf
    from grue.repl import QueryValue, _format_value
    from gnusto.commands import handle_command
    from gnusto.web import block_to_dict

    # `/eval` shows `QueryValue(value=...)`, the result object's repr (see
    # RUN_GNUSTO below): the REPL's readable form is what is compared.
    QueryValue.__str__ = lambda self: _format_value(self.value)

    game_dir = ROOT / "games/testgame"
    steps = af.walk_steps(game_dir)
    turns = af.walkthrough_commands(steps, 40)
    sess = af.new_session(game_dir, False)
    events: list[dict] = []
    todo = iter(turns)

    def turn() -> None:
        spec = next(todo)
        af.STUB.begin(spec["replies"])
        stream: list[dict] = []
        sess.process_input(
            spec["input"],
            on_blocks=lambda bs: stream.extend(block_to_dict(b) for b in bs),
            on_debug=(lambda label, content: stream.append(
                {"type": "debug", "label": label, "content": content}))
            if sess.debug else None,
        )
        events.append({
            "kind": "turn",
            "input": spec["input"],
            "replies": [c["reply"]["text"] for c in af.STUB.calls],
            "blocks": stream,
        })

    def command(line: str, chat_reply: str | None = None) -> None:
        af.STUB.begin([])
        af.STUB.chat_replies = [chat_reply] if chat_reply is not None else []
        result = handle_command(line, sess, game_dir)
        event = {
            "kind": "command",
            "line": line,
            "blocks": [block_to_dict(b) for b in result.blocks],
            "action": result.action,
        }
        if chat_reply is not None:
            event["chat_reply"] = chat_reply
        events.append(event)

    with tempfile.TemporaryDirectory(prefix="gt-", dir="/tmp") as home:
        os.environ["HOME"] = home
        for line in ("/history", "/state", "/kg", "/look"):
            command(line)
        for _ in range(3):
            turn()
        for line in ("/history", "/state", "/s", "/kg", "/kg map", "/kg MAP", "/kg @key",
                     "/kg @cell", "/kg key", "/kg nothing-like-this", "/look", "/l"):
            command(line)
        command("/hint", "  1. Try the door.\n2. Look closer.  ")
        command("/debug on")
        turn()
        turn()
        command("/debug off")
        turn()
        command("/save slotone")
        command("/saves")
        turn()
        command("/history")
        command("/load slotone")
        command("/history")
        command("/state")
        command("/load nothere")
        command("/eval (loc @key)")
        for line in ("/reset", "/clear", "/quit", "/q", "/bogus"):
            command(line)
        out = {"home": home, "events": hf.mask_errors(events)}
    text = json.dumps(out, ensure_ascii=False, indent=1)
    text = text.replace(home, "$HOME")
    text = re.sub(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d", "<TIME>", text)
    return json.loads(text)


# --- transcripts --------------------------------------------------------------

# Slash commands every game answers.
GENERIC = """\
/help
/h
/?
/look
/l
/state
/s
/history
/kg
/kg map
/kg MAP
/kg nothing-like-this
/kg @nothing
/eval (+ 1 2)
/eval "a string"
/eval (list 1 "a" :k nil true)
/eval (print "hi")
/eval (/ 1 0)
/eval (frobnicate)
/eval (look
/eval
/debug
/debug on
/debug off
/debug ON
/debug maybe
/d
/clear
/bogus
/BOGUS argument
/
   
/saves
/load
/load nothere
/quit
"""

TRANSCRIPTS: dict[str, tuple[str, str, int, list[str]]] = {}


def transcript(name: str, game: str, text: str, columns: int = 80, flags: list[str] | None = None) -> None:
    TRANSCRIPTS[name] = (game, text, columns, flags or [])


for game in ("testgame", "mini", "zork1", "lurkinghorror"):
    transcript(f"{game}-commands", f"games/{game}/", GENERIC)
transcript("testgame-narrow", "games/testgame/", GENERIC, columns=30)
transcript("zork1-narrow", "games/zork1/", "/look\n/state\n/quit\n", columns=47)
transcript(
    "testgame-entities",
    "games/testgame/",
    "/kg @key\n/kg @cell\n/kg key\n/kg door\n/kg @safe\n/eval (:location @key)\n"
    "/eval (:location @player)\n/eval @key\n/eval (:description @key)\n/eval (visible)\n/eval 42\n"
    "/eval true\n/eval nil\n/eval :kw\n/eval (list)\n/eval (str \"a\" 1)\n/quit\n",
)
# At most one save is written before `/saves` lists them: Python orders saves
# written in the same second by directory order, Rust by slot name.
transcript(
    "testgame-saves",
    "games/testgame/",
    "/saves\n/save\n/saves\n/save my slot!\n/save other\n/load other\n/load\n/load myslot\n"
    "/load my-slot\n/load missing\n/reset\n/look\n/quit\n",
)
transcript("testgame-saves-two-slots", "games/testgame/", "/save a\n/saves\n/quit\n")
transcript("testgame-eof", "games/testgame/", "/look\n")
transcript("testgame-empty", "games/testgame/", "")
transcript("testgame-legacy-quit", "games/testgame/", "/h\nQuit\n/look\n")
transcript("testgame-exit", "games/testgame/", "exit\n")
transcript("testgame-debug-flag", "games/testgame/", "/debug\n/quit\n", flags=["--debug"])
transcript("testgame-reset", "games/testgame/", "/reset\n/reset\n/look\n/q\n")
transcript("testgame-quit-short", "games/testgame/", "/q\n")
transcript(
    "testgame-file",
    "games/testgame/testgame.grue",
    "/look\n/quit\n",
)


def scrub(text: str, home: str) -> str:
    """The temporary HOME becomes ``$HOME``; save timestamps ``<TIME>``."""
    text = text.replace(home, "$HOME")
    return re.sub(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d", "<TIME>", text)


# `/eval` prints `=> {result}` of the REPL evaluator's result object, so a query
# shows as `=> QueryValue(value=3)`: a leak of the dataclass's repr, where the
# REPL prints the value's readable form. The transcripts run Python's gnusto with
# that one formatting fixed, so that what is compared is the evaluation.
RUN_GNUSTO = """
import sys
from grue.repl import QueryValue, _format_value
QueryValue.__str__ = lambda self: _format_value(self.value)
from gnusto.__main__ import main
sys.argv = ["gnusto"] + sys.argv[1:]
main()
"""


def run_transcripts() -> dict:
    out_dir = FIXTURES / "transcripts"
    out_dir.mkdir(parents=True, exist_ok=True)
    index = []
    for name, (game, text, columns, flags) in TRANSCRIPTS.items():
        # A short HOME, so that the path of a save is one line of 80 columns
        # whatever the temporary directory's name.
        with tempfile.TemporaryDirectory(prefix="gt-", dir="/tmp") as home:
            env = {
                **os.environ,
                "HOME": home,
                "COLUMNS": str(columns),
                "TZ": "UTC",
                "ANTHROPIC_API_KEY": "fixture-key",
                "PYTHONIOENCODING": "utf-8",
            }
            for var in ("NO_COLOR", "FORCE_COLOR", "GRUE_LLM_MODEL"):
                env.pop(var, None)
            done = subprocess.run(
                [sys.executable, "-c", RUN_GNUSTO, game, "--plain", *flags],
                input=text,
                capture_output=True,
                text=True,
                env=env,
                cwd=ROOT,
                check=False,
            )
            if done.returncode != 0 or done.stderr.strip():
                raise SystemExit(f"{name}: status {done.returncode}\n{done.stderr}")
            (out_dir / f"{name}.in").write_text(text)
            (out_dir / f"{name}.out").write_text(scrub(done.stdout, home))
        index.append({"name": name, "game": game, "columns": columns, "flags": flags})
    return {"transcripts": index}


def main() -> None:
    FIXTURES.mkdir(parents=True, exist_ok=True)
    render = render_fixtures()
    (FIXTURES / "render.json").write_text(json.dumps(render, ensure_ascii=False, indent=1))
    images = image_fixtures()
    (FIXTURES / "images.json").write_text(json.dumps(images, ensure_ascii=False, indent=1))
    commands = command_fixtures()
    (FIXTURES / "commands.json").write_text(json.dumps(commands, ensure_ascii=False, indent=1))
    index = run_transcripts()
    (FIXTURES / "transcripts" / "index.json").write_text(json.dumps(index, indent=1))
    print(
        f"tui fixtures: {len(render)} renders, {len(images['detect'])} detections, "
        f"{len(images['data'])} data outputs, {len(images['files'])} file outputs, "
        f"{len(commands['events'])} command-session events, {len(index['transcripts'])} transcripts"
    )


if __name__ == "__main__":
    main()
