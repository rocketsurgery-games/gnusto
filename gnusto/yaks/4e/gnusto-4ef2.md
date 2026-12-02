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
