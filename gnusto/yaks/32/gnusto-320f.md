---
id: gnusto-320f
title: 'frotz CLI: reach and analyze on the kernel, plus map/lint/render/requires'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:38Z'
parent: gnusto-78c1
depends_on:
- gnusto-43a5
- gnusto-a7ee
- gnusto-d020
- gnusto-5759
- gnusto-a920
tags:
- rust
---

A `clap` CLI with the current subcommands. `map`, `lint`, `render` and `requires` keep their output (golden-tested). `reach` and `analyze` are rebuilt on the kernel instead of porting the old explorer, so their output changes; they are checked against the kernel answer keys rather than the old Python output. Add `frotz kernel` / `frotz differential` (the answer-key CLI).

#### 2026-12-02T03:21:41Z

*rust-port-planner · kind: ask · needs: human*

asked: needs human

Today `frotz reach` and `frotz analyze` run on the old `explorer.py`, which has known soundness defects ([otr.12](/gnusto/yaks/gnusto-otr.12.md), [otr.14](/gnusto/yaks/gnusto-otr.14.md)). The plan rebuilds them on the kernel instead of porting the explorer, so their output will change, and there's no Python output to golden-test them against. They'd be checked against the kernel answer keys instead.

Is it OK that they won't match the current output? The alternative is to re-root them on the kernel in Python first, which is extra work that gets thrown away.

Lean: yes, rebuild them in Rust only.

#### 2026-12-02T03:37:08Z

*Joel Webber · kind: answer · needs: agent*

Yup, that makes sense to me. Let's not drag anything along that's unsound.

#### 2026-12-02T03:46:51Z

*rust-port-planner · kind: pickup*

picked up

Decision: rebuild `reach` and `analyze` on the kernel in Rust only, checked against kernel answer keys rather than the old Python output. Nothing unsound comes along: the old explorer and its defect yaks are retired (see notes on otr.12, otr.15).

#### 2026-12-05T04:58:32Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:58:32Z

*rust-port-planner*

Claim: worker `cli-1` on `rust-port`, in a new `crates/frotz` (clap binary). Evidence: `map`, `lint`, `render` and `requires` stdout and exit status byte-identical to Python on every game; `reach` and `analyze` rebuilt on the kernel and checked against the kernel answer keys; new `frotz kernel` and `frotz differential` subcommands. `scripts/check` green. Judge: coordinator.

#### 2026-12-05T05:06:41Z

*cli-1*

Started: date -u = Sat Dec  5 05:06:32 UTC 2026; toplevel = /home/joel/src/rs/gnusto/.delta/worktrees/mkm2r7cad88j/gnusto; branch rust-port @ 8e0cc9f.

#### 2026-12-05T05:17:17Z

*cli-1*

Milestone 1 (crates/frotz written, builds): clap bin `frotz` with map/lint/render/requires (thin wrappers over grue-analysis / frotz-analysis), reach/analyze on the kernel, kernel, differential. CLI conformance (binary vs Python fixtures): lint 56, map 50, render 98, requires 595 runs = 799 identical (stdout, status; requires also stderr).
Decision: added `Kernel::explore_to`/`explore_to` (stop_at_goal) to frotz-explore, additive; `explore` unchanged. Without it reach on Zork would always run to the cap.
Decision: reach/analyze drop `--max-depth`, `--deep`, `--from` (kernel is exhaustive so depth/tracked-refs are meaningless; Python ignored --from). Gains `--max-states` (default 100000).
Decision: exit status for reach/analyze: 0 YES, 1 NO, 3 unknown (cap hit). Never NO on a capped search.
Decision: goal specs error on unknown entities/properties/events instead of silently answering NO (typo guard); goals on `moves`/`score` un-project that bookkeeping prop in the kernel.
