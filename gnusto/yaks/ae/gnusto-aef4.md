---
id: gnusto-aef4
title: 'Port prep: conformance oracle and Python-ism cleanups on main'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:24Z'
parent: gnusto-6d07
tags:
- rust
- lang
---

Work that lands on `main`, in Python, before or alongside the Rust port, so the port implements a defined language and has an oracle to diff against. See "Python semantics that leak into Grue" in [the research dok](/doks/topics/rust-port.md).

Each cleanup is a language change: per AGENTS.md it gets discussed, documented in `docs/grue.md`, and tested, and the games are fixed in the same change.

#### 2026-12-02T04:11:10Z

*rust-port-planner · kind: move · from: hairy · to: shaving · child: gnusto-dddd · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T11:18:03Z

*rust-port-planner*

Port prep complete. Every rule in [docs/grue-semantics.md](code:docs/grue-semantics.md) is implemented in Python on `main` (status line updated in commit:7160c85).

Landed: dead code (commit:d6e32c2), trace oracle (commit:8a9d24a), golden table (commit:585a54a), spec (commit:02a1a16), value types / printing / maps / undeclared reads (commit:15ddefe..commit:55d398b), effects as constructor calls (commit:cdb3e2f), lossless saves (commit:88ab31d), one effect engine (commit:9508efa), error kinds (commit:9141631).

Final numbers on `main`:

- pytest: 1364 passed, 6 skipped (889 at the start)
- grue-test: 720
- conformance table: 531 cases
- frotz lint: clean on all games

#### 2026-12-02T11:18:04Z

*rust-port-planner · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T11:18:04Z

*rust-port-planner · kind: change · section: changed*

Grue's semantics are now defined by a written spec and implemented in Python: distinct value types, real maps, effects as constructor calls, one effect engine, closed error kinds and lossless saves.
