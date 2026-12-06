---
id: gnusto-9168
title: 'lm crate: what gnusto and filfre need'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:38Z'
parent: gnusto-6d07
tags:
- rust
---

gnusto uses `litellm` for two calls (strict JSON-schema structured output, and plain chat) and filfre uses `google-genai` for one image call. The existing `lm` crate (`~/src/rs/somation/crates/lm`: blocking, OpenAI-compatible and Gemini backends, structured output, record/replay) covers most of it.

#### 2026-12-06T02:29:44Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T02:29:50Z

*rust-port-planner · kind: ask · needs: human*

asked: needs human

How should gnusto depend on `lm`? It lives in somation's workspace (`crates/lm`).

- A. **Git dependency on somation:** `lm = { git = "https://github.com/rocketsurgery-games/somation", branch = "main" }`. Cargo builds only `lm`. No new repo. Every `lm` change is a somation commit.
- B. **Extract `lm` into its own repo,** the way `toque` came out of yaks. Somation and gnusto both depend on it by git. It's a cleaner shared-crate story as more projects use it, at the cost of one more repo.
- C. A path dependency on a sibling checkout. Ruled out: it breaks on any machine without that checkout, and this thread moves between machines.

Lean: **B**. You said one reason for the port is sharing crates across projects, and `lm` already says "this crate knows nothing about Somation". Until you decide, the extensions land on a somation branch (`lm-for-gnusto`), and gnusto uses a git dependency on that branch.

#### 2026-12-06T03:48:16Z

*Joel Webber · kind: answer · needs: agent*

Agreed, let's extract it to its own crate, under rocketsurgery. Both projects can share it.

#### 2026-12-06T03:53:10Z

*rust-port-planner · kind: pickup*

picked up

Decision (Joel): extract `lm` into its own repo under rocketsurgery-games, shared by somation and gnusto by git dependency. Filed as a child yak; it needs a new GitHub repo created first.

#### 2026-12-06T04:21:48Z

*rust-port-planner*

Both children done (748d, 8234), and `lm` is extracted (d720). The somation fmt follow-up (037d) moved up under the epic, since it isn't gnusto-port work.

#### 2026-12-06T04:21:49Z

*rust-port-planner · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-06T04:21:49Z

*rust-port-planner · kind: change · section: none*

No user-facing change.
