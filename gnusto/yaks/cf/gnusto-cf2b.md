---
id: gnusto-cf2b
title: 'Cutover: delete the Python, merge rust-port'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:43Z'
parent: gnusto-6d07
depends_on:
- gnusto-ecb4
- gnusto-320f
- gnusto-a0d0
- gnusto-0c74
- gnusto-7602
- gnusto-01b9
tags:
- rust
---

When everything above passes:

- full conformance green; a natural-language playthrough of Zork and Lurking Horror through the Rust harness (the `play-grue` skill) and the web UI
- update `docs/grue.md`, `docs/frotz.md`, `docs/gnusto.md`, `docs/filfre.md`, `README.md`, `AGENTS.md` (commands, the effect-sync rule), and the `grue-testing`, `play-grue` and `translate-zil` skills
- delete `src/`, `tests/`, `pyproject.toml`, `uv.lock`; `cargo install` replaces `pip install -e .`
- merge `rust-port` into `main` (with explicit sign-off)
