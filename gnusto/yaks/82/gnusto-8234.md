---
id: gnusto-8234
title: 'lm: Gemini image output'
status: shorn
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

#### 2026-12-06T02:56:16Z

*lm-1*

Decision: images are requested with a new `Format::Image { aspect_ratio: Option<String> }` (Format is already "what shape the reply must take"; no new Request field). Gemini sends `generationConfig.responseModalities: ["IMAGE"]` and `imageConfig.aspectRatio` when set. OpenAI-compatible and Anthropic backends return `Error::Config` for it, before any network call, rather than silently returning text. (OpenRouter-style `modalities` image output is a possible follow-up.)
Decision: output is `Response.images: Vec<Image>` where `Image { mime, data }` keeps the bytes base64-encoded like `Part::Image`, so recordings stay readable JSON; `Image::bytes()` decodes, `extension()` names the file type, `Part::from(&Image)` feeds one back as a reference. `images` is `#[serde(default, skip_serializing_if = empty)]`, so existing recordings still load and request keys do not change.
Decision: an image request whose reply has no image is `Error::Parse` carrying the finishReason/blockReason and any text (mirrors filfre's "returned no image"; e.g. IMAGE_SAFETY).
Decision: `thought: true` parts (draft images from thinking image models) are skipped like thought text; images are not sent to the text callback, they arrive whole in the Response; `first_text_ms` now means first text or image.
Decision: `Response` now derives Default; the two `Response {..}` literals in oracle's test code (conversation.rs, tests/guarantees.rs) use `..Response::default()` to keep building. Replay no longer calls on_text for an empty text.
Decision: added `examples/image.rs` (config backend + prompt + out path + optional aspect) for hand smoke tests.
Live smoke: RAN. `gemini-2.5-flash-image`, prompt "A small friendly troll waving from under a stone bridge, flat illustration", aspect 16:9, via `cargo run -p lm --example image` with GEMINI_API_KEY from the environment (config in a scratch file naming only `api_key_env`): wrote a valid PNG, 1344x768 (16:9), 1,374,563 bytes, 4.9 s, usage 14 in / 1290 out. Reference-image input was covered by the offline request-shape test only, not live.

#### 2026-12-06T02:56:17Z

*lm-1*

Summary: Gemini image output landed in crates/lm. `cargo test -p lm` 39 passed (was 31 after yak 748d; +8 gemini tests: request shape incl. reference image part, optional aspect ratio, inlineData decoding with thought-image skipped, text streaming, no-image error, HTTP 400, other backends refuse Format::Image, Recording->Replay of an image plus old-recording compatibility). `cargo test -p oracle` 7 passed. `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo build --workspace` ok. `cargo fmt --check` red at baseline workspace-wide (see Decision on 748d); new code follows the existing wide house style. Live smoke: ran, see Decision above.

#### 2026-12-06T02:56:19Z

*lm-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAKDWRZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-06T02:56:19Z

*lm-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-06T02:58:03Z

*rust-port-planner*

Verified (coordinator): on `origin/lm-for-gnusto` (790d9a4, based on somation `main`): `cargo test -p lm` 39 passed, workspace clippy `-D warnings` clean, `cargo test -p oracle` green. `cargo fmt --check` is red on somation `main` too; that's tracked separately. The branch is pushed, and merging it into somation `main` is Joel's call (see the ask on gnusto-9168).
