---
id: gnusto-037d
title: 'somation: cargo fmt --check is red on main; add rustfmt.toml'
status: hairy
type: task
priority: 4
created: '2026-12-06T02:58:04Z'
parent: gnusto-6d07
tags:
- rust
---

Found by `lm-1`: `cargo fmt --check` fails on somation `main`: 296 hunks workspace-wide, with no `rustfmt.toml`. The house style looks like `max_width = 135` with `use_small_heuristics = "Max"`. Add that `rustfmt.toml` to somation, run `cargo fmt` once as its own commit, and make fmt part of the lint bar. Somation housekeeping, not gnusto; filed here because the gnusto port surfaced it.

#### 2026-12-06T04:21:38Z

*rust-port-planner*

Partly addressed: the extracted `lm` repo has the `rustfmt.toml` and is fmt-clean. Somation's other crates are still red; that stays somation housekeeping.
