---
id: gnusto-266.5
title: 'State-graph kernel restart: concrete reference oracle + layered sound abstraction'
status: hairy
type: task
priority: 2
created: '2026-07-15T03:32:22Z'
parent: gnusto-266
tags:
- tooling
---

#### 2026-07-15T03:32:33Z

Ground-up restart of winnability/reachability analysis (supersedes explorer.py + deferred/). Built the reference KERNEL: src/frotz/kernel.py (concrete BFS oracle over the exact state graph) + games/mini/ (hand-enumerable fixture) + tests/frotz/test_kernel.py (5 tests) + docs/design/state-graph-kernel.md (the formal LTS, the layered sound-abstraction stack, correctness methodology).

Two lessons the kernel surfaced immediately: (1) 'fully concrete' is INFINITE -- the engine's move counter (@player:moves) grows unbounded, so the first sound reduction (cone-of-influence: drop vars no guard/goal reads) is mandatory just to be finite; kernel.BOOKKEEPING_PROPS is the hand-coded degenerate case. (2) permissive actions manufacture explosion -- allowing put into non-containers blew the 2-room game past 100k states; put must target containers/surfaces (matching the effect model). Scale post-fix: Mini=20 states instant; Zork hits a 2000-state cap in ~42s without finishing -> motivates the layers.

Abstraction stack (each = sound transformer + differential test vs kernel): 4.1 cone-of-influence projection (the rigorous 'tracked refs'; fixes the old over-aggressive collapse), 4.2 value-domain/numeric-interval abstraction (ties to 266.3, l8k, 81s), 4.3 reversibility/independence quotient (otr.14, reachability.py), 4.4 residual concrete search. Next proposed increment: a differential-test harness (kernel vs a layer over a corpus of tiny games), then land 4.1 as the first proven layer. explorer.py/deferred stay until parity, then hard-cutover.

#### 2026-09-28T16:35:41Z

*Joel Webber*

PROGRESS. Children .1 (oracle-honesty) and .2 (differential harness + corpus) are SHORN. .1: enumerate_actions is now a true sound superset -- multi-arg cartesian + source-literal value-arg pool (LH login / combination locks enumerable; foreknowledge-only residual -> .4). .2: src/frotz/differential.py (static_atoms probe set, kernel answer key, differential() classifying false-NO=unsound vs over-approx=imprecise) + tests/frotz/corpus.py (8 tiny games seeded to stress each layer, hand-verified anchors) + tests, frotz suite 152 green. NEXT INCREMENT: 4.1 cone-of-influence, filed as child [gnusto-5c82](/gnusto/yaks/5c/gnusto-5c82.md) (ready; deps .2). Deferred: .3 bisimulation mode B, .4 hidden-knowledge args. Follow-up idea (unfiled): a frotz kernel / frotz differential CLI to eyeball a games answer key on demand (the throwaway demo that produced the example output was deleted).

#### 2026-12-01T21:53:45Z

*Joel Webber · kind: move · from: shaving · to: hairy*

moved: shaving -> hairy

#### 2026-12-02T03:49:47Z

*rust-port-planner*

Port note: the kernel restart moves to Rust ([gnusto-43a5](/gnusto/yaks/43/gnusto-43a5.md)). Its remaining layers (de89, .3, .4) depend on that, and explorer.py/deferred/ are retired at the port rather than at parity. The duplicate layer-4.1 yak 5c82 is slaughtered in favour of de89, and e27f is absorbed into [gnusto-320f](/gnusto/yaks/32/gnusto-320f.md).

#### 2026-12-06T04:22:05Z

*rust-port-planner · kind: move · from: hairy · to: shaving · child: gnusto-4755 · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T17:03:44Z

*Joel Webber · kind: move · from: shaving · to: hairy*

moved: shaving -> hairy