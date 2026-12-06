---
id: gnusto-a25d
title: Move the web UI to crates/gnusto/webui
status: shorn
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

#### 2026-12-06T18:03:18Z

*webui-1*

Moved src/gnusto/webui -> crates/gnusto/webui (git mv, 100% renames; commit aaba3bd on wip/webui-1). Updated default_webui_dir (CARGO_MANIFEST_DIR/webui/dist), Python WEBUI_DIR, the 'Web UI not built' hint in Rust and Python (the web conformance fixtures record it for the no-ui case; scripts/check regenerates them from Python, so both stay identical), README, docs/gnusto.md, .sightmap/gnusto.yaml, serve.rs docs. Nothing to change: scripts/check, AGENTS.md, .agents/skills (no references), root .gitignore (the UI carries its own .gitignore with node_modules/dist, moved with it), vite/svelte/tsconfig (no path assumptions). Evidence: npm ci && npm run build OK; target/release/gnusto games/testgame --web --port 8761: / 200 (byte-identical to dist/index.html), /_app/index-*.js 200, /_app/index-*.css 200; scripts/check exit 0. Decision: the default dir is still compile-time CARGO_MANIFEST_DIR; embedding/exe-relative lookup is not done, filed as gnusto-a5b5 under gnusto-a0d0.

#### 2026-12-06T18:03:19Z

*webui-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAKO6fJIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn
