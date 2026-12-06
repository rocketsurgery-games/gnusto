---
id: gnusto-d720
title: Extract lm into rocketsurgery-games/lm; somation and gnusto depend on it
status: shorn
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

#### 2026-12-06T04:21:35Z

*rust-port-planner*

Done (coordinator).

- **`rocketsurgery-games/lm`**, `main` at 7f37a0f. It is `git subtree split` of somation's `crates/lm` from `lm-for-gnusto`, so somation's three lm commits are preserved. On top of that: an explicit standalone `Cargo.toml`, a README, a `rustfmt.toml` (house style: `max_width = 135`, `use_small_heuristics = "Max"`) and one `cargo fmt` commit. Standalone it passes `cargo test` (39 passed), clippy with `-D warnings`, and `cargo fmt --check`.
- **somation `lm-for-gnusto`**: aa96690 deletes `crates/lm`, and 904c007 switches the workspace dependency to `lm = { git = "https://github.com/rocketsurgery-games/lm" }` and updates the README and `models.toml`. A fresh clone of the pushed branch passes `cargo build --workspace`, clippy with `-D warnings`, and the `oracle` tests. I botched the add in aa96690, so the manifest and lock half landed separately in 904c007; each commit is coherent with the branch tip.
- Merging `lm-for-gnusto` into somation `main` is Joel's call. gnusto depends on `rocketsurgery-games/lm` directly, so it doesn't wait on that.

#### 2026-12-06T04:21:37Z

*rust-port-planner · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-06T04:21:37Z

*rust-port-planner · kind: change · section: none*

No user-facing change.
