---
id: gnusto-17dd
title: Python skips multi-form entity-scoped defn silently; use the fn_body rule
status: shorn
type: bug
priority: 2
created: '2026-12-05T04:30:02Z'
parent: gnusto-f4f4
tags:
- rust
- lang
---

Found by `align-1` ([gnusto-4b47](/gnusto/yaks/4b/gnusto-4b47.md)): an entity-scoped `(defn name (params) a b)` with several body forms is silently skipped by `GrueRuntime._build_entity_scope` in Python. The function just isn't defined. Rust's loader accepts it and wraps the body in `do` (the one `fn_body` rule).

Joel's rule (gnusto-e662, item 4): silently dropping forms is the worst option; multi-form bodies are an implicit `do`.

Fix: Python's entity-scope builder uses the same `fn_body` rule. Add a conformance case (an entity-scoped multi-form `defn`) so both implementations are pinned, and make malformed scoped forms a load error rather than a silent skip.

#### 2026-12-05T04:58:32Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:58:32Z

*rust-port-planner*

Claim: worker `fixes-1`: Python on `main` first, then the `rust-port` follow-up after merging `main`. Judge: coordinator.

#### 2026-12-05T05:06:53Z

*fixes-1*

Start: Sat Dec  5 05:06:53 AM UTC 2026; toplevel: /home/joel/src/rs/gnusto/.delta/worktrees/447dxkbr1k4h/gnusto; branch main @ 21bf66a

#### 2026-12-05T05:12:34Z

*fixes-1*

main 66dd0b1: read_defn/read_def in src/grue/forms.py are now the one reader for top-level and entity-scope def/defn (docstring dropped, multi-form body via fn_body). parse_entity_body reads every nested form at load, so a malformed one is a GrueParseError; GrueRuntime._build_entity_scope re-reads the validated forms (no silent `continue` left). tests/grue/test_entity_scope.py: positive (multi-form, docstring) and 27 malformed cases x object/room/event; all 29 fail on the old code. docs/grue-semantics.md section 2 states the rule. pytest 1470 passed/6 skipped, grue-test 720 passed, frotz lint clean on every games/ dir.

Decision: the eval table in tests/conformance/eval.grue cannot reach an entity-scoped function (entity scope exists only while a behavior runs, and eval has no action op; `desc`/`ldesc` don't see it), and a malformed scoped form is a load error, which the table has no kind for. So on main the pin is the pytest file above; the two-sided pin goes on rust-port as a case in the edge world (crates/grue-test/tests/fixtures/edge), which scripts/trace_conformance.sh already diffs Python vs Rust byte for byte.

#### 2026-12-05T05:17:52Z

*fixes-1*

rust-port 09b4729 (merge main) + c0420e7: no Rust change needed (the Rust loader already reads scoped forms with the top-level rules and wraps in do). Pinned both sides with a case in the edge world (crates/grue-test/tests/fixtures/edge: object @gizmo with a multi-form and a docstring scoped defn, and a test). It fails on the old Python (`Unbound function: spin`) and passes on new Python and Rust; scripts/trace_conformance.sh shows `[edge] 1 trace files, 664 steps, byte-identical`. scripts/check exit 0.

#### 2026-12-05T05:17:53Z

*fixes-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAJ4FyZIBxBCg_8DSgeNASrgoPHtnOl5O*

moved: shaving -> shorn

#### 2026-12-05T05:17:53Z

*fixes-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-05T05:23:12Z

*rust-port-planner*

Landed (coordinator): `main` fast-forwarded to commit:3a672d3 (17dd commit:66dd0b1, 21cf commit:3a672d3); `rust-port` fast-forwarded to commit:c0420e7 (via merge 09b4729). Re-verified on `main`: pytest 1470 passed / 6 skipped, grue-test 720, lint clean on 4 games, `requires --victory` on LH identical under PYTHONHASHSEED 0/1/2. On c0420e7: `scripts/check` exit 0, requires 595 goals identical, traces byte-identical (edge now 664 steps).
