---
id: gnusto-4755
title: Kernel fingerprint ignores event-queue order (unsound per spec §7)
status: shorn
type: bug
priority: 2
created: '2026-12-05T04:40:01Z'
parent: gnusto-266.5
tags:
- rust
- tooling
---

Found by `explore-1` porting the kernel ([gnusto-43a5](/gnusto/yaks/43/gnusto-43a5.md), its Decision 2): the kernel fingerprint treats the event queue as an **unordered set** (Python `frozenset`, mirrored in Rust so the state counts match). [docs/grue-semantics.md](code:docs/grue-semantics.md) §7 makes queue order semantic: events fire in insertion order, so two states that differ only in queue order can behave differently. The kernel can then merge non-equivalent states, which is unsound: a false NO in the oracle everything else is measured against.

Fix (Rust only, under the port freeze): fingerprint the queue as an ordered sequence of (event, countdown). Measure the state-count change on the corpus, Mini and Zork-capped. Make sure the differential corpus still agrees, and add a corpus game where two events' order decides the outcome.

The Python kernel stays as it is (frozen). Python and Rust answer keys will then legitimately differ, so record that in the fixture comparison.

#### 2026-12-06T04:22:05Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T04:22:11Z

*rust-port-planner*

Claim: worker `kernel-2` on `rust-port` (`crates/frotz-explore`), arc 4755 → cd92. Judge: coordinator.

#### 2026-12-06T04:27:21Z

*kernel-2*

Started: Sun Dec  6 04:27:21 UTC 2026 · toplevel: /Users/joel/Library/Application Support/delta/worktrees/yn63q1841dmr/gnusto · branch wip/kernel-2 from origin/rust-port eb4d344 · kernel-2

Baseline (eb4d344, release build, cargo run --example time_explore): corpus mini 20, sealed 2, combo 2, twoarg 8, counter 5, oneway 3, oneway_ok 12, independent 4; games/mini 20 (finishes); testgame cap 2000 -> 2000 hit_limit; zork1 cap 2000 -> 2000 hit_limit; zork1 cap 100000 -> 100000 hit_limit; lurkinghorror cap 300 -> 300.
Plan: fingerprint queue in firing order (no sort); new Rust-only corpus game 'eventorder' (two indefinite events, ev-a sets :x, ev-b toggles :x, armed only after both queued, so the pull order alone decides :x); test with a test-local copy of the old set-fingerprint BFS to show the false NO; conformance keeps Python comparison where keys are identical, Rust-pinned keys otherwise.

#### 2026-12-06T04:31:45Z

*kernel-2*

Decision: the queue in a Fingerprint is the ORDERED sequence of (event, countdown) in firing order (the runtime's own queue order, docs/grue-semantics.md §7); the per-run name-rank sort on the queue is gone (still used for props). QueueId interning is unchanged (exact, keyed by the Vec). No fingerprint option or flag: hard cutover.
Decision: new corpus game `eventorder` is Rust-only (CorpusGame gains `in_python: bool`; the conformance test compares corpus sources with Python only for in_python games; Python's tests/ are frozen). Two levers queue ev-a / ev-b (pull order = queue order), arming needs both and locks the levers, so only queue order tells a,b from b,a apart; ev-a sets :x, ev-b toggles it, so :x is true only after b,a. Old (set) fingerprint: 5 states, victory NO (false NO); new: 7 states, victory YES, witness `pull @lever-b, pull @lever-a, arm @machine`.
Decision: the "old fingerprint" in the tests is a test-local BFS on the kernel's public parts (queue as BTreeSet by event name), not a kernel option. tests/kernel.rs: queue_order_is_part_of_the_fingerprint (same forms + same queue as a set, different Fingerprint, arm gives different outcomes), a_queue_blind_fingerprint_makes_a_false_no_and_the_kernel_does_not, and a check that on the 8 Python corpus games old and new searches have identical (goal, states).
Decision: NO game diverges from Python's answer keys. Measured with examples/time_explore.rs (new `queue_order_merges` = states of the new search equal to another once queue order is forgotten; 0 means the old and new search are the same graph): 0 on all 8 Python corpus games, Mini, testgame (cap 2000), zork1 (caps 300, 2000, 100000), lurkinghorror (caps 25, 300). So conformance.rs still compares all 12 games x 2 renderings with Python's keys, unchanged; no Rust-pinned key is needed (a header comment says where one would go). Only `eventorder` differs (merges=1), and it is not in Python's corpus.
Evidence (state counts, before eb4d344 -> after, release): corpus mini 20->20, sealed 2->2, combo 2->2, twoarg 8->8, counter 5->5, oneway 3->3, oneway_ok 12->12, independent 4->4, eventorder (new, Rust-only) 5 (old fingerprint) -> 7; games/mini 20->20; testgame cap 2000 2000->2000 (hit_limit, 0 merges); zork1 cap 2000 2000->2000 (0 merges); zork1 cap 100000 100000->100000 (0 merges); lurkinghorror cap 300 300->300 (0 merges). Zork's queue never holds two events in two orders within the first 100k states, so the change costs nothing there.

#### 2026-12-06T04:48:24Z

*kernel-2*

Summary: queue order now in the fingerprint; eventorder corpus game + tests (old fingerprint false NO shown in tests/kernel.rs); no game diverges from Python's keys (queue_order_merges=0 everywhere else). scripts/check green (exit 0, after fixing a venv whose packages were half-uninstalled, and a clippy unused-mut). Committing as one commit on wip/kernel-2.

#### 2026-12-06T04:48:26Z

*kernel-2 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAKFwzpIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-06T04:48:26Z

*kernel-2 · kind: change · section: none*

No user-facing change.

#### 2026-12-06T15:23:23Z

*rust-port-planner*

Landed (coordinator): merged `wip/kernel-2` (commit:56cc53b, commit:1c297b6) into `rust-port` as 221e4d1. Clean merge. `scripts/check` exit 0, answer keys 12 games (4 pinned as Rust-only divergences) × 2 renderings. Pushed.
