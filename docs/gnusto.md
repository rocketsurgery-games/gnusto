# Gnusto

Gnusto is an LLM-powered interactive fiction system. Named after the write-magic-spell
from Infocom's Enchanter, it uses the Grue language to define game worlds.

The core innovation is the use of a language model to parse and interpret user input;
and to adapt world state to user-visible descriptions. The idea's pretty simple:
there's a logical world model that maintains the state of all the world's rooms,
objects, actors, and their varied relationships to one another. It interprets actions,
enforces constraints, and provides structured responses and world state information
that the agent interprets on behalf of the player.


```
           written/spoken commands
           structured interactions
                 ┌────────┐
              ┌─►│ Input  ├──┐
  ┌────────┐  │  └────────┘  │  ┌────────┐   actions    ┌─────────┐
  │        ├──┘              └─►│        ├─────────────►│         │
  │  User  │                    │ Agent  │              │  World  │
  │        │◄─┐              ┌──┤        │◄─────────────┤         │
  └────────┘  │  ┌────────┐  │  └────────┘  world state └─────────┘
              └──┤ Output │◄─┘               updates
                 └────────┘
              text descriptions
              structured data
              images & sounds
```

# The world model

Is implemented in a Lisp-family language called Grue, that we designed for the express purpose of porting old Infocom Z-Machine games written in ZIL. It uses largely the same set of built-in concepts as ZIL did -- rooms, objects, actors, behaviors, events, etc. But with a modern reformulation that removes a lot of the 1970s-era language design & optimizations, as well as anything related to text parsing and generation.

Grue exists to provide a precise, statically-analyzable backbone for the game's moving parts, possible states, and the framework of the story. But unlike old-school interactive fiction, the program isn't responsible for parsing user input or producing text. Instead, it accepts structured Grue actions as inputs -- e.g., `(do @hacker :give @pc)` -- that specify the exact action the player wishes to take. The game's world model then validates these actions, applies them to the world state, and returns objects detailing relevant updates to the world state -- e.g., `(blocked "He isn't interested.")`.

The world model also provides structured information about the world to the agent. E.g., a room might be described as follows:
```grue
(room @terminal-room
  :description "Terminal Room"
  :ldesc "This is a large room crammed with computer terminals, small computers, and printers. An exit leads south.
    Banners, posters, and signs festoon the walls. Most of the tables are covered with waste paper, old pizza boxes,
    and empty Coke cans. There are usually a lot of people here, but tonight it's almost deserted."
  :properties (
    :lit true
  )
  :exits (
    (south :to @cs-2nd :via @hacker-exit-barrier)
    (out :to @cs-2nd :via @hacker-exit-barrier)
  )
  :objects (
    @player
    @hacker
    @pc
    @chair
  )
```

And an object as:
```grue
(object @pc
  :description "pc"
  :ldesc "A really whiz-bang pc"
  :properties (
    :on false
    :unplugged false
    :logged-in false
  )
  :behaviors (
    :examine
    :listen
    :take
    :put-on ?item
    :read
    :turn-on
    :turn-off
    :plug-in
    :unplug
    :sit-at
    :type ?text
    :login ?username
    :password ?password
  )
)
```

The goal is for the agent to have all the information it needs to communicate to the player what's happening in the world. And to have sufficient information to generate text, images, and audio, and to interpret the player's requests (whatever form they take), adapting it to the internal structures of the world model.

# The LLM Agent

The agent's job is to make sense of the world model for the player, describe it using the tools at its disposal (e.g., text, images, sounds, etc), and help the player take actions. In its simplest manifestation, this could be nothing more than a replacement for the text parser and generator in the original Infocom games. But it can be much more than this.

In the original Infocom games, wrestling with the text parser and identifying possible actions could be extraordinarily frustrating. This was an unavoidable consequence of using hand-written text parsers on the simple micros of the era. But a modern language model is capable of parsing arbitrary input and matching the user's intentions to the world state, and available actions. This should dramatically reduce the frustration of wrestling with the parser, figuring out exactly which terminology the implementor expected, and so forth.

## Model Configuration

By default, Gnusto uses Claude Sonnet 4.5 via the Anthropic API. You can switch models using environment variables:

| Variable | Default | Description |
|----------|---------|-------------|
| `GRUE_LLM_MODEL` | `anthropic/claude-sonnet-5-5` | Model ID (litellm format) |
| `GRUE_LLM_API_BASE` | *(none)* | API base URL for local servers |
| `GRUE_LLM_TEMPERATURE` | `0.7`; none for `anthropic/` models, whose current models reject one | Sampling temperature |
| `GRUE_LLM_MAX_TOKENS` | `2048` | Max response tokens |
| `GRUE_HINT_MODEL` | `anthropic/claude-haiku-5-5` | Model for hint generation |

### Local models via MLX

On Apple Silicon, you can run a local model using `mlx-lm`:

```bash
pip install gnusto[mlx]

# Start the MLX server (downloads model on first run)
mlx_lm.server --model mlx-community/Qwen3-4B-4bit --port 8800

# Use a model alias
gnusto games/lurkinghorror/ --model local    # Qwen3-4B
gnusto games/lurkinghorror/ --model local8b  # Qwen3-8B
```

The `--model` flag accepts aliases (`sonnet`, `opus`, `haiku`, `local`, `local8b`) or any
litellm model ID. Local models auto-configure `api_base` to `localhost:8800`. You can also
use env vars directly:

```bash
GRUE_LLM_MODEL=openai/mlx-community/Qwen3-4B-4bit \
GRUE_LLM_API_BASE=http://localhost:8800/v1 \
gnusto games/lurkinghorror/
```

Any OpenAI-compatible local server works (llama.cpp, vLLM, etc.) — just set the model ID with an `openai/` prefix and point `GRUE_LLM_API_BASE` at the server.

### Engine-authoritative text (default) vs. LLM narration

The game is the author of record. By **default**, the LLM only parses the player's input into
actions; the game's own output effects (`narrate`/`say`/`focus`/`reveal`/`emphasize`/`splash`/
`sfx` — see `docs/grue.md`) are shown verbatim as the narration. Because the model never
writes prose in this mode, it cannot skip or fabricate text — what you authored is what the
player reads. This is the right default for Infocom-style conversions with hand-crafted text.

Full-agent **LLM narration** is available as an opt-in with `--llm-narration`: the model both
chooses actions and authors the prose (relaying the engine's outcomes faithfully — never
inventing results, stopping on `blocked`/`error`). It's useful for experimentation, but for a
game whose text is already written, the engine-authoritative default is preferred.

```bash
gnusto games/lurkinghorror/                 # engine-authored text (default)
gnusto games/lurkinghorror/ --llm-narration # LLM writes the prose
```

(A future per-beat `:generate` hook will let a game request LLM-generated text for specific
moments while keeping everything else engine-authored.)

### The parse-only action loop

In the default (engine-authoritative) mode the agent runs a text-free sense-act loop: it emits
an action, the engine executes it and feeds the results + updated state back, and the model
chooses the next action toward the player's request. The loop is bounded so it can neither
plow ahead speculatively nor run away:

- **Short-circuit on block/error** — a speculative batch stops at the first `blocked`/`error`
  result, so the model re-plans from the real post-block state.
- **Repeated-block guard** — if the same action blocks twice, the loop stops rather than
  banging on it.
- **Idle wait = a single turn** — a bare `wait` the engine has nothing to say about advances
  exactly one turn and emits a minimal `Time passes.` beat (so the turn is never blank). Only
  waiting *for/until* a condition keeps repeating, because those turns produce real engine text
  (e.g. elevator in-transit narration); the loop ends as soon as a wait stops making progress.
- **`max_iterations`** — a hard cap on LLM calls per request as a final backstop.

## Narrative Generation

The agent's primary job is to **interpret Grue output faithfully** while **stitching it together coherently**. The game's Grue code provides the narrative soul -- room descriptions, action results, character dialogue -- and the agent provides the glue that makes it flow naturally.

This is deliberately conservative: the agent doesn't invent narrative from scratch. Instead it:
- Adapts player input to available actions (flexible parsing)
- Executes actions and receives structured results from Grue
- Weaves multiple results into coherent prose
- Reduces repetition when similar actions occur
- Preserves character dialogue and key descriptions verbatim

This approach lets game authors maintain control over tone and story, while the agent handles the tedious work of natural language parsing and smooth presentation.

## Hints

The downside of being able to generate an unbounded amount of expository text, is that the player has no way of knowing whether or not they're "on the beaten path". To balance this, we can leverage the language model's interpretation and reasoning capabilities to gently guide the player in the right direction. 

## Context Management

Long play sessions create a challenge: the agent needs enough context to be helpful ("where did we leave that stone?") without overwhelming the LLM's context window. We address this with **progressive summarization**.

### History Tiers

The agent maintains three tiers of history:

```
[Summaries...] [Pending Buffer] [Recent turns]
                    ↑
       Summarize when action count exceeds threshold
```

**Recent turns**: Full detail -- player command, actions taken, Grue results, and the agent's narrative response. This provides immediate context for ongoing interactions.

**Pending buffer**: Full turns waiting to be batched. When the total action count exceeds the threshold, we summarize the oldest turns into a narrative block.

**Summaries**: Narrative blocks summarizing earlier gameplay. These form "the story so far" and grow as the game progresses.

### Action-Based Counting

A single user command ("sit at the pc and work on my term paper") can execute many game actions (sit, login, type, read, etc.). We track **actions**, not user commands, to ensure proper context management.

When total actions exceed `recent_actions + pending_buffer_actions`:
1. Remove oldest TurnRecords until we've cleared ~`pending_buffer_actions` worth
2. Call LLM to summarize those turns into narrative
3. The summary preserves: room context, objects found, NPC interactions, key events
4. Add the summary block to the summaries list

TurnRecords are never split -- we always summarize complete user commands together, preserving the connection between what the player asked and what happened.

### What the Agent Sees

Each turn, the agent receives:
```
System prompt
+ Summaries (oldest → newest, "the story so far")
+ Recent full turns (as conversation history)
+ Current game state + player command
```

The summaries provide long-term context while recent turns provide immediate detail.

### Notes as Emergent Knowledge

This design naturally supports player queries like "where was that stone?" or "what did the hacker say about the key?" The knowledge is embedded in the narrative summaries. Because the agent only knows what emerged through play (not by introspecting Grue state), it can't accidentally spoil puzzles.

Future enhancements could extract structured data from summaries (rooms visited, objects found, NPC relationships) for more precise queries, but the narrative-first approach works well as a starting point.

## Notes & Maps (Future)

While there's a certain nostalgia for the hand-written maps and notes needed to solve these games in their heyday, it's also very labor intensive (and often frustrating) for players. The agent can help players by generating contextual notes and maps automatically. Rather than simply exposing a fixed set of pre-canned "notes", as is still common even in modern games, we can leverage the agent to create notes and maps that precisely reflect the player's experience. And because the agent can see "behind the curtain", it can do so in such a way that they gently guide the player in the right direction.

## Conversations

Conversations in Infocom games aren't modeled specially -- spoken text is interleaved with regular text and not treated specially. In Gnusto, we're taking the opportunity to structure the output in such a way that the renderer can identify spoken words, alongside text and metadata indicating the speaker, demeanor, and anything else needed to capture the essence of the interaction.

### Hacker conversation example:
Here's an example conversation implementation from the Lurking Horror game:

```grue
  (def stage1-desc "The hacker wanders over, trying to look nonchalant. \"Losing, huh?\" he asks wittily. He glances at your terminal, which displays a pattern of snow and unusual characters. He appears somewhat excited.")

  (def stage2-desc "The hacker, mumbling under his breath, begins a flurry of activity. First the screen returns to something nearly normal, then windows begin popping up like toadstools after a rain.")

  (def stage3-desc "The hacker types furiously. After a while he says, \"Chomping file system. Your directory has gone seriously west. I fixed it.\" He checks the screen. \"It was mixed up on the file server with some files from the Department of Alchemy.\" He grunts. \"People's names for their nodes are getting weird. This one is called 'Lovecraft.'\" He pauses. \"Your paper is gone, though. Sorry. Maybe they could help you down there.\"")

  (def stage4-desc "The hacker wanders back to his terminal and returns to his hacking.")

  :location @terminal-room
  :on-turn (condp = (:help-stage @hacker)
    0 (effects (set @hacker :help-stage 1) (success :context {:stage 1 :description stage1-desc}))
    1 (effects (set @hacker :help-stage 2) (success :context {:stage 2 :description stage2-desc}))
    2 (effects (set @hacker :help-stage 3) (success :context {:stage 3 :description stage3-desc}))
    (effects (dequeue @hacker-helps) (move @hacker @terminal-room)
             (success :context {:stage 4 :description stage4-desc}))))
```

In this format, there's no way to reliably distinguish arbitrarily quoted text from spoken words,
nor to reliably identify the speaker, even though it's often clear from context. Instead, we model
a mixture of conversation and exposition like this:

```grue
  (def stage1-desc (
    "The hacker wanders over, trying to look nonchalant."
    (speak @hacker "Losing, huh?" :demeanor "dry wit")
    "He glances at your terminal, which displays a pattern of snow and unusual characters. He appears somewhat excited."))

  (def stage2-desc (
    "The hacker, mumbling under his breath, begins a flurry of activity."
    "First the screen returns to something nearly normal, then windows begin popping up like toadstools after a rain."))

  (def stage3-desc (
    "The hacker types furiously."
    (speak @hacker "Chomping file system. Your directory has gone seriously west. I fixed it.")
    "He checks the screen."
    (speak @hacker "It was mixed up on the file server with some files from the Department of Alchemy.")
    "He grunts."
    (speak @hacker "People's names for their nodes are getting weird. This one is called 'Lovecraft.'")
    "He pauses."
    (speak @hacker "Your paper is gone, though. Sorry. Maybe they could help you down there.")))

  ...
```

## Saving and loading

`/save [slot]`, `/load [slot]` and `/saves` (and the REPL's `(save)`, `(load)`,
`(saves)`) write and read `~/.gnusto/saves/<game>/<slot>.save.grue`. A save is
one human-readable `(save ...)` form holding every entity's location and
properties, the event queue in firing order, and the agent's turn history and
summaries. Loading gives back exactly the state that was saved, for every value
Grue can hold (`docs/grue-semantics.md` section 9). The file is read with the
Grue reader, carries a `:version`, and a file of another version is rejected
rather than migrated. A value that cannot be saved (a function, say) is an
error and nothing is written. The knowledge graph is a separate
`<slot>.knowledge.json` beside it.

# The Rust port of the harness

The `gnusto` crate (`crates/gnusto`) is the LLM-independent layer, ported from this package and
checked against it (`scripts/harness_fixtures.py`, `crates/gnusto/tests/conformance.rs`):

| Rust | Python |
|---|---|
| `game_state`, `GameState::to_context_string` | `state.py` |
| `ContentBlock` (`#[serde(tag = "type")]`; its JSON is `block_to_dict`'s output) | `render.py` block types, `web.block_to_dict` |
| `blocks_from_results`, `Step`, `focus_entity_for`, `result_text`, `blocks_to_text` | `agent._blocks_from_results`, `_focus_entity_for`, `_eval_and_format`, `_blocks_to_text` |
| `build_room_block`, `build_scene_context` | `render.build_room_block`, `build_scene_context` |
| `KnowledgeGraph` (JSON companion file, its own format) | `knowledge.py` |

`ContentBlock` is the single block-vocabulary registry: a new block type is a new variant, and the
exhaustive matches in the crate stop compiling until each consumer handles it. The LLM's block
schema is to be derived from it (`gnusto-26e7`).

Differences from Python, where Python is unstable or broken: the inventory is in definition order
(Python builds it from a `set`, so its order changes from process to process), and an object with
no `:description` has the description `""` (Python's `None` prints as `None` in the context and
crashes `KnowledgeGraph.search`).

## The agent loop

`GameSession<E: Engine>::process_input` (`crates/gnusto/src/agent.rs`) is the parse-only loop of
`GameSession.process_input`, tested against Python by `scripts/agent_fixtures.py` and
`crates/gnusto/tests/sessions.rs`: Python plays multi-turn sessions of every game on the real runtime with
only `litellm.completion` stubbed, and the Rust loop, answered by a scripted `lm` backend, must be sent
each request byte for byte as Python sent it (system prompt, every message, sampling, response format), emit
the same blocks, and keep the same memory. `tests/agent_loop.rs` ports `test_parse_only_loop` and
`test_llm_schema` on a scripted engine.

| Rust | Python |
|---|---|
| `GameSession::process_input`, `Engine`, `RuntimeEngine` | `GameSession.process_input`, `_execute_action`, `_do_action`, `_move`, `_wait`, `_end_state` |
| `TurnRecord`, `summarize_action`, `GameSession::build_messages`, `maybe_summarize` | `TurnRecord`, `_summarize_action`, `_build_messages`, `_maybe_summarize` |
| `GameSession::hint` | `/hint` of `commands.py` |
| `llm`: `PARSING_ONLY_PROMPT` etc. (`src/prompts/*.txt`), `agent_response_schema`, `parse_response`, `Llm` | `llm.py`, the prompts of `agent.py` and `commands.py` |
| `ModelSetup::resolve` (an `lm::Config` with roles `interpret`, `summarize`, `hint`) | `MODEL_ALIASES`, `resolve_llm_config`, `LLMConfig`, `GRUE_HINT_MODEL` |

Not ported: the LLM-narration mode (`--llm-narration`: the long system prompt, model-written blocks, the
renderable-asset catalog). The request schema still offers `blocks`, as Python's does; the loop ignores them.
Differences from Python, deliberate: an empty message is sent as `(no output)` (Anthropic rejects empty
text blocks); `GRUE_LLM_TEMPERATURE` and `GRUE_LLM_MAX_TOKENS` also apply with `--model`; only `anthropic/`,
`gemini/` and `openai/` model ids are driven.

The response schema's key order is part of the prompt: a model fills a schema in the order it lists the
properties. With sorted keys (`args, direction, target, tool, verb`, what `serde_json` gives without its
`preserve_order` feature) Gemini left out the action's optional `target`, so no `take` ever reached the game
(`gnusto-7107`). `lm` and this crate enable `preserve_order`, `agent_loop.rs` and `sessions.rs` pin the order
(the latter against Python's `json.dumps` text of the schema), and `tests/recorded.rs` replays a real
Gemini session (`tests/recorded/gemini-2.5-flash/`, recorded with `LM_MODE=record`) that only matches if
the request is byte for byte the one that worked. `cargo run -p gnusto --example play -- games/testgame` plays
a game on stdin and stdout (the bare loop; the `gnusto` binary is the terminal front end, below).

## The terminal front end

`cargo run -p gnusto -- GAME [flags]` (the `gnusto` binary, `crates/gnusto/src/main.rs`) plays a game in
the terminal with the flags of `__main__.py`:

| Flag | |
|---|---|
| `GAME` | a game directory, or one `.grue` file |
| `-m, --model M` | an alias (`sonnet`, `opus`, `haiku`, `local`, `local8b`) or a model id (`anthropic/…`, `gemini/…`, `openai/…`) |
| `-d, --debug` | before each action, show it as the Grue form it comes to (`(do @key :take)`) and the engine's answer |
| `--plain` | no styles, no images |
| `-w, --web`, `-p, --port`, `--host` | the web server (`gnusto::web::serve`; see "The web server") |
| `--llm-narration` | not ported: an error saying so |

The front end is a styled print loop, not a full-screen app: each block prints as it arrives, a `> `
prompt reads a line (`rustyline` on a terminal; plain stdin, with the prompt written to stdout, when
piped), and `/` starts a slash command. Styles (`crossterm`) and images are for a terminal: a pipe,
`--plain` and `NO_COLOR` turn them off.

| Rust | Python |
|---|---|
| `tui::render`: `render_block` (the style table of `tui.py`, as `Printed` items), `layout` (Rich's word wrapping and rules), `write_lines` | `SimpleTUI.render_block`, `style_narrative` |
| `tui`: `Console`, `run` | `SimpleTUI.run`, `run_tui` |
| `terminal_images`: `TermEnv::detect_protocol`, `write_kitty`, `write_iterm2`, `display_image` | `terminal_images.py` (kitty, WezTerm, Ghostty by the kitty protocol; iTerm2 by `OSC 1337`) |
| `commands::handle_command`, `CommandResult`, `debug_context` | `commands.py`, `GameSession.format_debug_context` |
| `OpenGame::{open, session}` | `GameSession.from_game_file` |
| `debug`: `action_sexpr`, `compact_debug`; `GameSession::debug` | `_format_action_sexpr`, `_format_compact_debug`, `on_debug` |

Slash commands (`/help` lists them): `/hint` (the `hint` role, a cheaper model), `/look`, `/save [slot]`,
`/load [slot]`, `/saves`, `/debug [on|off]`, `/state`, `/history`, `/kg [map|@entity|word]`, `/eval <form>`,
`/clear`, `/reset`, `/quit`. `handle_command` returns blocks and an action (`Quit`, `Clear`, `Reset`) for
the front end, so the web UI can share it.

Checked against Python by `scripts/tui_fixtures.py`: `tests/tui_render.rs` (every block type at four
widths and Rich's rules at 21 widths, run for run: text, bold, dim, italic, color), `tests/terminal_images.rs`
(detection and the escape bytes), `tests/commands.rs` (a played session's commands and debug view) and
`tests/transcripts.rs` (`--plain` sessions of every game, byte for byte).

Differences from Python, deliberate: `Splash` is centered (Python's `justify="center"` is lost when Rich
joins the text, so it printed flush left); styles are `crossterm`'s (`ESC[38;5;Nm` for a palette color, not
`ESC[3Nm`) and off in a pipe (Python forced them); a kitty image that is already a PNG is sent as it is
(Python re-encoded it); `/eval` shows the value's readable form where Python showed `QueryValue(value=…)`
(a leaked repr), applies effect constructors as `grue-repl` does, and does not run the REPL's own commands
(`(do …)`, `(look)`); `/save` and `/load` also write and read the knowledge graph, as the web UI does
(Python's terminal `/load` kept the graph of the game it replaced); `--debug` does not print
Python's `_debug_log` lines for summaries and the iteration cap.

## The web server

`gnusto::web` (`crates/gnusto/src/web/`) is `web.py` on `axum` and `tower-http`: the Svelte UI
(`crates/gnusto/webui`, built with `npm ci && npm run build` into the gitignored `dist/`) is served unchanged,
so the protocol is Python's byte for byte (`json.dumps` layout, ASCII escapes, key order). HTTP: `/` is
`dist/index.html` (a JSON hint if the UI is not built), `/game/theme.css` is the game's `theme.css` (an empty
`200` if it has none), `/assets/*` is the game's `assets/`, and everything else is `dist/`. `WS /ws` takes
`command`, `get-state`, `get-kg`, `list-saves`, `save` and `load`, and sends `theme`, `scene_context`,
`blocks`, `turn_complete`, `clear`, `quit`, `state_update`, `state-context`, `kg-context`, `saves-list`,
`save-result` and `load-result`. A turn is: blocks as the agent produces them, `scene_context`, then a
`room_enter` block (the room changed) or a `state_update`, then `turn_complete`.

Each connection plays its own game: one `spawn_blocking` task owns the `GameSession` (a `Runtime` is not
`Send`), reads the client's messages from one channel and writes the replies to another. `web::serve(game_dir,
options)` runs it (`cargo run -p gnusto --example serve -- games/lurkinghorror --model gemini/gemini-2.5-flash`);
`web::router(WebApp)` is the same application without a socket, which is what the tests drive.

`scripts/web_fixtures.py` drives Python's FastAPI app (Starlette's `TestClient`, `litellm.completion`
stubbed, as in `agent_fixtures.py`) through HTTP requests and scripted sessions on every game (every client
message and slash command, a walkthrough, the agent specials, an ending) and records each response and each
text frame. `crates/gnusto/tests/web.rs` replays them against the axum app over a real socket with a scripted
model that must be sent the same requests, and the frames must be identical. Normalised: the saves directory,
save timestamps and order (a second's resolution), and the engine's error wording.

Not ported: `/eval` (answers with an error block), and `--debug` streaming (`on_debug` blocks; the Rust
agent does not report its actions yet). Python's `TestClient` never sees a close after `quit`; the Rust
server sends a normal close (1000) when the game thread ends.

## The transcript tool

`cargo run -p gnusto --example make_transcript -- GAME [-c COMMANDS] [-o OUT] [--save SLOT] [--load SLOT]`
(`gnusto::transcript`, `examples/make_transcript.rs`) is `scripts/make_transcript.py` with the same flags and
the same Markdown: the title, intro and opening room, then each command (`> ...`) with the game's own words,
and the destination room when it changes. `-c` is a file of natural-language commands (`#` lines and blank
lines ignored; the Zork I first-treasure walkthrough by default); `--save` checkpoints after the last command
and `--load` resumes from one (a continuation segment: no title, intro or opening room, and, as in Python, the
model starts it with no memory of the earlier segments); `-o` writes a file and prints where and how the game
ended (`[END: dead]`). `scripts/transcript_fixtures.py` runs Python's script (its real `main`) with the model
stubbed on scripted sessions of every game (built-in walkthrough, a command file with summaries, three
`--save`/`--load` segments, an ending), and `crates/gnusto/tests/transcript.rs` requires the same model
requests, the same transcripts and stdout, and byte-identical save files. A save's `:history` writes a turn's
room as an entity (`:room @cell`), as Python does (`gnusto::memory`).

# Open questions

## Result context
What do we _really_ want from effects like `(success :context {:description "..."})`? Consider pulling all the context (e.g., `:context {:timer-display ...`) into explicit ui-effects that give instructions on how context should be displayed to the user.

Related: Look at @help-key:click for an example of very repetitive success messages. The agent's narrative stitching should help reduce this repetition, but we may want to revisit how Grue expresses context for the agent to work with.

## Summarization tuning
The progressive summarization system has several parameters to tune:
- **Batch size**: How many turns per summary block? Smaller = finer granularity, more LLM calls.
- **Summary prompt**: What should the LLM preserve? Room context, object locations, NPC dialogue, puzzle state?
- **Re-summarization**: When summaries grow too long, we may need to summarize summaries. Design TBD.

## Structured knowledge extraction
The current design embeds knowledge in narrative summaries. For precise queries ("list all rooms I've visited"), we may want to extract structured data alongside the narrative. This could be a simple addition to the summarization prompt.

