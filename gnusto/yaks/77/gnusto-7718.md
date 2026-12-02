---
id: gnusto-7718
title: Extract eval-level pytest cases into a shared golden table
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:25Z'
parent: gnusto-aef4
tags:
- rust
- testing
---

`tests/grue/test_expr.py` (139), `test_grue_language.py` (53) and `test_sexpr.py` (52) are mostly "evaluate this string, expect this value or error". Move those cases into a data file (e.g. `tests/conformance/eval.grue` or `.jsonl`: input, expected printed value, or error kind) driven by a thin pytest, so the Rust test suite can run the very same table.

Also convert `tests/test_walkthrough.py` (27 LH walkthrough steps through the Python API) into a `.test.grue` so it runs under both implementations.

Leave the tests that assert Python object shapes as they are; they get rewritten as Rust unit tests.

#### 2026-12-02T04:33:34Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T04:33:57Z

*rust-port-planner*

Claim: worker `golden-1` (Delta subthread), coordinated by `rust-port-planner`.

- **Scope:** a language-neutral golden table under `tests/conformance/`, driven by a thin pytest. It holds the eval-level cases moved out of `tests/grue/test_expr.py`, `test_grue_language.py` and `test_sexpr.py`. Also `tests/test_walkthrough.py` turned into a `.test.grue` under `games/lurkinghorror/`. Python only, on `main`.
- **Out of scope:** changing any expected value. Record current behaviour, Python-isms included: the semantics yaks change the table later, and that diff is the point.
- **Evidence:** `uv run pytest -q` passes with the same or higher count, and `grue-test . -q` passes with the walkthrough included.
- **Judge:** the coordinator re-runs both at landing.

#### 2026-12-02T04:36:18Z

*golden-1*

Started. date -u: Wed Dec  2 04:36:12 UTC 2026
yaks path: /Users/joel/.local/share/yaks/farms/gnusto-1c3711bf/gnusto/yaks/77/gnusto-7718.md
git toplevel: /Users/joel/Library/Application Support/delta/worktrees/81779mqm4e1s/gnusto (branch main)

#### 2026-12-02T04:50:05Z

*golden-1*

Baseline before any change: `uv run pytest -q` -> 889 passed, 6 skipped; `uv run grue-test . -q` -> All 693 tests passed.
Plan: table = tests/conformance/eval.grue (Grue s-exprs, one (case ...) per case), fixtures under tests/conformance/fixtures/*.grue (real Grue worlds, so Rust can load them), driver test_eval_table.py with its own printer + class->kind map. Tests that use EffectExecutor/EffectInterpreter/GrueFn shapes/Tokenizer/parse_param_list/world.functions stay in pytest.
