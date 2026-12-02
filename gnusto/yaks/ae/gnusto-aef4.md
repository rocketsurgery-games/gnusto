---
id: gnusto-aef4
title: 'Port prep: conformance oracle and Python-ism cleanups on main'
status: hairy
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
