---
id: gnusto-d020
title: 'grue-analysis: lint'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:34Z'
parent: gnusto-6999
depends_on:
- gnusto-f4f4
tags:
- rust
---

Port `src/grue/lint.py` (undeclared-property writes, dropped event chains). Golden: `frotz lint` output per game.

#### 2026-12-02T13:06:35Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T13:06:39Z

*rust-port-planner*

Claim: worker `analysis-1` on `rust-port`, in a new `crates/grue-analysis`. Evidence: per module, Rust output identical to Python on every game (reduce: the test_reduce cases as golden pairs; lint/mapgraph/render: CLI output fixtures from `frotz lint/map/render`). `scripts/check` green. Judge: coordinator.

#### 2026-12-02T14:18:37Z

*analysis-1*

Start: Wed Dec  2 14:18:37 UTC 2026 in /Users/joel/Library/Application Support/delta/worktrees/19ryhw35t2x8/gnusto, branch rust-port.
Decision: lint output shape is LintFinding { entity, message, severity: Severity } with Display "[severity] entity: message", plus lint_report(label, findings, strict) -> (text, fails) which is exactly what `frotz lint` prints and its exit rule, so the later frotz CLI yak just calls it. Individual lints (lint_events/_property_writes/_property_reads/_entity_refs) are public too.
Decision: Python's nested_forms (whole def/defn forms) are walked here as the def value / defn body; same nodes except the def name and the params list, which no lint inspects.
Decision: capability flags implied properties use Python truthiness of the lowered property value (non-empty list, map truthy), matching GrueRuntime.IMPLIED_PROPERTIES mirror in lint.py.
Evidence: scripts/analysis_fixtures.py now also writes fixtures/lint: 24 cases (3 + 3 from test_lint.py, plus every rule: negative/computed countdown, victory-only queue, counter-not-advanced, implied flags, scoped def/defn, exit :when, quoted vs evaluated refs, mixed) comparing findings and the exact frotz lint stdout+status with and without --strict, and `frotz lint` on 4 game dirs with .grue files (amfv/enchanter/bureaucracy have no loadable .grue; fixtures cover dirs holding .grue files only). All identical. The 13 Rust tests include ports of every test in test_lint.py. scripts/check green.

#### 2026-12-02T14:18:38Z

*analysis-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI-2cJIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T14:18:38Z

*analysis-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T14:44:08Z

*rust-port-planner*

Landed (coordinator): `rust-port` fast-forwarded to commit:fc3caac, which carries 80c22a7, 06039c5, 167cdfb and fc3caac. Re-ran `scripts/check` on that tree: exit 0, 23 test-result lines with no failures.
