# gnusto-be5e: Rust harness cutover check, summary

Branch `wip/play-1` on `rust-port` 30edef5. Model `anthropic/claude-sonnet-5-5` (Anthropic key, not the LiteLLM proxy). Played 2026-12-06.

| Run | Commands | How far |
|---|---|---|
| Zork I, terminal (`zork1-rust.md`) | 122 | House, cellar, troll, dam, Dome/temple, Hades exorcism; 4 treasures banked |
| Lurking Horror, terminal (`lurkinghorror-rust.md`) | 129 | Walkthrough phase 7 of 15: past the hacker trade, forklift, cave, Great Dome, waxer corridor, Alchemy ritual escape; ring and vat in hand |
| Lurking Horror, web UI (Playwright, headless Chromium) | 10 turns | See below |

## Parser reliability (terminal runs)

237 of 251 commands did what a player would expect on the first try. The 14 that did not:

| # | Command (game) | What happened | Class |
|---|---|---|---|
| 1-2 | "what am I carrying?", "check my inventory" (Zork) | No actions, nothing printed (the same phrase sometimes comes back as `look`, which prints `Carrying:`) | harness: no feedback, gnusto-74cb |
| 3 | "what's my score?" (Zork) | No actions, nothing printed (Python says "You can't do that." once, same silence other times) | harness, gnusto-74cb |
| 4 | "follow the passage onward" (Zork, two exits) | Chose west, a dead end | model guess on an ambiguous phrase, not a bug |
| 5 | "read the strange paper" (LH, before the paper exists) | Read the YAK window twice; recovered with "read on" | model, reasonable given state |
| 6 | "give the hacker the hot food" (LH) | `(do @hacker :give @chinese-food)`, refused "No thanks, keep it for now". Reproduced twice. | game data, gnusto-0416 |
| 7-14 | Eight commands that were invalid for the state (no such exit, item not present, already moved): "keep heading north", "keep going west", "read the black book" (not held), "climb up the chimney" (already in kitchen), "pick up the smooth stone" (not there yet), "keep going down", "go east" x2 | Parsed as no actions and printed nothing. My mistakes, but the silence gives the player no clue. | harness, gnusto-74cb |

No misparse changed game state wrongly. Natural chaining worked well: "force the kitchen window open and climb inside", "grab the lamp and the sword", "open the trap door and climb down", "put the trunk of jewels and the platinum bar into the trophy case", "climb back up into the lab" (the agent noticed the trap door was closed, opened it, then climbed), "set the timer to 300 and start it". Multi-room moves such as "walk all the way back west through the storage rooms to the aero basement" executed 4 `go` actions in one turn.

## Failures and yaks

| Yak | P | Class | Summary |
|---|---|---|---|
| gnusto-0416 | 2 | game data | LH hacker `:give` accepts only `@carton`; `@chinese-food` (inside the carton) is refused. Natural "give him the food" dead-ends the trade (recoverable with "give him the carton"). Python/Gemini cannot confirm the same behavior because gemini-2.5-flash flails on this phrase; the data is identical in both engines. |
| gnusto-74cb | 3 | harness | Silent turn when the agent yields no actions (parity with Python, which is silent in the same cases). |
| gnusto-9eb3 | 3 | game data | Zork: dead troll still shown as "You see: troll" in the Troll Room (Python shows it too: same data). |
| gnusto-ac25 | 3 | game data | LH: taking the fire axe prints nothing (`:take` has no narration). |
| gnusto-0de9 | 3 | game data / engine | LH: "go south" into Alchemy prints "The door is locked." then opens it and moves you. |
| gnusto-5deb | 4 | game data | LH: "manhole cover" listed twice in Ancient Storage before prying. |
| gnusto-58fb | 4 | game data | Text nits: `darker., the professor`, Zork candles light without a lit match, Reservoir South still a lake after draining. |

No engine bug found; no Anthropic or `lm` errors in about 550 model calls (the playthroughs plus the replays). No code was changed.

Python comparison: with `gemini/gemini-2.5-flash`, the Python harness is silent for "what am I carrying?" and "keep going west" and lists the dead troll, matching Rust. Python also loaded the Rust `.save.grue` checkpoints. Python+Anthropic 5.5 was not used (known broken).

## Web UI (Lurking Horror, `gnusto games/lurkinghorror --web --port 8751`)

Ten turns driven through Playwright (headless Chromium, 1400x900): "look around the room", "go south into the hallway", "head west to the kitchen", "grab the Funny Bones", "open the refrigerator and take the carton", `/saves`, `/state`, "go back east to the hallway", "head back north to the terminal room", "check what I'm carrying". All turns answered, about 3 s each.

- Room changes (3 of them, plus the return trip): the sidebar (exits and "HERE") updated every time, and took and removed items live (Funny Bones left HERE when taken; the satchel count went 0, 1, 3). **gnusto-99dd (stale sidebar after a room change) did not reproduce** on the Rust server in these runs.
- `/saves` opened the Save / Load panel (listing the shared `~/.gnusto/saves`); `/state` opened the Game State panel with the recent turns and actions; both close with the x button.
- "check what I'm carrying" in the web UI examined the carried items (carton, snack), unlike the terminal where it was silent: the web UI shows carried items in the Satchel.
- Each browser page load starts a fresh game (as in Python's `web.py`, which also creates a session per websocket).
- Screenshots: `web-lurkinghorror-rust.png` (final state, sidebar updated), `web-lurkinghorror-rust-satchel.png`, `web-lurkinghorror-rust-saves.png`.

## Cost

`lm` reports no token usage, so there is no measured figure. Roughly 550 Sonnet calls at a few thousand input tokens each; my unmeasured estimate is a few dollars to under ten.

## Friction

- No Delta browser tool in this agent; used Playwright from a scratch venv (`/tmp/play1/pw`).
- The terminal is not reactive when stdin is piped, so I played in 3 to 10 command batches with `/save` and `/load`; `make_transcript` has no debug output, so I used `gnusto --plain --debug` for the real session and `make_transcript` replays for clean transcripts.
- The coordinator is moving the web UI to `crates/gnusto/webui` (aaba3bd); nothing under `src/gnusto/webui` was committed (the built `dist/` is gitignored).
