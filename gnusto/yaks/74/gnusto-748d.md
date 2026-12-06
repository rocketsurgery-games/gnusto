---
id: gnusto-748d
title: 'lm: native Anthropic Messages backend'
status: shorn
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

#### 2026-12-06T02:38:16Z

*lm-1*

Decision: structured output on Anthropic is a forced single tool call (tool_choice {type: tool, name, disable_parallel_tool_use: true}) whose input_schema is the requested schema; Format::Json uses the same with `{"type":"object"}`. The tool input streams as input_json_delta and is returned as Response.text, so Response::json and the streaming callback work as on other backends. Consequences (documented in anthropic.rs): schema root must be an object; extended thinking cannot be combined with it.
Decision: auth scheme is chosen by key prefix inside the backend (`sk-ant-oat` -> Authorization: Bearer + anthropic-beta: oauth-2025-04-20, else x-api-key). A user `anthropic-beta` header is merged with the OAuth beta rather than duplicated. In TOML, an unset `api_key_env` means ANTHROPIC_OAUTH_TOKEN if set else ANTHROPIC_API_KEY (matching llm.py's precedence).
Decision: retry policy lives in the shared `post()` for all three backends: `Retry {attempts: 3 total, backoff 500ms*n, max_delay 30s}`, retried only before any reply starts: connection/timeout/DNS errors and HTTP 408/429/5xx (Retry-After honoured, capped). Never retried mid-stream, so a caller cannot see text twice. TOML `max_attempts` per backend. Python retried on string-matched network errors only; this is a deliberate superset (429/5xx).
Decision: `<think>` stripping is in Response::json only (text reply is untouched). It also handles a lone `</think>` (template supplied the opener) and drops an unterminated block. The Python "null" string -> null mapping is NOT done: it is per-field gnusto domain cleanup, not a JSON-parsing concern; left for gnusto.
Decision: Usage.input_tokens for Anthropic includes cache_creation + cache_read input tokens (the Usage struct has one input counter).
Decision: prompt caching is the optional `cache_system` flag (cache_control ephemeral on the system block); default off. `default_max_tokens` (4096) is sent when a Request has none, since the API requires it.
Decision: tests use a scripted localhost HTTP server (src/testing.rs, cfg(test)) plus SSE fixtures in crates/lm/tests/fixtures/anthropic/, so the real ureq path (headers, body, SSE framing, statuses, retries) is exercised with no network. Record/replay goes through Recording -> Replay with the server exhausted.
Decision: formatting. `cargo fmt --check` is red on main in every crate (296 diff hunks workspace-wide, 34 in lm; no rustfmt.toml). Existing code follows a wide style close to `max_width=135,use_small_heuristics=Max`. New code follows that style (verified: the only remaining diffs under that config are the 3 pre-existing ones), so default `cargo fmt --check` reports more lm hunks than before (86). I did not reformat existing code or add a rustfmt.toml (outside crates/lm).
Not run: live smoke call. Neither ANTHROPIC_API_KEY nor ANTHROPIC_OAUTH_TOKEN is set in this environment.
Unverified risk: Anthropic OAuth tokens (Claude Code subscription) may require a particular system prompt for some models; llm.py does not add one, nor do I.

#### 2026-12-06T02:38:16Z

*lm-1*

Summary: native Anthropic Messages backend landed in crates/lm. Evidence (somation worktree, branch lm-for-gnusto): `cargo test -p lm` 31 passed, 0 failed (was 9; +22: 13 in anthropic.rs, 4 in lib.rs for think-stripping/retry, 4 in config.rs, 1 in openai.rs). Record/replay tests: anthropic `recorded_text_and_structured_exchanges_replay_offline` and config `a_configured_anthropic_backend_records_then_replays_by_role`, alongside the existing 2 in record.rs. Mock-server tests cover text, structured (forced tool), streaming, OAuth headers, 401 (not retried), 529/429 retried to success, retries exhausted, in-stream error event. `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo build --workspace` ok; `cargo fmt --check` red at baseline (see Decision). Live smoke: not run (no Anthropic key in env).

#### 2026-12-06T02:38:18Z

*lm-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAKDWRZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-06T02:38:18Z

*lm-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-06T02:58:01Z

*rust-port-planner*

Verified (coordinator): on `origin/lm-for-gnusto` (790d9a4, based on somation `main`): `cargo test -p lm` 39 passed, workspace clippy `-D warnings` clean, `cargo test -p oracle` green. `cargo fmt --check` is red on somation `main` too; that's tracked separately. The branch is pushed, and merging it into somation `main` is Joel's call (see the ask on gnusto-9168).
