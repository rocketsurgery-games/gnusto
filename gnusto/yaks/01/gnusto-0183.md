---
id: gnusto-0183
title: 'grue: effect interpreter and the Mutation enum'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:31Z'
parent: gnusto-f4f4
depends_on:
- gnusto-f217
- gnusto-70f5
- gnusto-2fe7
tags:
- rust
---

Port `EffectInterpreter` (`expr.py:335-631`): terminator validation (exactly one), ordered application of mutations, output-effect collection, terminator kwargs → `context`. Effect heads parse into `enum Mutation` once; there is no string matching downstream.

#### 2026-12-02T11:18:38Z

*rust-port-planner*

Scope note (coordinator): port `src/grue/effects.py` (typed effect and outcome values, `MutationKind`, `(effects ...)` validation) as a Rust `enum Mutation` and outcome types. Application to state belongs to the runtime yak; this yak covers construction and validation. Acceptance: the `effects/` cases in the conformance table.

#### 2026-12-02T11:18:41Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T11:18:43Z

*rust-port-planner*

Claim: worker `core-1` on `rust-port`, arc f217 → e662 → 0183, one commit each. Evidence: `scripts/check` green, plus the Rust conformance-table driver's pass count per yak. Judge: coordinator.

#### 2026-12-02T12:59:24Z

*core-1*

Start 2026-12-02T12:59:23Z; toplevel /Users/joel/Library/Application Support/delta/worktrees/mwkp8p0245db/gnusto; branch rust-port @ 616682b (f217=445ec38, e662=616682b). Plan: crates/grue/src/effects.rs (enum Effect{Mutation,Output,Outcome}, enum Mutation + MutationKind, Output, Outcome, EffectList with exactly-one-outcome invariant, build_effects/flatten/as_effect_list), two new Value variants (Effect, EffectList), constructors as native builtins in builtins/effects.rs, conformance PENDING list emptied.

#### 2026-12-02T13:04:03Z

*core-1*

Summary (0183 done). Evidence at commit time:
- `scripts/check` exit 0 (fmt, clippy -D warnings, all tests).
- Conformance driver: `conformance: 530 cases: 530 passed, 0 failed, 0 skipped`. PENDING is empty: every case in the table passes (the "531" in the brief counts the header's example line; the table has 530 cases, and Python's pytest reports 531 = 530 + its hygiene test).
- New tests: `crates/grue/tests/effects.rs` (11: typed mutation shapes, nil dest, exactly-one-outcome and the type invariant, bare-outcome body via `as_effect_list`, outcome message/context forms and their errors, `set-in` path rules, effect equality/hash/map-key/nesting, type names, constructors as function values + arity, deeply nested effects compare/hash/print/drop on a 256 KiB stack).

What landed (`crates/grue/src/effects.rs`, port of effects.py): `enum MutationKind` (9 heads, `ALL`, `as_str`, `from_name`), `enum Mutation` (typed fields: `Move{obj,dest:Option}`, `Take`, `Set`, `SetIn{path:Rc<[Value]>}`, `Inc/Dec{amount:Option<i64>}`, `Queue{countdown:Option<i64>}`, `Dequeue`, `Expose`) with `kind()` and `args()`, `enum Output` (narrate say focus reveal emphasize splash sfx), `enum Outcome` (Success/Blocked/Victory/Default/Redirect/RedirectTo), `enum Effect {Mutation, Output, Outcome}`, `EffectList` (private fields; `validate`/`build_effects` are the only constructors, so exactly-one-outcome is a type invariant; `outcome()`, `mutations()`, `outputs()`, `items()`), `flatten_effects`, `build_effects`, `as_effect_list`, `construct(name, args, names)` (the one place that matches head strings, i.e. parses them into the enums) and `CONSTRUCTORS`. Two new `Value` variants (`Effect`, `EffectList`, both `Rc`); constructors and `effects` are native builtins in `builtins/effects.rs`, so `(map success xs)` works. Effects print as the constructor call that builds them (readable args) and compare structurally.
Applying mutations and interpreting outcomes (the EffectInterpreter half of expr.py, `interpret_setup`, `EffectOutcome`) is NOT here, per the scope note: the runtime yak matches `Mutation` / `Outcome` / `Output` with no `_` arm.

Decision: `Mutation` stores entities/properties as interned `Name`s and `i64` for amounts; a `nil` `queue` countdown and an omitted one are both `countdown: None` (they print the same in Python too).
Decision: `Effect` and `EffectList` are separate from `Mutation` so the runtime's `match` over `Effect` has three arms and the analyzer's over `Mutation` has nine; neither needs `_`.
Decision: `EffectList` has private fields plus a stored outcome index, so no code can hold an effect list with zero or two outcomes; `Value::EffectList` can only be built through `validate`.
Decision: `Outcome::args` needs the interner to print `:context` and `:to` keywords; `Interp::new` interns `context` and `to` up front so that printing never fails.
Decision: `Map` got its own `PartialEq`/`Eq`/`Hash` (order-independent, previously inlined in `Value`) so effects can derive them.
Decision: `set-in` validates that the first path element is a keyword (the property) at construction; Python only failed later, at application (`_key_name`).

#### 2026-12-02T13:04:04Z

*core-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI9d_JIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T13:04:04Z

*core-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T13:06:12Z

*rust-port-planner*

Landed (coordinator): merged commit:91b088c into `rust-port` as 49284fa (resolved a `Cargo.toml` workspace-deps conflict with zilch: `stacker` plus `tempfile`). I re-ran `scripts/check` on the merged tree: exit 0, conformance 530/530.
