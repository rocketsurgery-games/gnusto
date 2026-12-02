---
id: gnusto-383b
title: 'grue (Rust): follow main''s value cleanups in the loader and world dump'
status: shaving
type: task
priority: 1
created: '2026-12-02T07:35:07Z'
parent: gnusto-f4f4
tags:
- rust
---

After `main` gained the value cleanups (`gnusto-8e81`, `gnusto-024c`), merging into `rust-port` (31b4f64) breaks `world_dump_matches_python`:

- `:context` is now a map literal `{:k v}` (victory/defeat, exits). The Rust loader still expects the old `((k v))` list.
- Python's `GrueFn.params` now keep the `?` (`?obj`); the dump no longer strips it. Rust should drop its one-`?`-stripping special case.
- Property values may now be maps (`SMap`), entities (`Entity`), symbols and keywords. Check that `scripts/dump_world.py` lowers them the same way on both sides.

Fix the Rust loader and the dump so the test is green again, then `scripts/check`.

#### 2026-12-02T07:35:19Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T07:35:20Z

*rust-port-planner*

Claim: worker `world-2` on `rust-port`. Evidence: `scripts/check` green, with world dumps identical for 4/4 games. Judge: coordinator.
