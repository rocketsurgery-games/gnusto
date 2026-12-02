---
id: gnusto-4cef
title: Cargo workspace on the rust-port branch
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:28Z'
parent: gnusto-6d07
tags:
- rust
---

Create the `rust-port` branch and a cargo workspace at the repo root (`crates/*`), edition 2024, beside `src/`. Crate list and boundaries are in [the research dok](/doks/topics/rust-port.md): `grue-syntax`, `grue`, `grue-analysis`, `grue-test`, `grue-repl`, `frotz`, `gnusto`, `filfre`, `zilch`.

Include: `rust-toolchain.toml`, workspace lints (clippy pedantic where sensible), a `scripts/check` that runs fmt, clippy, tests and the conformance diff, and `.gitignore` for `target/`. Note in AGENTS.md that the branch merges `main` regularly.

#### 2026-12-02T04:33:33Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving
