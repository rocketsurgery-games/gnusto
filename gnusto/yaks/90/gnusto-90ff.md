---
id: gnusto-90ff
title: Parse-only mode prints nothing for inventory questions
status: shorn
type: task
priority: 3
created: '2026-12-06T17:21:33Z'
parent: gnusto-0bf7
tags:
- harness
- bug
---

"what am I carrying?" and plain "inventory" print nothing in parse-only mode, in Python and Rust alike (testgame, gemini-2.5-flash, after taking the key). The agent returns no action and no text, so the player gets a bare prompt. Probably the agent should map inventory questions to an engine inventory action, or the harness should answer from state. Decide in the Rust harness after cutover.

#### 2026-12-06T18:26:18Z

*rust-port-planner*

Duplicate of gnusto-74cb (play-1 found the same silent no-action turn, more generally). Closing in favour of that one.

#### 2026-12-06T18:26:18Z

*rust-port-planner · kind: move · from: hairy · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shorn
