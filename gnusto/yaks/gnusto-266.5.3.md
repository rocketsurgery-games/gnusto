---
id: gnusto-266.5.3
title: '''Stronger differential check mode B: bisimulation verification of the abstraction'
status: hairy
type: task
priority: 3
created: '2026-07-31T03:45:50Z'
parent: gnusto-266.5
depends_on:
- gnusto-266.5.2
- gnusto-43a5
tags:
- tooling
---

#### 2026-07-31T03:46:04Z

Comparison mode B (deferred; mode A first per user). WHAT: verify the abstraction map alpha: S_concrete -> S_abstract is a BISIMULATION on each tiny corpus game, not just that goal-reachability agrees. A bisimulation requires two directions: (1) every concrete transition s->s' has an abstract image alpha(s)->alpha(s') (the abstraction does not DROP behavior); (2) every abstract transition A->A' has a concrete witness s->s' with alpha(s)=A, alpha(s')=A' (the abstraction does not INVENT behavior). 'Abstract image' = where a concrete state/edge lands after applying alpha. If both hold, concrete and abstract are behaviorally indistinguishable, so ANY reachability/temporal query agrees exactly -- the strongest soundness guarantee. Mode A (multi-goal reachability) only spot-checks reachability of chosen predicates and can miss a collapse that merges non-bisimilar states when no probed goal separates them. B is the gold standard esp. for the 4.3 reversibility quotient. Implement as: build kernel concrete graph, build abstract graph, check the two simulation conditions via the quotient map.

#### 2026-12-02T03:49:45Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Build it in Rust on the ported kernel and differential harness [gnusto-43a5](/gnusto/yaks/43/gnusto-43a5.md). The Python corpus anchors carry over.