---
id: gnusto-74cb
title: Parse-only harness is silent when a request yields no actions (inventory, score, impossible direction)
status: hairy
type: bug
priority: 3
created: '2026-12-06T18:18:26Z'
parent: gnusto-a0d0
tags:
- rust
- harness
---

#### 2026-12-06T18:25:17Z

*play-1*

Seen 14 times in ~250 commands (gnusto-be5e). Python is silent too (checked with gemini-2.5-flash), so not a regression. Web UI differs: 'check what I am carrying' examined the items. Suggest: when the agent returns no actions and no text, print a short refusal or the inventory.
