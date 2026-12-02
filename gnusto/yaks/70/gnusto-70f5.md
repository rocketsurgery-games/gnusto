---
id: gnusto-70f5
title: 'Effects as constructor calls: (effects (move ...) (success)), no quoted effect lists'
status: shaving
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
