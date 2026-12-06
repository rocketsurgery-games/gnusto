---
id: gnusto-be5e
title: 'Cutover check: natural-language Zork and Lurking Horror playthroughs on the Rust harness'
status: shorn
type: task
priority: 3
created: '2026-12-06T17:49:05Z'
parent: gnusto-cf2b
tags:
- rust
- harness
---

The cutover criterion from gnusto-cf2b: natural-language playthroughs of Zork I and The Lurking Horror through the Rust harness, using the default Anthropic model (claude-sonnet-5-5), in the terminal (`gnusto GAME`) and in the web UI (`gnusto GAME --web`, driven in a browser). Report the transcripts and every parser or harness failure, with a yak for each real bug.

#### 2026-12-06T17:49:13Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T18:25:19Z

*play-1*

Done. Zork I: 122 commands, LH terminal: 129 commands (phase 7 of 15), LH web: 10 turns via Playwright, 237/251 terminal commands first-try OK. Bugs filed: gnusto-0416 (P2 hacker give food), gnusto-74cb, gnusto-9eb3, gnusto-ac25, gnusto-0de9 (P3), gnusto-5deb, gnusto-58fb (P4). gnusto-99dd did not reproduce on the Rust web UI. No code changed. See docs/playthroughs/SUMMARY-gnusto-be5e.md on wip/play-1.

#### 2026-12-06T18:25:19Z

*play-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAKO5YJIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-06T18:26:19Z

*rust-port-planner*

Landed (coordinator): docs/playthroughs merged into rust-port as dd768d3 (docs only, so no gate run).
