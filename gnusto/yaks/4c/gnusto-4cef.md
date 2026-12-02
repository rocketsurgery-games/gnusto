---
id: gnusto-4cef
title: Cargo workspace on the rust-port branch
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:28Z'
parent: gnusto-6d07
depends_on:
- gnusto-dddd
tags:
- rust
---

Create the `rust-port` branch and a cargo workspace at the repo root (`crates/*`), edition 2024, beside `src/`. Crate list and boundaries are in [the research dok](/doks/topics/rust-port.md): `grue-syntax`, `grue`, `grue-analysis`, `grue-test`, `grue-repl`, `frotz`, `gnusto`, `filfre`, `zilch`.

Include: `rust-toolchain.toml`, workspace lints (clippy pedantic where sensible), a `scripts/check` that runs fmt, clippy, tests and the conformance diff, and `.gitignore` for `target/`. Note in AGENTS.md that the branch merges `main` regularly.
