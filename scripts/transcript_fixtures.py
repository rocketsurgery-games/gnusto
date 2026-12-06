#!/usr/bin/env python3
"""Cross-implementation fixtures for the transcript tool (gnusto-ebf9).

Runs Python's ``scripts/make_transcript.py`` (its real ``main``, argument
parsing included) with only the model stubbed (``litellm.completion``, as in
``agent_fixtures.py``) on scripted sessions of every game, and records per run:
the arguments, the command file, the model calls (every request and the
scripted reply), what it printed, the transcript file it wrote (``-o``) and
the save file it left (``--save``).

It writes ``crates/gnusto/tests/transcript-fixtures/<game>.json``, which the
``gnusto`` ``transcript`` test replays through the Rust tool (the
``gnusto::transcript`` library behind ``examples/make_transcript.rs``) with a
scripted model that must be sent the same requests; the transcript text, the
stdout and the save file must be identical.

Scenarios, per game:

* ``builtin``: no ``-c``: the built-in Zork walkthrough as the commands,
  printed to stdout (the model answers one action per command);
* ``file``: ``-c`` with a command file (comments and blank lines), 24
  commands of the game's walkthrough in the three reply styles, ``-o``; the
  oldest turns are summarized;
* ``segments``: a first run with ``--save cp1``, then ``--load cp1 --save cp2``
  (no title, no opening room), then ``--load cp2``;
* ``ending`` (where a test scenario ends the game): the game ends mid-batch,
  the transcript stops and says how (``[END: ...]``).

Run after ``agent_fixtures.py`` (it shares its stubbed model and plans).
"""

from __future__ import annotations

import contextlib
import io
import json
import os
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
import make_transcript as mt  # noqa: E402
from grue.sexpr import parse  # noqa: E402
from gnusto.agent import GameSession  # noqa: E402

FIXTURES = ROOT / "crates/gnusto/tests/transcript-fixtures"
STUB = af.STUB
R = af.R


def run_main(args: list[str], files: dict[str, str], replies: list, work: Path, home: Path) -> dict:
    """One run of ``make_transcript.main``, in a temporary directory."""
    for name, text in files.items():
        (work / name).write_text(text)
    argv = [a.replace("{dir}", str(work)) for a in args]
    old_argv, sys.argv = sys.argv, ["make_transcript.py", *argv]
    STUB.begin(replies)
    STUB.chat_replies = []
    STUB.summaries = 0
    out = io.StringIO()
    try:
        with contextlib.redirect_stdout(out):
            mt.main()
    finally:
        sys.argv = old_argv
    record = {
        "args": args,
        "files": files,
        "calls": list(STUB.calls),
        "stdout": out.getvalue().replace(str(work), "{dir}"),
    }
    out_path = argv[argv.index("-o") + 1] if "-o" in argv else None
    if out_path:
        record["out"] = Path(out_path).read_text()
    saves = {}
    for path in sorted((home / ".gnusto" / "saves").rglob("*.save.grue")):
        saves[path.relative_to(home / ".gnusto" / "saves").as_posix()] = path.read_text()
    record["saves"] = saves
    # The wording of engine errors is masked (docs/conformance.md), here and in the Rust test.
    return hf.mask_errors(record)


def scenario(name: str, game: str, runs: list[tuple], setup=()) -> dict:
    """Runs ``runs`` (args, files, replies) in one temporary HOME and directory."""
    work = Path(tempfile.mkdtemp(prefix="gnusto-transcript-"))
    home = Path(tempfile.mkdtemp(prefix="gnusto-transcript-home-"))
    old_home = os.environ.get("HOME")
    os.environ["HOME"] = str(home)
    pending = list(setup)
    orig = GameSession.from_game_file.__func__

    def from_game_file(cls, *a, **kw):
        session = orig(cls, *a, **kw)
        while pending:  # the test hook: effects applied once, after the session starts
            session.evaluator.eval(parse(pending.pop(0)))
        return session

    GameSession.from_game_file = classmethod(from_game_file)
    try:
        records = [run_main(args, files, replies, work, home) for args, files, replies in runs]
    finally:
        GameSession.from_game_file = classmethod(orig)
        if old_home is None:
            del os.environ["HOME"]
        else:
            os.environ["HOME"] = old_home
        shutil.rmtree(work, ignore_errors=True)
        shutil.rmtree(home, ignore_errors=True)
    return {"name": name, "game": game, "setup": list(setup), "runs": records}


def command_file(commands: list[str]) -> str:
    """A command file with a header, comments and blank lines around the commands."""
    lines = ["# generated: comments and blank lines are ignored", ""]
    for i, command in enumerate(commands):
        if i % 5 == 0:
            lines += ["", f"# section {i // 5 + 1}"]
        lines.append(f"  {command}  " if i % 7 == 3 else command)
    return "\n".join(lines) + "\n"


def plan(game_dir: Path, n_actions: int) -> list[dict]:
    return af.walkthrough_commands(af.walk_steps(game_dir), n_actions)


def flat(commands: list[dict]) -> list:
    return [reply for c in commands for reply in c["replies"]]


def scenarios_for(game_dir: Path) -> list[dict]:
    rel = str(game_dir.relative_to(ROOT)) + "/"
    steps = af.walk_steps(game_dir)
    out = []

    # The built-in walkthrough: one scripted action per command.
    builtin = [R([af.action_of(steps[i % len(steps)])], True) for i in range(len(mt.WALKTHROUGH))]
    out.append(scenario("builtin", rel, [([rel], {}, builtin)]))

    # A command file, written to a file; summaries kick in.
    walk = plan(game_dir, 24)
    inputs = [c["input"] for c in walk]
    out.append(
        scenario(
            "file",
            rel,
            [([rel, "-c", "{dir}/commands.txt", "-o", "{dir}/transcript.md"], {"commands.txt": command_file(inputs)}, flat(walk))],
        )
    )

    # Segments: save a checkpoint, resume from it, resume again.
    everything = plan(game_dir, 40)
    seg1, seg2, seg3 = everything[:4], everything[4:8], everything[8:11]
    seg = lambda cs: command_file([c["input"] for c in cs])  # noqa: E731
    out.append(
        scenario(
            "segments",
            rel,
            [
                ([rel, "-c", "{dir}/seg1.txt", "--save", "cp1", "-o", "{dir}/t1.md"], {"seg1.txt": seg(seg1)}, flat(seg1)),
                ([rel, "--load", "cp1", "-c", "{dir}/seg2.txt", "--save", "cp2", "-o", "{dir}/t2.md"], {"seg2.txt": seg(seg2)}, flat(seg2)),
                ([rel, "--load", "cp2", "-c", "{dir}/seg3.txt"], {"seg3.txt": seg(seg3)}, flat(seg3)),
            ],
        )
    )

    ending = af.ending_plan(game_dir)
    if ending:
        scenario_name, lead, actions, how = ending
        batch = [af.action_of(s) for s in actions] + [{"tool": "wait"}, {"tool": "wait"}]
        commands = [f"ending: {scenario_name}", "look", "wait"]
        replies = [R(batch, False), R([{"tool": "look"}], True), R([{"tool": "look"}], True)]
        out.append(
            scenario(
                f"ending-{how}",
                rel,
                [([rel, "-c", "{dir}/commands.txt", "-o", "{dir}/transcript.md"], {"commands.txt": command_file(commands)}, replies)],
                setup=lead,
            )
        )
    return out


def count(doc: dict) -> dict:
    runs = [r for s in doc["scenarios"] for r in s["runs"]]
    return {
        "scenarios": len(doc["scenarios"]),
        "runs": len(runs),
        "prompts": sum(len(r["calls"]) for r in runs),
        "transcript_chars": sum(len(r.get("out", r["stdout"])) for r in runs),
    }


def main() -> int:
    shutil.rmtree(FIXTURES, ignore_errors=True)
    FIXTURES.mkdir(parents=True)
    for game_dir in hf.game_dirs():
        doc = {"game": game_dir.name, "scenarios": scenarios_for(game_dir)}
        doc["counts"] = count(doc)
        (FIXTURES / f"{game_dir.name}.json").write_text(
            json.dumps(doc, sort_keys=True, ensure_ascii=False, separators=(",", ":")) + "\n"
        )
        print(f"{game_dir.name}: {doc['counts']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
