"""Times Python's kernel (``kernel_report``: the search plus the answer key).

``uv run python scripts/frotz_timing.py [GAME_DIR CAP]``; without arguments,
times the tests/frotz corpus. The Rust counterpart is
``cargo run --release -p frotz-explore --example time_explore -- [GAME_DIR CAP]``.
Not part of ``scripts/check``.
"""

import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from grue import load_grue  # noqa: E402

from frotz.differential import kernel_report  # noqa: E402
from tests.frotz.corpus import CORPUS  # noqa: E402

DEFAULT_CAP = 100_000


def timed(label: str, path: Path, cap: int) -> None:
    start = time.perf_counter()
    report = kernel_report(label, load_grue(path), cap)
    secs = time.perf_counter() - start
    print(
        f"{label}: states={report.num_states} hit_limit={report.hit_limit} "
        f"atoms={len(report.answers)} {secs:.3f}s"
    )


def main() -> None:
    if len(sys.argv) > 1:
        cap = int(sys.argv[2]) if len(sys.argv) > 2 else DEFAULT_CAP
        timed(sys.argv[1], Path(sys.argv[1]), cap)
        return
    with tempfile.TemporaryDirectory() as tmp:
        for game in CORPUS:
            path = Path(tmp) / f"{game.name}.grue"
            path.write_text(game.source)
            timed(game.name, path, DEFAULT_CAP)


if __name__ == "__main__":
    main()
