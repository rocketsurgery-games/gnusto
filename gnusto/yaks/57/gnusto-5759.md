---
id: gnusto-5759
title: 'grue-analysis: mapgraph'
status: shorn
type: task
priority: 3
created: '2026-12-02T03:20:35Z'
parent: gnusto-6999
depends_on:
- gnusto-f4f4
tags:
- rust
---

Port `src/grue/mapgraph.py` (frontier, dangling refs, DOT). Golden: `frotz map` text, `--rooms` and `--dot` per game; `tests/frotz/test_map.py`.

#### 2026-12-02T13:06:36Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T13:06:40Z

*rust-port-planner*

Claim: worker `analysis-1` on `rust-port`, in a new `crates/grue-analysis`. Evidence: per module, Rust output identical to Python on every game (reduce: the test_reduce cases as golden pairs; lint/mapgraph/render: CLI output fixtures from `frotz lint/map/render`). `scripts/check` green. Judge: coordinator.

#### 2026-12-02T14:20:23Z

*analysis-1*

Start: Wed Dec  2 14:20:23 UTC 2026 in /Users/joel/Library/Application Support/delta/worktrees/19ryhw35t2x8/gnusto, branch rust-port.
Decision: API is build_map -> MapReport {room_count, exit_count, blocked_count, dangling: Vec<DanglingRef>} with a DanglingKind enum (Exit/Via/Visible/Location) instead of Python's strings; MapReport::frontier(), dangling_of(kind), and fails(strict, strict_refs) which is cmd_map's exit rule. format_text/to_dot return text without the trailing newline, like Python, so frotz adds one println.
Decision: Python's ex.blocked-is-None check is dropped: ExitTarget is To|Blocked, so a to-less exit always has a message (the loader guarantees it).
Decision: "dark" is :lit exactly false, as Python's `is False`; :lit 0 / nil is not dark (pinned by a fixture case).
Evidence: fixtures/map: 6 hand cases (test_map.py's CLEAN/DANGLING/nil-location plus unnamed world, dark rooms, odd directions, multi-source frontier, via/visible sort order, empty world) and 4 game dirs, each run through frotz.cli.main as plain, --rooms, --dot, --strict, --strict-refs: 30 + 20 = 50 outputs (stdout and exit status), all identical in Rust. test_map.py's 6 unit tests ported plus a strict-gate test. scripts/check green.

#### 2026-12-02T14:20:24Z

*analysis-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI-2cJIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T14:20:24Z

*analysis-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T14:44:09Z

*rust-port-planner*

Landed (coordinator): `rust-port` fast-forwarded to commit:fc3caac, which carries 80c22a7, 06039c5, 167cdfb and fc3caac. Re-ran `scripts/check` on that tree: exit 0, 23 test-result lines with no failures.
