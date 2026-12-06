---
id: gnusto-0416
title: 'Lurking Horror: hacker refuses (give @chinese-food) though the food is the intended gift; only @carton accepted'
status: hairy
type: bug
priority: 2
created: '2026-12-06T18:18:26Z'
parent: gnusto-a0d0
tags:
- game-data
- lurkinghorror
---

#### 2026-12-06T18:25:16Z

*play-1*

Repro: LH, hold the hot carton in the Terminal Room, say 'give the hacker the hot food' (Rust+sonnet-5-5 -> (do @hacker :give @chinese-food), reproduced twice). hacker.grue :give (line ~61) only matches ?item = @carton. 'give the hacker the carton' works. Found in gnusto-be5e; checkpoint-free repro: docs/playthroughs/lurkinghorror-rust-debug.log segment l6.
