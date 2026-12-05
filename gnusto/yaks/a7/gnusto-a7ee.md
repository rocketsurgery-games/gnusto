---
id: gnusto-a7ee
title: 'frotz: backward analyzer and requires'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:37Z'
parent: gnusto-78c1
depends_on:
- gnusto-eed5
tags:
- rust
---

Port `backward.py` (1.5k lines of condition decomposition) and `frotz requires`. Highest risk of semantic drift: golden-test `requires` output on every game.

#### 2026-12-05T04:00:14Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:00:14Z

*rust-port-planner*

Claim: worker `static-1` on `rust-port`, in a new library crate `crates/frotz-analysis` (effects analyzer with an exhaustive Mutation match, then the backward analyzer). Evidence: effect analysis and `frotz requires` output identical to Python on every game; `scripts/check` green. Judge: coordinator.

#### 2026-12-05T04:06:44Z

*static-1*

static-1 start (yak 2 queued behind eed5): Sat Dec  5 04:06:44 AM UTC 2026 toplevel /home/joel/src/rs/gnusto/.delta/worktrees/zqrfz5m5rcab/gnusto
