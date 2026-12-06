---
id: gnusto-0bf7.6
title: Parse-only mode leaks narrative summarization + 'I'll continue narrating' priming
status: hairy
type: task
priority: 2
created: '2026-07-13T03:21:50Z'
parent: gnusto-0bf7
depends_on:
- gnusto-f8c3
tags:
- harness
needs: agent
---

#### 2026-07-13T03:22:03Z

Found during Zork playthrough validation ([gnusto-fa93.19](/gnusto/yaks/fa/gnusto-fa93.19.md)), debug mode. When the action buffer exceeds ~25 actions, GameSession._maybe_summarize() drops the oldest turns and compresses them into an LLM-generated NARRATIVE (SUMMARIZE_PROMPT: 'Summarize these game turns into a brief narrative paragraph'), stored in self.summaries. _build_messages injects that as a '[Story so far:]' user turn FOLLOWED BY a canned assistant line: '(Acknowledged - I'll continue narrating from here.)'.

Problem: the system prompt and the renderable-asset catalog are correctly gated by self.parsing_only, but the summarization + story-so-far block are NOT. So in parse-only / engine-authoritative mode (the mode explicitly chosen for Infocom conversions to STOP the model fabricating):
  1. We still spend an extra LLM call generating fabricated prose for agent memory (can drift from ground truth), and
  2. We prime the agent with 'I'll continue narrating from here' -- the opposite of parse-only intent. Plausible contributor to the 'skips text / makes shit up' drift over long sessions that kicked off this whole line of work.

It is NOT player-facing (summaries feed agent context only; the text is shown solely under --debug). So this is a context-model refinement, not a crash.

Options to discuss with user before implementing:
  A. In parse-only mode, build the 'story so far' deterministically/extractively from TurnRecord.to_summary() (faithful engine outputs) instead of an LLM narrative call -- cheaper and drift-free. There is already a non-LLM fallback ('; '.join(...)) to model on.
  B. Gate/replace the '(Acknowledged - I'll continue narrating from here.)' priming line in parse-only mode (e.g. 'Acknowledged - I'll continue selecting actions.').
  C. Keep LLM summary for rich-narration mode only.
Prefer A+B. Raised to user; do not implement until they weigh in on the memory model.

#### 2026-12-02T03:49:56Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Decide A+B (extractive story-so-far, no 'continue narrating' priming) with Joel when porting the agent loop [gnusto-f8c3](/gnusto/yaks/f8/gnusto-f8c3.md), so the Rust loop doesn't copy the leak.

#### 2026-12-06T04:27:55Z

*agent-1 · kind: ask · needs: human*

asked: needs human

Question (from agent-1, porting the parse-only loop, gnusto-f8c3): in the Rust loop, what should parse-only memory look like?

Today (Python, and what I am implementing until you answer): once the action buffer exceeds 25 actions, the oldest turns are compressed by an extra LLM call (`summarize` role, SUMMARIZE_PROMPT: "Summarize these game turns into a brief narrative paragraph") and re-injected as `[Story so far:]` followed by the canned assistant line "(Acknowledged - I'll continue narrating from here.)".

My lean: A+B.
- A: in parse-only mode build the story-so-far extractively from the dropped turn records (`[room] command → actions` plus each non-"Done." result, i.e. `TurnRecord.to_summary()`), with no LLM call. Cheaper, drift-free, and the `summarize` role stays only for a future narration mode.
- B: replace the priming line with "(Acknowledged - I'll continue selecting actions from here.)".

Consequence of A+B: the Rust parse-only loop makes exactly one LLM call per iteration and the story-so-far is the engine's own words, so the golden session fixtures need a one-line change. Alternative C (keep the LLM summary for narration mode only) is moot while narration mode is not ported.

Reply with A+B, or say which parts to keep.

#### 2026-12-06T04:53:48Z

*Joel Webber · kind: answer · needs: agent*

SGTM; let's give that a shot and see how it goes.