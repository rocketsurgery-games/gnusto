---
id: gnusto-7107
title: Rust agent with Gemini drops action targets (Python picks up the key)
status: shaving
type: bug
priority: 1
created: '2026-12-06T15:23:26Z'
parent: gnusto-a0d0
tags:
- rust
- harness
---

Live divergence found at landing ([gnusto-f8c3](/gnusto/yaks/f8/gnusto-f8c3.md)): with `--model gemini/gemini-2.5-flash` on `games/testgame`, "pick up the brass key" in the Rust agent gives "You can't see any such thing." (the action comes back without a `target`). Python's `gnusto` with the same model and the same input picks up the key.

The recorded-session conformance makes the prompts byte-identical, so the difference is in what reaches Gemini or how its reply is read. Likely `lm`'s Gemini structured-output encoding differs from litellm's: `responseSchema` vs `responseJsonSchema`, `strict` handling, nullable or optional fields, the property ordering Gemini needs. A reply-parsing difference is also possible.

Fix: capture both raw requests (litellm debug on the Python side, `LM_MODE=record` on the Rust side), diff them, fix `lm` (rocketsurgery-games/lm) or the agent, and add a replay fixture of a real Gemini reply that pins it. Also fix `lm`'s record-dir default (agent-1: `RecordConfig` derives `Default`, so records go to the cwd instead of `captures/lm`). Live Anthropic is still unverified; no key on this machine.

#### 2026-12-06T15:23:37Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T15:23:44Z

*rust-port-planner*

Claim: `agent-1` (woken in its thread with its context) on `wip/agent-2`. Judge: coordinator, with a live Gemini replay of the same three commands.

#### 2026-12-06T15:26:02Z

*agent-1*

Picked up by agent-1 on wip/agent-2 (from origin/rust-port 221e4d1). Sun Dec  6 15:26:01 UTC 2026. toplevel /Users/joel/Library/Application Support/delta/worktrees/5bx3mn0qshsc/gnusto. Plan: capture the raw Gemini request both sides (litellm vs lm), diff, fix lm and/or agent, pin with a replay fixture of a real Gemini exchange, fix RecordConfig dir default.
