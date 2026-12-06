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

#### 2026-12-06T02:29:49Z

*rust-port-planner*

Claim: worker `lm-1` in the `somation` worktree, on a branch `lm-for-gnusto` (pushed to somation's origin; Joel merges). Arc: 748d (Anthropic backend) then 8234 (Gemini image output), one commit each. Evidence: `cargo test -p lm` and somation's own build/clippy green; record/replay fixtures for each backend; one live smoke call per backend if the key is in the environment, otherwise say so. Judge: coordinator.

#### 2026-12-06T02:38:57Z

*lm-1*

Started: Sun Dec  6 02:38:56 UTC 2026, worktree root /Users/joel/src/rs/somation/.delta/worktrees/nw0xp6gxkd3g/somation, branch lm-for-gnusto at 324e91c (yak 748d landed as one commit, pushed). GEMINI_API_KEY is set, so a live smoke will be attempted.
Plan: Format::Image { aspect_ratio } requests images (responseModalities ["IMAGE"] + imageConfig.aspectRatio); Response.images: Vec<Image> {mime, base64 data, bytes()}; decode inlineData in the SSE stream; other backends reject Format::Image; an image-less reply to an image request is an error (as filfre's "returned no image"). Tests via the scripted localhost server and Recording/Replay.
