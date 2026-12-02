---
id: gnusto-4ef2
title: 'grue: world model and loader (forms)'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:30Z'
parent: gnusto-f4f4
depends_on:
- gnusto-91f3
tags:
- rust
---

Port `forms.py` + `parser.py`: the top-level form registry becomes a `match`, `GrueWorld` becomes plain structs (`serde`-serializable), and `load_grue` concatenates files in the same order as `parser.py:121-135` and merges `builtins.grue`.

## Acceptance

Add a `--dump-world` JSON emitter on the Python side and diff the Rust dump against it for every game.

#### 2026-12-02T05:28:37Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T05:28:41Z

*rust-port-planner*

Claim: worker `world-1` on `rust-port`. Evidence: a Python `--dump-world` JSON emitter (in `scripts/`, not `src/`) and a Rust test whose dump is identical for every game, plus `scripts/check` green. Judge: coordinator.

#### 2026-12-02T05:30:47Z

*world-1*

Start: 2026-12-02T05:30Z (date -u). Toplevel: /Users/joel/Library/Application Support/delta/worktrees/vq1zbdtk5key/gnusto
Friction: branch `rust-port` did not exist locally or in `local` remote refs by name; `git checkout rust-port` failed. Found commit 3fd38c4 (gnusto-91f3, on top of 1a144bd cargo workspace) via `git ls-remote local` and created `rust-port` there. docs/grue-semantics.md exists only on main (read via git show main:...).

#### 2026-12-02T06:18:16Z

*world-1*

Milestone 1 (05:50Z): read forms.py/parser.py/sexpr.py param parsing; surveyed what the 4 games (lurkinghorror, zork1, mini, testgame) actually use. Findings that shape the loader:
- games rely on: unknown entity keywords being ignored (:fdesc x6, :text x2), `:behaviors <const-symbol>` resolving against earlier `def`s, `?x`/`x` defn params, defn docstring + multi-body (12), `(fn (?topic :entity) ..)` annotations (6), `:location nil`, `:blocked` exits (29), duplicate room/object definitions (later replaces, first position kept: inf-3, dome-ladder in LH).
- games never use: legacy `((k v))` property form, non-keyword junk in kwargs/properties/behaviors, fn bodies with >1 form, defn type annotations, nested defn at all (26 nested def, 0 nested defn).
Plan: crates/grue = world.rs (model), forms.rs (handlers as `match`), load.rs, dump.rs (canonical JSON), tests/world_dump.rs; scripts/dump_world.py.
