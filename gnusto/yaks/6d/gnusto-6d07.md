---
id: gnusto-6d07
title: Port gnusto to Rust
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:24Z'
tags:
- rust
---

Port the grue language and runtime, frotz, the gnusto harness, filfre and zilch from Python to Rust, so gnusto shares one language with the other Rust projects and the grue runtime can be embedded as a crate.

Research and the full rationale: [Porting gnusto to Rust](/doks/topics/rust-port.md).

## Approach

- **Branch:** the Rust code lives on a `rust-port` branch as a cargo workspace beside `src/` until cutover. Python stays working on `main`.
- **Conformance, not FFI:** the 693 `grue-test` tests plus a golden per-step trace are the oracle. Every Rust crate is diffed against the Python output on all games. No PyO3 bridge.
- **Fix Python-isms first:** semantics that are really CPython leaking into Grue (`str` formatting, `bool`=`int`, symbol=string, the effect-arg heuristic) get defined and fixed in Python on `main` before the Rust port copies them.
- **Don't port dead code:** `frotz/deferred`, the old `explorer`, `domains`, legacy tool-call and `EffectExecutor` paths.
- **Hard cutover** at the end: delete Python, merge the branch.

## Phases

1. Python prep on `main` (oracle + semantic cleanups)
2. Workspace and `grue-syntax`
3. `grue` core (the embeddable crate) and the conformance runner
4. `grue-analysis` (reduce, lint, mapgraph, render)
5. `frotz`
6. `lm` extensions (Anthropic, Gemini images)
7. `gnusto` harness (agent, TUI, web)
8. `filfre`, `zilch`
9. Cutover

#### 2026-12-02T03:21:39Z

*rust-port-planner · kind: ask · needs: human*

asked: needs human

Two decisions before work starts. They shape how the other open yaks are scheduled.

1. **What happens to new work in Python during the port?** Options:
   - A. Freeze feature work on the language, runtime and frotz in Python: new lang/analysis yaks get built in Rust, after the matching port yak. Game content, the Svelte UI and the Python prep yaks continue on `main`.
   - B. Keep building everything in Python and port it as it lands. The port chases a moving target.
   - C. Freeze everything in Python, including harness and render features.

   Lean: **A**. The big open analysis work (cone-of-influence layer, `requires`/`deadends` tools, the macro system) gets much cheaper on the Rust kernel, and doing it twice is waste. Harness and render features are small, so they can still land in Python until the harness port starts. Once you pick, I'll add the matching `depends_on` edges to the affected yaks (they only have notes for now).

2. **What does the other Rust project need from the embedded runtime?** Is it native only, or also `wasm32`? Sync or async host? Does it load games from disk or from in-memory sources? Does it need snapshot/restore? This decides how the `grue` crate's public API is cut ([embedding yak](/gnusto/yaks/f2/gnusto-f27b.md)), and whether it should come before the conformance work.

#### 2026-12-02T03:41:10Z

*Joel Webber · kind: answer · needs: agent*

1. Definitely. In fact, I promise not to actually implement anything else while we're porting :)
2. Not really determined yet; we can worry about the interface later, but it will likely be very similar to gnusto -- just a different sort of game interface.

#### 2026-12-02T03:46:48Z

*rust-port-planner · kind: pickup*

picked up

Decision: all new feature work moves to Rust (option A, made stricter: nothing new lands in Python during the port). Only the port-prep yaks change Python on `main`.

- Each open non-port yak gets a `depends_on` edge to the port yak that builds the code it touches, plus a note saying where it will be built.
- The embedding API is deferred. It will look much like gnusto's own use of the runtime, with a different game interface. [gnusto-f27b](/gnusto/yaks/f2/gnusto-f27b.md) drops to p3 and no longer blocks anything.

#### 2026-12-02T04:11:09Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T04:34:01Z

*rust-port-planner*

Batch 1 (coordinator `rust-port-planner`; base commit:d6e32c2 on `main`). The `rust-port` branch is cut at the same commit.

- `oracle-1`: [gnusto-cb68](/gnusto/yaks/cb/gnusto-cb68.md), trace oracle (Python, `main`)
- `golden-1`: [gnusto-7718](/gnusto/yaks/77/gnusto-7718.md), golden eval table and walkthrough (Python, `main`)
- `syntax-1`: [gnusto-4cef](/gnusto/yaks/4c/gnusto-4cef.md), then [gnusto-91f3](/gnusto/yaks/91/gnusto-91f3.md), workspace and reader (Rust, `rust-port`)
- coordinator: [gnusto-3ec3](/gnusto/yaks/3e/gnusto-3ec3.md), semantics audit

Models: the profile default (worker). `lm` work ([gnusto-748d](/gnusto/yaks/74/gnusto-748d.md)) waits until somation is attached to a thread.

#### 2026-12-02T05:29:27Z

*rust-port-planner*

Batch 1 landed (coordinator `rust-port-planner`):

- `syntax-1`: [gnusto-4cef](/gnusto/yaks/4c/gnusto-4cef.md) commit:1a144bd and [gnusto-91f3](/gnusto/yaks/91/gnusto-91f3.md) commit:3fd38c4 on `rust-port`
- `oracle-1`: [gnusto-cb68](/gnusto/yaks/cb/gnusto-cb68.md), landed as commit:8a9d24a on `main`
- `golden-1`: [gnusto-7718](/gnusto/yaks/77/gnusto-7718.md), landed as commit:585a54a on `main`
- coordinator: [gnusto-dddd](/gnusto/yaks/dd/gnusto-dddd.md) commit:d6e32c2, and [gnusto-3ec3](/gnusto/yaks/3e/gnusto-3ec3.md) (spec, commit:02a1a16)

`rust-port` is merged with `main` at b3d7450. Trace baseline: `~/.local/share/gnusto-traces/baseline-585a54a`.

Batch 2:

- `values-1`: [gnusto-8e81](/gnusto/yaks/8e/gnusto-8e81.md) → [gnusto-5026](/gnusto/yaks/50/gnusto-5026.md) → [gnusto-024c](/gnusto/yaks/02/gnusto-024c.md) → [gnusto-3e7e](/gnusto/yaks/3e/gnusto-3e7e.md) on `main`
- `world-1`: [gnusto-4ef2](/gnusto/yaks/4e/gnusto-4ef2.md) on `rust-port`

Models: the worker profile default.

#### 2026-12-02T07:36:07Z

*rust-port-planner*

Batch 2 landed:

- `values-1`: fast-forwarded to commit:55d398b (four commits)
- `world-1`: merged on `rust-port` as d83256e

`rust-port` is merged with `main` at 31b4f64. The world dump then failed against the new value model, which is expected; it's filed as [gnusto-383b](/gnusto/yaks/38/gnusto-383b.md).

Batch 3:

- `effects-1`: [gnusto-70f5](/gnusto/yaks/70/gnusto-70f5.md) on `main`
- `world-2`: [gnusto-383b](/gnusto/yaks/38/gnusto-383b.md) on `rust-port`

Trace baseline: `~/.local/share/gnusto-traces/baseline-55d398b`.

#### 2026-12-02T09:38:59Z

*rust-port-planner*

Batch 3 landed:

- `effects-1` [gnusto-70f5](/gnusto/yaks/70/gnusto-70f5.md) commit:cdb3e2f (ff on `main`)
- `world-2` [gnusto-383b](/gnusto/yaks/38/gnusto-383b.md) commit:706662f (ff on `rust-port`)

`rust-port` is merged with `main` at e226548, gate green. Baseline: `~/.local/share/gnusto-traces/baseline-cdb3e2f`.

Batch 4 (the last Python prep):

- `engine-1`: [gnusto-2fe7](/gnusto/yaks/2f/gnusto-2fe7.md) then [gnusto-ab9e](/gnusto/yaks/ab/gnusto-ab9e.md)
- `save-1`: [gnusto-24cf](/gnusto/yaks/24/gnusto-24cf.md), confined to `save.py`

Both run on `main`, with no overlapping files. After this the Rust evaluator ([gnusto-f217](/gnusto/yaks/f2/gnusto-f217.md)) is unblocked.

#### 2026-12-02T11:19:34Z

*rust-port-planner*

Batch 4 landed. Port prep ([gnusto-aef4](/gnusto/yaks/ae/gnusto-aef4.md)) is complete.

- `save-1`: commit:88ab31d (fast-forward)
- `engine-1`: commit:9508efa and commit:9141631 (rebased over the save landing with `yaks land`)
- spec status: commit:7160c85

`rust-port` is merged with `main` at bcd7b2a, gate green. Baseline: `~/.local/share/gnusto-traces/baseline-9141631`.

Batch 5 (Rust core):

- `core-1`: [gnusto-f217](/gnusto/yaks/f2/gnusto-f217.md) → [gnusto-e662](/gnusto/yaks/e6/gnusto-e662.md) → [gnusto-0183](/gnusto/yaks/01/gnusto-0183.md), plus a Rust conformance-table driver
- `zilch-1`: [gnusto-01b9](/gnusto/yaks/01/gnusto-01b9.md) in `crates/zilch`

`lm` ([gnusto-748d](/gnusto/yaks/74/gnusto-748d.md)) still waits on somation being attached to a thread.

#### 2026-12-02T13:07:26Z

*rust-port-planner*

Batch 5 landed on `rust-port`:

- `zilch-1`: commit:864c050 (fast-forward)
- `core-1`: commit:445ec38, commit:616682b, commit:91b088c, merged as 49284fa

Conformance is 530/530 in Rust. Follow-ups:

- [gnusto-a65f](/gnusto/yaks/a6/gnusto-a65f.md): zilch TABLE property bug
- [gnusto-4b47](/gnusto/yaks/4b/gnusto-4b47.md): align Python with core-1's spec-gap leans, after Joel answers the ask on [gnusto-e662](/gnusto/yaks/e6/gnusto-e662.md)

Batch 6:

- `runtime-1`: [gnusto-190e](/gnusto/yaks/19/gnusto-190e.md) → [gnusto-6600](/gnusto/yaks/66/gnusto-6600.md) → [gnusto-ecb4](/gnusto/yaks/ec/gnusto-ecb4.md); the gate is a byte-identical trace diff over all 720 tests
- `analysis-1`: [gnusto-94d6](/gnusto/yaks/94/gnusto-94d6.md) → [gnusto-d020](/gnusto/yaks/d0/gnusto-d020.md) → [gnusto-5759](/gnusto/yaks/57/gnusto-5759.md) → [gnusto-a920](/gnusto/yaks/a9/gnusto-a920.md)

#### 2026-12-02T17:36:30Z

*rust-port-planner*

Batch 6 landed on `rust-port` (fast-forward to e45c131): runtime-1's runtime (f902c9b), saves (88ff135) and Rust grue-test with a byte-identical trace gate (e45c131); analysis-1's four analysis modules (fc3caac). The full gate passes on the branch. Open asks: the three Python-behaviour questions on gnusto-ecb4 (a bare `(test)` in a group; `:describe` applying effects; the `moves` counting rule).

#### 2026-12-05T03:59:44Z

*rust-port-planner*

Recovery and integration (coordinator), after the thread moved to Joel's Linux machine.

What I found:

- This machine's Delta clone is **shallow**: it borrows objects from `/home/joel/src/rs/gnusto`, and older commits such as 616682b and bcd7b2a are not present. Its `rust-port` branch had been created fresh at 6fe66d7.
- **My mistake from the previous session:** I had "fast-forwarded" `rust-port` to e45c131 (runtime-1) without noticing that e45c131 does not contain fc3caac (analysis-1); my ancestry check printed nothing and I missed it. So that move dropped the `grue-analysis` crate from the branch.
- The bad turn on 2026-12-05 also wrote duplicate decision and pickup notes under a mis-set actor. I reverted those with `yaks undo` (6 commits) and redid the pickups cleanly.

What I did:

- Fetched every worker tip from `refs/delta/*` in the local repo. Both e45c131 and fc3caac have complete trees, and their common base is 49284fa.
- Rebuilt `rust-port` = merge of e45c131 and fc3caac (clean), plus a cherry-pick of main's 7160c85 (91fbdde), plus an integration fix for the new `Interp` API (commit:b22a5c3), plus a no-content merge commit recording `main` as merged (b6fc63d).
- Added the two commits with missing parents (864c050, 91b088c) to this clone's shallow file, so `git merge-base main rust-port` works (it is 7160c85).

Evidence: `scripts/check` on the rebuilt tree exits 0.

- eval table: 530/530
- world dumps: 4 games
- reduce: 74 cases and 1032 bodies
- lint, map and render: identical to Python
- zilch: 134 outputs
- `[games] 36 trace files, 6587 steps, byte-identical`
- `[edge] 621 steps, byte-identical`
- `trace_conformance: ok`

**Machine note:** this machine has no `uv` and no `pip`. I ran the gate with `uv` installed into a throwaway venv in the turn's scratch directory (`python3 -m venv`, then `pip install uv`). `somation` is not checked out here, so the `lm` yaks stay blocked.

#### 2026-12-05T04:00:14Z

*rust-port-planner*

Decision (coordinator): frotz in Rust is two library crates plus a CLI crate. `frotz-explore` holds the kernel, differential and reachability. `frotz-analysis` holds the effects and backward analyzers. `frotz` will be the clap CLI ([gnusto-320f](/gnusto/yaks/32/gnusto-320f.md)). That lets two workers proceed without sharing a crate. AGENTS.md's crate list gets updated with the CLI yak.

#### 2026-12-05T04:01:23Z

*rust-port-planner*

Batch 7 (coordinator `rust-port-planner`; `rust-port` at b6fc63d, `main` at 7160c85), all on Joel's Linux machine:

- `align-1`: [gnusto-4b47](/gnusto/yaks/4b/gnusto-4b47.md). Python on `main` first, then the Rust follow-up on `rust-port`.
- `explore-1`: [gnusto-43a5](/gnusto/yaks/43/gnusto-43a5.md) → [gnusto-6602](/gnusto/yaks/66/gnusto-6602.md), in `crates/frotz-explore`
- `static-1`: [gnusto-eed5](/gnusto/yaks/ee/gnusto-eed5.md) → [gnusto-a7ee](/gnusto/yaks/a7/gnusto-a7ee.md), in `crates/frotz-analysis`

Models: the worker profile default. Each worker bootstraps `uv` in its scratch directory.

#### 2026-12-05T04:59:52Z

*rust-port-planner*

Batch 7 landed on `rust-port`:

- `align-1` [gnusto-4b47](/gnusto/yaks/4b/gnusto-4b47.md): `main` 21bf66a, `rust-port` d5ce29a (both fast-forwards)
- `explore-1` [gnusto-43a5](/gnusto/yaks/43/gnusto-43a5.md) and [gnusto-6602](/gnusto/yaks/66/gnusto-6602.md): merged as 8df57f0
- `static-1` [gnusto-eed5](/gnusto/yaks/ee/gnusto-eed5.md) and [gnusto-a7ee](/gnusto/yaks/a7/gnusto-a7ee.md): merged as 8e0cc9f, with keep-both conflicts resolved

The gate is green on 8e0cc9f. Follow-ups filed: [gnusto-17dd](/gnusto/yaks/17/gnusto-17dd.md), [gnusto-4755](/gnusto/yaks/47/gnusto-4755.md), [gnusto-21cf](/gnusto/yaks/21/gnusto-21cf.md). Open ask: blocked actions and `moves`, on [gnusto-4b47](/gnusto/yaks/4b/gnusto-4b47.md).

Batch 8 (base 8e0cc9f / 21bf66a):

- `cli-1`: [gnusto-320f](/gnusto/yaks/32/gnusto-320f.md), the `frotz` CLI
- `repl-1`: [gnusto-7602](/gnusto/yaks/76/gnusto-7602.md)
- `harness-1`: [gnusto-375f](/gnusto/yaks/37/gnusto-375f.md)
- `fixes-1`: [gnusto-17dd](/gnusto/yaks/17/gnusto-17dd.md) and [gnusto-21cf](/gnusto/yaks/21/gnusto-21cf.md)

#### 2026-12-06T02:30:27Z

*rust-port-planner*

**Machine hop, and what it cost.** The thread moved to Joel's Mac. Local git history does not follow a Delta thread between machines; only replicated worktree files and pushed refs do. What each machine has:

- **Mac:** the old Delta clone (`…/delta/worktrees/q73zmx8qy6r6/gnusto`) has full history up to `main` 7160c85 and `rust-port` e45c131, plus fc3caac.
- **Linux desktop only:** everything landed there. That is `main` 21bf66a → 3a672d3 and `rust-port` b6fc63d → fe4183a: align-1, explore-1, static-1, fixes-1, cli-1 and harness-1. repl-1's commit, still unreported, is also there.

Done from the Mac (Joel authorized aggressive pushing):

- pushed `origin/main` 6fe66d7 → 7160c85 (all the Python port prep)
- pushed `origin/rust-port` = e45c131

Every Mac-era ancestor of the Linux branches is now on GitHub, so the Linux clone can fetch `origin`, which fills its shallow history, and push `main` (3a672d3) and `rust-port` (fe4183a) as fast-forwards. That needs a turn on the Linux desktop.

**Policy from here:** after every landing, push `main` and `rust-port` to `origin`, and brief workers to branch from `origin`, not from a local ref.

#### 2026-12-06T04:04:22Z

*rust-port-planner*

Resolved the machine split: ssh'd to the Linux box (`j15r`) and pushed its Delta clone's branches to GitHub (`main` 7160c85→3a672d3, `rust-port` e45c131→fe4183a, both fast-forwards). Then merged repl-1's commit (6c3c01f, pushed via a temporary `wip/` branch, since deleted) on the Mac as eb4d344. Gate green. `origin/rust-port` = eb4d344 and `origin/main` = 3a672d3 now hold all the work. From here every landing is pushed, and workers start from `origin`.

#### 2026-12-06T04:22:14Z

*rust-port-planner*

Batch 9 (coordinator; base `origin/rust-port` eb4d344, `origin/main` 3a672d3). Workers branch from `origin` and push their own work branch (`wip/<name>`); the coordinator merges, gates, and pushes `rust-port` and `main`.

- `agent-1`: [gnusto-f8c3](/gnusto/yaks/f8/gnusto-f8c3.md), the agent loop on `lm`
- `filfre-1`: [gnusto-0c74](/gnusto/yaks/0c/gnusto-0c74.md)
- `fixes-2`: [gnusto-684c](/gnusto/yaks/68/gnusto-684c.md)
- `kernel-2`: [gnusto-4755](/gnusto/yaks/47/gnusto-4755.md) → [gnusto-cd92](/gnusto/yaks/cd/gnusto-cd92.md)

`lm` now lives in `rocketsurgery-games/lm` (7f37a0f).

#### 2026-12-06T15:24:59Z

*rust-port-planner*

Batch 9 landed on `origin/rust-port`. Every step was pushed, and each merge, gate and push ran in a single call.

- `fixes-2` [gnusto-684c](/gnusto/yaks/68/gnusto-684c.md): `main` 478ff91, `rust-port` e02410f (fast-forwards)
- `agent-1` [gnusto-f8c3](/gnusto/yaks/f8/gnusto-f8c3.md): fde3d99
- `filfre-1` [gnusto-0c74](/gnusto/yaks/0c/gnusto-0c74.md): 39d1811
- `kernel-2` [gnusto-4755](/gnusto/yaks/47/gnusto-4755.md) and [gnusto-cd92](/gnusto/yaks/cd/gnusto-cd92.md): 221e4d1

**A near-miss to learn from:** a landing push failed because the turn's scratch worktree had vanished, and I had already deleted the worker's `wip/` branch. The merge commit survived in a local branch and was pushed in the next turn. Rule from now on: delete a `wip/` branch only after confirming that `origin/rust-port` contains it.

Batch 10:

- `agent-1` (woken): [gnusto-7107](/gnusto/yaks/71/gnusto-7107.md) Gemini target bug, P1
- `tui-1`: [gnusto-58ef](/gnusto/yaks/58/gnusto-58ef.md)
- `web-1`: [gnusto-54d5](/gnusto/yaks/54/gnusto-54d5.md) → [gnusto-ebf9](/gnusto/yaks/eb/gnusto-ebf9.md)

#### 2026-12-06T18:55:17Z

*rust-port-planner*

The port is complete: main at 88acf24 is Rust-only (Python deleted, gate Rust-only, docs and skills updated). Left open as the parent of the post-port follow-ups (coverage, game-data bugs, harness gaps, embedding API gnusto-f27b).
