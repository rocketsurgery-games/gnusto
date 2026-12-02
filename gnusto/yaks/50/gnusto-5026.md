---
id: gnusto-5026
title: Define str/print formatting of non-string values (Clojure-style)
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:25Z'
parent: gnusto-aef4
tags:
- rust
- lang
---

`str` and output interpolation use Python's `str()`: `(str nil true (list 1 2))` gives `"NoneTrue[1, 2]"` (`src/grue/expr.py:2743`), and keywords print via `Keyword.__repr__`. Define it as Clojure does (`nil` → `""`, `true` → `"true"`, lists as `(1 2)`, keywords as `:k`, entities as `@x`) in one printer, document it in `docs/grue.md`, and fix any game text that relied on the Python form.

#### 2026-12-02T04:55:07Z

*rust-port-planner*

Spec §4 defines the two printed forms (display and readable) with a table. Implement one printer with both modes, used by `str`/`join`/output effects (display), and by the REPL, traces and error messages (readable). The 40 `str` calls in the games are all on integers, so nothing changes for them.

#### 2026-12-02T05:28:36Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T05:28:39Z

*rust-port-planner*

Claim: worker `values-1` (Delta subthread) takes the values arc on `main` in order: 8e81 → 5026 → 024c → 3e7e, one commit each, landed by the coordinator. Evidence per yak: pytest and grue-test green; matching `:quirk` cases in `tests/conformance/eval.grue` flipped to the spec's answer; and `grue-test games/ --trace` diffed against `~/.local/share/gnusto-traces/baseline-585a54a`, with every difference explained in a note. Judge: coordinator.

#### 2026-12-02T06:14:38Z

*values-1*

Start: Wed Dec  2 06:14:38 UTC 2026 · toplevel /Users/joel/Library/Application Support/delta/worktrees/xs9wtjyt6qaj/gnusto · worker values-1 on main @ 585a54a (works after the earlier yaks in the arc: 8e81 -> 5026 -> 024c -> 3e7e)

#### 2026-12-02T06:57:35Z

*values-1*

Decision: one printer in `grue.values` (`display(v)` / `readable(v)`, both over `type_name`), used everywhere a value becomes text: `str`/`join`/output effects/`:description`/`:ldesc` results/blocked-message extraction = display; the new `pr-str`, `print`, REPL results, `effects_applied` descriptions, agent debug lines = readable. Collections always print elements readable. Replaced the three ad-hoc formatters (`str()` calls, `repl._format_value`, `ExprEvaluator._print_value`); `print` no longer inspects world state (it used to print `@room (room)` / object locations; nothing used it).
Decision: added `(pr-str ...)` (Clojure name) so the readable mode is reachable from Grue and testable in the conformance table. Not in the yak text, tiny, and the table needs it.
Done (commit follows). Evidence, final tree:
- `uv run pytest -q`: 1051 passed, 6 skipped.
- `uv run grue-test . -q`: All 720 tests passed.
- `frotz lint` on lurkinghorror and zork1: no lint issues.
- Table: the six `:str-uses-python` quirk cases flipped (and the tag retired); 25 new `str/` `join/` `pr-str/` cases (nil, bools, ints, keywords, symbols, entities, nested lists, escaping, function, no-args).
- Trace diff vs baseline (full-state), differences added by THIS yak on top of gnusto-8e81's: only `effects_applied` descriptions, 354 result entries + 112 per-turn entries: `set @x locked = False` -> `= false` (and `True` -> `true`). Cause: those strings interpolated the value with Python formatting; they now use the readable printer. Nothing else moved: no output text, outcome, context or state difference. The 40 `str` calls in the games are all on integers/strings (confirmed by the trace: zero output-text diffs). No test or consumer matches on the `= True`/`= False` text.
Spec: dropped the `(pending: gnusto-5026)` marker and added the str/pr-str sentence in docs/grue-semantics.md section 4. docs/grue.md: new "Printing" section with the display-vs-readable table, `str`/`pr-str`/`join` rows.

#### 2026-12-02T06:57:36Z

*values-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI21mpIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T06:57:36Z

*values-1 · kind: change · section: none*

No user-facing change.
