# Development Philosophy

This is a single-developer research project. There are no other users of this code.
Always prefer hard cutovers to backward-compatible migrations - just change things directly.


# CLI Tools

The project provides several CLI commands (installed via `pip install -e .`):

## gnusto - Play Games

Play a Grue game with an LLM-powered natural language agent:

```bash
gnusto games/lurkinghorror/            # Play a game
gnusto games/lurkinghorror/ --debug    # Show agent tool calls
```

## grue-test - Run Tests

Run Grue-native tests for game validation:

```bash
grue-test games/testgame/              # Test a game
grue-test games/lurkinghorror/ -v      # Verbose output
grue-test . -q                         # Quiet, summary only
```

## grue-repl - Interactive REPL

Interactive REPL for exploring Grue games directly (without LLM):

```bash
grue-repl games/testgame/
```

## frotz - Design Tools

Static analysis tools for game design validation. See `docs/frotz.md` for detailed documentation.

```bash
# Check if a state is reachable
frotz reach --to "@key@player" games/testgame
frotz reach --to "(= (:location @player) @lair)" games/lurkinghorror

# Generate DOT graph of reachability
frotz reach --to "@key@player" games/testgame --dot reach.dot

# Full state space analysis with victory path
frotz analyze games/testgame --walkthrough
frotz analyze games/testgame --fast --dot states.dot

# Room-topology map + dangling-reference report (conversion support)
frotz map games/zork1                 # summary + "what's left to wire" frontier
frotz map games/zork1 --rooms         # per-room exit listing (marks dark rooms)
frotz map games/zork1 --dot map.dot   # Graphviz room graph
frotz map games/zork1 --strict-refs   # fail on typo-prone :via/:visible refs
```

**State specification syntax:**

| Format | Meaning |
|--------|---------|
| `@obj@room` | `(= (:location @obj) @room)` |
| `@obj@player` | Object held by player |
| `@obj:prop=value` | `(= (:prop @obj) value)` |

## zilch - ZIL Converter

Convert ZIL source code to Grue format (ZIL-changer):

```bash
zilch path/to/zil-game/ -d output/   # Multi-file output
zilch path/to/zil-game/ --stdout     # Print to stdout
```

## filfre - Scene Generation

Generate illustrations using the NanoBanana (Google Gemini 2.5 Flash Image) cloud
backend. Named after the Enchanter spell that creates gratuitous fireworks. See
`docs/render.md` for the pipeline/visual-style design and `docs/filfre.md` for the CLI.

```bash
# Direct image generation (requires GEMINI_API_KEY)
filfre generate --prompt "A troll under a bridge" --output troll.png
filfre generate --prompt "A scene" -r lantern.png -r table.png -o scene.png
```


# Skills

Project-local skills live in `.agents/skills/<name>/SKILL.md`. Reach for them by name:

- **`translate-zil`** — converting ZIL/MDL source to Grue (vocabulary, event-queue contract, truthiness gotchas).
- **`grue-testing`** — how to test games: `grue-test` vs `pytest` vs `grue-repl`, multi-turn `(until ...)` tests, event-lifecycle assertions, and manual TUI/REPL probing.
- **`play-grue`** — playing a game as a natural-language agent and producing a human-readable transcript (natural-play philosophy, driving the harness, `scripts/make_transcript.py`, and a Zork I walkthrough).


# Converting ZIL to Grue

When converting ZIL source to Grue, make sure to remove the converted ZIL comments (once fully implemented) as you go. Make sure to add Grue tests as you go. When discovering bugs in *already converted* code, make their yaks P1, so we fix them before moving on to the rest of the conversion.

See the `translate-zil` skill for the full mapping (ZIL-flag → property reference, output vocabulary, and conversion pitfalls). Three hard-won gotchas worth repeating here:

- **Event queue is ZIL-`CLOCKER`-faithful.** `(queue X N)` with a finite `N` is a **one-shot** that auto-dequeues when it fires; to keep firing, the `:on-turn` body must re-queue itself (the chain idiom, e.g. `(queue X 1)`). `(queue X)` / `nil` / negative is **indefinite** (fires every turn until `(dequeue X)`). See `docs/grue.md`.
- **Truthiness is LISP/Clojure-faithful:** only `nil` and `false` are falsy; `0`, `""`, `[]`, `{}` are all **truthy** (like ZIL's `<>`-only-false). So `(and ?floor ...)` is safe when `?floor` is `0`. To test emptiness/zero use `(empty? x)` / `(= n 0)` / `(nil? x)`, not raw truthiness. See `docs/grue.md`. Also note `and`/`or` return the **deciding operand's value** (Clojure-faithful), not a coerced bool: `(or x default)` and `(and a b)` are value-select idioms. `(not ...)` stays a strict bool.

- **Declare every property you touch.** Grue is strict: reading or writing an undeclared property raises at runtime, but only on the path that executes — so a stray write in a cold branch passes the tests and crashes only in real play. A read can instead give a default, `(:p @obj default)`, which is returned when `:p` is undeclared (use it for probes over entities that may not declare the property, e.g. `(:invisible ?x false)`). Run **`frotz lint <game>`** to catch undeclared-property reads and writes (and dropped event chains) statically, and treat an `error` outcome as a bug to fix (never `blocked`). Engine errors are atomic (roll back) and fail tests loudly.

Generalized ZIL→Grue lessons now live in the **`translate-zil` skill** (the source of truth). The Lurking Horror is the canonical reference conversion; its `README.md` keeps only LH-specific notes.


# The Grue Language

Remember that we're building a language in the spirit of LISP/Scheme/Clojure, so use those idioms to add language
features that support Interactive Fiction development.

**Standard library:** Add Scheme/Clojure stdlib functions as needed (e.g., `str`, `nth`, `first`, `rest`). Default to
Clojure style, but fall back to Scheme/Racket when Clojure depends on syntax we don't have (like `[vectors]`).
No need to ask permission for obvious stdlib additions.

**Purity:** Keep functions pure. All side-effects must go through the formal effects system: effects and outcomes are
constructor calls collected by `(effects (move ...) (set ...) (success))`, never quoted lists.
This enables future state-space exploration for winnability analysis.

**Effect model is the single source of truth — keep frotz in sync.** The runtime's
effect vocabulary is the closed enum `MutationKind` in `src/grue/effects.py`
(`EffectInterpreter.MUTATIONS` in `src/grue/expr.py` is its set of names; plus the
engine default actions take/drop/put/go). Each is an ordinary constructor call
(`(move ...)`, `(set ...)`, `(queue @event 2)`, ...), and frotz walks those calls. The frotz
static analyzer (`src/frotz/effects.py`) must model *every* one of these — any
mutation the runtime can apply but the analyzer doesn't see is hidden state that
silently corrupts every design tool (reach, requires, depgraph, deadends). So
**whenever you add or change an effect constructor or a default action, update
`frotz.effects` in the same change**: add a handler in `_walk_expr` (or
`_collect_takeable_effects` for engine actions) and update the
`HANDLED_EFFECT_MUTATIONS` constant. The drift is caught by
`tests/frotz/test_effects_completeness.py`, which asserts analyzer vocabulary ==
runtime vocabulary exactly. See `docs/frotz.md`.

**LLM interface:** The game will be played via an LLM, so prefer explicit formal action interfaces like
`(do @hacker :ask @master-key)` over fiddly parser-dependent constructs. Don't rely on adjectives or other
parser-level distinctions.

IMPORTANT: As you convert to Grue, always look for opportunities to improve the language design for flexibility and expressiveness. If you see such an opportunity, or any language construct that isn't generalized, or doesn't behave as an experienced Scheme/Clojure developer might expect, stop and initiate a discussion with the user.

Always track language & runtime improvements and fixes as yaks (label them `lang` / `runtime`) so design decisions and their rationale are captured.

**Documentation:** When adding new language features, entity fields, or changing behavior, update the relevant docs:
- `docs/grue.md` - Language reference (syntax, semantics, entity fields)
- `docs/filfre.md` - Scene rendering and illustration
- `docs/frotz.md` - Static analysis tools
- `docs/gnusto.md` - Game runtime and LLM interface


# Rust port

The `rust-port` branch holds a Cargo workspace (`Cargo.toml`, `crates/*`) that ports the
Python implementation to Rust. The Python code in `src/` stays in place and keeps working
until cutover; the Rust crates are built one at a time and diffed against Python.

- **Branch:** work on `rust-port`, never `main`. The branch merges `main` regularly so the
  Python oracle and the games stay in step.
- **Gate:** `scripts/check` runs `cargo fmt --check`, `cargo clippy --workspace --all-targets
  -- -D warnings` and `cargo test --workspace`. It must pass before committing. Its
  last step is the Python-vs-Rust conformance diff, `scripts/trace_conformance.sh` (below). It first runs
  `scripts/sexpr_fixtures.py` (via `uv`), which regenerates the gitignored
  `crates/grue-syntax/tests/fixtures/` that the `grue-syntax` round-trip test compares against. It then runs `scripts/dump_world.py`, which writes the gitignored
  `crates/grue/tests/fixtures/<game>.json` (Python's loaded world) that the `grue` `world_dump` test
  compares against. `scripts/save_fixtures.py` then plays all 720 tests under Python and writes a
  save plus state dump for each (`crates/grue/tests/save-fixtures/`); the `grue` `save` test loads them and
  re-saves byte-identically, and `save_fixtures.py --verify-rust` (last step of the gate) loads
  the Rust-written saves in Python.
  `scripts/frotz_analysis_fixtures.py` writes the gitignored `crates/frotz-analysis/tests/fixtures/`
  (Python's effect analysis and `frotz requires` output, run in a fixed iteration order because
  Python's depends on string hashing; see `crates/frotz-analysis/src/backward.rs`) that the
  `frotz-analysis` tests compare against.
  `scripts/harness_fixtures.py` plays scripted scenarios of every game (each test's steps, the
  Lurking Horror walkthrough) through Python's `gnusto` and writes the gitignored
  `crates/gnusto/tests/fixtures/` (state, context string, blocks as `block_to_dict` JSON, LLM
  text, knowledge-graph answers per step) that the `gnusto` conformance test replays. Engine
  error wording is masked there (conformance compares error kinds).
  `scripts/agent_fixtures.py` then plays multi-turn sessions of every game through Python's
  `GameSession` on the real runtime with only `litellm.completion` stubbed, and writes the
  gitignored `crates/gnusto/tests/session-fixtures/` (every model request, the blocks emitted, the
  memory); the `gnusto` `sessions` test replays them through the Rust `GameSession` with a scripted
  backend that requires each request to equal Python's byte for byte (engine error wording masked;
  an empty message is sent as `(no output)`). `crates/gnusto/tests/recorded/` (committed) holds a real
  Gemini session recorded by `lm`; the `recorded` test replays it, which pins the exact request
  (prompts and schema key order) that got a correct reply.
  `scripts/web_fixtures.py` then drives Python's FastAPI app (`gnusto.web`, Starlette's `TestClient`,
  the model stubbed) through HTTP requests and scripted WebSocket sessions on every game and writes the
  gitignored `crates/gnusto/tests/web-fixtures/` (every response, every text frame); the `gnusto` `web`
  test replays them against the axum app and requires identical frames (saves directory, save timestamps and
  engine error wording masked).
  `scripts/transcript_fixtures.py` runs Python's `scripts/make_transcript.py` (real `main`, model stubbed)
  on scripted sessions of every game and writes the gitignored `crates/gnusto/tests/transcript-fixtures/`; the
  `gnusto` `transcript` test requires identical transcripts, stdout and save files from the Rust tool.
  `scripts/tui_fixtures.py` records Python's terminal front end (every block type rendered at four
  widths and Rich's rules, as styled runs; the image escape bytes; a played session's slash commands and
  debug view; `python -m gnusto GAME --plain` transcripts) into the gitignored
  `crates/gnusto/tests/tui-fixtures/`, which the `gnusto` tests `tui_render`, `terminal_images`,
  `commands` and `transcripts` compare against (`docs/gnusto.md`, "The terminal front end").
  `scripts/repl_fixtures.py` runs Python's `grue-repl` on scripted sessions (stdin from a file,
  a temporary `HOME` holding the saves) and writes the gitignored `crates/grue-repl/tests/fixtures/`;
  the `grue-repl` `session` test runs the Rust binary on the same stdin and requires identical
  stdout. Only the temporary `HOME` and save timestamps are scrubbed (see the script).
  `scripts/filfre_fixtures.py` runs Python's `filfre` (`brief`, `fill --dry-run`, runs that draw nothing,
  usage and load errors) on every game and the render-case worlds and writes the gitignored
  `crates/filfre/tests/fixtures/conformance.json`; the `filfre` `conformance` test requires identical
  stdout, stderr and exit status.
- **Crates** (`crates/`):
  - `grue-syntax`: reader, AST with spans, printer (replaces `sexpr.py`)
  - `grue`: world model, loader, values, evaluator, effects, runtime, save (the embeddable crate)
  - `grue-analysis`: partial evaluator, lint, mapgraph, render manifest
  - `grue-test`: test DSL runner, trace writer, `grue-test` bin (the `grue-test` CLI is the same as
    Python's; `crates/grue-test/tests/fixtures/` holds an edge-case world that the conformance
    gate runs too, and that `grue-test` discovery skips)
  - `grue-repl`: the REPL (`grue-repl GAME`; `rustyline` on a terminal, Python's plain `grue> `
    prompt text otherwise)
  - `frotz-explore`: the exact state-graph kernel, differential harness and corpus, and the gated room-graph
    reachability core (petgraph); `scripts/frotz_fixtures.py` writes Python's answer keys for its conformance test
  - `frotz-analysis`: frotz's effect analysis (`effects.py`, matched exhaustively against
    `grue::MutationKind`), the backward analyzer (`backward.py`) and the logic of
    `frotz requires`
  - `frotz`: the `frotz` clap binary (`map`, `lint`, `render`, `requires` byte-identical to Python;
    `reach` and `analyze` rebuilt on the `frotz-explore` kernel, not ported from `explorer.py`;
    `kernel` and `differential`). Its `conformance` test runs the binary against Python's CLI output
    recorded in the `grue-analysis` and `frotz-analysis` fixtures; its `reach` test checks `reach`
    atom by atom against the kernel's answer keys
  - `gnusto`: agent loop, state, blocks, knowledge, TUI, web. Written so far: the
    LLM-independent layer (`state`, the `ContentBlock` registry and result-to-blocks
    mapping, `knowledge`), the model side (`llm`: prompts, schema, response parsing; `models`:
    Python's aliases and env vars as an `lm::Config` with roles `interpret`, `summarize`, `hint`)
    and the parse-only agent loop (`agent`: `GameSession::process_input` over an `Engine`);
    `cargo run -p gnusto --example play -- games/testgame` plays it on stdin/stdout. The terminal front
    end is the `gnusto` binary (`gnusto GAME [--model M] [--debug] [--plain]`, Python's flags; `tui`: a
    `crossterm` print loop with `tui::render` as the style table of `tui.py`; `commands`: the slash
    commands; `terminal_images`: kitty and iTerm2 images; `debug`; `open`). The web server and
    LLM-narration mode come later
  - `filfre`: the `filfre` clap binary (`brief` and `fill --dry-run` byte-identical to Python;
    `generate` and `fill` draw through `lm::Gemini` image output, with the `image` crate for EXIF
    orientation, RGB, resize and JPEG q90). Its `conformance` test runs the binary against Python's
    output recorded by `scripts/filfre_fixtures.py` (gitignored `crates/filfre/tests/fixtures/`); its
    `replay` test runs generation on `lm` `Replay` exchanges committed in `crates/filfre/tests/replay/`
    (re-record with `cargo test -p filfre --test replay -- --ignored bless`)
  - `zilch`: ZIL reader and converter
- **Conformance gate:** `scripts/trace_conformance.sh` runs Python `uv run grue-test games/ --trace A`
  and Rust `grue-test games/ --trace B` from the repo root and `diff -r A B` (see
  `docs/conformance.md`); a difference is a bug in one implementation, never filtered in the script.
  It also runs the edge-case world (most of its tests fail on purpose; the two must agree on every
  printed line, the exit status and every trace byte).
- **Effects:** the effect vocabulary is one Rust enum in `grue` (`Mutation`, with its head
  names `MutationKind`), matched without a `_` arm by both the runtime and `frotz-analysis`'s
  effect analysis (`crates/frotz-analysis/src/effects.rs`), so a new effect head is a compile
  error in the analyzer. The engine default actions take/drop/put/go are `EngineAction` there.
  This replaces `HANDLED_EFFECT_MUTATIONS` and `test_effects_completeness.py` on the Rust side;
  until cutover keep the Python analyzer in step as the "single source of truth" rule above says.
- Lints live in `[workspace.lints]`; each crate opts in with `[lints] workspace = true`.

## Task tracking

This project uses Yaks to track its own work. Every piece of work must be bracketed: shave a yak before coding, shear it right after committing. Follow the **`yak`** skill for the full workflow.

