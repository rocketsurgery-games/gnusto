---
id: gnusto-a920
title: 'grue-analysis: render manifest and briefs'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:35Z'
parent: gnusto-6999
depends_on:
- gnusto-f4f4
tags:
- rust
---

Port `src/grue/render.py` (`build_render_manifest`, `assemble_brief`, `assemble_style`, `resolve_asset_key`, `lint_render`). Golden: `frotz render` output per game; `test_render.py` (64).
