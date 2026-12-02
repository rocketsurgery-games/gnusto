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

#### 2026-12-02T04:33:58Z

*rust-port-planner*

Claim: worker `syntax-1` owns this yak and [gnusto-91f3](/gnusto/yaks/91/gnusto-91f3.md), one after the other, on branch `rust-port`. Coordinated by `rust-port-planner`. Evidence: `cargo fmt --check`, `cargo clippy --workspace -- -D warnings` and `cargo test --workspace` are green, and `scripts/check` runs them.

#### 2026-12-02T04:39:14Z

*syntax-1*

Starting yak 1 as syntax-1. date -u: Wed Dec  2 04:39:13 UTC 2026
yaks path: /Users/joel/.local/share/yaks/farms/gnusto-1c3711bf/gnusto/yaks/4c/gnusto-4cef.md
toplevel: /Users/joel/Library/Application Support/delta/worktrees/861snvv88d6v/gnusto
Branch rust-port (cut from main d6e32c2). Plan: Cargo.toml workspace (resolver 3, edition 2024), rust-toolchain.toml, .gitignore, scripts/check (fmt, clippy, test; conformance diff and sexpr fixtures added later), AGENTS.md "Rust port" section.
