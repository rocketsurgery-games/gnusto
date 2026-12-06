---
id: gnusto-a0d0
title: gnusto harness in Rust (agent, TUI, web)
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:39Z'
parent: gnusto-6d07
depends_on:
- gnusto-f4f4
- gnusto-9168
tags:
- rust
---

Port `src/gnusto` (~5k lines) onto the `grue` crate and `lm`. The Svelte web UI stays as it is: the WebSocket protocol is kept byte-compatible.

#### 2026-12-05T04:58:32Z

*rust-port-planner · kind: move · from: hairy · to: shaving · child: gnusto-375f · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T18:55:16Z

*rust-port-planner*

Ported and merged to main (88acf24) in the cutover. Open children are post-port follow-ups.

#### 2026-12-06T18:55:35Z

*rust-port-planner · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn
