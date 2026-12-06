---
id: gnusto-54d5
title: 'gnusto: axum web server, protocol-compatible with the Svelte UI'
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

Port `web.py` to `axum` + `tower-http`: `/`, `/game/theme.css`, `/assets/*`, static `dist/`, and `/ws` with the exact message sequence (blocks…, `scene_context`, `room_enter` or `state_update`, `turn_complete`). The blocking agent runs in `spawn_blocking` with a channel to the socket. `test_web.py` becomes an integration test; the Svelte UI is checked in a browser.

#### 2026-12-06T15:23:41Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T15:23:47Z

*rust-port-planner*

Claim: worker `web-1`, from `origin/rust-port` (221e4d1), arc 54d5 → ebf9. Evidence: WebSocket message sequence identical to Python for scripted sessions (`test_web` ported), the Svelte UI checked in a browser against the Rust server, and the transcript tool output identical. Judge: coordinator.

#### 2026-12-06T15:26:43Z

*web-1*

start: Sun Dec  6 15:26:42 UTC 2026; toplevel /Users/joel/Library/Application Support/delta/worktrees/4a78f299b5r9/gnusto; branch wip/web-1 @ 221e4d1

![gnusto-web-1-lurkinghorror-gemini](gnusto-54d5/gnusto-web-1-lurkinghorror-gemini.png)
