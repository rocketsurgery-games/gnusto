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
