---
id: gnusto-7602
title: grue-repl in Rust
status: shorn
type: task
priority: 3
created: '2026-12-02T03:20:33Z'
parent: gnusto-6d07
depends_on:
- gnusto-190e
tags:
- rust
---

Port `src/grue/repl.py` with `rustyline`: evaluate expressions and actions against a loaded game, inspect state, history.

#### 2026-12-05T04:58:32Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-05T04:58:32Z

*rust-port-planner*

Claim: worker `repl-1` on `rust-port`, in a new `crates/grue-repl`. Evidence: a scripted REPL session (stdin transcript) with output identical to Python's `grue-repl` on every game, plus `scripts/check` green. Judge: coordinator.

#### 2026-12-05T05:04:38Z

*repl-1*

Start: Sat Dec  5 05:04:38 AM UTC 2026 ; toplevel /home/joel/src/rs/gnusto/.delta/worktrees/1mpmb0kxgs68/gnusto; branch rust-port @ 8e0cc9f

#### 2026-12-05T05:15:11Z

*repl-1*

Milestone: crates/grue-repl (lib + rustyline bin) and scripts/repl_fixtures.py written; session test passes: 11 sessions, 1562 lines identical to Python. scripts/check wired; full gate running.

Decision: Scrubbing is only the temporary $HOME (in `[Saved to ...]`) and ISO save timestamps (`(saves)`); both sides apply the same function (script `scrub`, Rust test `scrub`). Sessions run with TZ=UTC and a fresh HOME seeded with two save files of fixed mtimes (old-a, old-b), so `(saves)` order is deterministic; a session lists at most one save written during the session (Python orders same-second ties by directory order, Rust by slot name). One session (`endings`) runs unseeded to cover `[No saves]`.
Decision: `grue::Runtime::read_property` made `pub` (visibility only): the `(state)` command needs Python's strict `get_object_property`, whose undeclared-property error is part of its output (testgame/mini have no `score`).
Decision: `chrono` (clock feature only) for Python's local-time `isoformat(timespec="seconds")` of a save's mtime (`unsafe` is forbidden, so no libc localtime); `rustyline` with default-features off.
Decision: queue keys print without the `@` (Python keys its queue by bare event name; Rust's queue holds `@name`).
Decision: victory `:context` values are printed as `readable(Value::from_datum(expr))`: Python reads them as quoted data, so `'(a b)` prints `(quote (a b))` and `(+ 1 2)` prints as a list.
Decision: plain (non-TTY) mode writes the `grue> ` prompt to stdout, because Python's `input("grue> ")` does; EOF prints `\nGoodbye!`. The `(help)` text is a copy of Python's module docstring (`src/help.txt`, from `grue.repl.__doc__`).
Decision: `amfv`, `bureaucracy`, `enchanter` define no `:player`, so Python's REPL dies with a traceback after `Loading ...`; those sessions pin Python's stdout (just the Loading line) and exit status 1; the Rust binary prints the error on stderr. Games without victory context (all of them) cannot cover the victory-context print, so sessions also run the grue-test edge world (`crates/grue-test/tests/fixtures/edge/`: redirects, vehicles, darkness, events, say/focus/..., errors) and a new `crates/grue-repl/tests/worlds/endings/` world.
Friction (not fixed, not mine): three evaluator/reader message differences between Python and Rust, all in free text, kept out of the sessions: `(@key)` -> Python `Unbound function: @key` vs Rust `Cannot call non-function: @key`; a stray `)` -> Python `Unexpected token: TokenType.RPAREN` (a Python enum-repr artifact) vs Rust `Unexpected token: ')'`; an unterminated string reports Python col = end of input (`col 16`), Rust col = string start (`col 2`).

#### 2026-12-05T05:23:58Z

*repl-1*

Summary: crates/grue-repl (lib `Repl` + `grue-repl GAME` bin; rustyline on a TTY, plain lines with Python's `grue> ` prompt text otherwise; verified on a pty: editing, up-arrow history, Ctrl-D). Every command ported (quit help look inventory exits state reset go do wait/advance queues save load saves) plus the effect and expression fallback, event loop and victory/defeat messages. scripts/repl_fixtures.py + crates/grue-repl/tests/session.rs + scripts/check wiring; fixtures gitignored.
Evidence: `scripts/check` exit 0 on the committed tree (full gate incl. trace conformance). `cargo test -p grue-repl -- --nocapture` last lines: `repl conformance: 11 sessions, 1562 lines, identical` / `test result: ok. 1 passed`. Sessions (output lines, exit status): testgame-tour 251/0, mini-win 70/0, endings 145/0, edge-actions 314/0, edge-events 177/0, zork1-tour 327/0, lurkinghorror-tour 274/0, amfv/bureaucracy/enchanter-noplayer 1/1 each (Python dies: no :player), missing-game 1/1; 316 stdin lines.
grue-testing skill: not changed; grue-repl usage (piping scripts, (queues), (wait N), save slots under ~/.gnusto/saves) is identical in the Rust binary.

#### 2026-12-05T05:23:58Z

*repl-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAJ4CoJIBxBCg_8DSgeNASrgoPHtnOl5O*

moved: shaving -> shorn

#### 2026-12-05T05:23:58Z

*repl-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-06T04:04:20Z

*rust-port-planner*

Landed (coordinator): merged commit:6c3c01f into `rust-port` as eb4d344, after cli-1's and harness-1's merges. Resolved keep-both conflicts in `.gitignore` and `AGENTS.md`. Re-ran `scripts/check` on the Mac: exit 0, traces byte-identical. REPL conformance: 11 sessions, 1564 lines identical. Pushed to `origin/rust-port`.
