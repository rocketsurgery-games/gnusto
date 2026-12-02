---
id: gnusto-f27b
title: 'grue: embedding API for other Rust projects'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:33Z'
parent: gnusto-f4f4
depends_on:
- gnusto-190e
tags:
- rust
---

Define and document the public surface another Rust project uses to host a grue world: load from a directory or from in-memory sources, step with an action, read the outcome (output effects, reason, context), query the world, snapshot/restore, save/load. Keep it free of terminal, network and LLM dependencies, and check whether it should build for `wasm32` (no threads, no filesystem required).

Ship a small `examples/` host and rustdoc. The target project's needs shape this; see the ask on the epic.
