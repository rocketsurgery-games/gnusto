---
id: gnusto-7107
title: Rust agent with Gemini drops action targets (Python picks up the key)
status: shorn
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

#### 2026-12-06T15:38:58Z

*agent-1*

Root cause and fix (agent-1, wip/agent-2; lm: rocketsurgery-games/lm wip/agent-2 @ 2a43462).

Cause: schema property ORDER. `serde_json::Value` sorts object keys alphabetically, so the action schema reached Gemini as `args, direction, target, tool, verb`, not Python's `tool, target, verb, args, direction`. Gemini fills a schema's properties in listed order and drops the optional ones it reaches late: it answered `{"tool":"do_action","verb":"take"}`, so the key was never named.

How found: captured litellm's request body (monkeypatched `HTTPHandler.post`): it sends the same schema (`response_json_schema`, same enum/required/nullable), in Python's order; prompts, sampling and the endpoint semantics are not the difference (the recorded Rust `lm::Request` equals Python's messages and schema). Then A/B against live gemini-2.5-flash, same prompt: litellm 5/5 and a hand-built lm-shaped body in Python order 5/5 named `@key`; lm's actual body (`Gemini::body` of the recorded request) 3/3 dropped `target`; the same body with only the action properties re-sorted to Python's order 3/3 named `@key`.

Fix: lm enables serde_json `preserve_order` (schema key order now reaches every backend's body and `Recording`); gnusto declares it too. Pinned by: lm test `schema_property_order_reaches_every_backend` (fails without the feature, checked); gnusto `schema_properties_keep_the_order_the_model_fills_them_in`; `sessions.rs` compares the schema's text, key order included, with Python's `json.dumps`; and `tests/recorded.rs` replays three real gemini-2.5-flash exchanges (look / pick up the brass key / what am I carrying?), which `lm::Replay` serves only for the byte-identical request (re-sorting the schema makes it fail with NotRecorded, checked).

Also fixed in lm: `RecordConfig` no longer derives `Default` (recordings went to the cwd; now `captures/lm`), with a test.

Live: the coordinator's session on gemini-2.5-flash, Rust, after the fix: "You pick up the key." Third command ("what am I carrying?") the model answers with no actions (the recorded reply), so nothing prints; not compared with Python. `scripts/check` green (exit 0).

Merge notes for the coordinator: gnusto's Cargo.toml points lm at `branch = "wip/agent-2"` until lm main has 2a43462; then drop the `branch` and `cargo update -p lm`. serde_json `preserve_order` is now on workspace-wide (the check passes with it).

#### 2026-12-06T15:38:59Z

*agent-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAKFtfpIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-06T15:38:59Z

*agent-1 · kind: change · section: fixed*

The Rust agent no longer loses the target of actions with Gemini: the response schema keeps its property order.

#### 2026-12-06T15:55:42Z

*rust-port-planner*

Landed (coordinator): lm `main` fast-forwarded to commit 2a43462 (41 tests, clippy, fmt green). gnusto `origin/rust-port` is now 9735bb7: agent-2's commit:594193c plus an unpin to lm `main` (lock at 2a43462). `scripts/check` exit 0 with traces byte-identical. I re-ran the live check on `gemini/gemini-2.5-flash`: 'pick up the brass key' gives 'You pick up the key.'
