---
id: gnusto-6602
title: 'frotz: reachability core (room graph, gated BFS, SCCs)'
status: shorn
type: task
priority: 3
created: '2026-12-02T03:20:37Z'
parent: gnusto-78c1
depends_on:
- gnusto-190e
tags:
- rust
---

Port `reachability.py` on `petgraph`. Currently unwired in Python; port it with its tests and leave the wiring to the design yaks that own it.

#### 2026-12-05T04:00:14Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:00:14Z

*rust-port-planner*

Claim: worker `explore-1` on `rust-port`, in a new library crate `crates/frotz-explore` (kernel, differential and corpus, then the reachability core). Evidence: kernel answer keys identical to Python's for every corpus game and Mini; `scripts/check` green. Judge: coordinator.

#### 2026-12-05T04:28:18Z

*explore-1*

explore-1 starting gnusto-6602 after landing gnusto-43a5 (commit 631899b). date -u: Sat Dec  5 04:28:18 AM UTC 2026. toplevel: /home/joel/src/rs/gnusto/.delta/worktrees/e8fqvrpfr5ym/gnusto. Branch rust-port.
Plan: crates/frotz-explore/src/reachability.rs on petgraph 0.8 (DiGraph + EdgeFiltered/Bfs + tarjan_scc), ported tests, Python fixtures for every game dir (scripts/frotz_fixtures.py gains reach/<game>.json) compared in tests/reachability_fixtures.rs. Unwired, as in Python.

#### 2026-12-05T04:35:01Z

*explore-1*

Decision: reachability.rs ports reachability.py onto petgraph 0.8 (default-features off): RoomGraph = DiGraph<String, RoomEdge> + name index (as_petgraph() exposed); gated reachability is petgraph Bfs over an EdgeFiltered view with a caller gate `impl Fn(&RoomEdge) -> bool`; results are BTreeSet/BTreeMap, so output is deterministic (Python returns sets). It takes &GrueWorld like Python (works for parse_sources worlds), not Game.
Decision: sccs() is a hand-written ITERATIVE Tarjan over the petgraph graph, not petgraph::algo::tarjan_scc: petgraph's recurses once per room of the deepest path and overflowed the 2 MiB test-thread stack on a 20 000-room ring (the Python one is iterative for this reason). petgraph's tarjan_scc and kosaraju_scc are used as oracles in the conformance test (same partition on every game x 3 gate states). Components come out in completion order (reverse topological), deterministic.
Decision: petgraph is declared in the crate's Cargo.toml, not [workspace.dependencies], to keep the shared root manifest untouched while others edit it. Cargo.lock: only the petgraph additions (fixedbitset, foldhash, hashbrown 0.15.5, petgraph); cargo 1.100's re-resolve also wanted to downgrade 7 unrelated wasm-bindgen/js-sys/bumpalo entries, which I did not commit (`cargo build --locked` passes).
Decision: dark_rooms follows Python truthiness of the room's `:lit` literal (false, 0, "", () are dark; no :lit = lit); flags (`:flags`) are not consulted, as in Python.
Evidence: scripts/frotz_fixtures.py now also writes reach/<game>.json for every game directory that has .grue files (mini, testgame, zork1, lurkinghorror; amfv/bureaucracy/enchanter have no .grue yet): rooms, edges, barriers, dark rooms, per-room reach counts, and from the player's start under 3 gate states (open / ungated / every other barrier closed) reach sets, SCC partitions, and required barriers for every target. tests/reachability_conformance.rs: 4 games, 193 rooms, 130 required-barrier entries, 410 queries identical to Python (zork1: 110 rooms, 315 edges, 19 barriers; lurkinghorror: 71 rooms, 196 edges, 32 barriers).
Evidence: tests/reachability.rs ports test_reachability.py (all 6 Python tests, plus unknown start, gate-state SCCs, a 20 000-room ring) = 10 tests; 1 doctest. Not wired into the kernel or any CLI. scripts/check green (3m25s), exit 0.

#### 2026-12-05T04:35:02Z

*explore-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAJzxb5IBxBCg_8DSgeNASrgoPHtnOl5O*

moved: shaving -> shorn

#### 2026-12-05T04:35:02Z

*explore-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-05T04:40:01Z

*rust-port-planner*

Landed (coordinator): merged commit:01e58a5 (with commit:631899b) into `rust-port` as 8df57f0, on top of align-1's d5ce29a. Clean merge. Re-ran `scripts/check` on the merged tree: exit 0. Answer keys: 12 games × 2 renderings identical. Reachability: 4 games, 193 rooms, 410 queries identical. Traces byte-identical.
