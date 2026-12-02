"""Dump Python ``zilch`` output for every ZIL source tree, for the Rust conformance test.

Runs the real CLI (``grue.converter.cli_main``, i.e. ``zilch``) in-process on:

* every ``games/*/source/`` directory that exists (whole tree),
* every ``*.zil`` file in those directories (one file at a time, which also covers
  Zork I's ``1actions.zil``, a file the Python reader rejects),
* every directory under ``crates/zilch/tests/trees/`` (hand-written trees covering the
  ``tests/zil`` cases and the converter's branches).

For each case ``crates/zilch/tests/fixtures/<case>/`` gets ``stdout.grue`` (``--stdout``),
``stderr.txt`` and ``status`` (the exit code); trees also get ``out/`` (``-d``), with its
own ``out.stderr.txt``. The temporary output directory in stderr is replaced by ``<OUT>``.

One thing is pinned so the output is deterministic: Python iterates a ``set``
(``DIRECTION_PROPERTIES``) when it emits a room's exits, so the exit order changes with the
process's string-hash seed. The Rust port uses a fixed order, and this script makes Python
use the same one by replacing the set with a list. Nothing else in Python is touched.

The ``zilch`` crate's ``conformance`` test compares the Rust binary against these files.
``scripts/check`` regenerates them first; run by hand with::

    uv run python scripts/zilch_fixtures.py
"""

import contextlib
import io
import os
import shutil
import signal
import sys
import tempfile
from pathlib import Path

import grue.converter as converter

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "crates" / "zilch" / "tests" / "fixtures"
TREES = ROOT / "crates" / "zilch" / "tests" / "trees"

# Rust's order (`zilch::converter::DIRECTION_PROPERTIES`); Python's literal order.
converter.DIRECTION_PROPERTIES = [
    "NORTH", "SOUTH", "EAST", "WEST", "NE", "NW", "SE", "SW", "UP", "DOWN", "IN", "OUT",
]


class Hung(BaseException):
    """Python's parser loops forever on a stray ``>``/``)``; a case that does is a bug in the case.

    A ``BaseException`` so the CLI's own ``except Exception`` cannot swallow it."""


def _alarm(_signum, _frame):
    raise Hung


TIMEOUT_SECONDS = 120


def run(args: list[str]) -> tuple[int, str, str]:
    """Run ``zilch <args>`` from the repo root: (exit status, stdout, stderr)."""
    signal.signal(signal.SIGALRM, _alarm)
    signal.alarm(TIMEOUT_SECONDS)
    try:
        return _run(args)
    except Hung:
        raise SystemExit(f"zilch {' '.join(args)} did not finish in {TIMEOUT_SECONDS}s") from None
    finally:
        signal.alarm(0)


def _run(args: list[str]) -> tuple[int, str, str]:
    out, err = io.StringIO(), io.StringIO()
    status = 0
    old_argv = sys.argv
    sys.argv = ["zilch", *args]
    try:
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            try:
                converter.cli_main()
            except SystemExit as e:
                status = e.code if isinstance(e.code, int) else 1
    finally:
        sys.argv = old_argv
    return status, out.getvalue(), err.getvalue()


def write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="")


def cases() -> list[tuple[str, Path, bool]]:
    """(case name, path relative to the repo root, whether to also run ``-d``)."""
    found: list[tuple[str, Path, bool]] = []
    for source in sorted((ROOT / "games").glob("*/source")):
        if not source.is_dir():
            continue
        game = source.parent.name
        found.append((game, source.relative_to(ROOT), True))
        for zil in sorted(source.glob("*.zil")):
            found.append((f"{game}@{zil.name}", zil.relative_to(ROOT), False))
    for tree in sorted(TREES.iterdir()):
        if tree.is_dir():
            found.append((f"tree-{tree.name}", tree.relative_to(ROOT), True))
    return found


def main() -> int:
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    os.chdir(ROOT)

    all_cases = cases()
    failed = 0
    for name, path, with_dir in all_cases:
        case = OUT / name
        status, stdout, stderr = run([str(path), "--stdout"])
        failed += status != 0
        write(case / "stdout.grue", stdout)
        write(case / "stderr.txt", stderr)
        write(case / "status", f"{status}\n")
        if with_dir:
            with tempfile.TemporaryDirectory() as tmp:
                out_dir = Path(tmp) / "out"
                _, _, dir_stderr = run([str(path), "-d", str(out_dir)])
                write(case / "out.stderr.txt", dir_stderr.replace(str(out_dir), "<OUT>"))
                if out_dir.exists():
                    for file in sorted(out_dir.rglob("*")):
                        if file.is_file():
                            rel = file.relative_to(out_dir)
                            write(case / "out" / rel, file.read_text(encoding="utf-8"))
    trees = sum(1 for _, _, d in all_cases if d)
    print(
        f"wrote {len(all_cases)} zilch fixtures ({trees} trees, "
        f"{len(all_cases) - trees} single files; {failed} exit non-zero) "
        f"to {OUT.relative_to(ROOT)}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
