---
id: gnusto-375f
title: 'gnusto: state extraction, blocks, knowledge graph'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:40Z'
parent: gnusto-a0d0
depends_on:
- gnusto-190e
tags:
- rust
---

Port `state.py` (runtime → LLM context), the result → block mapping (`_blocks_from_results`, `agent.py:1113-1208`) as a `#[serde(tag = "type")]` block enum, and `knowledge.py`. Port `test_state`, `test_parse_only_blocks`, `test_knowledge` as golden fixtures.

#### 2026-12-05T04:58:32Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:58:32Z

*rust-port-planner*

Claim: worker `harness-1` on `rust-port`, in a new `crates/gnusto` (library only for now). Evidence: the state-extraction, result-to-block and knowledge-graph outputs are golden-identical to Python for scripted sessions on every game (`test_state`, `test_parse_only_blocks` and `test_knowledge` as fixtures). `scripts/check` green. Judge: coordinator.

#### 2026-12-05T05:06:42Z

*harness-1*

start: Sat Dec  5 05:06:42 AM UTC 2026; toplevel /home/joel/src/rs/gnusto/.delta/worktrees/eft1y2b4m802/gnusto; branch rust-port @ 8e0cc9f

#### 2026-12-05T05:16:47Z

*harness-1*

milestone 1: crates/gnusto lib compiles (state, blocks, results, scene, knowledge). Next: scripts/harness_fixtures.py + Rust conformance + ported unit cases. Decision: GameState inventory uses definition order (Python builds it from a set => hash order, nondeterministic); fixtures script patches Python to ordered. Decision: undescribed objects have description "" (Python None prints 'None' and crashes KnowledgeGraph.search); script patches get_object_description.

#### 2026-12-05T05:28:47Z

*harness-1*

milestone 2: scripts/harness_fixtures.py (4 games, 726 scenarios, 8,000+ steps, 85k compared outputs) + tests/conformance.rs identical on first full run (one wording-only diff class: engine error text, masked per docs/conformance.md: kinds not wording). Ported unit tests: state (23), blocks (26), knowledge (29). Clippy/fmt clean. Remaining: scripts/check run, docs, summary.

#### 2026-12-05T05:50:16Z

*harness-1*

Summary (harness-1): `crates/gnusto` library (state, blocks, results, scene, knowledge) + scripts/harness_fixtures.py + conformance test, wired into scripts/check.

Evidence:
- `scripts/check` green (exit 0, last lines: "trace_conformance: ok").
- Fixture counts (games x scenarios x steps x compared outputs, Python == Rust, asserted per game in the test):
  lurkinghorror 509 scenarios / 5515 steps / 63420 outputs; zork1 215 / 2440 / 20781; testgame 2 / 30 / 450; mini 2 / 14 / 210. Total 728 scenarios, 8,000 steps, 84,861 outputs. An output = a compared field (state JSON, context string, room block, scene, blocks JSON, text, result_text) or one knowledge query answer.
- Ported unit cases: tests/state.rs (23), blocks.rs (26), knowledge.rs (29), plus 1 doctest.
- fixtures regenerate deterministically (checked with PYTHONHASHSEED=7), 30 s.

Decision: ContentBlock is the registry: `#[serde(tag="type")]`, narrative blocks flatten a shared `Intent {beat, group}`, `type_name()`/`intent()`/`text()` are exhaustive matches (no `_` arm), so a new variant is a compile error in the crate; LLM schema derivation (schemars) left to gnusto-26e7.
Decision: `Step` (Result | Blocked | Failed) with `from_do`/`from_go`/`event` mirrors Python's REPL ActionDone/ActionBlocked/ActionError classification; a wait passes only its events.
Decision: engine error wording is masked ("[game error] <message>") on both sides of the conformance test: grue's error text is free text, docs/conformance.md compares kinds. 16 outputs differed otherwise (undeclared-property message).
Decision: fixtures normalise two Python defects (inventory built from a set => hash order; None description printed as "None" and crashing search); Rust uses definition order and "".
Decision: knowledge JSON format is serde's own (nodes IndexMap, `<slot>.knowledge.json` beside `<slot>.save.grue` via grue::save_path); tested by roundtrip, not golden.
Decision: scenarios replay the way the agent plays (process_events after every action), not the way grue-test does; steps come from the golden-trace tracer so `run`/`until` expand as executed.
Decision: `format_behavior` is public (the Python tests call it); params keep the game's `?` (`give <@?item>`), as Python.
Decision: no change to crates/grue was needed.

Not done / follow-ups: LLM schema + TypeScript types from ContentBlock (gnusto-26e7); `_summarize_action`, `_do_action` argument conversion (test-local helper in conformance.rs) and `_end_state` belong to the agent loop (gnusto-f8c3); computed (fn) :description is read as empty, as grue's object_description does.

#### 2026-12-05T05:50:16Z

*harness-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAJ4EOZIBxBCg_8DSgeNASrgoPHtnOl5O*

moved: shaving -> shorn

#### 2026-12-05T05:50:16Z

*harness-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-05T05:57:44Z

*rust-port-planner*

Landed (coordinator): merged commit:b792ac7 into `rust-port` as fe4183a, on top of cli-1's merge. Resolved the `AGENTS.md` crate-list conflict by keeping the `frotz` and `gnusto` entries from both sides. Re-ran `scripts/check`: exit 0, traces byte-identical. Harness conformance: lurkinghorror 63,420, zork1 20,781, testgame 450 and mini 210 outputs identical.
