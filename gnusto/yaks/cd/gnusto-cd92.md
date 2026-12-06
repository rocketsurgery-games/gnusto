---
id: gnusto-cd92
title: Kernel keeps exploring past defeat (and victory) states
status: shorn
type: bug
priority: 2
created: '2026-12-05T05:35:47Z'
parent: gnusto-266.5
tags:
- rust
- tooling
---

Found by `cli-1` building `frotz analyze` ([gnusto-320f](/gnusto/yaks/32/gnusto-320f.md)): the kernel does not treat **defeat** states as terminal. On Zork, 48,544 of the 100,000 states searched are defeat states, so about half the cap is spent exploring a dead player's world.

That is both wasteful and potentially **unsound** for winnability: a "victory reachable" answer could pass through a defeat state, which a real player can never continue from. Victory states have the same question: does the game continue after a win?

Fix (Rust, `frotz-explore`): defeat and victory states are terminal, with no outgoing edges. Record it in `docs/design/state-graph-kernel.md` (the formal LTS). Re-check the corpus anchors and the differential harness, and measure Zork's state counts before and after. Python's kernel stays as it is (frozen), so the answer-key fixtures will legitimately diverge on games where it matters. Record which ones.

#### 2026-12-06T04:22:06Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T04:22:12Z

*rust-port-planner*

Claim: worker `kernel-2` on `rust-port` (`crates/frotz-explore`), arc 4755 → cd92. Judge: coordinator.

#### 2026-12-06T04:48:45Z

*kernel-2*

Started: Sun Dec  6 04:48:45 UTC 2026 · toplevel: /Users/joel/Library/Application Support/delta/worktrees/yn63q1841dmr/gnusto · branch wip/kernel-2 at 56cc53b (gnusto-4755 landed on the branch first) · kernel-2
Plan: Kernel::terminal() classifies the runtime's current state: Defeat if rt.check_defeat() or player :dead truthy, else Victory if rt.check_victory() or player :won truthy; explore_to records victory_ids / defeat_ids for every state found and does not expand terminal states (no outgoing edges, not queued on the frontier). Measure Zork before/after with a temporary unpruned switch (not committed).

#### 2026-12-06T15:04:24Z

*kernel-2*

Decision: Kernel::terminal() = Defeat if rt.check_defeat() is Some (any `(defeat ...)`) or the player's `:dead` is truthy; else Victory if rt.check_victory() or the player's `:won` is truthy. The flags are what `(death true)` / `(victory true)` contexts leave on the player (runtime record_flag), so a game that ends that way without a declared condition still ends; Zork's `(defeat death :when (:dead @player))` is the same set. Tested both ways (tests/kernel.rs: deathtrap via check_defeat, `flags` via the contexts only). A state that is both is a Defeat.
Decision: terminal-ness is a property of the GAME, not of the goal: with a custom goal (`frotz reach --to X`) the world's victory/defeat still end the game, and the goal is still tested in the terminal state itself (so a goal that is itself a victory/defeat state is reachable). Consequence, documented in docs/design/state-graph-kernel.md §1 and docs/frotz.md: an atom only makable after the game ended is NO (Mini: `loc(@gem)=@cell` YES->NO, because holding the gem is the victory). That is the intended soundness fix, but `reach --to` users will see it.
Decision: StateGraph gains `victory_ids` and `defeat_ids` (ascending), recorded for every state found, terminal or not; the BFS does not push a terminal state on the frontier (no outgoing edges at all, not even self-loops). Kernel::terminal is public. No toggle to explore past terminals (hard cutover); the 'before' numbers below came from a temporary, uncommitted constant.
Decision: frotz crate: `analyze` used a goal-callback hack to count defeats (check_defeat only); replaced with graph.defeat_ids.len() and removed the `count_defeats` parameter from goal::reach_with / run_on and `Reach.defeats`: one source of truth for what a defeat state is. Output unchanged otherwise ("Defeat states: N" when N > 0).
Decision: frotz tests changed only for Mini, all because holding the gem (the victory) is now terminal: analyze/reach/kernel/dot expectations 20 states -> 11, 65 transitions -> 24 (tests/cli.rs: reach_no_means_the_whole_space..., analyze_reports_winnable_games, analyze_writes_the_state_graph, kernel_shows_hit_limit_prominently). The kernel-agreement tests in crates/frotz/tests/reach.rs (reach vs kernel on corpus, Mini, testgame, Zork) pass unchanged: both sides run on the same kernel. Corpus anchors (all 8 Python games + eventorder) unchanged and green; the 9th corpus game `deathtrap` (Rust-only) pins the soundness bug: the only way to the crown leads through a pit that is a defeat, the unpruned search says YES, the kernel NO.
Decision: conformance.rs now has an explicit `DIVERGES` table (id, reason) with Rust-pinned keys under tests/pinned/ (`.key` always, `.full` when < 16 KB; regenerate with FROTZ_BLESS=1), and a second test that fails if a listed game does NOT differ from Python's key (list is exact both ways). Diverging games (4 of 12): corpus-mini and game-mini (20 -> 11 states, loc(@gem)=@cell YES -> NO), corpus-oneway_ok (12 -> 7 states; atoms identical), game-zork1 at cap 300 (different first 300 states: reachable atoms 393 -> 391). Still identical to Python: corpus sealed, combo, twoarg, counter, oneway, independent (victory unreachable or the victory state has no successors that matter), game-testgame at cap 2000 (it searches a different 2000 states, 208 -> 134 defeats, but the atoms known are the same) and game-lurkinghorror at cap 25 (no defeats/victory in reach).
Evidence (Zork, release, `time_explore`; BEFORE = same code with terminals still expanded, which reproduces cli-1's figure exactly): cap 100000: 48,544 defeat states (48.5%) -> 10,844 (10.8%), so non-defeat states found 51,456 -> 89,156 (+73%); cap 2000: 488 -> 172 defeats; cap 300: ? -> 22 defeats. testgame cap 2000: 208 -> 134 defeats. Mini 20 -> 11 states (3 victory states, was 6 + successors); oneway_ok 12 -> 7. frotz analyze games/zork1 (cap 100000): `Defeat states: 10844`, Transitions 461,097, still UNKNOWN (no victory found within the cap, as before); frotz analyze games/testgame --max-states 2000: Defeat states 134. Zork at 100k still hits the cap: terminal pruning removes a dead player's world but does not make Zork enumerable.

#### 2026-12-06T15:09:30Z

*kernel-2*

Correction: the Zork cap-300 'before' defeat count was not measured (the note's '?'); the 2000/100000 and testgame figures were. Summary: victory/defeat states are terminal in the Rust kernel (Kernel::terminal, StateGraph::victory_ids/defeat_ids), LTS updated in docs/design/state-graph-kernel.md, frotz docs and tests updated, Python-vs-Rust divergence is an explicit pinned table (4 of 12 games). scripts/check green (exit 0).

#### 2026-12-06T15:09:32Z

*kernel-2 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAKFwzpIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-06T15:09:32Z

*kernel-2 · kind: change · section: none*

No user-facing change.

#### 2026-12-06T15:23:25Z

*rust-port-planner*

Landed (coordinator): merged `wip/kernel-2` (commit:56cc53b, commit:1c297b6) into `rust-port` as 221e4d1. Clean merge. `scripts/check` exit 0, answer keys 12 games (4 pinned as Rust-only divergences) × 2 renderings. Pushed.
