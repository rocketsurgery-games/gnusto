---
id: gnusto-6d07
title: Port gnusto to Rust
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:24Z'
tags:
- rust
---

Port the grue language and runtime, frotz, the gnusto harness, filfre and zilch from Python to Rust, so gnusto shares one language with the other Rust projects and the grue runtime can be embedded as a crate.

Research and the full rationale: [Porting gnusto to Rust](/doks/topics/rust-port.md).

## Approach

- **Branch:** the Rust code lives on a `rust-port` branch as a cargo workspace beside `src/` until cutover. Python stays working on `main`.
- **Conformance, not FFI:** the 693 `grue-test` tests plus a golden per-step trace are the oracle. Every Rust crate is diffed against the Python output on all games. No PyO3 bridge.
- **Fix Python-isms first:** semantics that are really CPython leaking into Grue (`str` formatting, `bool`=`int`, symbol=string, the effect-arg heuristic) get defined and fixed in Python on `main` before the Rust port copies them.
- **Don't port dead code:** `frotz/deferred`, the old `explorer`, `domains`, legacy tool-call and `EffectExecutor` paths.
- **Hard cutover** at the end: delete Python, merge the branch.

## Phases

1. Python prep on `main` (oracle + semantic cleanups)
2. Workspace and `grue-syntax`
3. `grue` core (the embeddable crate) and the conformance runner
4. `grue-analysis` (reduce, lint, mapgraph, render)
5. `frotz`
6. `lm` extensions (Anthropic, Gemini images)
7. `gnusto` harness (agent, TUI, web)
8. `filfre`, `zilch`
9. Cutover
