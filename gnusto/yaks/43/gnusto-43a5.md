---
id: gnusto-43a5
title: 'frotz: kernel, differential harness and corpus'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:36Z'
parent: gnusto-78c1
depends_on:
- gnusto-190e
tags:
- rust
---

Port `kernel.py` and `differential.py` with `tests/frotz/corpus.py` (8 tiny games, hand-verified anchors). States are fingerprinted over interned slots (`FxHashMap`), snapshots are `im` clones, action enumeration order is deterministic.

## Acceptance

The answer key (`render_answer_key`) matches Python's on all corpus games and on Mini.

#### 2026-12-05T04:00:14Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:00:14Z

*rust-port-planner*

Claim: worker `explore-1` on `rust-port`, in a new library crate `crates/frotz-explore` (kernel, differential and corpus, then the reachability core). Evidence: kernel answer keys identical to Python's for every corpus game and Mini; `scripts/check` green. Judge: coordinator.

#### 2026-12-05T04:16:29Z

*explore-1*

explore-1 starting. date -u: Sat Dec  5 04:16:29 AM UTC 2026. toplevel: /home/joel/src/rs/gnusto/.delta/worktrees/e8fqvrpfr5ym/gnusto. Branch rust-port @ b6fc63d.
Plan: crate crates/frotz-explore (kernel, differential, corpus); scripts/frotz_fixtures.py writes gitignored crates/frotz-explore/tests/fixtures; Rust conformance test diffs answer keys; wired into scripts/check.
Python timing probe (cap 300): zork1 8.5s, testgame 0.5s, lurkinghorror 206s (20k atoms; 14.8s at cap 25); amfv/bureaucracy/enchanter have no :player so neither kernel can load them. testgame does NOT finish (hits 3000 states).

#### 2026-12-05T04:27:38Z

*explore-1*

Decision: fingerprint = per-entity "forms" (entity, location, props sorted by a per-run name rank, minus BOOKKEEPING_PROPS) interned in a StateTable (FxHashMap<Rc<Form>,id>); a Fingerprint is Rc<[u32]> of form ids + a queue id. Exact (Value is Hash+Eq, Grue `=`), not hash-only. Answer atoms are read off the interned forms, not per state.
Decision: the queue part of the fingerprint is the SET of (event, countdown), order-insensitive, exactly like Python's frozenset (queue firing order is not part of a state). Unsound in principle if two states differ only in queue order; kept for byte-identical state counts. Follow-up: an order-sensitive option when a layer needs it.
Decision: takeable/container/surface are read from the entity's INITIAL STATE properties (flags and implied props included), not from `:properties` only as Python does (Python's `world.objects[n].properties` ignores `:flags`, so a `:flags (takeable)` object is never takeable to Python's kernel = false NOs). Identical on every game today (none uses :flags); bool probe atoms still follow Python (literal `:properties` bools only) so atom counts match.
Decision: `held?` is "location == the game's player entity" (Python hard-codes the string "@player"); identical while every game's player is @player.
Decision: Action is an enum {Do{target,verb,args}, Wait} with Arg {Entity, Str, Int, Bool}; edges refer to an interned action table. Rendered text matches Python except booleans print `true` not `True`. Enumeration order and the (duplicate-containing) cartesian pools are Python's exactly.
Decision: BFS keeps only the frontier's GameState snapshots (Python keeps all); StateGraph keeps fingerprints, interned actions, edges, BFS parent edges (path_to). No rayon: grue::Runtime is Rc-based, not Send.
Decision: no change to crates/grue was needed (Game::entities, Runtime::snapshot/restore/exits/visible_objects/inventory, GameState::entity were already public).
Evidence: scripts/frotz_fixtures.py dumps Python's key (abridged + full) for 12 games: 8 corpus, games/mini (cap 100000, finishes), games/testgame (cap 2000, hit_limit), games/zork1 (cap 300, hit_limit), games/lurkinghorror (cap 25, hit_limit); amfv/bureaucracy/enchanter are not playable yet (no :player). Rust test conformance.rs: 12/12 games x 2 renderings byte-identical, plus corpus sources identical. Extra one-off (not in the gate): Zork at cap 2000 key byte-identical.
Evidence: tests: 13 kernel, 7 differential, 3 conformance, 1 doctest, all green; scripts/check green end to end (3m49s).
Timing (kernel_report: search + answer key + game load, same cap; Rust release): mini 20 states 1 ms vs Python 23 ms; corpus (8 games) ~0 ms each vs 6-32 ms; testgame cap 2000: 0.047 s vs 4.36 s (93x); zork1 cap 300: Rust 0.04 s vs Python 8.5 s; zork1 cap 2000: 0.27 s vs 66.9 s (250x; 42 s on a quieter box). Rust zork1 cap 20000: 3.0 s; lurkinghorror cap 300: 0.44 s (Python 206 s). Tools: scripts/frotz_timing.py, cargo run --release -p frotz-explore --example time_explore -- GAME CAP [key].

#### 2026-12-05T04:27:38Z

*explore-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAJzxb5IBxBCg_8DSgeNASrgoPHtnOl5O*

moved: shaving -> shorn

#### 2026-12-05T04:27:38Z

*explore-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-05T04:40:01Z

*rust-port-planner*

Landed (coordinator): merged commit:01e58a5 (with commit:631899b) into `rust-port` as 8df57f0, on top of align-1's d5ce29a. Clean merge. Re-ran `scripts/check` on the merged tree: exit 0. Answer keys: 12 games × 2 renderings identical. Reachability: 4 games, 193 rooms, 410 queries identical. Traces byte-identical.
