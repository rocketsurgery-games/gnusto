---
id: gnusto-eed5
title: 'frotz: effects analyzer with an exhaustive Mutation match'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:36Z'
parent: gnusto-78c1
depends_on:
- gnusto-94d6
tags:
- rust
---

Port `effects.py` on the `Mutation`/`EngineAction` enums, matched with no `_` arm, so a new effect head is a compile error in the analyzer. This replaces `tests/frotz/test_effects_completeness.py` and the `HANDLED_EFFECT_MUTATIONS` constant; update the "keep frotz in sync" rule in AGENTS.md accordingly.

#### 2026-12-05T04:00:14Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:00:14Z

*rust-port-planner*

Claim: worker `static-1` on `rust-port`, in a new library crate `crates/frotz-analysis` (effects analyzer with an exhaustive Mutation match, then the backward analyzer). Evidence: effect analysis and `frotz requires` output identical to Python on every game; `scripts/check` green. Judge: coordinator.

#### 2026-12-05T04:06:44Z

*static-1*

static-1 start: Sat Dec  5 04:06:44 AM UTC 2026 toplevel /home/joel/src/rs/gnusto/.delta/worktrees/zqrfz5m5rcab/gnusto branch rust-port HEAD b6fc63d
