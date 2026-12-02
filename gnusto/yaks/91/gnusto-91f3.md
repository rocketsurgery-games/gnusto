---
id: gnusto-91f3
title: 'grue-syntax: reader, AST with spans, printer'
status: shaving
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
