"""Python's `filfre` output for the `filfre` conformance test.

Writes the gitignored ``crates/filfre/tests/fixtures/conformance.json``: Python's
``filfre.cli.main`` run on every game under ``games/`` and on the render cases of
``scripts/analysis_fixtures.py`` (worlds with assets on disk), for ``brief`` and
``fill --dry-run`` with several flag sets, plus ``fill`` runs that draw nothing
(every requested key skipped or unknown) and the CLI-level cases of
``tests/filfre/test_cli.py``. Each run records its arguments, stdout, stderr
and exit status; ``brief --out`` runs also record the files written. The Rust
test runs the same arguments through the ``filfre`` binary and requires equal
results. ``scripts/check`` regenerates them first; run by hand with::

    uv run python scripts/filfre_fixtures.py

Games run from the repository root as ``games/<name>``; a case runs in its own
scratch directory as ``case.grue``, so relative paths are stable. An absolute
scratch ``--out`` directory is written ``<DIR>`` in the recorded text.
"""

import contextlib
import io
import json
import os
import sys
import tempfile
from pathlib import Path

from analysis_fixtures import RENDER_CASES

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "crates" / "filfre" / "tests" / "fixtures"

MINI_GAME = """
(world :name "Test Game" :player @player
  :visual-style (:prompt "Inked horror." :palette "dark blues" :aspect-ratio "1:1"))
(object @player :description "you")
(room @lab :description "Lab" :rdesc "An empty dingy lab.")
(object @microwave
  :description "microwave"
  :render (fn () (if (:open self) "open" "closed"))
  :rdesc (:open "Microwave, door open." :closed "Microwave, door closed."))
"""


def run_filfre(args: list[str], scrub: str = "") -> dict:
    from filfre.cli import main

    out, err = io.StringIO(), io.StringIO()
    old_argv = sys.argv
    sys.argv = ["filfre", *args]
    status = 0
    try:
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            try:
                main()
            except SystemExit as e:
                status = e.code if isinstance(e.code, int) else (0 if e.code is None else 1)
    finally:
        sys.argv = old_argv
    stdout, stderr = out.getvalue(), err.getvalue()
    if scrub:
        stdout, stderr = stdout.replace(scrub, "<DIR>"), stderr.replace(scrub, "<DIR>")
    return {"args": args, "stdout": stdout, "stderr": stderr, "status": status}


def manifest_keys(target: str) -> list[str]:
    from grue import load_grue
    from grue.render import build_render_manifest

    return [e.key for e in build_render_manifest(load_grue(target))]


def target_runs(target: str, out_dir: str, scrub: str) -> dict:
    """The runs for one game or case: `target` is the path the CLI is given."""
    keys = manifest_keys(target)
    first = keys[0] if keys else "nothing"
    runs = {
        "brief": run_filfre(["brief", target]),
        "brief_key": run_filfre(["brief", target, "--key", first]),
        "brief_key_missing": run_filfre(
            ["brief", target, "--key", "no-such-key", "--key", first, "--key", "also-not"]
        ),
        "brief_out": run_filfre(["brief", target, "--out", out_dir], scrub),
        "fill_dry": run_filfre(["fill", target, "--dry-run"]),
        "fill_dry_force": run_filfre(["fill", target, "--dry-run", "--force"]),
        "fill_dry_aspect": run_filfre(["fill", target, "--dry-run", "--aspect-ratio", "3:2"]),
        "fill_dry_key": run_filfre(["fill", target, "--dry-run", "--key", first]),
        "fill_dry_key_missing": run_filfre(
            ["fill", target, "--dry-run", "--key", "no-such-key", "--key", first, "--force"]
        ),
        "fill_dry_seed": run_filfre(["fill", target, "--dry-run", "--seed", "7"]),
        # Nothing to draw (the key does not exist), so no model is involved.
        "fill_nothing": run_filfre(["fill", target, "--key", "no-such-key"]),
    }
    files = {}
    for path in sorted(Path(out_dir).glob("*.txt")) if Path(out_dir).is_dir() else []:
        files[path.name] = path.read_text()
    runs["brief_out"]["files"] = files
    return runs


def main() -> int:
    games = {}
    os.chdir(ROOT)
    for d in sorted(p for p in (ROOT / "games").iterdir() if any(p.glob("*.grue"))):
        if not d.is_dir():
            continue
        with tempfile.TemporaryDirectory() as tmp:
            out_dir = str(Path(tmp) / "briefs")
            games[d.name] = target_runs(f"games/{d.name}", out_dir, tmp)

    cases = []
    sources = [("mini", MINI_GAME, [])] + [(n, s, f) for n, s, f in RENDER_CASES]
    for name, source, files in sources:
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "case.grue").write_text(source, encoding="utf-8")
            if files:
                Path(tmp, "assets").mkdir()
                for f in files:
                    Path(tmp, "assets", f).write_text("", encoding="utf-8")
            os.chdir(tmp)
            try:
                runs = target_runs("case.grue", "briefs", "")
            finally:
                os.chdir(ROOT)
        cases.append({"name": name, "source": source, "files": files, "runs": runs})

    # CLI-level cases: errors and usage. Help text differs between argparse and
    # clap, so those runs are compared on status (and stdout presence) only.
    cli = {}
    with tempfile.TemporaryDirectory() as tmp:
        os.chdir(tmp)
        try:
            Path(tmp, "bad.grue").write_text("(room @a", encoding="utf-8")
            cli["no_command"] = run_filfre([])
            cli["generate_needs_prompt"] = run_filfre(["generate"])
            cli["brief_needs_game"] = run_filfre(["brief"])
            cli["unknown_command"] = run_filfre(["paint"])
            cli["brief_missing_game"] = run_filfre(["brief", "missing"])
            cli["fill_missing_game"] = run_filfre(["fill", "missing", "--dry-run"])
            cli["brief_bad_game"] = run_filfre(["brief", "bad.grue"])
            cli["fill_bad_game"] = run_filfre(["fill", "bad.grue", "--dry-run"])
        finally:
            os.chdir(ROOT)

    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "conformance.json").write_text(
        json.dumps({"games": games, "cases": cases, "cli": cli}, indent=1, ensure_ascii=False)
        + "\n",
        encoding="utf-8",
    )
    n_runs = sum(len(g) for g in games.values()) + sum(len(c["runs"]) for c in cases)
    print(
        f"filfre: {len(games)} games, {len(cases)} cases, {n_runs} runs, {len(cli)} cli cases"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
