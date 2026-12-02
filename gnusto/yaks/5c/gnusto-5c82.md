---
id: gnusto-5c82
title: 'Implement abstraction layer 4.1 cone-of-influence projection: drop vars no guard/goal transitively reads, differential-tested vs kernel'
status: dead
type: task
priority: 2
created: '2026-09-28T16:34:56Z'
parent: gnusto-266.5
depends_on:
- gnusto-266.5.2
tags:
- tooling
---

#### 2026-09-28T16:35:41Z

*Joel Webber*

Scoping (not started). Layer 4.1 of the abstraction stack (docs/design/state-graph-kernel.md 4.1). Drop every state variable not transitively read by any transition guard or the goal predicate; the remaining projection is a bisimulation w.r.t. the tracked set, so goal-reachability is preserved exactly. This is the rigorous, computed generalization of kernel.BOOKKEEPING_PROPS (which hand-drops moves/score) and of the old explorers ad-hoc tracked-refs -- but sound this time. Dependency relation comes from the effect model (frotz.effects reads/modifies, now complete per otr.13). Validate with the 266.5.2 harness: differential vs kernel over the corpus must be exact (ok=True), especially the counter game (must not collapse the numeric gate) and the sealed/oneway negatives (must not manufacture reachability). This is where the OLD explorer went wrong (over-projected, false NO), so the corpus counter + sealed + oneway are the key regression probes.

#### 2026-12-02T03:49:29Z

*rust-port-planner*

Slaughtered: duplicate of [gnusto-de89](/gnusto/yaks/de/gnusto-de89.md) (both are layer 4.1, cone-of-influence). de89 has the acceptance criteria.

#### 2026-12-02T03:50:11Z

*rust-port-planner · kind: move · from: hairy · to: dead · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> dead