---
id: gnusto-f217
title: 'grue: values, environments, special forms'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:30Z'
parent: gnusto-f4f4
depends_on:
- gnusto-4ef2
- gnusto-7718
- gnusto-8e81
- gnusto-ab9e
- gnusto-3ec3
- gnusto-70f5
- gnusto-024c
- gnusto-3e7e
- gnusto-5026
tags:
- rust
---

Port the evaluator core of `src/grue/expr.py` to the `grue` crate, implementing [docs/grue-semantics.md](code:docs/grue-semantics.md) exactly (§1–§5, §8). The spec is normative; Python on `main` is the reference implementation of it.

- **`Value` enum:** nil, bool, `i64`, string, keyword, symbol, entity, list, map (insertion-ordered), function (closure or builtin), effect and outcome values. Immutable, cheap to clone (`Rc`), and interned names.
- **Equality and printing:** type-strict `=`, and the display and readable printers (§4).
- **Environments:** lexical chain, then entity scope, then action bindings (the nine `?` names, which read `nil` when unset), then globals. `?x` ≠ `x`.
- **Constants:** evaluated once at load, in order.
- **Special forms:** `fn`/`defn`, `if`, `when`, `cond`, `let`, `match`, `condp`, `and`/`or` (returning the deciding operand), `not`, `do`, `->`/`->>`/`cond->`/`cond->>`, `quote`/`quasiquote`, `for`/`doseq`.
- **Errors:** the closed set of kinds (§8) and a call-depth cap of 1000, with no Rust stack overflow.

Acceptance: every `:op eval` / `:op read` case in `tests/conformance/eval.grue` that doesn't need builtins or a world passes under a Rust driver for the table.

#### 2026-12-02T11:18:40Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T11:18:41Z

*rust-port-planner*

Claim: worker `core-1` on `rust-port`, arc f217 → e662 → 0183, one commit each. Evidence: `scripts/check` green, plus the Rust conformance-table driver's pass count per yak. Judge: coordinator.

#### 2026-12-02T11:20:47Z

*core-1*

Start 2026-12-02T11:20:47Z; toplevel /Users/joel/Library/Application Support/delta/worktrees/mwkp8p0245db/gnusto; branch rust-port @ bcd7b2a (fetched from sibling worktree q73zmx8qy6r6/gnusto)

#### 2026-12-02T12:26:55Z

*core-1*

Plan and Decisions (f217, written before coding; see the final summary note for the outcome).

Decision: map = `indexmap::IndexMap<Value, Value, FxBuildHasher>` wrapped in `GrueMap`. `Value` implements `Eq`+`Hash` with exactly Grue `=` (type-strict, structural, map hash is order-independent, function by pointer), so key lookup is Grue equality and `assoc` on an existing key keeps its position (IndexMap::insert), as the spec requires. No hand-rolled map.
Decision: call depth = counter in `call_closure` (cap 1000, `recursion-limit`), and `stacker::maybe_grow` at every `eval` (and in the recursive printer/equality/hash) so the native stack can never be the thing that stops a program. No dedicated big-stack thread: embedders (the REPL, tests, the TUI) keep running on whatever thread they have.
Decision: entities, keywords and symbols are `grue_syntax::Name`s from the world's interner (entity names include the `@`). `Interner` gains `#[derive(Clone)]` so the evaluator can own a copy of the world's interner; the `Name`s stay valid.
Decision: the evaluator is `Interp<W: WorldState>`; `WorldState` is READ-ONLY queries (what `ExprEvaluator` calls on `runtime.py`: has_entity, player, location, property/has_property, is_visible, is_room, contents, visible_objects, exits, exit, is_queued, description/ldesc, room_description). Mutation belongs to the effect-application yak. `MemoryWorld` is the in-memory impl built from a `GrueWorld` (no darkness/`:describe` behaviors in `visible_objects`/`room_description`: those need the runtime's `lit?`).
Decision: `GrueWorld.definitions: Vec<(DefKind, String)>` added to the loader (Python's `world.definitions`), so constants are evaluated once at load, in order, each seeing only the earlier defs.
Decision: threading forms, `condp` and `cond->` do not build quoted forms like Python; they bind the value(s) to hidden variables (names containing a space, so no source text can spell them) and evaluate a synthesized call form. Same semantics, no `quote` wrapping of symbols/nil.
Decision: closure bodies are `Rc<Expr>` (cloned out of the tree when `fn` is evaluated); the AST stays owned and un-Rc'd.
Spec-vs-Python gaps I resolve toward the spec (to be raised with `yaks ask`): (1) `nil` is the empty sequence for map/filter/remove/keep/reduce/some/every?/for/doseq/rest/nth/list-set (Python raises type-error); (2) bare names of builtins and global functions are values (`(reduce + 0 xs)`, `(map first xs)`; Python: unbound); a lexical variable bound to a function shadows a builtin or global of the same name in head position (Python: the global wins); (3) a `nil` pattern in `match` matches nil (Python: never matched); (4) `(fn (x) a b)` wraps several body forms in `do` (Python silently drops all but the first); (5) bare `score`/`moves` do not read player properties (not in the spec). Strings: kept as Python/the table have them for `count`/`nth`/`rest` (the table pins `(nth "ab" 2)` as `index`).

#### 2026-12-02T12:48:57Z

*core-1*

Summary (f217 done). Evidence at commit time:
- `scripts/check` exit 0 (fmt, clippy -D warnings, all tests).
- Conformance driver (`cargo test -p grue --test conformance -- --nocapture`): `conformance: 530 cases: 353 passed, 0 failed, 177 skipped`. (The table has 530 cases; "531" counts the header's example line, and pytest's 531 is 530 + its table-hygiene test.)
- All 177 skips are in the explicit `PENDING` list in `crates/grue/tests/conformance.rs` with one reason ("gnusto-e662: needs a builtin or world query that is not ported yet"). A pending case is still run and must fail; one that starts passing fails the test as STALE, so the list can only shrink. They are all `unbound` today (builtin/world functions that are not ported).
- Extra tests: `crates/grue/tests/eval.rs` (8: recursion cap and deep values on a 256 KiB thread, spans, kinds, checked arithmetic, printers, constants-in-order), `load.rs` (definitions order), doctest.

What landed: `Value` (+ `Map`, `List`, `Function`), Grue `=` as `PartialEq`/`Hash`, display/readable printers, `ErrorKind` (spec 8 + parse-error + usage), `GrueError` with spans (innermost form wins), `Env` chain, `Interp` with every special form of expr.py (fn defn if when cond let match condp and or not do -> ->> cond-> cond->> quote quasiquote for doseq), constants evaluated once in order via `GrueWorld.definitions`, `WorldState` trait + `MemoryWorld` + `EmptyWorld`, native `+ - * / mod = not= < > <= >= nil? list str pr-str`.

Decision: the evaluator never recurses on the native stack unguarded: `stacker::maybe_grow` in `eval`, and in the recursive Eq/Hash/printer/from_datum; `Drop` for List/Map/Binding is iterative. Tested on a 256 KiB stack with a 200,000-deep value. (The reader, grue-syntax, still needs ~1 MiB in debug for its 400-level cap; not mine to change.)
Decision: `Interp` takes `&dyn WorldState` (not a generic) so builtins are plain `fn` pointers (`BuiltinFn`) and the table is a `const` slice.
Decision: the head of a call resolves like any variable (lexical, bindings, constants, functions, natives), so `(f 3)` with a lexical `f` works and shadows a global; special forms are not shadowable. Bare builtin/function names are values.
Decision: `MemoryWorld` lowers `:properties` values with `Value::from_datum` (quote semantics, `@x` entity, `nil`), flags become `true` properties, `:openable/:wearable/:lightable true` imply `:open/:worn/:lit false`, every entity declares `description` and `location`, as `runtime.py` does.
Decision: errors raised by a symbol or call head carry that span; an error raised inside a nested form keeps the innermost span (`GrueError::at` only fills an empty span).

#### 2026-12-02T12:49:03Z

*core-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI9d_JIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T12:49:03Z

*core-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T13:06:10Z

*rust-port-planner*

Landed (coordinator): merged commit:91b088c into `rust-port` as 49284fa (resolved a `Cargo.toml` workspace-deps conflict with zilch: `stacker` plus `tempfile`). I re-ran `scripts/check` on the merged tree: exit 0, conformance 530/530.
