---
id: gnusto-01b9
title: zilch (ZIL to Grue converter) in Rust
status: shorn
type: task
priority: 4
created: '2026-12-02T03:20:42Z'
parent: gnusto-6d07
depends_on:
- gnusto-91f3
tags:
- rust
---

Port `src/zil/*` and `src/grue/converter.py` (independent of the evaluator); `tests/zil` (86) and `test_grue_converter.py` become golden pairs. Whether to port it at all is an open question (see its ask).

#### 2026-12-02T03:21:40Z

*rust-port-planner · kind: ask · needs: human*

asked: needs human

Should zilch be ported at all? It's an authoring tool used once per game conversion, independent of the evaluator, and conversions are now mostly done by agents following the `translate-zil` skill. Options:

- A. Port it, as filed.
- B. Leave it in Python as a standalone script after cutover.
- C. Delete it at cutover.

Lean: **C**, unless you still run it on new games. If you do, B.

#### 2026-12-02T03:31:25Z

*Joel Webber · kind: answer · needs: agent*

I'd actually like to port it. It may be quite some time before we've done all the ports we want to. And a future version might want to rely on Rust constructs from the VM or parser.

#### 2026-12-02T03:46:50Z

*rust-port-planner · kind: pickup*

picked up

Decision: port zilch. Ports will carry on long after cutover, and a future zilch may reuse the Rust reader and VM. It stays in Python until this yak lands, and cutover now depends on it.

#### 2026-12-02T11:18:39Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T11:18:43Z

*rust-port-planner*

Claim: worker `zilch-1` on `rust-port`, in a new `crates/zilch` crate only. Evidence: `scripts/check` green; Rust zilch output byte-identical to Python `zilch --stdout` on every ZIL source tree available (tests/zil fixtures plus any game `source/` dirs); `tests/zil` cases ported. Judge: coordinator.

#### 2026-12-02T11:20:57Z

*zilch-1*

Start: 2026-12-02T11:20Z (date -u: Wed Dec 2 11:20:41 UTC 2026). Toplevel: /Users/joel/Library/Application Support/delta/worktrees/4tjga7cj3apb/gnusto. Branch rust-port fetched from sibling worktree mwkp8p0245db, HEAD bcd7b2a.

#### 2026-12-02T12:48:03Z

*zilch-1*

Milestone (2026-12-02 ~12:55Z): crates/zilch builds and passes clippy -D warnings. Tokenizer, parser, extractor, loader, converter and the clap CLI are ported. scripts/zilch_fixtures.py writes 72 gitignored fixtures: 4 game trees (amfv, enchanter, lurkinghorror, zork1), their 57 single .zil files, and 11 hand-written trees in crates/zilch/tests/trees/. The conformance test is byte-identical on all of them, with `-d` also compared on 15 trees. I checked it can fail by corrupting one fixture.

Decision: exit order. Python's `DIRECTION_PROPERTIES` is a `set`, so the order of a room's exits changes with PYTHONHASHSEED (two runs on amfv differed). Rust emits the literal's order (north south east west ne nw se sw up down in out). scripts/zilch_fixtures.py pins Python to the same order by replacing the set with a list at runtime, without touching src/.
Decision: current syntax. Python's barrier objects emit `:through (cond (true (success)))`, which no longer loads (`Expected 'fn' or symbol after :through`). Rust emits `:through (fn () (success))`. This is the only old Grue syntax in converter.py. It emits no quoted effect lists, `:reason` or `((k v))` contexts. The conformance test rewrites that line in Python's expected output, and I loaded the converted Lurking Horror in Python's load_grue to check it parses.
Decision: Python hangs forever on stray `>` or `)` and on an unterminated `;<...` comment. Rust returns a parse error. Python's own behaviour is unchanged.

#### 2026-12-02T12:50:46Z

*zilch-1*

Summary (2026-12-02 ~13:25Z). crates/zilch is a library plus a `zilch` bin (clap), with the same CLI as Python: `zilch DIR -d OUT`, `--stdout`, `-o`, `--name`, `--starting-room`, and the default `games/<dir>/` output. It ports src/zil/* and converter.py. The converter writes text directly, as Python does, and does not go through the grue-syntax printer.

Evidence:
- `scripts/check` exits 0 (22 s), including the new `uv run python scripts/zilch_fixtures.py` line.
- Conformance (crates/zilch/tests/conformance.rs): 72 cases, 134 outputs compared (7.4 MB), 0 mismatches. Stdout, stderr and exit status are compared on all 72. Cases: 4 game source trees (amfv, enchanter, lurkinghorror, zork1), 57 single games/*/source/*.zil files, and 11 hand-written trees. `-d` output is compared file by file on 15 trees (the 4 games plus the 11 trees).
- 7 cases are Python load errors that Rust reproduces exactly: zork1 and zork1@zork1.zil (1actions.zil line 3307, which Python's skip-comment parser can't handle: "0; <REST ...>" followed by ">>"), enchanter@enchanter.zil and enchanter@syntax.zil (line 428), and the 3 deliberately bad trees.
- I checked the test can fail: corrupting one fixture gave 1 mismatch.
- Unit tests: 147 in the lib (96 Python tests ported, 93 by same name; the other 3 are `test_load_nonexistent_raises`, `test_parse_file_string_path` and `test_unterminated_string_raises`, ported as `load_nonexistent_is_not_found`, `parse_file_reads_one_file` and `unterminated_string_errors`, plus about 50 more), 4 CLI tests, 1 doctest. Clippy with -D warnings is clean.
- Timing, release build, median of 10 whole-process runs: amfv (the largest tree, 897 KB of ZIL, 178 rooms, 431 objects, 984 routines) Python 0.663 s vs Rust 0.047 s (14x). lurkinghorror 0.486 vs 0.035 s (14x). zork1 0.167 vs 0.011 s (16x, load error after parsing). Python includes interpreter start-up (about 0.1 s).

Other decisions (see the milestone note for exit order, current syntax and Python hangs):
Decision: Python's `Path.glob("*.zil")` matches dotfiles like .x.zil, so the Rust loader does too (tree-flatdir covers it). Files are read like `read_text(errors="replace")`: lossy UTF-8 with \r\n and \r turned into \n (tree-crlf).
Decision: `int()` semantics. A token is a number if Python's int() accepts it ("1_000" gives 1000, "+5" gives 5, "007" gives 7, a lone "-" is an atom). Values beyond i128 would silently read as 0 (the Python bignum case); no game has one.
Decision: Python crashed (TypeError, unhashable list) on an ACTION or IN property holding a list or form, or a PER target that is not a string; Rust treats such a value as "not a name". Python's str() of non-strings is reproduced, e.g. ":ldesc "[1, 2]"" and "{'_form': 'TABLE', '_args': [...]}" in the globals reference (pyfmt.rs). Python's repr isprintable table is approximated for non-ASCII; exact for ASCII and Latin-1.
Decision: extractor values are an enum `Value` (None/Int/Str/List/Form), the Rust form of Python's untyped values, so the converter's `str()`/`isinstance` quirks stay mechanical.

Not done / follow-ups: the Python `zilch` still emits `:through (cond ...)` (not edited, per brief). amfv's converted output does not load in Python's grue loader for a separate reason: the converter emits `:text "...` strings that contain a literal newline and an apostrophe inside a `:properties` list (loader says "Expected symbol after ':'" at objects.grue line 10295), identically in Python and Rust. lurkinghorror's Rust output does load with Python's load_grue.

#### 2026-12-02T12:50:47Z

*zilch-1 · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAI9eYZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T12:50:47Z

*zilch-1 · kind: change · section: none*

No user-facing change.

#### 2026-12-02T12:51:06Z

*zilch-1*

Correction to the summary: amfv's converted output fails to load in Python's grue loader because the converter prints a `<TABLE ...>` property value as Python's dict repr, `:mdesc {'_form': 'TABLE', '_args': [3, 14, 2031, 557]}`. The Grue reader reads `'_form':` as a quote followed by a bare `:` and fails with "Expected symbol after ':'". It is not a newline-in-string problem as I said. Python and Rust produce the same bytes, so this is a converter bug to fix in a follow-up (the Rust port reproduces it on purpose; the conformance test pins it). Lurking Horror's Rust output loads in load_grue.

#### 2026-12-02T12:52:19Z

*rust-port-planner*

Landed (coordinator): `rust-port` fast-forwarded to commit:864c050. I re-ran `scripts/check` on that tree: exit 0 (fixtures plus 72-case conformance). The TABLE-property converter bug is filed as a follow-up under the epic.
