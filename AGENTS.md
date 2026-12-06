# Development Philosophy

This is a single-developer research project. There are no other users of this code.
Always prefer hard cutovers to backward-compatible migrations - just change things directly.


# CLI Tools

The project provides several CLI commands, one crate each under `crates/`. Install one with
`cargo install --path crates/<crate>` (`crates/gnusto`, `crates/grue-test`, `crates/grue-repl`,
`crates/frotz`, `crates/zilch`, `crates/filfre`), or run it in place with `cargo run -p <crate> -- ARGS`
(for example `cargo run -p grue-test -- games/testgame/`). The commands below assume the installed names:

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
- **`grue-testing`** — how to test games: `grue-test` vs `cargo test` vs `grue-repl`, multi-turn `(until ...)` tests, event-lifecycle assertions, and manual TUI/REPL probing.
- **`play-grue`** — playing a game as a natural-language agent and producing a human-readable transcript (natural-play philosophy, driving the harness, the `make_transcript` example, and a Zork I walkthrough).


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
effect vocabulary is the closed enum `MutationKind` in `crates/grue/src/effects.rs` (the heads of
`Mutation`; plus the engine default actions take/drop/put/go, `EngineAction` in `frotz-analysis`).
Each is an ordinary constructor call (`(move ...)`, `(set ...)`, `(queue @event 2)`, ...), and frotz
walks those calls. The frotz static analyzer (`crates/frotz-analysis/src/effects.rs`) must model
*every* one of these — any mutation the runtime can apply but the analyzer doesn't see is hidden
state that silently corrupts every design tool (reach, requires, depgraph, deadends). The sync is
enforced by the compiler: every `match` over `MutationKind`, `Mutation` and `EngineAction` in
`frotz-analysis` has no `_` arm, so **a new effect constructor or default action does not build
until the analyzer models it**; model it in the same change. The `effects` test in
`frotz-analysis` also checks that the source-level walker and `writes_of` agree for every kind.
See `docs/frotz.md`.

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


# Architecture

A Cargo workspace (`Cargo.toml`, `crates/*`). The toolchain is pinned by `rust-toolchain.toml`.

- **Gate:** `scripts/check` runs `cargo fmt --check`, `cargo clippy --workspace --all-targets
  -- -D warnings` and `cargo test --workspace`, then `grue-test games/` (every game's
  `*.test.grue` tests) and `frotz lint` on each game that has Grue source. It must pass before
  committing. It needs a Rust toolchain and nothing else.
- **Crates** (`crates/`):
  - `grue-syntax`: reader, AST with spans, printer
  - `grue`: world model, loader, values, evaluator, effects, runtime, save (the embeddable crate).
    `crates/grue/src/builtins.grue` holds the builtins written in Grue; the loader embeds it.
    `crates/grue/tests/conformance/` holds the language conformance table (`eval.grue`, with its
    README), run by `crates/grue/tests/conformance.rs`
  - `grue-analysis`: partial evaluator, lint, mapgraph, render manifest
  - `grue-test`: test DSL runner, trace writer (`--trace`, `docs/conformance.md`), `grue-test` bin;
    `crates/grue-test/tests/fixtures/` holds an edge-case world that `grue-test` discovery skips
  - `grue-repl`: the REPL (`grue-repl GAME`; `rustyline` on a terminal, plain `grue> ` prompt
    text otherwise)
  - `frotz-explore`: the exact state-graph kernel, differential harness and corpus, and the gated
    room-graph reachability core (petgraph)
  - `frotz-analysis`: frotz's effect analysis (matched exhaustively against `grue::MutationKind`),
    the backward analyzer and the logic of `frotz requires`
  - `frotz`: the `frotz` clap binary (`reach`, `requires`, `analyze`, `render`, `lint`, `map`,
    `kernel`, `differential`); `reach` and `analyze` run on the `frotz-explore` kernel
  - `gnusto`: agent loop, state, blocks, knowledge, TUI, web. Layers: the LLM-independent core
    (`state`, the `ContentBlock` registry and result-to-blocks mapping, `knowledge`), the model
    side (`llm`: prompts, schema, response parsing; `models`: aliases and env vars as an
    `lm::Config` with roles `interpret`, `summarize`, `hint`) and the parse-only agent loop
    (`agent`: `GameSession::process_input` over an `Engine`). The `gnusto` binary is the terminal
    front end (`gnusto GAME [--model M] [--debug] [--plain] [--web]`; `tui`: a `crossterm` print
    loop with `tui::render` as the style table; `commands`: the slash commands;
    `terminal_images`: kitty and iTerm2 images; `debug`; `open`) and the web server (`web`, with
    the Svelte UI in `crates/gnusto/webui`). Not supported: `--llm-narration`, web `/eval`, web
    `--debug`. `cargo run -p gnusto --example play -- games/testgame` plays the loop on
    stdin/stdout; `cargo run -p gnusto --example make_transcript` writes playthrough transcripts
    (`play-grue` skill). `crates/gnusto/tests/recorded/` (committed) holds a real Gemini session
    recorded by `lm`; the `recorded` test replays it, which pins the exact request (prompts and
    schema key order) that got a correct reply
  - `filfre`: the `filfre` clap binary (`brief`, `fill`, `generate`; images come from
    `lm::Gemini` image output, with the `image` crate for EXIF orientation, RGB, resize and JPEG
    q90). Its `replay` test runs generation on `lm` `Replay` exchanges committed in
    `crates/filfre/tests/replay/` (re-record with
    `cargo test -p filfre --test replay -- --ignored bless`)
  - `zilch`: ZIL reader and converter
- **Effects:** the effect vocabulary is one Rust enum in `grue` (`Mutation`, with its head names
  `MutationKind`), matched without a `_` arm by both the runtime and `frotz-analysis`'s effect
  analysis, so a new effect head is a compile error in the analyzer (see the effect-sync rule
  above). The engine default actions take/drop/put/go are `EngineAction` there.
- Lints live in `[workspace.lints]`; each crate opts in with `[lints] workspace = true`.

## Task tracking

This project uses Yaks to track its own work. Every piece of work must be bracketed: shave a yak before coding, shear it right after committing. Follow the **`yak`** skill for the full workflow.

