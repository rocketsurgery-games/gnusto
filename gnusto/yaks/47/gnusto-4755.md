---
id: gnusto-4755
title: Kernel fingerprint ignores event-queue order (unsound per spec §7)
status: shaving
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
