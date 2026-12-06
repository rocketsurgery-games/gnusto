---
id: gnusto-a25d
title: Move the web UI to crates/gnusto/webui
status: shaving
type: task
priority: 3
created: '2026-12-06T17:49:06Z'
parent: gnusto-cf2b
tags:
- rust
- webui
---

Move the Svelte app from src/gnusto/webui to crates/gnusto/webui, so that deleting src/ at the cutover keeps it. Update default_webui_dir, the web fixtures/tests, scripts/check, .gitignore, the docs and AGENTS.md. Python's web.py still serves it until the cutover, so point Python at the new path as well.

#### 2026-12-06T17:49:14Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving
