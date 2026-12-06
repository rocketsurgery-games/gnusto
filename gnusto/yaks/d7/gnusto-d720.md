---
id: gnusto-d720
title: Extract lm into rocketsurgery-games/lm; somation and gnusto depend on it
status: shaving
type: task
priority: 2
created: '2026-12-06T03:53:11Z'
parent: gnusto-9168
tags:
- rust
---

Decision on [gnusto-9168](/gnusto/yaks/91/gnusto-9168.md) (Joel): extract `lm` into its own repo, `rocketsurgery-games/lm`, shared by somation and gnusto.

Steps:

1. Create the GitHub repo. This needs Joel, or `gh repo create rocketsurgery-games/lm --private` if he OKs it.
2. Move `crates/lm` (from somation's `lm-for-gnusto` branch, which has the Anthropic and image work) into it, keeping history if practical (`git subtree split` / `git filter-repo`). Add its own `Cargo.toml` workspace-free package metadata, a README, CI-equivalent checks, and a `rustfmt.toml`.
3. Switch somation to `lm = { git = "https://github.com/rocketsurgery-games/lm" }` and delete `crates/lm`. somation's build, clippy and the `oracle` tests stay green.
4. gnusto's `crates/gnusto` depends on the same git URL.

#### 2026-12-06T04:21:34Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving
