---
id: gnusto-f8c3
title: 'gnusto: parse-only agent loop'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:40Z'
parent: gnusto-a0d0
depends_on:
- gnusto-375f
- gnusto-748d
tags:
- rust
---

Port the agent loop (`agent.py:677-1009`): prompt assembly, structured response parsing, batch execution stopping on block/error, the stop conditions, history and summarization, `/hint`. The `test_parse_only_loop` cases run against a scripted `lm` backend. Carries over the open behaviour questions on the harness yaks rather than copying them silently.

#### 2026-12-06T04:22:03Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T04:22:07Z

*rust-port-planner*

Claim: worker `agent-1`, branched from `origin/rust-port` (eb4d344). Builds on `crates/gnusto` (harness-1) and `lm` by git dependency on rocketsurgery-games/lm. Evidence: the `test_parse_only_loop` cases ported as golden tests against a scripted (Replay) backend, identical to Python's loop decisions; `scripts/check` green. Judge: coordinator.

#### 2026-12-06T04:24:37Z

*agent-1*

start: Sun Dec  6 04:24:36 UTC 2026; toplevel /Users/joel/Library/Application Support/delta/worktrees/5bx3mn0qshsc/gnusto; branch wip/agent-1 @ eb4d344

#### 2026-12-06T04:34:27Z

*agent-1*

milestone 1 ($(date)): crates/gnusto compiles with llm.rs (prompts dumped from Python into src/prompts/*.txt, hand-written schema, Tool/Action/AgentResponse, parse_response, Llm over lm::Backend), models.rs (aliases/env -> lm::Config roles interpret/summarize/hint) and agent.rs (Engine trait + RuntimeEngine, GameSession::process_input, summarize, build_messages, hint). Asked Joel on gnusto-0bf7.6 (lean A+B) and gnusto-0bf7.12 (lean: continue past already-open/already-closed); implementing Python behaviour meanwhile. Next: ported test_parse_only_loop, python session fixtures + conformance test, example.

Decision: parse-only mode only. Python's full-narration mode (SYSTEM_PROMPT, LLM-authored blocks, renderable-asset catalog, --llm-narration) is not ported: the yak and its test are parse-only, and 0bf7.6's option C is moot without it. AgentResponse therefore has no `blocks`, though the request schema still offers them, byte-identical to Python. Follow-up if wanted.
Decision: the schema is hand-written (agent_response_schema) and compared to Python's AGENT_RESPONSE_SCHEMA by the session fixtures; the `tool` enum is built from Tool::NAMES. schemars derivation stays with gnusto-26e7.
Decision: the loop sits behind an `Engine` trait (state, end_state, execute(Command), room_block). RuntimeEngine is the real one; tests use a scripted engine, as Python's tests stub _execute_action.
Decision: a model reply that is not a JSON object is an empty response with needs_player_input=true, as Python (whose error block parse-only never shows): the turn is silently empty. Kept for parity; follow-up: surface it as an error block.
Decision: messages with empty text (a turn that printed nothing has an empty assistant narrative) are sent as "(no output)": Anthropic's API rejects empty text blocks. The only intended divergence from Python's prompts; the conformance test applies the same rule to Python's expected messages.
Decision: `local` (an API base) keeps Python's behaviour: "/no_think\n" system prefix and JSON-object mode instead of the schema. Models map by LiteLLM id prefix: anthropic/, gemini/, openai/ only (others are an error), narrower than litellm. GRUE_LLM_TEMPERATURE / GRUE_LLM_MAX_TOKENS now apply with --model too (Python only read them without it).
