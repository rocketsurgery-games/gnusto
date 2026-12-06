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
