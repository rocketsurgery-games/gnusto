# Conformance traces (`grue-test --trace`)

`grue-test --trace DIR` records a **golden, per-step trace** of every test it
runs. The Python runtime is the oracle: the Rust port runs the same
`*.test.grue` files and its trace is diffed byte-for-byte against Python's.
Test assertions alone are not enough for that — they match output by substring
(`output?`) and look at a few properties — so the trace also carries the full
output, the result fields, and a digest of the *entire* game state after every
step.

The Rust runner must emit **exactly this format**. This document is the spec;
`src/grue/test/trace.py` is the reference implementation.

```bash
grue-test games/ --trace out/                    # one .jsonl per test file
grue-test games/ --trace out/ --trace-full-state # also inline the state dump
diff -r out-python/ out-rust/                     # the conformance check
scripts/trace_conformance.sh                      # both runs and the diff (part of scripts/check)
```

Tracing only observes. It does not change what runs or how a test is judged
(`grue-test . -q` reports the same results with or without it).

## Files

One file per `*.test.grue`, at `DIR/<test file path relative to the cwd>` with
`.grue` replaced by `.jsonl`:

    games/lurkinghorror/kitchen.test.grue -> DIR/games/lurkinghorror/kitchen.test.jsonl

Paths never contain `..`, and nothing in a trace is an absolute path. Run both
implementations from the repository root with the same path arguments.

A file is **JSON Lines**: UTF-8, `\n` line endings, one object per line, a
trailing newline after the last line, tests in file order (a `test-group`'s
tests in order, named `GROUP / TEST`).

## Canonical JSON

Every line is serialized as: keys sorted (by Unicode code point), no
whitespace (`,` and `:` separators), all non-ASCII escaped as `\uXXXX` (with
surrogate pairs above U+FFFF), no `NaN`/`Infinity`. Integers are plain decimal.
Other string escapes follow Python's `json.dumps` (`\"`, `\\`, `\n`, `\r`,
`\t`, `\b`, `\f`; other control characters as `\u00XX`).

## Step record

Fields present on **every** line:

| field | meaning |
|-------|---------|
| `test_file` | test file path as above (POSIX separators) |
| `test` | test name (`GROUP / TEST` inside a `test-group`) |
| `step` | 0-based index of this line within the test |
| `kind` | what the step is (table below) |
| `at` | position in the test body: `"3"` = body form 3 (1-based); `"4.2"` = item 2 of the `(run ...)` / `(until ...)` at form 4; `"setup.2"` = 2nd setup effect; `null` for `start`/`end` |
| `iter` | 1-based iteration of the enclosing `(until ...)` for steps run inside its body, else `null` |
| `state_sha256` | digest of the state dump *after* this step (below); `null` only when the test never started (no body forms) |

Plus, depending on `kind`:

| `kind` | extra fields |
|--------|--------------|
| `start` | none. State is the fresh world, before setup. (Absent for a test rejected before it runs, e.g. no body forms; then that test has only an `end` line, with `state_sha256: null`.) |
| `setup` | `form`, `error` (`null`, or the error's kind). One per `:setup` effect, group setup first. Setup forms are constructor calls applied by the one effect engine. |
| `effect` | `form`, `error` (`null`, or the error's kind). A bare `move`/`set`/`inc`/`queue`/`dequeue`/`take` form in the test body. |
| `do`, `go` | `form`, `result`, `error` |
| `wait`, `advance` | `form`, `result`, `error`, `turns` |
| `assert` | `form`, `passed` (bool), `failures` (list of messages) |
| `until` | `form`, `iterations` (loop bodies run), `passed`, `failures`. Emitted *after* its body steps. |
| `end` | `passed`, `failures` (all failure messages of the test), `error` (the kind of a test-level exception, else `null`) |

`form` is the form evaluated, printed as Grue text (`to_string`), e.g.
`"(do @door :unlock @key)"`.

The steps of a `(run NAME)` are `do`/`go`/... lines at `at` `"N.i"`; the `run`
itself emits no line. `until` body steps come first (with `iter`), then one
`until` line.

If an action raises a runtime exception (e.g. an unknown action type), the
line has `result: null` and `error` set to the error's kind; otherwise `error`
is `null`. Engine errors that the runtime *returns* (`outcome: "error"`) are in
`result`. The kinds are the closed set of `docs/grue-semantics.md` section 8,
plus `usage` (a malformed test form or REPL command, which no Grue program can
raise) and `internal` (a host exception reaching the harness: always a runtime
bug).

### `result` (an `ActionResult`)

```json
{"outcome": "blocked", "reason": "locked", "error": null,
 "context": [["message", "It's locked."], ["object", {"ent": "@door"}]],
 "output": [{"type": "narrate", "entity": null, "text": "…"}],
 "effects_applied": ["move @key to @player"],
 "redirects": ["(do @door :open)"], "default_action": null,
 "event_name": null}
```

- `outcome`: `success` / `blocked` / `redirect` / `default` / `error`.
- `reason`: string or `null`.
- `error`: the **kind** of the error (`docs/grue-semantics.md` section 8, e.g.
  `"undeclared-property"`) when `outcome` is `error`, else `null`. Messages are
  runtime-owned free text and are not traced, so the Rust port needs only the
  same kinds, not the same wording.
- `context`: **ordered** list of `[key, value]` pairs (keys may repeat;
  values encoded as below).
- `output`: the ordered output effects `{type, entity, text}`; `entity` is a
  string or `null`. Text is verbatim, not trimmed.
- `effects_applied`: ordered effect descriptions, verbatim.
- `redirects`: the chain of redirect actions followed, as Grue text.
- `default_action`: Grue text or `null`.
- `event_name`: set when the result came from a fired event.

For `wait`/`advance`, `result` is what the DSL itself returns (the first
event error across all turns if any, else the last event result of the last
turn that fired anything, else a synthetic `success` with context
`[["waited", true]]`). `turns` is the **complete** record: one entry per turn
passed, each a list of the `result` objects of the events that fired that turn
in order (empty list if none fired).

## Value encoding

Grue values become JSON so that **types stay distinct** — a keyword is not a
string, a `0` is not `false`, an entity reference is not a string. JSON-native
kinds map directly; everything else is a single-key tagged object:

| Grue value | JSON |
|------------|------|
| `nil` | `null` |
| bool | `true` / `false` |
| integer | number |
| string | string |
| list | array |
| entity (`@key`) | `{"ent": "@key"}` |
| keyword `:open` | `{"kw": "open"}` |
| symbol (`'foo`) | `{"sym": "foo"}` |
| float | `{"float": "1.5"}` (decimal `repr`, so exactness survives) |
| tuple | `{"tuple": [...]}` |
| set | `{"set": [...]}` elements sorted by their canonical JSON text |
| map | `{"map": [[k, v], ...]}` pairs sorted by canonical JSON text of `k` |
| unevaluated form | `{"form": "(+ 1 2)"}` |
| function value | `{"fn": {"params": [...], "body": "<Grue text>"}}` |
| anything else | `{"opaque": "<type name>"}` |

Entities, symbols and strings are three distinct types (`docs/grue-semantics.md`
section 1), so a string that happens to start with `@` encodes as a plain string
and only a real entity value encodes as `{"ent": ...}`.

Only the *values* inside `context` and object `properties` are encoded this
way. Fields that are always strings (`output` text, `effects_applied`,
object names, locations, event names) are plain strings.

## State dump and digest

After every step the runtime state is dumped to this canonical object:

```json
{"player": "@player",
 "score": 0, "moves": 3,
 "objects": {"@key": {"location": "@player",
                      "properties": {"takeable": true, "weight": 2}}},
 "rooms": ["@cell", "@outside"],
 "queue": [["grue-lurks", null], ["elevator-moves", 2]]}
```

- `objects`: **every** object *and* room by name (keys sorted). `location` is
  the entity name or `null` (rooms). `properties` holds *all* runtime
  properties (keys sorted, values encoded), including `moves`, `score`, flags
  as booleans, and implied properties (`open` for `openable`, ...).
- `score`, `moves`: the player's `score` / `moves` properties (default `0`),
  duplicated at top level for readability.
- `rooms`: names of the room objects, sorted.
- `queue`: the event queue as an **ordered** list of `[event, countdown]`
  (`null` countdown = indefinite). Queue order is significant — events fire
  in queue order — so it is *not* sorted. Order is insertion order:
  re-queueing an event that is already queued keeps its position; dequeue then
  queue moves it to the end.

`state_sha256` is the lowercase hex SHA-256 of the canonical JSON text of the
dump (UTF-8; ASCII by construction).

With `--trace-full-state` each line also has `"state": <dump>`. Traces get
large (a dump is ~100 KB per step for Lurking Horror), so use it on a single
test file when a digest mismatch needs explaining:

```bash
grue-test games/lurkinghorror/kitchen.test.grue --trace /tmp/t --trace-full-state
```

Digests are insensitive to anything not in the dump (bindings, cached
functions); the dump is the definition of "the game state" for conformance.

## Determinism

Two runs over the same sources produce byte-identical directories: keys
sorted, sets sorted, no timestamps, no absolute paths, no hash-order or
address-dependent output. If you find a source of nondeterminism, that is a
bug in the format.
