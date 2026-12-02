#!/usr/bin/env python3
"""Cross-implementation save fixtures (docs/grue-semantics.md section 9).

Without arguments: plays every test of every ``*.test.grue`` under ``games/``
with the Python runtime and, at the end of each test, writes

    crates/grue/tests/save-fixtures/python/<n>.save.grue   Python's save text
    crates/grue/tests/save-fixtures/python/<n>.state.json  the canonical state dump
    crates/grue/tests/save-fixtures/python/index.json      [{world, save, state}, ...]

The ``grue`` crate's ``save`` test loads each Python save, requires the
loaded state to equal the dump, requires save -> load -> save to be
byte-identical, and writes its own save of each state to
``crates/grue/tests/save-fixtures/rust/``.

With ``--verify-rust``: loads every Rust-written save with the Python
``load_game`` (the real loader, from a temporary ``$HOME``), requires the
loaded state to equal the same dump, and requires Python's ``render_save`` of
it to equal Rust's bytes. Together: Python -> Rust, Rust -> Python, and
byte-identical round trips on played states of every game.

The fixtures directory is gitignored; ``scripts/check`` regenerates it.
"""

from __future__ import annotations

import json
import os
import shutil
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "src"))
os.chdir(ROOT)

from grue import load_grue  # noqa: E402
from grue.runtime import GrueRuntime  # noqa: E402
from grue.save import load_game, render_save  # noqa: E402
from grue.test.cli import find_test_files  # noqa: E402
from grue.test.dsl import run_tests  # noqa: E402
from grue.test.trace import canonical_json, dump_state  # noqa: E402

FIXTURES = ROOT / "crates/grue/tests/save-fixtures"
PYTHON_SAVES = FIXTURES / "python"
RUST_SAVES = FIXTURES / "rust"


class SavingTracer:
    """Quacks like ``TraceWriter``; saves the runtime when a test ends."""

    def __init__(self, world: str, sink: list):
        self.world = world
        self.sink = sink
        self.at = None
        self.iter = None
        self._runtime = None

    def begin_test(self, name):
        self._runtime = None

    def attach(self, runtime):
        self._runtime = runtime

    def record(self, kind, form=None, **fields):
        pass

    def end_test(self, passed, failures, error):
        if self._runtime is not None:
            self.sink.append((self.world, self._runtime))


def generate() -> int:
    shutil.rmtree(PYTHON_SAVES, ignore_errors=True)
    PYTHON_SAVES.mkdir(parents=True)
    pairs = find_test_files(["games"])
    index = []
    n = 0
    for world_path, test_path in sorted(pairs, key=lambda p: str(p[1])):
        played: list = []
        run_tests(world_path, test_path, tracer=SavingTracer(str(world_path), played))
        for world, runtime in played:
            n += 1
            stem = f"{n:04d}"
            (PYTHON_SAVES / f"{stem}.save.grue").write_bytes(
                render_save(runtime).encode("utf-8")
            )
            (PYTHON_SAVES / f"{stem}.state.json").write_text(
                canonical_json(dump_state(runtime)) + "\n"
            )
            index.append({"world": world, "save": f"{stem}.save.grue", "state": f"{stem}.state.json"})
    (PYTHON_SAVES / "index.json").write_text(json.dumps(index, indent=1) + "\n")
    print(f"wrote {n} Python saves to {PYTHON_SAVES.relative_to(ROOT)}")
    return 0


def verify_rust() -> int:
    index = json.loads((PYTHON_SAVES / "index.json").read_text())
    worlds: dict[str, object] = {}
    failures = []
    home = Path(tempfile.mkdtemp(prefix="grue-save-verify-"))
    os.environ["HOME"] = str(home)
    try:
        for entry in index:
            rust_save = RUST_SAVES / entry["save"]
            if not rust_save.exists():
                failures.append(f"{entry['save']}: the Rust test wrote no save")
                continue
            world = worlds.setdefault(entry["world"], load_grue(entry["world"]))
            runtime = GrueRuntime(world)
            save_dir = home / ".gnusto" / "saves" / (world.name or "unknown")
            save_dir.mkdir(parents=True, exist_ok=True)
            (save_dir / "x.save.grue").write_bytes(rust_save.read_bytes())
            _history, _summaries, warnings = load_game(runtime, "x")
            if warnings:
                failures.append(f"{entry['save']}: warnings {warnings}")
            want = (PYTHON_SAVES / entry["state"]).read_text().strip()
            if canonical_json(dump_state(runtime)) != want:
                failures.append(f"{entry['save']}: state loaded from the Rust save differs")
            if render_save(runtime).encode("utf-8") != rust_save.read_bytes():
                failures.append(f"{entry['save']}: Python re-saves different bytes")
    finally:
        shutil.rmtree(home, ignore_errors=True)
    if failures:
        print("\n".join(failures[:30]))
        print(f"FAILED: {len(failures)} of {len(index)} Rust saves")
        return 1
    print(f"verified {len(index)} Rust-written saves in Python")
    return 0


if __name__ == "__main__":
    sys.exit(verify_rust() if "--verify-rust" in sys.argv[1:] else generate())
