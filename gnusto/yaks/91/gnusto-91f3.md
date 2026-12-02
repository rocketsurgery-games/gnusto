---
id: gnusto-91f3
title: 'grue-syntax: reader, AST with spans, printer'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:29Z'
parent: gnusto-6d07
depends_on:
- gnusto-4cef
tags:
- rust
---

Port `src/grue/sexpr.py` as a hand-written reader (not `lexpr`: tokens are custom: `:kw`, `?x`, `@x`, case-insensitive `true`/`false`, reader macros `' ` , ,@`), an AST carrying source spans for errors and a future LSP, interned symbols, and `to_string`.

## Acceptance

- `test_sexpr.py` cases pass from the golden table.
- `print(parse(f))` equals the Python `to_string(parse(f))` for every `.grue` file under `games/` (a diff script).

#### 2026-12-02T04:33:33Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T04:33:59Z

*rust-port-planner*

Claim: worker `syntax-1` (after [gnusto-4cef](/gnusto/yaks/4c/gnusto-4cef.md)). Evidence: a `grue-syntax` round-trip test proving `print(parse(f)) == python to_string(parse(f))` for every `games/**/*.grue`, with Python output captured by a script into fixture files, or run live if `uv` is available. The `test_sexpr.py` reader cases are ported as Rust tests.

#### 2026-12-02T04:45:21Z

*syntax-1*

Starting yak 2 as syntax-1 (yak 1 gnusto-4cef shorn, commit 1a144bd on rust-port). date -u: Wed Dec  2 04:45:20 UTC 2026
yaks path: /Users/joel/.local/share/yaks/farms/gnusto-1c3711bf/gnusto/yaks/91/gnusto-91f3.md
toplevel: /Users/joel/Library/Application Support/delta/worktrees/861snvv88d6v/gnusto
Read sexpr.py + test_sexpr.py. Findings that shape the port: (1) no float, '[' ']' '{' '}' or 'nil' handling in the tokenizer: '[' is "Unexpected character", nil is an ordinary symbol; (2) the whole input is tokenized before parsing, so tokenizer errors win over parse errors, and I keep that order; (3) :true / :FALSE read as booleans (bool check precedes keyword check); (4) int() semantics allow 1_000; (5) parse() ignores trailing input; (6) parse_param_list lives in sexpr.py but is evaluator-side (forms/expr) so it is not ported here.

#### 2026-12-02T04:55:14Z

*syntax-1*

Decision: own `Interner` (thin wrapper over `lasso::Rodeo`, newtype `Name`) rather than exposing lasso; caller owns it and shares it across files so names compare equal. Only dependencies: lasso, thiserror.
Decision: round-trip fixtures are generated, not committed: `scripts/sexpr_fixtures.py` writes `crates/grue-syntax/tests/fixtures/` (gitignored, 688K) and `scripts/check` runs it first (needs `uv`). Fixture = `to_string` of each top-level form of `parse_all`, one per line, or `ERROR: <msg at line, col>`.
Decision: `{k v ...}` map literal added to the Rust reader as `ExprKind::Map(Vec<(Expr, Expr)>)` per the coordinator's scope addition (gnusto-3ec3); odd count is a ParseError, prints back as `{:k v}`. Python has no `{`, so Rust unit tests only; fixtures unaffected (no game uses it). `[` `]` stay "Unexpected character", as in Python. true/false/nil read exactly as Python (nil is a plain symbol, :true is Bool).
Decision: Python quirks matched: parse() ignores trailing input; whole input tokenized before parsing (lexer errors win); `:true` reads as bool; `1_000` reads as int 1000 (Python int()); tab is not escaped by the printer; unknown `\x` escape yields x.
Decision: deliberate deviations: (1) Python hangs forever on a string cut off right after a newline (`"abc\n`); Rust reports Unterminated string. (2) ints are i64; beyond that is an "Integer out of range" error (Python is unbounded; no game needs it). (3) number starts and digits are ASCII only (Python's isdigit/int also accept e.g. Arabic-Indic digits). (4) nesting capped at 400 levels with a "Nesting too deep" error, like Python's recursion limit but without a stack overflow.
Decision: `parse_param_list` stays out of grue-syntax: it is evaluator-side (forms/expr) and belongs in the `grue` crate port. Reader-macro spans: list covers macro char to end of operand, synthetic head symbol covers the macro char.
Decision: Spans are byte ranges; `Span::start_line_col(source)` / `line_col()` compute 1-based line and char-based column (matching Python's col), on demand rather than stored.
Evidence: scripts/check passes (fmt, clippy --all-targets -D warnings, 82 unit tests + 1 doctest + round-trip). Round-trip covers 79 files / 1340 printed forms; 0 Python errors, no files needed special handling (18 contain non-ASCII text, no CRs).
Evidence: timing, release build, parse_all over all 79 games (reading files excluded, avg of 20 passes vs 3): Rust 10.9 ms, Python 643 ms, ~59x. (Rust builds an AST with spans and interning; Python builds its tokens list and dataclasses.)
Commit 3fd38c4 on rust-port.

#### 2026-12-02T04:55:16Z

*syntax-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI1bwJIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T04:55:16Z

*syntax-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T04:56:21Z

*rust-port-planner*

Landed (coordinator `rust-port-planner`): `rust-port` fast-forwarded to commit:3fd38c4, then merged with `main` at 975d33c (merge 8f4a6b7). I re-ran `scripts/check` on the merged tree: 79 fixtures, 82 unit tests, round-trip 1/1, doctest 1/1, all green. Parse of all games: 10.9 ms in Rust vs 643 ms in Python (worker's measurement).
