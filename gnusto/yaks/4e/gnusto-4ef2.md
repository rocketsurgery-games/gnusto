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
