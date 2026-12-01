---
id: gnusto-fa93.19
title: 'Zork I: full LLM-harness playthrough validation'
status: shorn
type: task
priority: 2
created: '2026-07-13T02:52:34Z'
updated: '2026-07-14T02:18:38Z'
tags:
- conversion
---

#### 2026-07-13T03:03:05Z

Playthrough validation surfaced two room-block rendering bugs, both fixed:
1. :nodesc scenery leaked into the 'You see:' listing. Root cause: get_game_state builds objects with for_description=False (so the LLM can still resolve 'examine the board'), but the display never re-filtered :nodesc. Fix: carry a nodesc flag through ObjectInfo -> EntityInfo and filter AFTER flattening in build_room_block, so a :nodesc container (kitchen table) is hidden while its real contents (sack, bottle) still show. state.visible_objects/to_context_string left unchanged (agent still needs nodesc objects for NL resolution).
2. Message-only blocked exits (ZIL string/SORRY exits, e.g. kitchen chimney 'Only Santa Claus climbs down chimneys.') were listed as navigable exits and produced a None destination name that crashed format_room_enter's join. Fix: skip exits with to is None in get_game_state. Verified at West-of-House and Kitchen; 810 pytest + 688 grue-test green.

#### 2026-07-13T03:22:27Z

Dam-region playthrough (LLM harness, --debug): drove start -> house -> gear up -> cellar -> troll (deterministic combat) -> EW passage -> round room -> NS passage -> deep canyon -> Dam -> maintenance room -> yellow button + wrench -> turn bolt -> reservoir drained. Two findings:
  1. Direction synonyms: (go northeast) hit no-exit vs stored 'ne' at NS Passage; stranded the agent. FIXED in [gnusto-0bf7.5](/gnusto/yaks/0b/gnusto-0bf7.5.md) (normalize_direction), re-ran to full dam drain -- clean.
  2. Confirmed the :nodesc fix under real play: the yellow button/bolt/bubble are :nodesc so absent from 'You see:', yet the agent still resolved 'push the yellow button' from context. Good.
Also observed (not a bug, filed [gnusto-0bf7.6](/gnusto/yaks/0b/gnusto-0bf7.6.md)): parse-only mode still runs LLM narrative summarization + injects an 'I'll continue narrating' priming line -- internal agent memory only, awaiting user input.
Playthrough validated through the dam puzzle; harness solid modulo the above.

#### 2026-07-13T03:33:24Z

Deposit-loop playthrough (LLM harness): start -> Gallery painting (troll avoided via Cellar->S->East-of-Chasm->E->Gallery) -> drop sword -> chimney carry-limit climb to Kitchen -> Living Room -> open trophy case -> deposit painting ('Done.'). All correct. Surfaced a P1: 'look' collapsed to 'wait' because the 'look' tool was missing from AGENT_RESPONSE_SCHEMA's enum -- FIXED in [gnusto-0bf7.7](/gnusto/yaks/0b/gnusto-0bf7.7.md). Note (by design): deterministic conversion dropped the 350-pt score, so depositing gives no score feedback (endgame gate is all-treasures-deposited?).

#### 2026-07-13T03:39:47Z

Precondition-chaining probe (kitchen): agent correctly opened containers, but 'eat the lunch'/'drink the water' both mapped to 'take' -- no eat/drink verb existed. FIXED as [gnusto-036d](/gnusto/yaks/03/gnusto-036d.md) (default eat/drink in builtins.grue). Re-verified via harness: eat/drink now dispatch. Session tally of playthrough findings: [gnusto-0bf7.5](/gnusto/yaks/0b/gnusto-0bf7.5.md) (direction synonyms, fixed), [gnusto-0bf7.7](/gnusto/yaks/0b/gnusto-0bf7.7.md) (look->wait enum, fixed), [gnusto-036d](/gnusto/yaks/03/gnusto-036d.md) (eat/drink defaults, fixed), [gnusto-0bf7.6](/gnusto/yaks/0b/gnusto-0bf7.6.md) (parse-only narrative summarization leak, filed/deferred pending user).

#### 2026-07-13T04:26:58Z

Egg region (climb tree, take egg, destructive self-open breaks canary, wind broken canary blocked): all clean, no bugs. Multi-action 'take the canary and wind it' decomposed correctly.

Grue-death run (attic, no lamp): grue mechanic works (dark tick -> pitch-black warning -> strike at grace exhaustion). Surfaced two issues: [gnusto-0bf7.8](/gnusto/yaks/0b/gnusto-0bf7.8.md) ('unknown' reason sentinel leaked into death output -- FIXED) and [gnusto-0bf7.9](/gnusto/yaks/0b/gnusto-0bf7.9.md) (P1: death/victory not terminal in the harness -- runtime sets :dead but the loop plays on as a corpse; filed, awaiting design call).

#### 2026-07-13T04:59:04Z

Maze + cyclops run (LLM harness): kill troll (2 blows -> W passage opens) -> navigate the dark maze through 8 identical 'twisty little passages' rooms via explicit directions (W,S,E,up,SW,E,S,SE) -> Cyclops Room -> examine cyclops -> 'say Odysseus to the cyclops' correctly mapped to (do @cyclops :odysseus) -> he flees and knocks down the east wall. NO BUGS. Confirms: full combat completion, robust navigation through indistinguishable dark rooms, direction synonyms in play (go southwest->sw, southeast->se), maze loot surfacing, and NL->named-verb mapping for the magic word.

#### 2026-07-13T05:02:10Z

Save/restore + thief run: (1) /save then /load round-trips through the harness (tree perch restored w/ 3 turns history; take egg + go down continued cleanly). (2) A PROGRAMMATIC save (grue.save.save_game from a repl-built state) loads in the gnusto harness -- cheap deep-region checkpointing for testing. (3) Thief encounter from a loaded checkpoint: go up (past subdued cyclops) -> 'give the egg to the thief' -> (do @thief :give @egg) [correct two-object target/arg], egg deft-opened (canary intact) + engrossed -> 2 sword blows (engrossed -3: 5->2->dead) -> stiletto/bag disgorge -> take chalice. NO BUGS. Validated: harness save/restore, externally-built saves, :give two-object verb, engross combat modifier, egg-fix, NPC death payoff.

#### 2026-07-13T15:25:21Z

Exorcism ritual (checkpointed at Entrance to Hades): ring the bell (paralyze) -> light the candles (needs matches) -> read the book (banish, gate opens) -> go in -> take crystal skull. Correct 3-step sequencing/preconditions, clean NL mapping. NO BUGS.

Gas-room torch death (checkpointed at Coal Mine holding lit candles): go north -> gas-room :on-enter detects the open flame -> BOOM death -> terminal (subsequent commands refused). Confirms terminal death via the player-MOVEMENT path (distinct from the grue event path). Minor cosmetic (fixed as [gnusto-0bf7.10](/gnusto/yaks/0b/gnusto-0bf7.10.md)): TUI was re-rendering the room you died in after the banner.

#### 2026-07-13T15:27:27Z

Boat/vehicle run (checkpointed at Dam Base with pump+sword): 'inflate the boat with the pump' -> (do @boat :inflate @pump) seaworthy; 'get in the boat' REFUSED while holding the sword (sharp/puncture guard); drop sword -> aboard; go down launches (via @river-launch, requires in-boat) and floats river-1->2->3 as a portable vehicle carrying the player. Clean two-object NL mapping, no bugs. Distinct-mechanic validation now covers: nav/synonyms/dark/maze, containers/eat/drink, combat/give/engross/magic-word, multi-step puzzles (dam, exorcism, chimney, boat), deposit, terminal death (grue event + gas movement), vehicle, save/restore (harness + programmatic), look/examine/end-state. Considered comprehensively validated.

#### 2026-07-13T16:07:18Z

Added the play-grue agent skill: guides an agent to play a Grue game in natural language (intents, not micro-commands), embrace stochastic misparses, recover, and produce a player-facing transcript. Contents: SKILL.md (natural-play philosophy + how the parse-only harness reads you + driving via make_transcript.py or interactive gnusto with /save-/load), zork1-walkthrough.md (spoiler-level natural-language guide to all the interesting paths/puzzles), zork1-first-treasure.txt (runnable natural walkthrough), zork1-sample-transcript.md (its generated output). Extended scripts/make_transcript.py with --commands FILE. Demonstrated: the natural, multi-action, human-style walkthrough (incl. a boarded-front-door dead end) parses reliably end-to-end into a clean transcript that banks the painting. Added play-grue to AGENTS.md skills list.

#### 2026-07-14T01:41:00Z

FULL END-TO-END PLAYTHROUGH ACHIEVED via the play-grue skill. Drove the whole game in natural language, region by region with save-checkpoints (added --load/--save to scripts/make_transcript.py), observing each segment before continuing. Result: all 19 treasures banked, '*** You have won ***' (284 turns). Saved .agents/skills/play-grue/zork1-full-transcript.md + zork1-full-walkthrough.txt (18 regions). The coal mine (where the prior flat-run died to a grue) cleared cleanly under checkpointing. Bug found + fixed en route: [gnusto-163b](/gnusto/yaks/16/gnusto-163b.md) (coffin trapped -> altar pray-teleport). Parser paper-cut filed: [gnusto-0bf7.12](/gnusto/yaks/0b/gnusto-0bf7.12.md) (redundant open-before-put). Approach correction from the earlier sub-agent drift: play from the walkthrough with checkpoints + observation, no parallel raw-action scripts / heavy pre-validation.

#### 2026-07-14T02:18:38Z

DONE. Full end-to-end natural-language playthrough to victory (all 19 treasures, 284 turns) via the play-grue skill; transcript + walkthrough committed. Conversion validated across every region and mechanic. Marking shorn.