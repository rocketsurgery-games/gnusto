---
id: gnusto-58ef
title: 'gnusto: terminal front end and slash commands'
status: shaving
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
