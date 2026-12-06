---
id: gnusto-4c33
title: Rust-native coverage for what the Python comparisons covered
status: hairy
type: task
priority: 3
created: '2026-12-06T18:43:57Z'
parent: gnusto-6d07
tags:
- rust
---

The cutover (gnusto-cf2b) deleted every Python-vs-Rust comparison suite. Native replacements were written only where cheap. Gaps, each previously covered by a comparison on every game (or recorded Rust output pinned beside it): (1) frotz-explore kernel answer keys for Mini, corpus games and capped testgame/Zork/LH (also deleted: tests/pinned/*.key); (2) text of frotz lint/map/render/requires per game (frotz/tests/commands.rs now only checks status 0 and non-empty output; requires has one exact-text test on Mini); (3) grue-analysis render manifest/briefs/resolve_asset_key (render.rs deleted; render_units.rs stays); (4) gnusto harness on every game: context string, blocks, scene, knowledge-graph answers; (5) agent loop sessions on real games (agent_loop.rs uses a scripted engine only); (6) web HTTP responses and WebSocket frames per game (web.rs has 4 tests on testgame); (7) the transcript tool (gnusto::transcript has no test now); (8) TUI render at several widths and the zilch output text (trees.rs only checks status and a world header); (9) save/load of played states (save.rs round-trips only each game's initial state). Pick the valuable ones and write them with inline expectations; do not freeze Python or Rust output as fixtures (Joel, gnusto-cf2b). Source for the old comparisons: git show dd768d3:scripts/<name>_fixtures.py
