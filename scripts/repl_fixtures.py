#!/usr/bin/env python3
"""Python's grue-repl on scripted sessions: the answer keys for the Rust ``grue-repl``.

Each session is a list of REPL lines run against one game with stdin from a file. The
script writes, for every session, to ``crates/grue-repl/tests/fixtures/``:

    <name>.in    the session's stdin (the lines)
    <name>.out   Python's stdout (scrubbed, see below)
    index.json   [{name, game, status, seeds}, ...]

The ``grue-repl`` ``session`` test runs the Rust binary on every ``<name>.in`` under the same
environment and requires identical stdout (and exit status).

Environment. Saves live under ``$HOME/.gnusto/saves/<game>/``, so each session runs with a fresh
temporary ``HOME``, ``TZ=UTC`` and the repository root as the working directory. A session's
``seeds`` are save files created in that ``HOME`` before it starts, with fixed modification
times: ``(saves)`` lists them in a deterministic order, and ``(load ...)`` can meet a file that
is not a save.

Scrubbing. Two things in the output are not reproducible: the temporary ``HOME`` in a
``[Saved to ...]`` path, and the modification time of a save written during the session
(``(saves)``). ``scrub`` replaces the first with ``$HOME`` and every ISO timestamp with
``<TIME>``; the Rust test applies the same function to its own output. The order of saves is
still checked, because only the timestamps are removed. A session lists at most one save
written during the session before a ``(saves)``, so two saves never share a second (Python
orders such ties by directory order, the Rust port by slot name).

The fixtures directory is gitignored; ``scripts/check`` regenerates it.
"""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "src"))
os.chdir(ROOT)

from grue import load_grue  # noqa: E402

FIXTURES = ROOT / "crates/grue-repl/tests/fixtures"

# Save files present before a session starts: (slot, modification time, text).
SEEDS = [
    ("old-a", 1577934245, "; Grue save file\n"),
    ("old-b", 1609459200, "this is not a save\n"),
]

# --- the sessions --------------------------------------------------------------------------

SESSIONS: dict[str, tuple[str, str, bool]] = {}


def session(name: str, game: str, text: str, seeded: bool = True) -> None:
    """A session; ``seeded`` sessions start with the ``SEEDS`` save files in ``$HOME``."""
    SESSIONS[name] = (game, text, seeded)


session(
    "testgame-tour",
    "games/testgame/",
    """\
(help)
(look)
(inventory)
(exits)
(queues)
(saves)
(state)
(do @key :take)
(do @book :examine)
(do @cell-door :open)
(do @cell-door :unlock @key)
(do @cell-door :open)
(do @safe :dial 1234)
(do @safe :dial "1234")
(do @safe :dial nil)
(do @nothing :take)
(do @key)
(do @key take)
(do @key :fly)
(do @key :examine (+ 1 2) (list 1 "a"))
(do key :examine)
(do "@key" :examine)
(do (str "@" "key") :examine)
(go north)
(go "south")
(go nowhere)
(go)
(go :east)
(go (str "no" "rth"))
(inventory)
(look)
(exits)
(wait)
(wait 3)
(advance 2)
(wait 0)
(wait -1)
(wait foo)
(wait 1.5)
(wait true)
(loc @key)
(held? @key)
(here? @book)
(visible? @book)
(contents @safe)
(visible)
(exits)
(room-description)
(:open @safe)
(:nope @safe)
(:location @key)
(+ 1 2)
(list 1 "a" :k @key nil true)
(str "a" 1 nil)
(print "hi")
(print 1 "two" :three)
(/ 1 0)
(frobnicate)
(frobnicate 1 2)
(1 2)
("head" 1)
((do) 1)
foo
42
()
(look
(look))
;comment

   
  (inventory)  
(MOVE @book @player)
(set @book :read true)
(set @book :bogus 1)
(inc @book :read)
(inc @book :read 2)
(dec @book :read)
(set-in @book :read true)
(queue @key 2)
(dequeue @key)
(take @coin)
(expose @key)
(move @nothing @player)
(move @key)
(move)
(effects (move @key @player))
(narrate "hello")
(success "done")
(inventory)
(state)
(queues)
(save)
(saves)
(load nosuch)
(load old-b)
(load old-a)
(save "slot two")
(save slot-three)
(save !!!)
(load "slot two")
(load default)
(look)
(load)
(reset)
(inventory)
(quit)
(look)
""",
)


session(
    "mini-win",
    "games/mini/",
    """\
(look)
(do @key :take)
(go east)
(do @door :open)
(go east)
(do @gem :take)
(inventory)
(state)
(look)
(do @door :open)
(reset)
(look)
""",
)

session(
    "endings",
    "crates/grue-repl/tests/worlds/endings",
    """\
(saves)
(load)
(look)
(state)
(go east)
(do @prize :take)
(inventory)
(look)
(set @me :hunger 3)
(wait)
(set @me :dead true)
(look)
(reset)
(inc @me :hunger 3)
(set @me :dead true)
(save)
(saves)
(quit)
""",
    seeded=False,
)

session(
    "edge-actions",
    "crates/grue-test/tests/fixtures/edge/",
    """\
(look)
(state)
(exits)
(go north)
(look)
(inventory)
(go south)
(go up)
(go east)
(do @door :open)
(go east)
(look)
(go west)
(go south)
(go down)
(go ne)
(go west)
(move @me @hall)
(look)
(do @rock :poke)
(do @rock :bad)
(do @rock :crash)
(do @rock :nothing)
(do @rock :decline)
(do @rock :die)
(do @rock :win)
(do @rock :arity)
(do @rock :sym hello)
(do @rock :sym "hello")
(do @rock :str hello)
(do @rock :str 12)
(do @rock :sayit)
(do @rock :nest)
(do @rock :badinc)
(do @rock :fall)
(look)
(reset)
(do @rock :blockit)
(do @rock :loop)
(do @rock :ping)
(do @rock :take)
(do @sack :open)
(do @coin :take)
(do @key :take)
(do @key :drop)
(do @lamp :take)
(do @ghost :examine)
(inventory)
(move @me @boat)
(look)
(exits)
(do @key :examine)
(move @me @chair)
(look)
(set @chair :surface true)
(look)
(move @me @hall)
(move @me @attic)
(look)
(move @me @lab)
(look)
(move @me @sunroom)
(look)
(move @me @cellar)
(look)
(do @rock :take)
(state)
(do @rock :nest 1 (list 1 2) {:a 1})
(do @rock :arity @key "text" 3)
(do @rock :arity (+ 1 2) '(a b))
(:weight @rock)
(:nested @rock)
(:names @rock)
(:label @rock)
(:tag @rock)
(visible)
(contents @sack)
(loc @coin)
(held? @rock)
""",
)

session(
    "edge-events",
    "crates/grue-test/tests/fixtures/edge/",
    """\
(queues)
(wait)
(queues)
(queue @beep 1)
(queues)
(wait)
(queue @boom)
(wait)
(queues)
(dequeue @boom)
(queue @dies 2)
(wait 3)
(queue @chain 1)
(wait 3)
(queue @killer 1)
(queue @beep)
(wait 2)
(queues)
(queue @stopper 1)
(wait)
(queues)
(queue @requeuer 1)
(wait 4)
(queues)
(queue @nothing)
(queue @here-only 1)
(queue @ticker 0)
(queue @ghost 1)
(queue @key)
(queue @nosuch 1)
(queue @beep nil)
(queue @late -1)
(advance 3)
(queues)
(dequeue @late)
(dequeue @beep)
(dequeue @beep)
(queues)
(go east)
(do @door :open)
(go east)
(queue @here-only 1)
(wait)
(print (:creaks @me))
(do @rock :take)
(wait 2)
(save)
(queue @chain 1)
(save)
(load default)
(queues)
(saves)
""",
)

session("amfv-noplayer", "games/amfv/", "(look)\n")
session("bureaucracy-noplayer", "games/bureaucracy/", "(look)\n(quit)\n")
session("enchanter-noplayer", "games/enchanter/", "")
session("missing-game", "games/nosuch/", "(look)\n")

session(
    "zork1-tour",
    "games/zork1/",
    """\
(look)
(queues)
(state)
(do @mailbox :open)
(do @mailbox :take)
(go north)
(go east)
(wait 2)
(queues)
(dequeue @grue-lurks)
(queues)
(go south)
(go west)
(inventory)
(do @leaflet :take)
(do @leaflet :read)
(do @mailbox :examine)
(save)
(go in)
(go sw)
(look)
(load default)
(look)
(state)
""",
)

session(
    "lurkinghorror-tour",
    "games/lurkinghorror/",
    """\
(look)
(queues)
(go south)
(go out)
(go north)
(do @hacker :examine)
(do @chair :examine)
(do @pc :examine)
(do @chair :take)
(wait 3)
(queues)
(state)
(save)
(saves)
(go south)
(look)
(load default)
(look)
(reset)
(look)
""",
)

# --- running -------------------------------------------------------------------------------

TIMESTAMP = re.compile(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d")


def scrub(text: str, home: str) -> str:
    """The output with the temporary ``HOME`` and save timestamps made reproducible."""
    return TIMESTAMP.sub("<TIME>", text.replace(home, "$HOME"))


def game_name(game: str) -> str:
    """The name a game's saves live under (``world.name or "unknown"``)."""
    return load_grue(Path(game)).name or "unknown"


def run(name: str, game: str, text: str, seeded: bool) -> dict:
    (FIXTURES / f"{name}.in").write_text(text)
    with tempfile.TemporaryDirectory() as home:
        home = os.path.realpath(home)
        try:
            saves = Path(home, ".gnusto", "saves", game_name(game))
        except Exception:  # a game that does not load has no saves
            saves = None
        seeds = []
        if saves is not None:
            saves.mkdir(parents=True)
            for slot, mtime, body in SEEDS if seeded else []:
                path = saves / f"{slot}.save.grue"
                path.write_text(body)
                os.utime(path, (mtime, mtime))
                seeds.append({"slot": slot, "mtime": mtime, "text": body})
        env = dict(os.environ, HOME=home, TZ="UTC", PYTHONPATH=str(ROOT / "src"))
        with open(FIXTURES / f"{name}.in") as stdin:
            done = subprocess.run(
                [sys.executable, "-c", "from grue.repl import main; main()", game],
                stdin=stdin,
                stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL,
                env=env,
                cwd=ROOT,
                text=True,
            )
    out = scrub(done.stdout, home)
    (FIXTURES / f"{name}.out").write_text(out)
    return {
        "name": name,
        "game": game,
        "game_name": game_name(game) if saves is not None else None,
        "status": 0 if done.returncode == 0 else 1,
        "seeds": seeds,
        "lines": out.count("\n"),
    }


def main() -> int:
    shutil.rmtree(FIXTURES, ignore_errors=True)
    FIXTURES.mkdir(parents=True)
    index = [run(name, game, text, seeded) for name, (game, text, seeded) in SESSIONS.items()]
    (FIXTURES / "index.json").write_text(json.dumps(index, indent=1) + "\n")
    lines = sum(entry["lines"] for entry in index)
    print(f"repl fixtures: {len(index)} sessions, {lines} output lines")
    return 0


if __name__ == "__main__":
    sys.exit(main())
