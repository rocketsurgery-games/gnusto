---
type: topic
title: Porting gnusto to Rust
created: '2026-12-02T03:21:00Z'
tags:
- rust
- tooling
description: 'Read before working on any yak in the Rust port family: size, strategy, Python semantics to fix first, crate layout, dependency mapping.'
---

# Porting gnusto to Rust

Research for the Rust port family ([Port gnusto to Rust](/gnusto/yaks/6d/gnusto-6d07.md)). Based on a read of `main` at 6fe66d7 by three scouts (grue core, frotz, harness/filfre), December 2026.

## Size and shape

| Area | Python LOC | Tests | Notes |
|---|---|---|---|
| `src/grue` + `src/zil` | ~14.5k | ~550 pytest + **693 `grue-test`** (LH 480, Zork 213) | Tree-walking interpreter; `expr.py` alone is 3.8k |
| `src/frotz` | ~9.3k (2.3k of it dead `deferred/`) | 152 pytest | Live: `effects`, `backward`, `kernel`, `differential`; old `explorer` behind `reach`/`analyze` |
| `src/gnusto` + `src/filfre` | ~5.8k | 154 pytest | Thin harness over grue; Svelte webui is separate and stays |
| Games | 79 `.grue` files, ~18k lines | | Unchanged by the port: the language is the contract |

Total ~29.7k lines of Python, 11.2k lines of tests.

## Strategy: conformance first, no FFI

The 693 `grue-test` tests plus a **golden trace** (per step: action, outcome, reason, context, ordered output, effects applied, canonical state digest) are a language-neutral oracle. Rust is built crate by crate and diffed against Python on every game. A PyO3 bridge was considered and rejected as the main seam: `frotz` and `gnusto` reach into the concrete Python `GameState` (`frotz/kernel.py:235`, `rt.state.objects`), so a bridge means refactoring Python only to throw it away. Each upper layer is ported wholesale onto the Rust core instead.

Python stays on `main` and keeps working until cutover. Python-side preparation (the oracle, the semantic cleanups below) lands on `main` first, and the `rust-port` branch merges `main` regularly.

## Python semantics that leak into Grue

These are the parts that would have to be copied bug for bug. The plan fixes them in Python first, as language changes, so the Rust port implements a defined language rather than CPython.

- **`str` uses Python formatting**: `(str nil true (list 1 2))` gives `"NoneTrue[1, 2]"` (`expr.py:2743`). Clojure gives `"true(1 2)"`.
- **`bool` is an `int`**: `(= 1 true)` is true and `(+ true 1)` is 2 (`expr.py:1382-1412`). Mixed-type `<` raises a raw Python `TypeError`.
- **Symbols, strings and entities are all `str`**: `(= 'foo "foo")` is true; an entity is a string starting with `@`; unknown `@x` or ALL-CAPS symbols evaluate to themselves (`expr.py:1166`).
- **Effect args**: `_resolve_arg` evaluates any list whose head is a string as an expression (`expr.py:388-403`), so a data list `'("a" "b")` is evaluated.
- **Two mutation paths**: events run with `allow_mutations=True` (inline `move`/`set`), and a legacy `EffectExecutor` (`expr.py:3412`) still exists.
- **Arbitrary-precision integers** with floor `/` and `mod`. The floor semantics are fine to keep (`div_euclid`-style); bigints are not needed.
- **No recursion limit of its own**: deep recursion is a Python `RecursionError` caught by a generic `except` (`runtime.py:1070`). In Rust that is a stack overflow.
- **Error text is Python exception text**, and it appears in results.
- **Save round-trip is lossy**: keywords inside lists come back as strings, `{}` as `[]`, keyword-led lists as dicts (`save.py`).
- **Ordering**: contents, inventory and event firing follow dict insertion order (`runtime.py:461-468`, `587-620`); re-queueing an event changes its position. Rust needs `indexmap` with the same rule.

There is no RNG and there are no floats in the core.

## Proposed workspace

A cargo workspace at the repo root, on branch `rust-port`, alongside `src/` until cutover.

| Crate | Contents | Replaces |
|---|---|---|
| `grue-syntax` | Hand-written reader (custom tokens `:kw ?x @x`), AST with spans, printer | `sexpr.py` |
| `grue` | World model and loader, values, evaluator, effects (`enum Mutation`), runtime, save. **The embeddable crate.** | `forms`, `parser`, `expr`, `runtime`, `save` |
| `grue-analysis` | Partial evaluator, lint, mapgraph, render manifest | `reduce`, `lint`, `mapgraph`, `render` |
| `grue-test` | DSL runner, trace writer, `grue-test` bin | `grue/test/` |
| `grue-repl` | `rustyline` REPL | `repl.py` |
| `frotz` | kernel, differential, effects, backward, reachability, clap CLI | `src/frotz` minus dead code |
| `gnusto` | agent loop, state, blocks, knowledge, commands, TUI, axum web | `src/gnusto` |
| `filfre` | brief/fill/generate over `grue-analysis` + `lm` | `src/filfre` |
| `zilch` | ZIL reader + converter | `src/zil`, `converter.py` |

Value model: interned symbols (`lasso`), `Rc` immutable lists and maps, `im` persistent maps for `GameState` so a snapshot is O(1). That removes the per-action `deepcopy` rollback (`runtime.py:1046-1075`) and frotz's per-successor deepcopy (`kernel.py:235,305,318`), which is where nearly all of frotz's ~20 ms/state goes today (Zork hits the 2,000-state cap in ~42 s).

**Effects invariant**: one `enum Mutation` (and `enum EngineAction { Take, Drop, Put, Go }`) in `grue`, matched without a `_` arm by both the runtime and `frotz::effects`. A new effect head becomes a compile error in the analyzer, replacing `tests/frotz/test_effects_completeness.py`.

## Dependency mapping

| Python | Rust | Gap |
|---|---|---|
| `litellm` | **`lm`** (`~/src/rs/somation/crates/lm`) | Needs a native Anthropic Messages backend (API key + `sk-ant-oat` OAuth bearer), configurable `strict` JSON schema, `<think>` stripping, retries. No tool calling or token streaming needed. |
| `google-genai` | `lm::Gemini` | Needs image output: `responseModalities: ["IMAGE"]`, `imageConfig.aspectRatio`, `inlineData` decoding. |
| `mlx-lm` | none | Never imported; `--model local` is just an OpenAI-compatible server (`mlx_lm.server`), which `lm::OpenAiCompat` already covers. |
| `rich` | `crossterm` print loop (later ratatui + `toque`) | The current TUI is a styled print loop, not a full-screen app. |
| `fastapi`/`uvicorn` | `axum` (ws) + `tower-http` | Blocking agent loop via `spawn_blocking` + channel. |
| `pillow` | `image` 0.25 | Only open/EXIF-orient/resize/JPEG q90; no compositing. |
| `anthropic`, `pyyaml` | none | Unused; drop. |

Other crates: `indexmap`, `im`, `lasso`, `thiserror`, `serde`/`serde_json`, `clap`, `rustyline`, `petgraph`, `rustc-hash`, `rayon`, `insta` (golden files), `strum`.

## Web UI protocol (kept byte-compatible)

HTTP: `GET /`, `/game/theme.css` (always 200), `/assets/*`, static `dist/`. WebSocket `/ws`: client sends `command`, `get-state`, `get-kg`, `list-saves`, `save`, `load`; server sends `theme`, `scene_context`, `blocks`, `turn_complete`, `clear`, `quit`, `state_update`, `state-context`, `kg-context`, `saves-list`, `save-result`, `load-result`. Block shapes are `block_to_dict` (`web.py:60-149`); a `#[serde(tag = "type")]` enum reproduces them.

## What not to port

- `frotz/deferred/` (dead), `frotz/explorer.py` and `frotz/domains.py` (replaced by the kernel and abstraction layers per `docs/design/state-graph-kernel.md`), the unwired `BuiltinRegistry`.
- Legacy `GAME_TOOLS`/tool-call code in `llm.py`, the legacy `EffectExecutor`.
- pytest tests that assert Python object shapes; rewrite as Rust unit tests. Convert the eval-level cases in `test_expr`, `test_grue_language` and `test_sexpr` into a shared golden table, and `tests/test_walkthrough.py` into a `.test.grue`.

## Effort

Rough, in units of "a focused agent session or two":

- grue core: XL (evaluator and builtins are most of it; ~100 builtins)
- grue analysis + test runner + repl: L
- frotz (live parts only): L
- lm extensions: M
- gnusto harness (agent, TUI, web): L
- filfre: S
- zilch: M
- Python prep (oracle + semantic cleanups): M
