---
id: gnusto-a920
title: 'grue-analysis: render manifest and briefs'
status: shorn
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

#### 2026-12-02T13:06:36Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T13:06:40Z

*rust-port-planner*

Claim: worker `analysis-1` on `rust-port`, in a new `crates/grue-analysis`. Evidence: per module, Rust output identical to Python on every game (reduce: the test_reduce cases as golden pairs; lint/mapgraph/render: CLI output fixtures from `frotz lint/map/render`). `scripts/check` green. Judge: coordinator.

#### 2026-12-02T14:42:06Z

*analysis-1*

Start: Wed Dec  2 14:42:06 UTC 2026 in /Users/joel/Library/Application Support/delta/worktrees/19ryhw35t2x8/gnusto, branch rust-port.
Decision: no change to crates/grue was needed. resolve_asset_key takes a `&mut grue::Interp` (built with Interp::load, so every world function is visible, like Python's GrueRuntime._functions) and binds ?self; results interpret Keyword/Str/Nil like Python. Errors: RenderError::{Invalid, Eval(GrueError)}.
Decision: Python's duck-typed entity (`getattr(entity,"render")`) becomes Renderable<'w>, a borrowed view built with From<&GrueRoom|&GrueObject|&GrueEvent>; its methods are is_renderable/variants/keyset/brief_for_variant. Manifest entries use EntityKind enum + Option fields; kind().as_str() gives the JSON strings.
Decision: assemble_style / assemble_brief / render_aspect take (&VisualStyle, &Interner names, ...) because the Rust loader keeps style values as Exprs; falsy checks and str() of values follow Python (`""`, nil, false, 0 are absent; True/False print Python-style). Style values that are lists/maps are treated as absent (Python would print their repr; no game does this).
Decision: render_reads returns an ordered de-duplicated Vec, not a set (Python's set order varies per run); lint_render returns the same LintFinding type as lint, with py_repr/py_list helpers so messages like "['a', 'b']" match Python byte for byte.
Decision: the frotz render report is library code, not test-only: render_report(world, path, RenderOptions) -> (text, fails) and render_json(world, path) write exactly the CLI output (json.dumps indent=2 with ensure_ascii escapes), plus find_asset / orphan_assets / assets_dir / SUPPORTED_IMAGE_EXTS (the lookup frotz, filfre fill and gnusto each duplicate in Python). The later frotz CLI yak only has to print.
Evidence: fixtures/render: 10 hand cases (every test_render.py scenario plus selector shapes, locality, event beats, unicode/escape/quote JSON, falsy/odd style hooks, orphans/missing with odd file names) each run through frotz.cli.main in 7 flag combinations with real asset dirs, + 4 game dirs x 7 runs; also style/aspect per kind (5 kinds), assembled brief+aspect per manifest entry, and resolve_asset_key for every selector (21 resolutions, incl. error kinds). 227 + 188 = 415 outputs compared, identical. Checked the test can fail: changing "Palette: " fails both. 35 unit tests ported from test_render.py (render_units.rs). scripts/check green.

#### 2026-12-02T14:42:07Z

*analysis-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI-2cJIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T14:42:07Z

*analysis-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T14:44:10Z

*rust-port-planner*

Landed (coordinator): `rust-port` fast-forwarded to commit:fc3caac, which carries 80c22a7, 06039c5, 167cdfb and fc3caac. Re-ran `scripts/check` on that tree: exit 0, 23 test-result lines with no failures.

#### 2026-12-05T03:59:44Z

*rust-port-planner*

Integration (coordinator): `grue-analysis` was written against the pre-runtime `Interp<'a>` with a borrowed `MemoryWorld`; runtime-1 removed both. commit:b22a5c3 makes `resolve_asset_key` take `&mut Interp`, and the render tests evaluate selectors in a `grue::Runtime`. Render conformance is unchanged: 10 cases (227 outputs), 4 games (188), identical.
