# Experiments

Throwaway R&D and archived prototypes related to rendering and visual style.
Code here is **not** part of the live system, **not** maintained, and may have
stale imports. The durable design decisions distilled from this work live in
[`../docs/render.md`](../docs/render.md).

The Python implementation of gnusto (`grue`, `gnusto`, `frotz`, `filfre`, `zil`) was deleted at
the Rust cutover (gnusto-cf2b); its last commit is `dd768d3` on `rust-port`. The scripts below that
import those packages (`grue.render`, `filfre.cli`) do not run any more; to rerun one, check out
that commit and use its `pyproject.toml`.

| Dir / file | What it is |
|------------|------------|
| [`dynamic-composition/`](dynamic-composition/) | **Archived** runtime scene-composition system (retired). `scene_renderer.py`, `render_cache.py`, and a `README.md` post-mortem of what worked / didn't. Imports are stale (the Grue render API it depended on was simplified). |
| [`composition/`](composition/) | Transparent-overlay & stepwise composition experiments (`overlay.py`) with findings in `REPORT.md` — empty stages, stepwise > single-shot, spatial-text framing. |
| [`layout/`](layout/) | Standalone graphic-novel **layout** prototype (HTML/CSS/JS) plus `compose.py` and Lurking Horror scenarios. Seeded the content-block vocabulary now in the real UI. |
| [`old-art/`](old-art/) | Superseded / unused source art pulled out of the games' `assets/` so there's no confusion (e.g. the black-and-white pencil era, unused alternate refs, old prompt notes). |
| [`art-sourcing-research.md`](art-sourcing-research.md) | Notes on finding contract artists for hand-drawn reference art. |

## Why these are kept

The dynamic-composition architecture was sound; it was limited by current
image-model capabilities for multi-reference conditioning. We retired it in favor
of a **static** pipeline (single-subject generation + UI-layer composition; see
`../docs/render.md`). These dirs preserve the research so we can revisit the
aspirational dynamic approach if/when models improve, without re-deriving the
findings.
