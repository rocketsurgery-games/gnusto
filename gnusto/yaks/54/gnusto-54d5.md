---
id: gnusto-54d5
title: 'gnusto: axum web server, protocol-compatible with the Svelte UI'
status: hairy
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
