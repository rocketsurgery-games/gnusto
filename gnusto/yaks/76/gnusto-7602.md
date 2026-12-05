---
id: gnusto-7602
title: grue-repl in Rust
status: shaving
type: task
priority: 3
created: '2026-12-02T03:20:33Z'
parent: gnusto-6d07
depends_on:
- gnusto-190e
tags:
- rust
---

Port `src/grue/repl.py` with `rustyline`: evaluate expressions and actions against a loaded game, inspect state, history.

#### 2026-12-05T04:58:32Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:58:32Z

*rust-port-planner*

Claim: worker `repl-1` on `rust-port`, in a new `crates/grue-repl`. Evidence: a scripted REPL session (stdin transcript) with output identical to Python's `grue-repl` on every game, plus `scripts/check` green. Judge: coordinator.

#### 2026-12-05T05:04:38Z

*repl-1*

Start: Sat Dec  5 05:04:38 AM UTC 2026 ; toplevel /home/joel/src/rs/gnusto/.delta/worktrees/1mpmb0kxgs68/gnusto; branch rust-port @ 8e0cc9f
