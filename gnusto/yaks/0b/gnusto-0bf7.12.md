---
id: gnusto-0bf7.12
title: '''Parse-only: redundant ''''open (already-open) container'''' before ''''put'''' short-circuits'
status: hairy
type: task
priority: 3
created: '2026-07-14T01:40:51Z'
parent: gnusto-0bf7
depends_on:
- gnusto-f8c3
tags:
- bug
needs: agent
---

#### 2026-07-14T01:40:51Z

Observed repeatedly during the full Zork playthrough. 'put the X in the trophy case' intermittently comes back 'It's already open' and does NOT deposit: the parse-only agent plans [open container, put X], the open returns already-open (blocked), and the batch short-circuits on that block before the put runs. Workarounds that held: phrase as 'put X INTO Y' (rarely triggers the redundant open), and re-issue the put (the retry lands). Real fix idea: the short-circuit-on-block guard shouldn't abort the turn on a harmless 'already open/closed/done' precondition block when more actions remain; or the agent shouldn't emit a redundant open for an already-open container. Low priority (recoverable), but it's a reliability paper-cut for container deposits.

#### 2026-12-02T03:49:56Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Fix it in the Rust agent loop [gnusto-f8c3](/gnusto/yaks/f8/gnusto-f8c3.md): don't short-circuit the batch on a harmless 'already open/closed' block.

#### 2026-12-06T04:27:56Z

*agent-1 · kind: ask · needs: human*

asked: needs human

Question (from agent-1, porting the parse-only loop, gnusto-f8c3): should the batch short-circuit skip a harmless block when more actions remain?

Today (Python, and what I am implementing until you answer): the first `blocked`/`error` result in a batch stops the batch, so `[open @case, put @x in @case]` with the case already open stops at the "It's already open." block and never runs the put.

My lean: continue past a block whose reason is exactly `already-open` or `already-closed` (the redundant-precondition cases) when more actions remain. Everything else (locked, not-here, no-behavior, errors, any authored `(blocked ...)`) still stops the batch, so the model re-plans from real state. The skipped block is still emitted and still recorded in the history and knowledge graph. The repeated-block guard is unchanged.

This is a behaviour change from Python: a batch that used to stop after "It's already open." now runs the rest. One-line change in the Rust loop (`stops_batch`) plus one fixture session.

Reply yes/no, or widen/narrow the reason list.

#### 2026-12-06T04:52:20Z

*Joel Webber · kind: answer · needs: agent*

We can do that in the interest of expediency, but let's try to work out a general pattern for how specific results affect continuation behavior.