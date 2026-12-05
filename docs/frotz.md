# Frotz: State-Space Analysis for Grue Games

Frotz is a static analysis toolkit for verifying winnability and detecting soft-locks
in Grue interactive fiction games. Named after the light spell from Enchanter, Frotz
"illuminates" the dark passages of game state space.

## Quick Start

```bash
# Check if a state is reachable
frotz reach --to "@key@player" games/testgame

# Full state space analysis with victory path
frotz analyze games/testgame --walkthrough

# Generate DOT graph
frotz reach --to "(= (:location @player) @lair)" games/lurkinghorror --dot reach.dot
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
│                        CLI (cli.py)                         │
│  frotz reach --to "..." | frotz analyze --walkthrough       │
└───────────────────────────┬─────────────────────────────────┘
                            │
┌───────────────────────────▼─────────────────────────────────┐
│                  State Space Explorer (explorer.py)         │
│  BFS/DFS with fingerprint-based deduplication               │
└───────────────────────────┬─────────────────────────────────┘
                            │ uses
┌───────────────────────────▼─────────────────────────────────┐
│         Constraint Back-Propagation (backward.py)           │
│  Victory → Achievers → Preconditions → State Refs           │
└───────────────────────────┬─────────────────────────────────┘
                            │ uses
┌───────────────────────────▼─────────────────────────────────┐
│              Effect Analysis (effects.py)                   │
│  modifies, reads, constants for all behaviors               │
└─────────────────────────────────────────────────────────────┘
```

### Core Modules

| Module | Purpose |
|--------|---------|
| `effects.py` | Analyzes which behaviors read/write which state |
| `backward.py` | Builds constraint trees from victory conditions |
| `explorer.py` | BFS/DFS state exploration with fingerprinting |
| `state.py` | State representation and fingerprinting |
| `domains.py` | Value domain inference for abstraction |
| `cli.py` | Command-line interface |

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

The collected state refs form the **minimal fingerprint** for exploration.

`frotz requires` prints this tree for a goal. Python builds it in the iteration order of `set`s,
which depends on string hashing, so its output can differ between runs (which branch a cycle or
the depth limit cuts). The Rust port (`crates/frotz-analysis`) fixes the order: behaviors as the
effect analysis found them, doors as the rooms name them.

See [design/constraint-backprop.md](design/constraint-backprop.md) for details.

### 3. State Space Exploration

BFS exploration with:
- **Fingerprinting**: States with identical tracked values are equivalent
- **Victory detection**: Check victory conditions on each state
- **Path tracking**: Parent pointers for reconstructing solution paths

### 4. Value Domain Inference

Analyzes expressions to determine minimal value domains:
- If a location is only checked `= @player`, abstract to {held, not-held}
- If checked against finite set, use that set
- Otherwise, full concrete values

See [design/abstract-interpretation.md](design/abstract-interpretation.md) for the theoretical framework.

## CLI Commands

### `frotz reach` - Reachability Query

Check if a target state is reachable:

```bash
# Shorthand syntax
frotz reach --to "@key@player" games/testgame

# Full Grue syntax
frotz reach --to "(= (:location @axe) @player)" games/lurkinghorror

# With DOT output
frotz reach --to "@key@player" games/testgame --dot reach.dot
```

### `frotz analyze` - Full Analysis

Explore full state space:

```bash
# Basic analysis
frotz analyze games/testgame

# Just show victory path
frotz analyze games/testgame --walkthrough

# Fast mode (guided search, may miss solutions)
frotz analyze games/testgame --fast

# Generate state graph
frotz analyze games/testgame --dot states.dot
```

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

Constraints use Grue syntax or shorthand:

| Format | Meaning |
|--------|---------|
| `@obj@room` | `(= (:location @obj) @room)` |
| `@obj@player` | Object held by player |
| `@obj:prop=value` | `(= (:prop @obj) value)` |
| `(= (:location @obj) @room)` | Full Grue syntax |
| `(not ...)` | Negation |
| `(>= (:count @obj) n)` | Numeric comparison |

## Theoretical Background

### The State Explosion Problem

Naive state space: `locations^objects × 2^flags × ...` = astronomically large.

Key insight: Most state is irrelevant for winnability. We reduce via:
1. **Victory-relevant slice**: Only track state that affects victory
2. **Fingerprinting**: Group equivalent states
3. **Domain abstraction**: Use minimal value domains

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
