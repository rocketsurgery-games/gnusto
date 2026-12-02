---
id: gnusto-9168
title: 'lm crate: what gnusto and filfre need'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:38Z'
parent: gnusto-6d07
tags:
- rust
---

gnusto uses `litellm` for two calls (strict JSON-schema structured output, and plain chat) and filfre uses `google-genai` for one image call. The existing `lm` crate (`~/src/rs/somation/crates/lm`: blocking, OpenAI-compatible and Gemini backends, structured output, record/replay) covers most of it.
