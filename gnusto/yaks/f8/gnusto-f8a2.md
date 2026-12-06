---
id: gnusto-f8a2
title: Web UI sidebar keeps the previous room's exits and objects after a room change
status: shorn
type: task
priority: 3
created: '2026-12-06T16:55:44Z'
parent: gnusto-a0d0
tags:
- webui
- bug
---

The web UI's right sidebar goes stale after a room change, in Python's server and Rust's alike.

Repro (Lurking Horror, gemini-2.5-flash, tab in the foreground): start in Terminal Room, "go south". The establishing panel and the locator show Second Floor, but "Ways out" shows only `south Elevator` and "Here" still lists chair/hacker/PC.

The server frame is correct. A WebSocket client against the Rust server receives `room_enter` with exits north/west/up/down/south and objects `[@elevator-door-2]`, and Python's server shows the same stale sidebar. So the bug is in `RightSidebar.svelte`. The likely cause is the keyed `{#each ... (exit.direction)}` lists with `transition:slide`: the item whose key survives (`south`) updates in place, while new items never appear and outgoing ones never leave.

Fix in the Svelte UI. Add a Playwright check that the sidebar matches the room_enter block after a move.

#### 2026-12-06T16:56:40Z

*rust-port-planner*

Duplicate of gnusto-99dd (created twice by a retried command).

#### 2026-12-06T16:56:44Z

*rust-port-planner · kind: move · from: hairy · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shorn
