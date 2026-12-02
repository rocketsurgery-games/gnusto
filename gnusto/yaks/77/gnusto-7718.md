---
id: gnusto-7718
title: Extract eval-level pytest cases into a shared golden table
status: shorn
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

#### 2026-12-02T05:26:58Z

*golden-1*

Decision: format = Grue s-expression table `tests/conformance/eval.grue`, one `(case "id" :src ... :setup ... :op ... :tags ... :expect|:error ...)` per case. Rust can read it with its own Grue reader; the Python driver reuses `grue.sexpr.parse_all`. Rejected JSONL (needs a second reader, and escaping source text is ugly).
Decision: :expect is a Grue datum, compared by printing both sides in one canonical text defined in the file header (nil/true/false/ints/"strings"/:kw/@entity/(lists)/{maps}/<fn/N>). Independent of Python repr. Python limit: no entity type, so a str starting with "@" prints as an entity (noted, one :quirk case).
Decision: error kinds = parse-error, unbound, arity, type-error, div-zero, syntax-error, undeclared-property, eval-error. EvalError is a single Python class, so the driver splits it by message regex (_EVAL_ERROR_KINDS); a Rust driver maps its error enum directly. An unmapped exception class fails the driver instead of guessing.
Decision: setups are real Grue worlds in tests/conformance/fixtures/ (mock-room = Grue form of the old MockWorldState; mock-room-dark[-lamp-off]; world-defns). Rust can load them. nil = bare evaluator.
Decision: the old pytest used eval_predicate, which coerced to bool, so falsy property reads were False. The table records the raw value: `(:takeable @door)` is nil, not false.
Decision: :quirk goes first in :tags, then a family tag (:symbols-are-strings, :bool-is-int, :str-uses-python, :self-evaluating-names, :python-type-error, :bigint). 39 cases carry it. grep ':quirk'. Quirk expectations hold what Python does today; no runtime code and no existing expected value changed.
Decision: tests that need Python shapes stay in pytest: EffectInterpreter/EffectExecutor (all of TestEffects*, TestExposeEffect), GrueFn.params/param_types, parse_param_list, Tokenizer, Keyword hashing, world.functions, shared registry, test_define_function_directly, test_invalid_effect_name (execute_effect API).
Decision: walkthrough port goes in a NEW file games/lurkinghorror/walkthrough-steps.test.grue (walkthrough.test.grue already exists and is the end-to-end path). All 27 steps expressible; none stay in pytest. Differences (prof-dead binding was a no-op, retry loops became `until`, etc.) are in tests/conformance/README.md "Walkthrough port".
Mutation checks: table: 4 deliberate wrong expectations failed 4 tests; walkthrough: 4 mutated asserts failed 4 tests; both restored.

#### 2026-12-02T05:26:59Z

*golden-1*

Evidence. Before: `uv run pytest -q` 889 passed, 6 skipped; `uv run grue-test . -q` 693 passed.
After: `uv run pytest -q` 970 passed, 6 skipped (889 - 165 moved - 27 walkthrough + 273 conformance [272 cases + 1 hygiene test]); `uv run grue-test . -q` "All 720 tests passed" (693 + 27 walkthrough steps).
Moved from pytest (tests deleted / still in file): test_expr.py 83 moved, 56 kept (of 139); test_grue_language.py 46 moved, 7 kept (of 53); test_sexpr.py 36 moved, 16 kept (of 52); test_walkthrough.py 27 -> deleted, ported to grue-test.
Table: 272 cases, 39 tagged :quirk. By origin (grep -cE '^\(case "prefix/'): expr-derived 126, language-derived 55, sexpr-derived 38, new pins 53 (quirk/truthy/edge). Multi-assertion pytests became several cases, so case counts exceed moved-test counts.

#### 2026-12-02T05:27:00Z

*golden-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI1bXpIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T05:27:00Z

*golden-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T05:27:35Z

*rust-port-planner · kind: landed · commit: 585a54ace0fb53f6df08fb8cad814804361e0cee · source: b0c29212e51b784da9900e3f53e166f60faf9c85 · branch: main*

landed: [585a54a](https://github.com/rocketsurgery-games/gnusto/commit/585a54ace0fb53f6df08fb8cad814804361e0cee) gnusto-7718: extract eval-level cases into tests/conformance golden table; port walkthrough to grue-test

#### 2026-12-02T05:28:02Z

*rust-port-planner*

Verified at landing (coordinator): landed as commit:585a54a. pytest: 970 passed, 6 skipped. grue-test: 720 passed. The table has 272 cases, 46 lines tagged `:quirk`. New trace baseline (including the walkthrough) at `~/.local/share/gnusto-traces/baseline-585a54a`.
