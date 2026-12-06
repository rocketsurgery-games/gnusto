---
id: gnusto-cf2b
title: 'Cutover: delete the Python, merge rust-port'
status: shaving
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

#### 2026-12-06T17:49:05Z

*rust-port-planner*

Decisions (Joel, 2026-12-06):
- Python conformance comparisons: keep Python only as long as the transition needs it, then delete the comparison suites with the Python. They compare against a partial implementation, so they are not golden. No frozen fixtures.
- Web UI moves out of src/ to the usual Rust-crate place: crates/gnusto/webui.
- Not ported, accepted: --llm-narration, web /eval, web --debug.

Found on the first live Anthropic run: the default Sonnet 4.5 was retired on 2026-11-30, and Claude 5.5 models reject a forced tool_choice and a temperature (Python broke the same way, via litellm). Fixed on the Rust side: lm 3ae33a5 uses output_config.format JSON output; gnusto aliases are now sonnet/opus/haiku 5.5, with no temperature for anthropic/ models. Landed as rust-port 30edef5; the gate passes. Live: testgame on the default model plays (unlock+open+go in one command; /hint on haiku-5-5).

#### 2026-12-06T17:49:13Z

*rust-port-planner · kind: move · from: hairy · to: shaving · child: gnusto-be5e · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving
