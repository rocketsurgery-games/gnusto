---
id: gnusto-a0d0
title: gnusto harness in Rust (agent, TUI, web)
status: hairy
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
