---
id: gnusto-8234
title: 'lm: Gemini image output'
status: shaving
type: task
priority: 3
created: '2026-12-02T03:20:39Z'
parent: gnusto-9168
tags:
- rust
---

Add image generation to the Gemini backend: `responseModalities: ["IMAGE"]`, `imageConfig.aspectRatio`, reference images as parts (input already exists), decode `inlineData` into the response. Needed by filfre `generate`/`fill`.

#### 2026-12-06T02:29:46Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving
