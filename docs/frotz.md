# Frotz: State-Space Analysis for Grue Games

Frotz is a static analysis toolkit for verifying winnability and detecting soft-locks
in Grue interactive fiction games. Named after the light spell from Enchanter, Frotz
"illuminates" the dark passages of game state space.

## Quick Start

`frotz` is the Rust binary of `crates/frotz` (`cargo run -p frotz -- <command>`).

```bash
# Check if a state is reachable (a shortest witness path, or an honest "unknown")
frotz reach --to "@key@player" games/testgame

# Full state space analysis with victory path
frotz analyze games/testgame --walkthrough

# Generate DOT graph of the search
frotz reach --to "(= (:location @player) @lair)" games/lurkinghorror --dot reach.dot

# The kernel's ground truth for a game, and `reach` checked against it
frotz kernel games/mini
frotz differential games/mini
```

## Goals

1. **Winnability verification**: Prove that victory is reachable from the initial state
2. **Soft-lock detection**: Find states where victory becomes unreachable
3. **Path extraction**: Generate winning paths for walkthroughs
4. **Design insight**: Understand puzzle dependencies and complexity

## Why Grue Makes This Tractable

Grue's design directly enables static analysis:

- **Pure effects model**: Behaviors return `(effects ...)` values built by constructor calls (`move`, `set`, `queue`, ...), not imperative mutations
- **Explicit state**: All state lives in object properties and event queues
- **Deterministic transitions**: Same action in same state = same result
- **Finite action space**: Visible objects × defined verbs × valid arguments

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                  CLI (crates/frotz, clap)                   │
│  reach | analyze | requires | map | lint | render           │
│  kernel | differential                                      │
└──────┬─────────────────────────┬────────────────────────────┘
       │ reach, analyze,         │ requires, map, lint, render
       │ kernel, differential    │
┌──────▼───────────────────┐  ┌──▼───────────────────────────┐
│ State-graph kernel       │  │ Constraint Back-Propagation  │
│ (frotz-explore)          │  │ (frotz-analysis: backward)   │
│ exact BFS on the runtime │  │ Victory → Achievers →        │
│ + differential harness   │  │ Preconditions                │
└──────┬───────────────────┘  └──┬───────────────────────────┘
       │ runs                    │ uses
┌──────▼───────────────────┐  ┌──▼───────────────────────────┐
│ grue runtime (O(1)       │  │ Effect Analysis              │
│ snapshots)               │  │ (frotz-analysis: effects)    │
└──────────────────────────┘  └──────────────────────────────┘
```

### Core Modules

| Crate | Purpose |
|-------|---------|
| `frotz` | The CLI: argument parsing, loading, exit statuses; the goal compiler and `reach` search (`goal.rs`) |
| `frotz-explore` | The exact state-graph kernel (BFS, answer keys), the differential harness and corpus, the gated room-graph core |
| `frotz-analysis` | Effect analysis (`modifies`/`reads`/`constants`), backward analyzer, the text of `requires` |
| `grue-analysis` | Partial evaluator, `lint`, `map`, `render` |

The Python `src/frotz/` modules (`explorer.py`, `cli.py`, ...) are what the Rust crates port;
`explorer.py` is deliberately *not* ported (see below).

## Key Algorithms

### 1. Effect Analysis

Scans all behaviors to build:
- `modifies: StateRef → set[BehaviorRef]` - what can modify each state
- `reads: StateRef → set[BehaviorRef]` - what reads each state
- `constants: set[StateRef]` - state that never changes

This is standard def-use analysis adapted for Grue's effect system.

**Completeness contract (single source of truth).** For this analysis to be
sound, it must model *every* state mutation the runtime can apply. The runtime's
authoritative vocabulary is the closed enum `MutationKind` (`src/grue/effects.py`,
also `EffectInterpreter.MUTATIONS`): `move, set, set-in, inc, dec, queue,
dequeue, take, expose`. Each is an ordinary constructor call in game code, so
the analyzer walks *calls* (`(set @obj :p v)`, `(queue @event 1)`), never quoted
lists. In addition, the engine applies four *default actions* that mutate
location without an effect constructor — `take`, `drop`, `put`, `go` — modeled in
`_collect_takeable_effects` / navigation-ref collection. A mutation the runtime
can apply but the analyzer doesn't see is **hidden state** that silently
corrupts every tool downstream (reach, requires, depgraph, deadends). Two
historical gaps of this kind: `inc`/`dec`/`set-in`/`expose` (property writes the
walker skipped) and the default `put` (defect A — a deposit goal like
`@painting:location = @trophy-case` had no achiever, so the backward analyzer
marked it *constant* and produced an empty dependency tree).

The analyzer's handled vocabulary is pinned in the constant
`HANDLED_EFFECT_MUTATIONS`, and `tests/frotz/test_effects_completeness.py`
asserts it equals `EffectInterpreter.MUTATIONS` **exactly**. So whenever you add
or change an effect constructor (or a default action), update `frotz.effects` in the
same change — add a `_walk_expr` handler and update the constant — or the drift
guard fails CI. (Mirrors the `EffectInterpreter.MUTATIONS` note in `AGENTS.md`.)

In the Rust port (`crates/frotz-analysis`) the guard is the compiler: the walker matches
`grue::MutationKind` and the engine actions (`EngineAction`: `take`, `drop`, `put`, `go`) with no
`_` arm, so a new effect head does not build until the analyzer models it. There is no constant
to update.

### 2. Constraint Back-Propagation

Works backwards from victory to build a constraint tree:

```
Victory: @power-cord:severed = true
└─ Achiever: @axe:cut-it
    └─ Preconditions:
        ├─ @axe:location = @player
        │   └─ Achiever: runtime:take
        └─ accessible(@power-cord)
```

`frotz requires` is this tree. The tree does not decide which state `reach` tracks: the kernel keeps
the whole state, so nothing a goal depends on can be projected away.

`frotz requires` prints this tree for a goal. Python builds it in the iteration order of `set`s,
which depends on string hashing, so its output can differ between runs (which branch a cycle or
the depth limit cuts). The Rust port (`crates/frotz-analysis`) fixes the order: behaviors as the
effect analysis found them, doors as the rooms name them.

See [design/constraint-backprop.md](design/constraint-backprop.md) for details.

### 3. State Space Exploration (the kernel)

`reach`, `analyze` and `kernel` run on the **kernel** of `frotz-explore` (design:
[design/state-graph-kernel.md](design/state-graph-kernel.md)): a breadth-first search over the
game's *exact* state graph, on the runtime's own `do` and one turn of events, with O(1) snapshots.

- **Exact states.** Two states are the same only if every object's location and properties and the
  event queue agree. The one projection is the engine's own `moves` and `score` counters (they
  grow forever and nothing reads them); a goal that names one un-projects it, and its search is
  then infinite and ends at the cap.
- **Sound and complete for what it finishes.** *Reachable* comes with a real shortest path (the
  BFS tree path, via `StateGraph::path_to`). *Unreachable* is claimed only when the search ran to
  a fixpoint. Action enumeration is a sound superset (every verb on every in-scope object, all
  argument pools, `take`/`drop`/`put`/`go`, waiting); its one documented gap is a value known
  only by foreknowledge, never written in source (gnusto-266.5.4).
- **Honest cap.** The search stops at `--max-states` (default 100,000). If it has not found the
  goal by then the answer is **unknown (hit state cap N)**, never NO, and the exit status says so.
  A real game like Zork I is far beyond the cap; for it, `reach` is a bounded search that finds
  nearby goals fast and says "unknown" for the rest. Abstraction layers that scale past the cap
  (cone-of-influence projection, the reversibility quotient) will be checked against this kernel
  with `frotz differential`.

The old `explorer.py` (a guided search over a hand-projected state, with its depth cutoff) is not
ported: it collapsed states that were not equivalent and so reported NO for reachable goals
(gnusto-otr.12, otr.14). Its output cannot be reproduced and is not golden-tested.

### 4. Value Domain Inference

Analyzes expressions to determine minimal value domains:
- If a location is only checked `= @player`, abstract to {held, not-held}
- If checked against finite set, use that set
- Otherwise, full concrete values

See [design/abstract-interpretation.md](design/abstract-interpretation.md) for the theoretical framework.

## CLI Commands

### `frotz reach` - Reachability Query

Is some reachable state a state where the goal holds?

```bash
# Shorthand syntax
frotz reach --to "@key@player" games/testgame

# Full Grue syntax
frotz reach --to "(= (:location @axe) @player)" games/lurkinghorror

# Search at most 5000 states; DOT of everything searched, with the witness highlighted
frotz reach --to "@key@player" games/testgame --max-states 5000 --dot reach.dot
```

```
Game: Test Game
Target: @key@player

Reachable: YES
Steps: 1
States explored: 8
Time: 0.00s

Path:
   1. take key
```

The answer is `Reachable: YES` (a shortest path follows), `Reachable: NO` (the whole state space
was searched), or `Reachable: unknown (hit state cap N)`. Exit status: **0** YES, **1** NO (or an
error), **3** unknown. `-q` leaves out the header and the path, `-v` adds the transition count,
`--dot FILE` writes the searched state graph (goal states green, the path blue). The search stops
at the first state satisfying the goal, so *States explored* is how far it had to look.
Winning and dying end the game: the search never goes on from a victory or defeat state, so a
state that can only be reached after the game has ended is NO (a goal that is itself a victory or
defeat state is reachable).

A spec that names an entity, property or event the game does not have is an error (`Error: the
game has no entity @nowhere`), not a NO. `reach` has no `--max-depth`, `--deep` or `--from`: the
kernel keeps the whole state, so there are no tracked refs to widen, and a depth bound would turn
NO into "unknown"; `--from` was never implemented.

### `frotz analyze` - Full Analysis

Is the game winnable? The same search with the world's victory condition as the goal.

```bash
# Basic analysis: winnable?, shortest victory, state and transition counts
frotz analyze games/testgame

# Just the victory path
frotz analyze games/testgame --walkthrough

# Stop at the first victory (the counts are then partial)
frotz analyze games/testgame --fast

# Generate state graph; bound the search
frotz analyze games/testgame --dot states.dot --max-states 20000
```

Results are `WINNABLE - Victory reachable in N steps` (the shortest, with state, transition and
defeat-state counts), `NO VICTORY PATH FOUND` (exhaustive), or `UNKNOWN - no victory in the first N
states (hit state cap N)`. Exit status 0 / 1 / 3 as for `reach`; a game with no `(victory ...)`
exits 0 without searching. `--walkthrough` prints only `# Walkthrough (N steps)` and the numbered
steps (to stderr, a message when there is none). `-v` adds the effect analysis.

### `frotz kernel` - The Kernel's Answer Key

```bash
frotz kernel games/mini              # exhaustive: hit_limit=false, YES/NO are exact
frotz kernel games/zork1 --cap 2000  # capped: hit_limit=true, unseen atoms are unknown
frotz kernel games/zork1 --full      # every atom, not the first 40 of each answer
```

Runs the whole search (no goal) and labels every static atom (every object at every plausible
location, every boolean property at both values; `static_atoms`) YES, NO or `?`. The first line
is the `hit_limit` flag: `hit_limit=false` means the search reached a fixpoint and every label is
exact; `!!! hit_limit=true ...` means it stopped at the cap, atoms seen are reachable and atoms
not seen are unknown, not NO.

### `frotz differential` - A Production Analysis Against the Oracle

```bash
frotz differential games/mini                       # reach vs the kernel on every static atom
frotz differential games/zork1 --cap 500 --atoms 100
```

Compares `reach` (one search per atom) with the kernel's answer key over the static atoms and
reports the atoms they label differently in two groups: **unsound** (`reach` says NO, the kernel
reached it) and **imprecise** (any other difference). Exit status 1 if there is an unsound
atom. Both stop at `--cap` (default 1,000), so on a capped game the comparison is of the same
prefix of the search. Each unreached atom costs a search to the cap, so `--atoms N` (default
200) probes an even spread of N atoms; `--atoms 0` probes all of them.

### `frotz render` - Render Manifest + Explosion-Guard Lint

Enumerate every pre-generatable image key from the game's `:render` / `:rdesc`
specs, check on-disk coverage, and run the **explosion-guard lint** that keeps the
scene-variant cross-product bounded by construction:

```bash
# Coverage report + lint
frotz render games/lurkinghorror

# Also print the assembled generation brief for each key
frotz render games/lurkinghorror --briefs

# Emit the manifest + lint as JSON (for an artist or external tooling)
frotz render games/lurkinghorror --json

# Treat missing/orphan assets as failures too (CI gate)
frotz render games/lurkinghorror --strict
```

Each line marks whether the key resolves on disk (`ok` / `MISS`); the summary
reports resolved/missing/orphan counts (use `-v` to list them). The lint enforces
two invariants via abstract interpretation over the `:render` selector:

1. **Codomain ⊆ declared variants** — every variant token a selector can return
   must have a matching `:rdesc` brief.
2. **Locality** — a *room* render may not read foreign object state (the thing
   that makes the cross-product explode); an *object* render may read only its
   own state. Reads of `self` and queues are always allowed.

Exits non-zero on a lint error (or, with `--strict`, on missing/orphan assets).
The manifest builder and lint live in `grue.render`; this is the enumeration
step that feeds `filfre brief` / `filfre fill` (see [`docs/render.md`](render.md)
and [`docs/filfre.md`](filfre.md)).

### `frotz lint` - Static Game-Logic Lint

Static checks on game logic (distinct from the render lint above). Run it on a
game directory or `.grue` file:

```bash
frotz lint games/lurkinghorror        # report issues
frotz lint games/lurkinghorror --strict   # exit non-zero on warnings too
```

Current checks:

1. **Dropped event chain** — flags a self-advancing counter event (one that
   dispatches via `(condp = (:prop @ent) ...)` and mutates that same `(:prop
   @ent)` across stages) which is only ever queued with a *finite* countdown and
   never re-queues itself. Under the ZIL-faithful one-shot queue contract
   (see [`docs/grue.md`](grue.md)) such an event fires exactly once, so its
   later stages are unreachable — the class of bug behind the `compulsion`
   nightmare sequence. Fix by re-queuing in the advancing branches
   (`(queue X 1)`) or queuing indefinitely (`(queue X)`).

2. **Undeclared property write** (error) — flags a `set`/`inc`/`dec`
   that writes a property the target entity never declares in its
   `:properties`/`:flags` (nor gains via an implied flag like `:openable →
   :open`). Grue is strict, so such a write raises `Undeclared property write`
   at runtime — but only when that path executes, so a write in a cold branch
   survives a green test suite and only crashes in real play (the endgame
   `hacker-returns` bug). Only statically resolvable targets are checked: a
   literal `@entity`, or `?self` inside that entity's own behaviors; writes to
   `?actor` or a computed target are skipped. Fix by declaring the property
   (with a default value) or removing the stray write.

3. **Undeclared property read** (error) — the same check for `(:prop @entity)`
   reads without a default (an `undeclared-property` error at runtime).

4. **Unknown entity reference** (error; warning in quoted data) — flags an
   `@name` that the world does not define as a room, object or event (nor one
   of the engine's own, such as `@movement`). An evaluated `@name` the world
   lacks raises `unknown-entity` at runtime, again only when its path runs. A
   reference inside `'(...)` data (an entity list kept in a `def`) is a warning,
   since the code that reads it decides whether it is ever evaluated. `frotz
   map` reports the related *structural* dangling references (exits, `:via`,
   `:location`); this lint covers the ones in code.

Exits non-zero on any error, and on warnings under `--strict`. The lint lives in
`grue.lint` (`lint_world`) and is also asserted lint-clean for The Lurking
Horror in the pytest suite, so a re-introduced dropped chain fails CI.

### `frotz map` - Room Topology + Dangling-Reference Report

A **conversion-support** tool (distinct from the winnability analyses): it walks
the static room graph and reports unresolved references and the connectivity
itself. Invaluable when converting a large game incrementally, and for eyeballing
a deliberately non-Euclidean area (a maze) against the source.

```bash
frotz map games/zork1                # summary + dangling-reference report
frotz map games/zork1 --rooms        # also list every room with its exits
frotz map games/zork1 --dot maze.dot # emit a Graphviz graph (or stdout if no FILE)
frotz map games/zork1 --strict-refs  # CI gate: fail on typo-prone :via/:visible refs
frotz map games/zork1 --strict       # fail on ANY dangling ref (conversion-complete gate)
```

It classifies dangling references into:

- **Frontier** — exits `:to` an undefined room, and objects whose `:location` is
  an undefined entity. Mid-conversion these are almost always *pending* (a room a
  later slice will add), so they're informational; the grouped list doubles as a
  "what's left to wire" ledger. (`:location nil` is intentional abstract scenery
  and is never flagged.)
- **Typo-prone** — `:via` barriers and `:visible` objects that aren't defined.
  These name objects that should already exist, so `--strict-refs` fails on them.
  (This check found 6 real dangling `:visible` refs and 23 objects at an undefined
  `@global` sentinel in The Lurking Horror — see yak gnusto-otr.11.1.)

The `--rooms` listing marks dark rooms (`:lit false`) and shows each exit's
direction, target, `:via` barrier, and `[blocked]` message exits. The `--dot`
graph renders defined rooms as solid boxes (dark rooms shaded), frontier rooms as
dashed gray nodes, and labels every edge with its direction. The logic lives in
`grue.mapgraph` (`build_map`, `format_text`, `to_dot`).

## State Specification Syntax

Constraints use Grue syntax or shorthand (`frotz reach --to`, `frotz requires --to`):

| Format | Meaning |
|--------|---------|
| `@obj@room` | `(= (:location @obj) @room)` |
| `@obj@player` | Object held by player |
| `@obj:prop=value` | `(= (:prop @obj) value)`; also `!=`, `>=`, `<=` |
| `queue:event=true` | The event is queued (`false`: it is not) |
| `(= (:location @obj) @room)` | Full Grue syntax |
| `(not ...)` | Negation (flips `=` and `!=`) |
| `(and ...)` | All of several constraints |
| `(>= (:count @obj) n)` | Numeric comparison |

`reach` holds a state to a constraint by the rule `requires` uses: `nil`, `"nil"` and `false` are
one falsy value (as Grue treats `(:prop @obj)` tests), an entity or keyword is its name as text,
and an ordering holds only between numbers.

## Theoretical Background

### The State Explosion Problem

Naive state space: `locations^objects × 2^flags × ...` = astronomically large.

Key insight: Most state is irrelevant for winnability. The kernel does not exploit it (it is the
exact oracle); the planned abstraction layers reduce via:
1. **Cone of influence**: Only track state that affects the goal
2. **Quotients**: Collapse states related by reversible, independent moves
3. **Domain abstraction**: Use minimal value domains

Each layer is checked against the kernel with `frotz differential`.

### References

- Mawhorter & Smith (2021). [Softlock Detection for Super Metroid with CTL](https://dl.acm.org/doi/fullHtml/10.1145/3472538.3472542)
- Gilbert, Ron. [Puzzle Dependency Charts](https://grumpygamer.com/puzzle_dependency_charts/)
- Cousot & Cousot. [Abstract Interpretation](https://www.di.ens.fr/~cousot/AI/IntroAbsInt.html)

## Future Work

See the IF Design Tools epic (gnusto-otr) for planned tools:
- `requires` - Precondition analysis
- `blockers` - Progress blocker detection
- `deadends` - Unwinnable state detection
- `critical` - Required object detection
- `depgraph` - Dependency visualization
- `solutions` - Alternative path finding
- `complexity` - Puzzle metrics
