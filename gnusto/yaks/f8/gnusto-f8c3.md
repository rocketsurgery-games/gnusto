---
id: gnusto-f8c3
title: 'gnusto: parse-only agent loop'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:40Z'
parent: gnusto-a0d0
depends_on:
- gnusto-375f
- gnusto-748d
tags:
- rust
---

Port the agent loop (`agent.py:677-1009`): prompt assembly, structured response parsing, batch execution stopping on block/error, the stop conditions, history and summarization, `/hint`. The `test_parse_only_loop` cases run against a scripted `lm` backend. Carries over the open behaviour questions on the harness yaks rather than copying them silently.

#### 2026-12-06T04:22:03Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T04:22:07Z

*rust-port-planner*

Claim: worker `agent-1`, branched from `origin/rust-port` (eb4d344). Builds on `crates/gnusto` (harness-1) and `lm` by git dependency on rocketsurgery-games/lm. Evidence: the `test_parse_only_loop` cases ported as golden tests against a scripted (Replay) backend, identical to Python's loop decisions; `scripts/check` green. Judge: coordinator.

#### 2026-12-06T04:24:37Z

*agent-1*

start: Sun Dec  6 04:24:36 UTC 2026; toplevel /Users/joel/Library/Application Support/delta/worktrees/5bx3mn0qshsc/gnusto; branch wip/agent-1 @ eb4d344
