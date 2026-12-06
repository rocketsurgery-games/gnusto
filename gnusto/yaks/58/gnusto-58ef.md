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
