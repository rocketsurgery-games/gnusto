---
id: gnusto-f4f4
title: 'grue crate: world, evaluator, runtime (the embeddable core)'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:29Z'
parent: gnusto-6d07
depends_on:
- gnusto-91f3
tags:
- rust
---

The heart of the port: `src/grue/{forms,parser,expr,runtime,save}.py` (~7k lines) become the `grue` crate, which other Rust projects embed.

Design points (see [the research dok](/doks/topics/rust-port.md)):

- interned symbols; immutable `Rc` lists and maps; `im` persistent maps for `GameState`, so a snapshot is O(1) and rollback and frotz search drop the per-action `deepcopy`
- `indexmap` ordering wherever Python dict order is observable (contents, inventory, event queue; re-queue keeps or moves position exactly as Python does)
- integers as `i64` with checked arithmetic and floor `/` and `mod`
- `enum Mutation` and `enum EngineAction` as the single effect vocabulary, matched exhaustively by the runtime and by frotz

Done when every `grue-test` test passes under Rust with traces identical to Python.

#### 2026-12-02T05:28:37Z

*rust-port-planner · kind: move · from: hairy · to: shaving · child: gnusto-4ef2 · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T18:55:12Z

*rust-port-planner*

Ported and merged to main (88acf24) in the cutover. Open children are post-port follow-ups.

#### 2026-12-06T18:55:34Z

*rust-port-planner · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn
