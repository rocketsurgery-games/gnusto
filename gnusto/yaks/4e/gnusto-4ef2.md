---
id: gnusto-4ef2
title: 'grue: world model and loader (forms)'
status: shorn
type: task
priority: 2
created: '2026-12-02T03:20:30Z'
parent: gnusto-f4f4
depends_on:
- gnusto-91f3
tags:
- rust
---

Port `forms.py` + `parser.py`: the top-level form registry becomes a `match`, `GrueWorld` becomes plain structs (`serde`-serializable), and `load_grue` concatenates files in the same order as `parser.py:121-135` and merges `builtins.grue`.

## Acceptance

Add a `--dump-world` JSON emitter on the Python side and diff the Rust dump against it for every game.

#### 2026-12-02T05:28:37Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T05:28:41Z

*rust-port-planner*

Claim: worker `world-1` on `rust-port`. Evidence: a Python `--dump-world` JSON emitter (in `scripts/`, not `src/`) and a Rust test whose dump is identical for every game, plus `scripts/check` green. Judge: coordinator.

#### 2026-12-02T05:30:47Z

*world-1*

Start: 2026-12-02T05:30Z (date -u). Toplevel: /Users/joel/Library/Application Support/delta/worktrees/vq1zbdtk5key/gnusto
Friction: branch `rust-port` did not exist locally or in `local` remote refs by name; `git checkout rust-port` failed. Found commit 3fd38c4 (gnusto-91f3, on top of 1a144bd cargo workspace) via `git ls-remote local` and created `rust-port` there. docs/grue-semantics.md exists only on main (read via git show main:...).

#### 2026-12-02T06:18:16Z

*world-1*

Milestone 1 (05:50Z): read forms.py/parser.py/sexpr.py param parsing; surveyed what the 4 games (lurkinghorror, zork1, mini, testgame) actually use. Findings that shape the loader:
- games rely on: unknown entity keywords being ignored (:fdesc x6, :text x2), `:behaviors <const-symbol>` resolving against earlier `def`s, `?x`/`x` defn params, defn docstring + multi-body (12), `(fn (?topic :entity) ..)` annotations (6), `:location nil`, `:blocked` exits (29), duplicate room/object definitions (later replaces, first position kept: inf-3, dome-ladder in LH).
- games never use: legacy `((k v))` property form, non-keyword junk in kwargs/properties/behaviors, fn bodies with >1 form, defn type annotations, nested defn at all (26 nested def, 0 nested defn).
Plan: crates/grue = world.rs (model), forms.rs (handlers as `match`), load.rs, dump.rs (canonical JSON), tests/world_dump.rs; scripts/dump_world.py.

#### 2026-12-02T06:46:35Z

*world-1*

Decision: builtins.grue is embedded with `include_str!("../../../src/grue/builtins.grue")`, not copied. One file to edit while both implementations exist; at cutover it moves into crates/grue. Only `defaults` and `functions` are merged from it, never overriding the game (as Python).
Decision: Rust loader is stricter than Python in four places where Python silently dropped input (no game hits any): non-keyword item inside `:properties (:k v junk)`; `(fn (..) a b)` with extra body forms (Python ignored all but the first); a positional item in `(world|victory|defeat|exit ...)` kwargs (Python's parse_kwargs stopped quietly); non-keyword items in `:behaviors` lists (Python skipped them as "comments"). All are errors with spans. Legacy `((key value))` property form is dropped (unused by games/tests/docs; the dump test can't cover it).
Decision: unknown entity keywords (`:fdesc` x6, `:text` x2 in lurkinghorror objects, which the runtime never reads) and repeated keywords are *warnings* (GrueWorld.warnings), not errors, since games have them. Duplicate room/object/event definitions (LH has two: @inf-3, @dome-ladder; the later wins, original position kept, as a Python dict) also warn. Not copying Python blindly, but not breaking games either; promoting these to errors is a follow-up for whoever fixes the games.
Decision: model keeps Properties values as unevaluated `Expr` (symbol vs string distinction preserved) rather than Python's lowered values; the dump lowers them via the sexpr_to_value rules so both sides compare. Nested `def`/`defn` are parsed at load into `ScopedForm` (Python keeps raw nested_forms and re-parses at runtime, silently skipping malformed ones: `len(form) != 4` etc). Python's runtime and loader disagree on a defn docstring/params there; the Rust loader uses the top-level rules for both. No game has a nested defn.
Decision: `def`/`defn` param names are kept as written (`?x`), with `ParamType` for `:entity/:string/:number/:symbol`; Python strips one `?`. Under grue-semantics §2 (`?x` and `x` differ) keeping the spelling is right; the dump strips one `?` only to compare with Python. Behavior params must start with `?` (as Python); defn params need not. Annotations on defn params are accepted (Python parsed and discarded them).
Decision: `:location nil` on an object -> None, an event `:location nil` stays the name "nil" (as Python; accidental inconsistency, flagged only). `defeat` with a name but repeated name replaces silently (no game does). Bare-symbol behavior `:look helper` becomes body `(helper)`, as Python.
Decision: load error carries file name, line, col via one global offset space: files are laid out with 1 separator byte (the "\n" Python joins with), `SourceMap::locate` maps back. Python's `\r\n` translation in read_text is reproduced in load_dir. `load_sources` does not skip anything; `load_dir` skips *.test.grue and subdirs, main files first then sorted (parser.py order).
Decision: dump schema: code as to_string text; data values as JSON ({"kw": name} for keywords, symbols as strings, lists as arrays); ordered tables as [[key, value]] arrays; Python side reuses the real `_parse_def/_parse_defn` to read nested forms. Fixtures at crates/grue/tests/fixtures/<game>.json (gitignored), game dirs = direct subdirs of games/ with *.grue (4: lurkinghorror, mini, testgame, zork1; amfv/enchanter/bureaucracy have none).
Note: `GrueWorld` has no serde derive: the brief said derive Serialize, but Expr (grue-syntax) has no serde and needs the Interner to print, so a derive would dump interner ids. `GrueWorld::to_json()` (hand-written, src/dump.rs) is the JSON dump instead; avoids adding serde to grue-syntax. Revisit if a real serialization consumer appears.
Milestone (06:05Z): scripts/check green (fmt, clippy -D warnings, tests); world_dump covers 4/4 game dirs identical JSON; negative-checked by corrupting a fixture. Timing, lurkinghorror load_dir (71 rooms, 178 objects, +builtins): Rust debug 55 ms, Rust release 5.3 ms (avg of 20); Python load_grue 177 ms (avg of 20, warm). ~33x in release.

#### 2026-12-02T06:46:48Z

*world-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI22Q5IBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T06:46:48Z

*world-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T06:47:45Z

*rust-port-planner*

Landed (coordinator): merged commit:e678e8c into `rust-port` (merge d83256e; the worker had branched from 3fd38c4). I re-ran `scripts/check` on the merged tree: green, with world dumps identical for 4/4 games, 12 loader tests and 82 syntax tests. Next: the Rust evaluator waits on the Python semantics cleanups ([gnusto-f217](/gnusto/yaks/f2/gnusto-f217.md) deps).
