"""Python's kernel answer keys, for the `frotz-explore` conformance test.

Writes the gitignored ``crates/frotz-explore/tests/fixtures/``; the Rust test
``tests/conformance.rs`` explores the same games with the Rust kernel and
compares ``render_answer_key`` byte for byte. ``scripts/check`` regenerates them
first; run by hand with::

    uv run python scripts/frotz_fixtures.py

What is dumped, one ``<id>.key`` (``render_answer_key`` with Python's default
``max_atoms=40``) and one ``<id>.full`` (every atom listed) per game, and an
``index.json`` recording the id, the game directory or corpus name, the state
cap used, and the headline numbers:

- every game of the ``tests/frotz/corpus.py`` corpus (``corpus-<name>``; their
  sources are written to ``corpus/<name>.grue`` so the Rust copies are checked
  against Python's), at the kernel's default cap (``DEFAULT_CAP``, 100 000):
  all eight finish;
- every game directory under ``games/`` that loads (``game-<name>``): ``mini``
  finishes; ``testgame``, ``zork1`` and ``lurkinghorror`` do not finish under
  any affordable Python cap, so they are dumped *capped* (``hit_limit``, a
  prefix of the BFS: the key then pins the exact search order, the states
  reached and the atoms still unknown). Caps are in ``GAME_CAPS``; a game not
  listed is probed at ``PROBE_CAP``, so a directory added later that finishes
  is picked up automatically. A directory that does not load (``amfv``,
  ``bureaucracy`` and ``enchanter`` have no ``:player`` yet) is skipped.

Python's kernel costs ~20 ms per state on Zork and ~0.7 s per state on Lurking
Horror, which is why the caps are what they are; the games run in parallel.
"""

import json
import shutil
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from grue import load_grue  # noqa: E402

from frotz.differential import kernel_report, render_answer_key  # noqa: E402
from tests.frotz.corpus import CORPUS  # noqa: E402

GAMES = ROOT / "games"
OUT = ROOT / "crates" / "frotz-explore" / "tests" / "fixtures"

DEFAULT_CAP = 100_000
PROBE_CAP = 25
GAME_CAPS = {
    "mini": DEFAULT_CAP,
    "testgame": 2000,
    "zork1": 300,
    "lurkinghorror": PROBE_CAP,
}
FULL = 10**9  # max_atoms for the unabridged key


def run(job: tuple[str, str, str, int]) -> dict | None:
    """One game: ``(id, label, path, cap)``; the entry for ``index.json``."""
    gid, label, path, cap = job
    try:
        world = load_grue(Path(path))
    except Exception as e:  # not a playable game yet
        print(f"skip {gid}: {e}", file=sys.stderr)
        return None
    report = kernel_report(label, world, cap)
    return {
        "id": gid,
        "kind": "corpus" if gid.startswith("corpus-") else "game",
        "path": str(Path(path).relative_to(ROOT)),
        "cap": cap,
        "states": report.num_states,
        "hit_limit": report.hit_limit,
        "goal_reachable": report.goal_reachable,
        "key": render_answer_key(report),
        "full": render_answer_key(report, FULL),
    }


def main() -> None:
    if OUT.exists():
        shutil.rmtree(OUT)
    (OUT / "corpus").mkdir(parents=True)

    jobs: list[tuple[str, str, str, int]] = []
    for game in CORPUS:
        src = OUT / "corpus" / f"{game.name}.grue"
        src.write_text(game.source)
        jobs.append((f"corpus-{game.name}", f"corpus/{game.name}", str(src), DEFAULT_CAP))
    for d in sorted(GAMES.iterdir()):
        if d.is_dir() and any(d.glob("*.grue")):
            jobs.append(
                (f"game-{d.name}", f"games/{d.name}", str(d), GAME_CAPS.get(d.name, PROBE_CAP))
            )

    with ProcessPoolExecutor() as pool:
        results = [r for r in pool.map(run, jobs) if r is not None]

    index = []
    for r in results:
        (OUT / f"{r['id']}.key").write_text(r.pop("key"), encoding="utf-8")
        (OUT / f"{r['id']}.full").write_text(r.pop("full"), encoding="utf-8")
        index.append(r)
    (OUT / "index.json").write_text(json.dumps(index, indent=1) + "\n", encoding="utf-8")
    for r in index:
        cap = " (capped)" if r["hit_limit"] else ""
        print(f"{r['id']}: states={r['states']} cap={r['cap']}{cap}")


if __name__ == "__main__":
    main()
