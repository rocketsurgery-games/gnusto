"""Dump the Python reader's output for every game file, for the Rust conformance test.

For each ``games/**/*.grue`` this writes ``to_string(expr)`` for every top-level form
(via ``parse_all``), one form per line, to the same relative path under
``crates/grue-syntax/tests/fixtures/``. If Python raises ``SExprError`` the fixture
holds ``ERROR: <message>`` instead, so the Rust reader is held to the same errors.

The ``grue-syntax`` test ``games_round_trip`` compares its own output to these files.
``scripts/check`` regenerates them first; run by hand with::

    uv run python scripts/sexpr_fixtures.py
"""

import shutil
import sys
from pathlib import Path

from grue.sexpr import SExprError, parse_all, to_string

ROOT = Path(__file__).resolve().parent.parent
GAMES = ROOT / "games"
OUT = ROOT / "crates" / "grue-syntax" / "tests" / "fixtures"


def render(source: str) -> str:
    try:
        return "".join(to_string(expr) + "\n" for expr in parse_all(source))
    except SExprError as e:
        return f"ERROR: {e}\n"


def main() -> int:
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)

    files = sorted(GAMES.rglob("*.grue"))
    errors = 0
    for path in files:
        rel = path.relative_to(ROOT)
        text = render(path.read_text(encoding="utf-8"))
        errors += text.startswith("ERROR: ")
        dest = OUT / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(text, encoding="utf-8", newline="")
    print(f"wrote {len(files)} fixtures to {OUT.relative_to(ROOT)} ({errors} errors)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
