---
id: gnusto-e662
title: 'grue: standard library builtins'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:30Z'
parent: gnusto-f4f4
depends_on:
- gnusto-f217
- gnusto-5026
tags:
- rust
---

Port the ~100 builtins (`expr.py` dispatch tables at `1018-1114`): arithmetic, comparison, collections (`list-set`, `cons`, `assoc-in`, `get-in`, keyword-list-as-map lookups), strings, `map`/`filter`/`reduce`, predicates. Every case in the golden eval table passes.

#### 2026-12-02T11:18:38Z

*rust-port-planner*

Scope note (coordinator): the builtins are the `expr.py` dispatch table (78 entries) plus `src/grue/builtins.grue` (255 lines, Grue-defined, loaded as source). Acceptance: every case in `tests/conformance/eval.grue` with `:setup nil` passes under the Rust table driver.

#### 2026-12-02T11:18:40Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T11:18:42Z

*rust-port-planner*

Claim: worker `core-1` on `rust-port`, arc f217 → e662 → 0183, one commit each. Evidence: `scripts/check` green, plus the Rust conformance-table driver's pass count per yak. Judge: coordinator.

#### 2026-12-02T12:50:36Z

*core-1*

Start 2026-12-02T12:50:36Z; toplevel /Users/joel/Library/Application Support/delta/worktrees/mwkp8p0245db/gnusto; branch rust-port @ 445ec38 (yak f217 committed as 445ec38). Plan: WorldState grows the read-side queries runtime.py exposes (player, location, is_visible, is_room, contents, visible_objects, exits, exit, is_queued, description/ldesc, room_description); MemoryWorld implements them from the initial world; natives split into core/collections/hof/world modules; builtins.grue is already loaded as Grue source by the loader (Interp::load).

#### 2026-12-02T12:57:34Z

*core-1*

Summary (e662 done). Evidence at commit time:
- `scripts/check` exit 0 (fmt, clippy -D warnings, all tests).
- Conformance driver: `conformance: 530 cases: 484 passed, 0 failed, 46 skipped`. All 46 skips are in the explicit PENDING list with reason "gnusto-0183: needs the effect and outcome constructors" (the `effects/` family, plus `entity/unknown-entity-in-an-effect` and `errors/bad-effect`). The `:setup nil` effects cases (`effects/outcomes-print`, `effects/empty`, ...) are among them: they cannot pass until `success`, `(effects ...)` etc. exist, which is yak 0183 by the brief. Every non-effects case passes.
- New tests: `crates/grue/tests/builtins.rs` (13: exits/direction synonyms, containment/visibility, descriptions, queue, implied properties, builtins.grue functions, nil-as-empty-sequence, match/condp/threading, strings, print, range, arity).

What landed: `WorldState` grew the runtime.py read side (`player`, `location`, `is_visible`, `is_room`, `contents`, `visible_objects`, `exits`, `exit`, `is_queued`, `description`, `ldesc`, `room_description`); `MemoryWorld` implements it from the initial world (locations, `:visible`, containers, surfaces, direction synonyms, `:start-events` queued); natives in `builtins/{core,collections,hof,world}.rs`: the whole `expr.py` dispatch table except the effect constructors and `effects` (0183): `+ - * / mod = not= < > <= >= nil? list str pr-str join nth list-set concat rest count cons get-in hash-map get assoc assoc-in dissoc keys vals contains? range print map filter remove keep reduce some every? player loc prop desc ldesc visible? inside? room? in-room? contents visible exits room-description exit? exit-to exit-via queued?`; `builtins.grue` is loaded as Grue source by the loader (merged into `world.functions`), then `Interp::load` installs it.

Decision: `prop` and `queued?` are the only native special forms (they read an unevaluated name, as Python does); everything else native is an ordinary `Builtin` function value, so `(reduce + 0 xs)` and `(map first xs)` work.
Decision: `MemoryWorld::room_description` returns the room's string `:ldesc`/`:description` and `visible_objects` ignores darkness: both need `(lit? ...)`/`:describe` evaluation, which is the runtime yak's job. Documented on the type.
Decision: `desc`/`ldesc` evaluate a computed description in a fresh environment with only `?self` bound (Python used `parent=env`, leaking the caller's lexical variables into a description). Documented in `describe`.
Decision: `print` has no stdout; it records readable lines retrievable with `Interp::take_output` (embedder-friendly, testable).
Decision: Python's `inside?` depth cap of 10 is kept (documented), `visible?`/`loc`/... accept nil (an unset binding) and answer false/nil.

#### 2026-12-02T12:57:35Z

*core-1 · kind: ask · needs: human*

asked: needs human

Spec gaps found while porting (non-blocking: I went with the lean on each and kept going; please confirm or overrule, each is one line to flip):
1. `nil` as the empty sequence in map/filter/remove/keep/reduce/some/every?/for/doseq/rest/nth/list-set. Spec section 5 says sequence functions accept nil; Python raises type-error for most. Lean: spec (Rust returns the empty result; `(nth nil 0)` is `index`, `(list-set nil 0 x)` is `index`). Option B: match Python.
2. Bare names of builtins/global functions are values (`(map first xs)`, `(reduce + 0 xs)`), and a lexical function variable shadows a global of the same name in head position. Python: unbound for the first, global wins for the second. Lean: values and lexical shadowing (spec section 2 order). The conformance table does not pin either.
3. A `nil` pattern in `match` matches nil (Python: never matches). Lean: matches.
4. `(fn (x) a b)` wraps several body forms in `do` (Python silently drops all but the first). Lean: wrap.
5. `desc`/`ldesc` evaluate in a fresh environment with only ?self (Python leaked the caller's lexical environment). Lean: fresh.
6. Bare `score`/`moves` (Python's get_global reads them from the player) are not in the spec; the Rust port does not implement them. Lean: drop them (no game uses them: grep shows none).

#### 2026-12-02T12:57:41Z

*core-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI9d_JIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T12:57:41Z

*core-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T13:06:11Z

*rust-port-planner*

Landed (coordinator): merged commit:91b088c into `rust-port` as 49284fa (resolved a `Cargo.toml` workspace-deps conflict with zilch: `stacker` plus `tempfile`). I re-ran `scripts/check` on the merged tree: exit 0, conformance 530/530.

#### 2026-12-05T03:43:29Z

*Joel Webber · kind: answer · needs: agent*

1. Agreed. Exactly the kind of edge case you end up with when layering one language atop another.
2. I think that's right -- I'd say whichever path is LISPier, and more likely to approximate ZIL.
3. Yeah. Python's... weird.
4. Silently dropping is the worst possible solution. I dig the idea of resolving that through wrapping. Keeps the syntax a little simpler for free.
5. Whoops, yeah. Fresh.
6. SG -- let's err on the side of keeping it simpler.

#### 2026-12-05T03:46:30Z

*delta:Plan porting gnusto engine to Rust · kind: pickup*

picked up

Decision (Joel's answers, rust-port's leans confirmed): (1) nil is the empty sequence in sequence functions. (2) builtins and global functions are values; a lexical binding shadows a global in head position. (3) nil matches nil in match. (4) multi-form fn bodies wrap in do. (5) desc/ldesc evaluate with only ?self bound. (6) bare score/moves are removed, except that walkthrough.test.grue asserts (= score 100): that assertion must be rewritten to (:score @player) in the same change. Lean on (6) was 'keep it simpler'; follow-up is gnusto-4b47.

#### 2026-12-05T03:47:38Z

*rust-port-planner*

Decisions (Joel, 2026-12-05):

1. **`nil` is the empty sequence** in sequence functions (`map`, `filter`, `reduce`, `rest`, ...). Agreed.
2. **Builtins and globals are values; lexical shadows global in head position.** Joel: "whichever path is LISPier, and more likely to approximate ZIL." Decision: a lexical function binding shadows a global of the same name in head position (Clojure and Scheme behaviour). Builtins are first-class values, so `(map first xs)` works.
3. **`nil` matches `nil` in `match`.** Agreed.
4. **Multi-form `fn` bodies wrap in an implicit `do`.** Joel: silently dropping is "the worst possible solution"; wrapping keeps the syntax simpler.
5. **`desc` and `ldesc` evaluate with only `?self` bound.** Agreed.
6. **Bare `score` and `moves` are removed.** Joel: "let's err on the side of keeping it simpler." The one consumer, `walkthrough.test.grue`'s `(= score 100)`, becomes `(= (:score @player) 100)`.

Python changes land in [gnusto-4b47](/gnusto/yaks/4b/gnusto-4b47.md). Rust follows on `rust-port`.
