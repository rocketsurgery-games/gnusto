---
id: gnusto-266.5.4
title: '''Model open-ended action arguments as hidden knowledge variables (password/copy-protection):'
status: hairy
type: task
priority: 3
created: '2026-07-31T03:45:50Z'
parent: gnusto-266.5
depends_on:
- gnusto-43a5
tags:
- tooling
---

#### 2026-07-31T03:46:04Z

Deferred idea (user-originated). Open-ended value args (LH login 'xyzzy'/'plugh', combination locks) are not enumerable from object scope. Near-term (266.5.1) approximates by harvesting literal constants from source. Fuller model: treat KNOWLEDGE as hidden state -- a value arg becomes an available action argument only once the player 'knows' it (produced in prior output, or foreknowledge like the LH doc-check copy-protection password). Makes the action space state-dependent and monotone-growing, and models info puzzles honestly for reachability. Revisit after the constant-pool approximation proves insufficient.

#### 2026-12-02T03:49:46Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Build it in Rust on the ported kernel and differential harness [gnusto-43a5](/gnusto/yaks/43/gnusto-43a5.md). The Python corpus anchors carry over.