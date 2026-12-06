---
id: gnusto-99dd
title: Web UI sidebar keeps the previous room's exits and objects after a room change
status: hairy
type: task
priority: 3
created: '2026-12-06T16:55:59Z'
parent: gnusto-a0d0
tags:
- webui
- bug
---

The web UI's right sidebar goes stale after a room change, in Python's server and Rust's alike.

Repro (Lurking Horror, gemini-2.5-flash, tab in the foreground): start in Terminal Room, "go south". The establishing panel and the locator show Second Floor, but "Ways out" shows only `south Elevator` and "Here" still lists chair/hacker/PC.

The server frame is correct. A WebSocket client against the Rust server receives `room_enter` with exits north/west/up/down/south and objects `[@elevator-door-2]`, and Python's server shows the same stale sidebar. So the bug is in `RightSidebar.svelte`. The likely cause is the keyed `{#each ... (exit.direction)}` lists with `transition:slide`: the item whose key survives (`south`) updates in place, while new items never appear and outgoing ones never leave.

Fix in the Svelte UI. Add a Playwright check that the sidebar matches the room_enter block after a move.

#### 2026-12-06T18:26:19Z

*rust-port-planner*

play-1 could not reproduce this on the Rust server in headless Chromium (Playwright): the sidebar updated on every room change. I reproduced it twice in Delta's browser, against both the Rust and the Python server. It may depend on the browser or on timing; repro before fixing.
