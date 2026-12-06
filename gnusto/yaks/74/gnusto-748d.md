---
id: gnusto-748d
title: 'lm: native Anthropic Messages backend'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:38Z'
parent: gnusto-9168
tags:
- rust
---

Add an Anthropic backend: API key and `sk-ant-oat` OAuth bearer auth (with `anthropic-beta: oauth-2025-04-20`, as `src/gnusto/llm.py:16-41` does), structured output via JSON schema, configurable `strict` (the OpenAI-compatible backend hard-codes `strict:false`), `<think>`-tag and code-fence stripping, network retries, optional prompt caching for the long system prompt. Record/replay fixtures for tests.

#### 2026-12-06T02:29:45Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T02:29:48Z

*rust-port-planner*

Claim: worker `lm-1` in the `somation` worktree, on a branch `lm-for-gnusto` (pushed to somation's origin; Joel merges). Arc: 748d (Anthropic backend) then 8234 (Gemini image output), one commit each. Evidence: `cargo test -p lm` and somation's own build/clippy green; record/replay fixtures for each backend; one live smoke call per backend if the key is in the environment, otherwise say so. Judge: coordinator.

#### 2026-12-06T02:33:48Z

*lm-1*

Started: 2026-12-06 02:31Z (date -u), worktree root /Users/joel/src/rs/somation/.delta/worktrees/nw0xp6gxkd3g/somation, branch lm-for-gnusto off somation main a265658.

Baseline findings: `cargo clippy --workspace --all-targets -- -D warnings` is green on main. `cargo fmt --check` is RED on main in every crate (no rustfmt.toml; no config I tried makes lm clean), so I will not reformat existing code. New files are written fmt-clean; I will report fmt diff counts for lm before and after.
Env: ANTHROPIC_API_KEY / ANTHROPIC_OAUTH_TOKEN not set; GEMINI_API_KEY is set.
Plan: shared retry policy in post(), Response::json strips <think>, OpenAiCompat.strict, new anthropic.rs (forced-tool structured output, SSE streaming, key/OAuth auth), Config + Recording/Replay wiring, tests against a localhost mock server (no live calls).
