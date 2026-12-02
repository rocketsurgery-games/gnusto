---
id: gnusto-dae1
title: Left sidebar — history, journal, player notes
status: hairy
type: task
priority: 3
created: '2026-02-24T12:00:00Z'
depends_on:
- gnusto-6ba8
- gnusto-54d5
---

The left sidebar surfaces the player's accumulated knowledge and history. Since the
narrative stream is now room-scoped, this is where past events live.

## Scope

1. **Room history** — Per-room summary of what happened. Auto-generated from content
   blocks (we have Narrate, Speak, Reveal, etc. — summarize key events per room visit).
   Clicking a room in history could show the full transcript.

2. **Player notes** — Free-text entries the player can create. Pin to a room or keep
   global. Useful for tracking clues, puzzles in progress, things to come back to.
   Could be triggered by a /note command or a UI button.

3. **Key discoveries** — Auto-tracked from Reveal/Focus blocks. "You found the master
   key." "The professor told you about the ritual." Timeline of important moments.

4. **Character log** — NPCs encountered, what they said, what they want. Built from
   Speak blocks and entity interactions.

5. **Visited rooms list** — All rooms the player has been to, ordered by recency or
   grouped by area. Serves as a lightweight alternative to the full map.

## Data source

All of this data is already flowing through content blocks. The work is accumulation,
summarization, and presentation — not new backend features.

#### 2026-12-02T03:50:01Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. The backend half is built in Rust after the web server port [gnusto-54d5](/gnusto/yaks/54/gnusto-54d5.md); the Svelte half is unchanged.
