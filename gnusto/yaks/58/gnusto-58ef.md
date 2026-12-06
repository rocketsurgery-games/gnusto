---
id: gnusto-58ef
title: 'gnusto: terminal front end and slash commands'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:41Z'
parent: gnusto-a0d0
depends_on:
- gnusto-f8c3
tags:
- rust
---

Port `commands.py`, `tui.py` and `terminal_images.py`. The current TUI is a `rich` print loop with `input()`, not a full-screen app; port it as a `crossterm` styled print loop with kitty/iTerm2 image output, then decide whether a ratatui redesign (with `toque` snapshot tests and `ratatui-image`) is worth a separate yak.

#### 2026-12-06T15:23:39Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T15:23:46Z

*rust-port-planner*

Claim: worker `tui-1`, from `origin/rust-port` (221e4d1). Evidence: rendered-output conformance against Python's `tui.py` for every block type (`test_tui_render` ported), slash commands ported, and a live play with Gemini. Judge: coordinator.

#### 2026-12-06T15:26:30Z

*tui-1*

start: Sun Dec  6 15:26:29 UTC 2026; toplevel /Users/joel/Library/Application Support/delta/worktrees/364ba5zy3ene/gnusto; branch wip/tui-1 @ 221e4d1

#### 2026-12-06T15:42:23Z

*tui-1*

milestone 1 ($(date -u)): crates/gnusto now has a `gnusto` bin (clap, Python's flags), modules `commands` (every slash command), `tui` (render.rs: block -> Printed -> wrapped lines of styled runs, crossterm output; mod.rs: Console + loop), `terminal_images`, `open` (OpenGame), `debug` (the --debug view), and scripts/tui_fixtures.py (Python's render_block via a Rich console that forces ANSI, parsed back to runs; rules; image bytes; --plain transcripts). Rust renders match Python run for run on the first full comparison (700 renders at widths 80/40/20/120 and rule widths 1..120).
Decision: seam for web-1: main.rs parses --web/--port/--host like __main__.py and calls `serve(ServeOptions{game_path, host, port, debug, setup: ModelSetup})`, a stub in main.rs returning an error ("not built in yet (gnusto-54d5)"). web-1 replaces the body of `serve` (or its call) with `gnusto::web::...`. Shared, reusable pieces: `gnusto::commands::handle_command(line, &mut Session, saves_root) -> CommandResult{blocks, action}` (Python's shared command processor, usable by the web UI), `gnusto::OpenGame::{open,session}`, and `GameSession.debug` (+ `Executed.details`): with debug on, process_input emits a `ContentBlock::Debug` through on_blocks before each action's own blocks (Python's on_debug -> DebugInfo), so no signature change.
Decision: Splash is centered in Rust, flush left in Python: tui.py passes justify="center" to Text, but console.print joins Text objects into a new one with justify=None, so Python never centered it. Rust implements the stated intent; the fixture test masks only splash padding.

#### 2026-12-06T15:52:33Z

*tui-1*

milestone 2: all four conformance tests green against Python; docs/gnusto.md ("The terminal front end"), AGENTS.md and scripts/check updated; scripts/check running.
Decision: a Python fixture script IS practical, so there is one (scripts/tui_fixtures.py), not just golden Rust renders: Python's real SimpleTUI.render_block draws on a Rich console that forces ANSI (standard colors, fixed width); the ANSI is parsed back to lines of (text, bold/dim/italic/color) runs and compared run for run, which checks the style table, wrapping and rules at once. Golden plain-text Rust tests exist as well (tests/tui_render.rs).
Decision: word wrapping is Rich's algorithm ported (divide_line, rstrip_end, cell widths via unicode-width), not a crate: textwrap/etc. break differently (Rich keeps trailing spaces up to the width, folds long words by cells), and the transcripts are compared byte for byte at widths 80/47/30.
Decision: styles and images are for a terminal: off for --plain, NO_COLOR and pipes (Python forced Rich's colors even into a pipe). Escape bytes are crossterm's (ESC[38;5;Nm for palette colors), not Rich's ESC[3Nm; same colors.
Decision: kitty image from a file that is already PNG is sent as is; other formats decode+re-encode with the image crate (Python always re-encoded through PIL). Escape structure/chunking/iTerm2 bytes are identical (108 data cases + iTerm2 files byte for byte).
Decision: --debug is a ContentBlock::Debug emitted through on_blocks before each action's blocks (Python: on_debug -> DebugInfo, same order), so process_input's signature is unchanged for web-1. Needed Executed.details (raw results formatted by the new `debug` module, port of _format_compact_debug/_format_action_sexpr) and GameSession.debug. Not ported: Python's raw print() _debug_log lines (summaries, max-iterations).
Decision: /eval evaluates a form with the base evaluator and prints `=> <readable>`; effect constructors (move, set, ...) are applied as grue-repl does. Python's /eval goes through the REPL evaluator and prints the result object's repr (`=> QueryValue(value=3)`, a leak); the fixtures run Python with that one __str__ patched. REPL commands inside /eval ((do ...), (look)) are not supported. Like Python, only a list with a head is accepted.
Decision: /save also writes <slot>.knowledge.json and /load reads it, as the web UI does (Python's terminal /load kept the old graph).
Decision: --llm-narration is accepted and answers with an error (not ported, per agent-1's decision); --web/--port/--host are parsed and call the stub `serve` in main.rs (seam for web-1).
Decision: shared pieces other front ends can use: gnusto::commands::handle_command, gnusto::OpenGame. web-1: if you want the web UI's slash commands to match, call handle_command.
Finding (not mine to fix, gnusto-7107): live Gemini 2.5 flash via lm drops `target` and `direction` on every action, and on `go north` it wrote a ~2,000-character run-on into the `verb` field of a `move` action (see final message). LM_MODE=record exchanges are in the worker's scratch dir only.
Finding: a pty that was never sized reports 0x0 to crossterm; the console printed blank lines until terminal_size() fell back to 80x24 on zero. Fixed in terminal_images::terminal_size.

#### 2026-12-06T16:09:42Z

*tui-1*

Summary (tui-1): the `gnusto` binary (terminal front end), slash commands, terminal images, `--debug` view, fixtures and tests, in crates/gnusto.

Evidence:
- `scripts/check` green (exit 0, last lines "trace_conformance: ok"), run on the final tree.
- Conformance against Python (scripts/tui_fixtures.py -> gitignored crates/gnusto/tests/tui-fixtures/):
  tui_render: 700 renders identical run for run (616 block renders: 44 cases x 4 widths of every block type incl. wrapping/unicode/tabs/long words/speaker breaks, + 84 Rich rules at 21 widths); terminal_images: 18 detections, 108 escape outputs for image data, 16 for files (iTerm2 byte-identical; kitty same control data and picture, PNG bytes differ by design); commands: 7 turns + 32 slash commands of a played session identical (blocks, actions, debug view); transcripts: 17 `--plain` sessions byte-identical (4 games, widths 80/47/30, saves, reset, eof).
- Own tests: 13 tui_render, 20 terminal_images, 7 commands, 1 transcripts (+ the existing suite).
- Live: gnusto games/testgame --plain --debug --model gemini/gemini-2.5-flash played 4 commands (see final message); reproduces gnusto-7107 (target/direction dropped). A pty run showed styles, rustyline and /clear working.
Not done: Python's raw _debug_log lines; LLM narration; ratatui redesign (not judged worth a yak: the print loop is the Python design and what the tests pin).
Follow-ups: web-1 can call commands::handle_command / OpenGame; `serve` stub in main.rs to replace; play-grue skill unchanged (Python commands did not change).

#### 2026-12-06T16:09:43Z

*tui-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAKJjb5IBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-06T16:09:43Z

*tui-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-06T17:21:32Z

*rust-port-planner*

Landed (coordinator): merged wip/tui-1 (0f96d44) into rust-port as b0875b1, after web-1. Conflicts in AGENTS.md, Cargo.toml, lib.rs, docs/gnusto.md, Cargo.lock were parallel additions; kept both. Replaced the serve stub: `gnusto --web` now calls `gnusto::web::serve`. Full scripts/check passes, traces byte-identical. Smoke-tested the release binary: testgame --plain --debug with gemini-2.5-flash (take key, unlock+open chain) and --web on lurkinghorror (WS session, room change).
