---
id: gnusto-91f3
title: 'grue-syntax: reader, AST with spans, printer'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:29Z'
parent: gnusto-6d07
depends_on:
- gnusto-4cef
- gnusto-7718
tags:
- rust
---

Port `src/grue/sexpr.py` as a hand-written reader (not `lexpr`: tokens are custom: `:kw`, `?x`, `@x`, case-insensitive `true`/`false`, reader macros `' ` , ,@`), an AST carrying source spans for errors and a future LSP, interned symbols, and `to_string`.

## Acceptance

- `test_sexpr.py` cases pass from the golden table.
- `print(parse(f))` equals the Python `to_string(parse(f))` for every `.grue` file under `games/` (a diff script).
