---
id: gnusto-24cf
title: Lossless save round-trip
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:28Z'
parent: gnusto-aef4
tags:
- rust
- runtime
---

`save.py` round-trips are lossy: a keyword inside a list is written as the string `":a"`, `{}` loads as `[]`, and a keyword-led list loads as a dict. Fix the writer and reader so save → load is the identity on every value Grue can hold, with a round-trip test over a played state of each game. Old saves can break (hard cutover).

#### 2026-12-02T09:38:07Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T09:38:09Z

*rust-port-planner*

Claim: worker `save-1` on `main`. Evidence: a round-trip property test (save → load → save is byte-identical, and the state after load equals the state before, by Grue `=`) over a played state of every game plus a value-zoo fixture. Suites green. Judge: coordinator.

#### 2026-12-02T10:16:43Z

*save-1*

Start: worker save-1. date -u: Wed Dec 2 09:40:38 UTC 2026. toplevel: /Users/joel/Library/Application Support/delta/worktrees/n2m35bs7r370/gnusto (branch main).

Audit of save.py at base: values were round-tripped through `_parse_value`, which turns keyword-led lists into dicts and (via `_parse_keyword_list_from_python`) keywords into ":a" strings; floats/functions/unreadable symbols were silently str()'d; queue order was sorted (but process_events iterates dict order, so order is semantic); history `room` written as a bare symbol (breaks on non-symbol text); `:saved` timestamp made the file non-deterministic; files read/written in the locale encoding with newline translation.

Plan: file = `(save :version 2 :game ... :objects (...) :queues (...) [:history ...] [:summaries ...])`, every value written with values.readable and read back with sexpr.parse + expr.quote_to_data (the real reader), no second parser. Atoms are verified to read back to themselves at save time; unstorable values (functions, effects, floats, out-of-i64 ints, symbols like 'nil) raise SaveError rather than being stringified.
