---
id: gnusto-54d5
title: 'gnusto: axum web server, protocol-compatible with the Svelte UI'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:41Z'
parent: gnusto-a0d0
depends_on:
- gnusto-f8c3
tags:
- rust
---

Port `web.py` to `axum` + `tower-http`: `/`, `/game/theme.css`, `/assets/*`, static `dist/`, and `/ws` with the exact message sequence (blocks…, `scene_context`, `room_enter` or `state_update`, `turn_complete`). The blocking agent runs in `spawn_blocking` with a channel to the socket. `test_web.py` becomes an integration test; the Svelte UI is checked in a browser.

#### 2026-12-06T15:23:41Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T15:23:47Z

*rust-port-planner*

Claim: worker `web-1`, from `origin/rust-port` (221e4d1), arc 54d5 → ebf9. Evidence: WebSocket message sequence identical to Python for scripted sessions (`test_web` ported), the Svelte UI checked in a browser against the Rust server, and the transcript tool output identical. Judge: coordinator.

#### 2026-12-06T15:26:43Z

*web-1*

start: Sun Dec  6 15:26:42 UTC 2026; toplevel /Users/joel/Library/Application Support/delta/worktrees/4a78f299b5r9/gnusto; branch wip/web-1 @ 221e4d1

![gnusto-web-1-lurkinghorror-gemini](gnusto-54d5/gnusto-web-1-lurkinghorror-gemini.png)

#### 2026-12-06T16:22:55Z

*web-1*

milestone 1: crates/gnusto `web` module (wire, session, router/serve), `examples/serve.rs`, scripts/web_fixtures.py + tests/web.rs: 19 sessions, 180 HTTP responses, 858 WS frames, 177 model prompts identical to Python's FastAPI app (every game + test_web's temp worlds + a UI-not-built app). Manual check done on lurkinghorror with gemini/gemini-2.5-flash: UI loads with theme, art, sidebar; "look around" and "wait a moment" work; "examine the hacker" and "go south" fail as gnusto-7107 describes (Gemini drops target/direction: examine with no target is treated as look, "go south" answers "You can't go that way."); same in the `play` example, so not a web problem. Screenshot attached. Next: scripts/check, commit.

Decision: connection = one `spawn_blocking` task owning the GameSession (Runtime holds Rc, so not Send) + two mpsc channels (client messages in, ready-made frames out); the session is built on that thread by a `SessionFactory` (Send+Sync closure), which is also the seam tests use (setup effects, scripted model).
Decision: frames are byte-identical to Python's `json.dumps` (", " / ": " separators, \uXXXX for non-ASCII, key order), via a serde_json Formatter in `web/wire.rs`, not just JSON-equal; the conformance test compares raw text frames.
Decision: static serving is `ServeDir` plus one middleware that makes its answers Starlette's: `; charset=utf-8` on text types, unknown extension = text/plain, missing file = FastAPI's `{"detail":"Not Found"}`. `/assets` is mounted only if the game has an `assets/` dir (as Python), dist only if it exists.
Decision: slash commands (`/help /save /load /kg /state /history /debug /hint /look ...`), `format_debug_context` and the turn-record <-> save-map conversion live privately in `web/session.rs`. tui-1 (gnusto-58ef) ports the same commands.py for the terminal; unify into a shared `commands` module when both are merged (follow-up; I did not touch lib.rs beyond `pub mod web`).
Decision: `/eval <expr>` is not ported (Python prints dataclass reprs of a ReplEvaluator result; use grue-repl): it answers with an error block. `--debug` streaming (on_debug) is not ported: the Rust agent has no debug callback yet (agent-1's follow-up); `/debug on|off` toggles a flag that does nothing.
Decision: saves-list/`/saves` order and timestamps are normalised in the conformance test (Python sorts on whole-second text, so saves written in the same second have no order); everything else is compared raw. After `quit`, Python's TestClient never sees a close, so the Rust close (code 1000) is checked in a Rust-only test.
Decision: `web::serve(game_dir, ServeOptions)` is blocking (it builds its own tokio runtime) so tui-1's synchronous `gnusto` binary can call it directly for `--web`; default UI dir is `default_webui_dir()` (src/gnusto/webui/dist of this checkout).
