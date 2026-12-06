---
id: gnusto-cf2b
title: 'Cutover: delete the Python, merge rust-port'
status: shorn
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

#### 2026-12-06T18:30:54Z

*cutover-1*

Decision: inventory before deleting (cutover-1, from rust-port dd768d3). Nothing a developer uses lacks a Rust counterpart, so no `yaks ask`.

Python packages (`src/`, all deleted with `pyproject.toml`/`uv.lock`):
- `grue` (`sexpr`, `forms`, `expr`, `runtime`, `effects`, `values`, `gmap`, `errors`, `save`, `parser`) -> `crates/grue-syntax` + `crates/grue`
- `grue/builtins.grue` -> NOT deleted. `crates/grue/src/load.rs` `include_str!`s it from `src/grue/`, so it moves to `crates/grue/src/builtins.grue`.
- `grue.test` (`grue-test`) -> `crates/grue-test`
- `grue.repl` (`grue-repl`) -> `crates/grue-repl`
- `grue.{lint,reduce,mapgraph,render}` -> `crates/grue-analysis`
- `grue.converter` + `zil` (`zilch`) -> `crates/zilch`
- `frotz.{cli,effects,backward}` -> `crates/frotz`, `crates/frotz-analysis`; `frotz.{kernel,differential,reachability}` -> `crates/frotz-explore`
- `frotz.{explorer,domains,state}` -> deliberately not ported (docs/frotz.md): `frotz reach`/`analyze` run on the Rust exact kernel instead. Their pytest suites (`test_domains`, `test_state`) go with them.
- `filfre` -> `crates/filfre`
- `gnusto.*` (agent, llm, knowledge, state, commands, tui, terminal_images, render, web) -> `crates/gnusto` (web UI assets in `crates/gnusto/webui`). Accepted as not ported: `--llm-narration`, web `/eval`, web `--debug`.

Scripts:
- `make_transcript.py` -> `crates/gnusto/examples/make_transcript.rs` (the play-grue skill and its walkthrough files must be re-pointed)
- `frotz_timing.py` -> `crates/frotz-explore/examples/time_explore.rs`
- `dump_world.py`, `sexpr_fixtures.py`, `save_fixtures.py`, `zilch_fixtures.py`, `analysis_fixtures.py`, `frotz_fixtures.py`, `frotz_analysis_fixtures.py`, `harness_fixtures.py`, `agent_fixtures.py`, `web_fixtures.py`, `transcript_fixtures.py`, `tui_fixtures.py`, `repl_fixtures.py`, `filfre_fixtures.py`, `trace_conformance.sh` -> comparison-only (they write gitignored fixtures that the Rust `*conformance*`/comparison tests diff against, or diff Python `grue-test --trace` against Rust). Deleted, with those Rust tests and their `.gitignore` entries.
- `scripts/check` is kept, Rust only.

Tests:
- `tests/**.py` pytest suites: the Rust crates carry ports (headers say "port of tests/..."); deleted. Exceptions noted: `test_domains`/`test_state` (frotz explorer, not ported, see above).
- `tests/conformance/{eval.grue,fixtures/,README.md}` is data, not Python-derived: the expectations are in `eval.grue` itself and `crates/grue/tests/conformance.rs` is the driver. Kept, moved to `crates/grue/tests/conformance/`. Only `test_eval_table.py` is deleted.

Not touched: `experiments/` (archived art-research scripts; two of them import the deleted `grue.render` / `filfre.cli`). Will add a note in `experiments/README.md` and file a follow-up yak.

#### 2026-12-06T18:48:45Z

*cutover-1*

Decision: Rust tests removed, and what coverage went with them (cutover-1, wip/cutover-1 8ca9824 + 0bd7bcf).

Removed (they read Python-generated, gitignored fixtures): frotz-explore `conformance`, `reachability_conformance` (+ `tests/pinned/*`, the Rust-pinned keys only they read; `CorpusGame::in_python` dropped); frotz `conformance`; grue-analysis `render.rs`, and the fixture halves of `lint.rs`, `mapgraph.rs`, `reduce.rs`; frotz-analysis fixture halves of `effects.rs`, `requires.rs`; grue `world_dump`, `save` (Python saves); grue-syntax round trip (Python reader output); zilch `conformance`; filfre `conformance`; grue-repl `session` (Python sessions); gnusto `conformance`, `sessions`, `transcript`, `transcripts`, the fixture halves of `web`, `commands`, `tui_render`, `terminal_images`. The `.gitignore` fixture entries are gone, and so are the dev-deps only they used.

Kept: every self-contained test, and `crates/grue/tests/conformance.rs` with `eval.grue` (expectations are in the table, not in Python; moved to crates/grue/tests/conformance/). `crates/grue/src/dump.rs` stays (`tests/load.rs` uses `to_json`).

Replaced cheaply (inline expectations, no frozen output): frotz `tests/commands.rs` (lint/map/render/requires run on every game, `map --dot FILE`, error statuses); grue-syntax round trip (every game file reads and print is a fixed point); grue-repl `session.rs` (6 scripted sessions: look, actions/effects, errors, save/reset/load, endings world, missing game); grue `save.rs` (every game's initial state saves, loads and re-saves byte-identical); zilch `tests/trees.rs`; filfre `tests/brief.rs`; frotz-analysis `requires` exact text on Mini; gnusto `web.rs` index route test.

Coverage lost, with no cheap replacement (follow-ups filed):
- gnusto-975b: `reduce`. tests/grue/test_reduce.py (557 lines) had its cases carried only by the Python fixture; 4 native tests remain.
- gnusto-4c33: kernel answer keys on real games, per-game text of lint/map/render/requires, render manifest/briefs/asset keys, gnusto harness on every game (context string, blocks, KG), agent-loop sessions on real games, web frames per game, the transcript tool (no test now), TUI render widths, zilch output text, save of played states.
- gnusto-de46: ~280 Python mentions in Rust comments, and the Python-format emulation in output (pystr/pyfmt, `True`/`None` in `frotz requires`).
- gnusto-1b92: experiments/ Python scripts; pytest mentions under games/ (untouched: games/ is not edited by the cutover).

#### 2026-12-06T18:48:46Z

*cutover-1 · commit: 0bd7bcf56fdb2eb1923a8e73613c6dd7ed03451f*

cutover-1 result: wip/cutover-1 pushed (8ca9824 delete Python + comparisons, 0bd7bcf docs/skills), based on rust-port dd768d3. Not shorn: waiting for Joel's approval of the merge into main.

- Gate: `scripts/check` green with `python3`, `python`, `uv`, `pytest`, `pip` shadowed on PATH by stubs that exit 99 (none called): fmt, clippy -D warnings, cargo test --workspace (629 tests), `grue-test games/` (720 tests), `frotz lint` on the four games. `cargo build --release` ok.
- Smoke (release binaries): `frotz reach --to "@key@player" games/testgame` YES in 1 step; `zilch --help`; `filfre brief games/lurkinghorror` prints briefs (testgame and mini have no render specs, so their brief is empty); `grue-repl` piped `(look)` prints @cell; `gnusto games/testgame --plain --model gemini/gemini-2.5-flash` with piped "look around" / "take the key" -> "You pick up the key." (live Gemini). `grue-test games/testgame` exits 1 with "No test files found": testgame has no tests; zork1 (213) and lurkinghorror (507) pass.
- `grep -rnE "\.py\b|pytest|uv run|pip install"` outside docs/playthroughs: remaining hits are experiments/ (archived art scripts, note added to experiments/README.md), `.gitignore` (compose.py), and games/ (history notes; games/ untouched). See gnusto-1b92.
- Friction: README claimed the web UI dev server proxies to the backend, but vite.config.ts has no proxy; removed the claim. serve.json (`uv run python -m gnusto`) now runs `cargo run --release -p gnusto`.

#### 2026-12-06T18:52:22Z

*rust-port-planner*

Landed on rust-port (coordinator): cutover-1's 8ca9824 + 0bd7bcf, plus 88acf24 dropping .python-version. scripts/check re-run with python3/python/uv/pip/pytest stubbed to fail: exit 0, no stub called, cargo tests green, grue-test 720/720, frotz lint clean on 4 games. origin/main..rust-port is a fast-forward. Waiting on Joel's sign-off to merge into main.

#### 2026-12-06T18:55:02Z

*rust-port-planner*

Merged (coordinator, with Joel's sign-off): main fast-forwarded 478ff91 -> 88acf24 and pushed; rust-port deleted on origin. The Mac's gnusto worktree is on main at 88acf24, clean.

#### 2026-12-06T18:55:03Z

*rust-port-planner · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn
