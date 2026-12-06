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
