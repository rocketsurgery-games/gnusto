---
id: gnusto-b87d
title: Unify the TUI and web slash commands on commands::handle_command
status: hairy
type: task
priority: 3
created: '2026-12-06T17:21:35Z'
parent: gnusto-a0d0
tags:
- rust
- harness
---

The slash commands exist twice in Rust: `crates/gnusto/src/commands.rs` (tui-1, public `handle_command`) and a private copy in `crates/gnusto/src/web/session.rs` (web-1). Both were ported from `commands.py` in parallel. Make the web session call `commands::handle_command`, keeping the web wire output byte-identical (the `web` test), and delete the copy.
