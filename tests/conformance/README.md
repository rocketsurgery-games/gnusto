# Conformance table

Language-level test cases that every Grue implementation must pass. The Python
evaluator runs them today (`tests/conformance/test_eval_table.py`); the Rust port
runs the very same file with its own thin driver.

```
tests/conformance/
  eval.grue              the table (one `(case ...)` form per case)
  fixtures/*.grue        world fixtures that cases name with :setup
  test_eval_table.py     the Python driver
```

Run it: `uv run pytest tests/conformance -q`.

The table itself is the source of truth. Its header comment defines the case
shape, the printing of values and the error kinds; this README explains how to use
and extend it.

## A case

```scheme
(case "defn/with-args-true"                 ; unique id, "area/name"
  :src   "(defn is-takeable? (obj) (:takeable obj)) (is-takeable? @flashlight)"
  :setup mock-room                          ; fixture name, or nil (the default)
  :tags  (:quirk :bool-is-int)              ; optional
  :expect true)                             ; OR :error KIND
```

| Field | Meaning |
|---|---|
| `:src` | Source text: one or more forms. |
| `:setup` | `nil` (default) is a bare evaluator with only the builtins. A name loads `fixtures/NAME.grue` into a fresh runtime for each case. |
| `:op` | `eval` (default): evaluate the forms in order in one evaluator and report the last value. `read`: report the list of forms read, without evaluating. `roundtrip`: read one form and print it back with reader sugar (`'x`, `` `x ``, `,x`, `,@x`); `:expect` is then the printed text as a string. |
| `:tags` | Optional. `:quirk` first, then a family tag (below). |
| `:expect` | The printed result, written as a Grue datum. |
| `:error` | An error kind instead of `:expect`. Exactly one of the two. |

## Printing

`:expect` is read by the Grue reader and compared with the result by printing both
in one canonical text, so layout in the table does not matter. Types stay
distinct:

| Value | Printed |
|---|---|
| nil | `nil` |
| booleans | `true`, `false` (never `1`/`0`) |
| integers | `-17`, `0`, `42` |
| strings | `"text"` with `\\`, `\"`, `\n`, `\t` escapes |
| keywords | `:name` |
| entities | `@name` |
| lists | `(a b c)`, `()` |
| maps | `{k v k v}` (no case produces one yet) |
| functions | `<fn/N>` where N is the parameter count |

`:open`, `"open"`, `@open` and `(:open)` are four different results. `()` is not
`nil`. Printing never uses Python's `repr`.

**Python limit:** Python has no entity type, so a string that starts with `@` is
printed as an entity. A case that depends on that is tagged `:quirk`
(`quirk/entity-equals-string`).

## Error kinds

Errors are a coarse kind, never message text:

`parse-error`, `unbound`, `arity`, `type-error`, `div-zero`, `syntax-error`,
`undeclared-property`, `eval-error`.

The Python driver maps exception classes to kinds in `error_kind()`
(`UnboundVariableError` is `unbound`, `SExprError` is `parse-error`, a
`ValueError` about an undeclared property is `undeclared-property`, and so on).
`EvalError` is one class for many errors, so the driver also splits it by message
(`_EVAL_ERROR_KINDS`). That is Python-only machinery: a Rust driver maps its own
error enum straight to the kinds. An unmapped exception class makes the driver
fail instead of guessing.

## `:quirk`: behaviour recorded on purpose

A `:quirk` case records what Python does today but the language should not keep.
Do not edit its expectation to be "right" without changing the runtime. When a
semantics-cleanup yak changes the behaviour, **flip the `:expect`/`:error`, drop
`:quirk`, and keep the case**. Find them with `grep -n ':quirk' tests/conformance/eval.grue`.

| Tag | Meaning |
|---|---|
| `:symbols-are-strings` | quoted symbols evaluate to strings, so `'(a b)` is `("a" "b")` |
| `:bool-is-int` | `(= 1 true)` is `true`, `(+ true 1)` is `2` |
| `:str-uses-python` | `(str nil)` is `"None"`, `(str true)` is `"True"`, a list is `"[1, 2]"` |
| `:self-evaluating-names` | an unbound `@name` or ALL-CAPS symbol evaluates to itself |
| `:python-type-error` | a raw host `TypeError` escapes (`(< 1 "a")`, `(+ nil 1)`) |
| `:bigint` | integers are arbitrary precision |

Some non-quirk cases pin things the port should keep and that are easy to get
wrong: `and`/`or` return the deciding operand, `0`/`""`/`()` are truthy, `/` and
`mod` floor toward negative infinity.

## Fixtures

`fixtures/mock-room.grue` is the Grue form of the old `MockWorldState` in
`tests/grue/test_expr.py` (same rooms, objects and properties, `@`-named). Property
reads are strict, so every property a case reads is declared there. Keep fixtures
small and add a new one rather than growing `mock-room` for one case.

## What did not move

Tests that assert Python object shapes or internal APIs stay in pytest and become
Rust unit tests: `EffectInterpreter` / `EffectOutcome` / `EffectExecutor` state,
`GrueFn.params` and `param_types`, `parse_param_list`, `Tokenizer` token types and
line numbers, `Keyword` hashing, the shared function registry, and
`world.functions`.

## Walkthrough port

`tests/test_walkthrough.py` (27 steps through the Python API) became
`games/lurkinghorror/walkthrough-steps.test.grue`, run by `grue-test`. The
existing `walkthrough.test.grue` is the end-to-end path; the new file keeps the
27 short steps.

Expressible in the DSL, with these differences from the pytest:

- `game.get_visible_objects()` / `get_inventory()` / `get_player_location()` became
  `(visible? ...)`, `(held? ...)` and `(player-at? ...)`.
- `game.state.objects[...].properties[...] = x` became setup effects
  (`(set @mummified-hand :person true)`).
- The old `game.bindings["prof-dead"] = True` set a binding nothing reads, so it
  did nothing. The port sets `(set @professor :dead true)`, which the lab code
  does read.
- `for _ in range(10): process_events()` became `(advance 10)`.
- The "retry while blocked" loops became `(until (loc? ...) (go ...) (wait))`,
  which is capped at 100 iterations rather than 20.
- The elevator ride uses `(until (:open @door) (wait))`; the pytest capped it at 25
  turns.
- `test_login_to_pc` accepted `success` or `blocked`; the port asserts `success`,
  which is what the game does.
- `test_room_has_description` asserted a truthy description. `""` is truthy in
  Grue, so the port checks `(> (count (room-description)) 0)`.
- `test_examine_hacker` asserts that the action emitted text, as `(output? "")`.
- Empty `TestPart6/7/8` stubs were dropped. `walkthrough.test.grue` covers those
  parts.

Every step could be expressed, so nothing stays in pytest.
