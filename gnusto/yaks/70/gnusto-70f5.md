---
id: gnusto-70f5
title: 'Effects as constructor calls: (effects (move ...) (success)), no quoted effect lists'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:26Z'
parent: gnusto-aef4
tags:
- rust
- lang
---

Per [docs/grue-semantics.md](code:docs/grue-semantics.md) §6, decided on [gnusto-3ec3](/gnusto/yaks/3e/gnusto-3ec3.md) (option B): **effects become constructor calls**.

`move`, `take`, `set`, `set-in`, `inc`, `dec`, `queue`, `dequeue`, `expose`, the output effects (`narrate`, `say`, `focus`, `reveal`, `emphasize`, `splash`, `sfx`) and the outcomes (`success`, `blocked`, `redirect`, `default`, `victory`) become pure functions that return typed effect and outcome values. `(effects E ...)` builds an effect list: it splices nested effect lists, drops `nil`, and checks there is exactly one outcome. Arguments are ordinary evaluated expressions.

## Work

- Runtime: add the effect and outcome value types and constructors, and `effects`. `EffectInterpreter` consumes typed values; delete `_resolve_arg`, `_list_to_slist` and the in-quote substitution.
- Rewrite every game: about 751 `'((...))` lists and 164 backquoted ones become `(effects ...)`. Remove the `,` unquotes, and keep `?var`s as they are, since they're plain variable references now. Write a throwaway codemod script (keep it out of the repo, or under `scripts/` until done), then hand-check the cases it can't do.
- Outcome argument forms: there are three spellings of `blocked` today (`(blocked :reason r ...)` ×325, `(blocked :message ...)` ×78, positional ×14). Pick one canonical signature with keyword options, record it as a `Decision:`, and rewrite to it.
- frotz (`effects.py`, `backward.py`), `reduce.py`, `lint.py` and `render.py` walk effect *calls* instead of quoted lists. `tests/frotz/test_effects_completeness.py` must still pass.
- Docs: `docs/grue.md` (all effect examples), the `translate-zil` and `grue-testing` skills, and AGENTS.md examples.

## Evidence

- `grue-test . -q` passes everywhere, and pytest passes.
- `frotz lint` is clean on every game.
- The trace diff ([gnusto-cb68](/gnusto/yaks/cb/gnusto-cb68.md)) before and after shows outcomes, output and state unchanged on every step; only the internal effect encoding differs.

#### 2026-12-02T07:35:19Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T07:35:20Z

*rust-port-planner*

Claim: worker `effects-1` on `main`. Evidence as in the description: suites green, frotz lint clean, and a trace diff against `~/.local/share/gnusto-traces/baseline-55d398b` showing no behaviour change. Also: a `git grep` showing no quoted effect lists left in `games/`, `docs/` or the skills. Judge: coordinator.

#### 2026-12-02T07:36:59Z

*effects-1*

Start: Wed Dec  2 07:36:59 UTC 2026 ; toplevel: /Users/joel/Library/Application Support/delta/worktrees/94vv95g0eybr/gnusto; base 55d398b

#### 2026-12-02T08:36:37Z

*effects-1*

Milestone 1 (survey done, base green: pytest 1165/6, grue-test 720).

Plan / Decisions (recorded early, will repeat in the summary):
- Decision: outcome signature is uniform: (success [msg] [:context {..}]), (blocked [msg] [:context {..}]), (victory [msg] [:context {..}]), (default [:context {..}]). Positional message = context key `message`. `:reason` is dropped (deprecated: the pure path already ignored it, nothing reads it for authored blocks; runtime-originated reasons not-here/no-exit stay). Extra keywords (:render, :compelled, :forced-target) move into :context.
- Decision: (redirect TARGET :verb ARG...) replaces (redirect :action (do TARGET :verb ARG...)); (redirect :to ROOM) stays for :through reroutes. All args evaluated normally. `:context` on redirect dropped (1 site, nothing reads it).
- Decision: queue/dequeue take an entity: (queue @dam-flood 2) (spec: events are entities). `queued?` left as is (accepts symbol or entity) - follow-up.
- Decision: set-prop is deleted (it was an alias of set; 8 sites in kitchen.grue).
- Scope note: pick-direction (elevator.grue) mutates inline. With move/set/inc as pure constructors an inline (set ...) would silently be a no-op, so it blocks me: I make it a pure (pick-direction) returning the direction and thread it into the effects. Remaining inline-mutation machinery (allow_mutations, EffectExecutor) is left to gnusto-2fe7 except that ExprEvaluator no longer dispatches move/set/inc to inline mutators.

#### 2026-12-02T09:08:10Z

*effects-1*

Milestone 2: runtime (effects.py, errors.py, EffectInterpreter on typed values), codemod over 39 game files + builtins.grue, pick-direction -> pure next-direction in elevator.grue. grue-test . : 720/720. Still to do: trace diff, pytest fixups, frotz/reduce/lint/render, docs, conformance cases.

#### 2026-12-02T09:28:56Z

*effects-1*

Milestone 3: pytest 1180 passed/6 skipped, grue-test 720, frotz lint clean (lh, zork1, testgame). frotz backward/effects walk calls (queue/quote branches removed, set-prop gone); lint + render read the new spellings. Trace diff vs baseline: outcomes/output/state digests identical on all 6587 steps; diffs only in effects_applied wording (set-prop->set; elevator direction set now an effect), context/reason (blocked :reason death dropped; hacker success message), one redirect form text. Remaining: conformance cases, docs/skills/AGENTS, eval.grue quasi cases check, REPL, final greps.

#### 2026-12-02T09:29:49Z

*effects-1*

Milestone 4: conformance table +effects/ cases (487 conformance pass), bad-effect error kind added to table driver. Test DSL/REPL/:setup untouched (EffectExecutor, gnusto-2fe7). Now docs/skills/AGENTS.

#### 2026-12-02T09:36:08Z

*effects-1*

Summary: effects are constructor calls. Evidence (all re-run at the end): `uv run pytest -q` 1226 passed, 6 skipped (base 1165; +61 effects/conformance/construction tests). `uv run grue-test . -q` 720/720. `frotz lint` clean on lurkinghorror, zork1, testgame. Quoted-effect-list grep (quote and backquote forms) over games/docs/.agents/src: empty. Trace diff vs baseline-55d398b: 6587 steps, 0 mismatches in outcome, output, error or state digest; 96 steps differ only in wording (below).

What changed: new src/grue/effects.py (Effect/Mutation/Output/Outcome classes with a field per argument, closed MutationKind enum, CONSTRUCTORS, build_effects/validate) and src/grue/errors.py (error classes moved out of expr.py; new BadEffectError = kind bad-effect). EffectInterpreter now consumes typed values; _resolve_arg, _list_to_slist, in-quote ?var substitution, BehaviorSuccess/Blocked/Redirect/Default and the inline move/set/inc dispatch in ExprEvaluator are deleted. frotz backward/effects, lint, render walk calls. Codemod (/tmp/e1/codemod.py, not committed) rewrote 39 .grue files; comments/formatting preserved, `,@(if c '((E)) '())` became `(when c (E))`.

Trace differences, all explained: (a) set-prop -> set in effects_applied wording (kitchen, 8 sites); (b) elevator: pick-direction became a pure next-direction and its :direction write is now an explicit (set ...) in the effect list, so effects_applied gains one 'set @cs-elevator-room direction = N' entry, state identical; (c) blocked :reason death / :reason text on success: the old context carried a 'reason' key (from `(success "text")` positional text and `(blocked :reason ...)`); now success text is context key `message`, and blocked `reason` is always the unknown sentinel; (d) context key order for a few blocked results (message first); (e) one redirect form prints as `(do @bowl-room :go "in")` instead of `(do (loc @player) :go in)`.

Decision: outcome signature is uniform: (success|blocked|victory [message] [:context {...}]) and (default [:context {...}]). Positional string becomes context :message. :reason codes dropped everywhere (the pure path already ignored them; nothing reads authored reasons; runtime-originated reasons not-here/no-exit/no-behavior stay). 309 `:reason r :message "m"` sites became `(blocked "m")`; reason-only sites got a message or no message; other keywords (:render, :compelled, :forced-target) moved into :context.
Decision: (redirect TARGET :verb ARG ...) replaces `(redirect :action (do ...))`; `(go dir)` actions became (redirect @movement :go "dir"); `(sleep)` -> (redirect @global-sleep :sleep); (redirect :to ROOM) stays for :through reroutes. `:context` on redirect dropped (1 site, unread). A followed redirect no longer prepends the redirecting result's context to the final result.
Decision: events are entities in effects: (queue @dam-flood 2), (dequeue @x); queued? accepts @x (and still a bare symbol, as a stopgap). The interpreter keys the queue by the bare name so saves/traces/tests are unchanged.
Decision: set-prop deleted (alias of set). `set`/`inc`/`dec` require a keyword property; set-in a '(...) path list; object/destination/speaker args must be entities, text a string, amounts integers; mismatches are type-error/arity at the constructor call.
Decision: victory is its own outcome class (success + context victory true), :render tags live under :context {:render :tag} and render.event_render_tags reads them there.
Decision: pick-direction (elevator.grue, belongs to gnusto-2fe7) had to change now: with pure constructors an inline (set ...) is a silent no-op. It is now pure (next-direction) with callers writing :direction via effects. Also removed 4 unused inline-mutating helpers (set-*-button!, clear-all-buttons-at!). allow_mutations / EffectExecutor / test :setup / REPL left for gnusto-2fe7.

#### 2026-12-02T09:36:09Z

*effects-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI5WP5IBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T09:36:09Z

*effects-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T09:37:58Z

*rust-port-planner*

Landed (coordinator): fast-forwarded `main` to commit:cdb3e2f. Re-verified: pytest 1226 passed / 6 skipped; grue-test 720; frotz lint clean on LH, Zork and testgame; 0 quoted effect lists left. Checked the harness: success text moved from `reason` to context `message`, which is in `TEXT_CONTEXT_KEYS`, so player-facing prose is unchanged. Merged into `rust-port` (e226548), `scripts/check` green. New baseline: `~/.local/share/gnusto-traces/baseline-cdb3e2f`.
