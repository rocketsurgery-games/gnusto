# Conformance table

Language-level test cases for the Grue evaluator and reader, one `(case ...)`
form each. `crates/grue/tests/conformance.rs` is the driver: it reads the table
with `grue-syntax`, runs each case and compares by the table's canonical text,
or by error kind.

```
crates/grue/tests/conformance/
  eval.grue              the table (one `(case ...)` form per case)
  fixtures/*.grue        world fixtures that cases name with :setup
```

Run it: `cargo test -p grue --test conformance -- --nocapture`.

The table itself is the source of truth. Its header comment defines the case
shape, the printing of values and the error kinds; this README explains how to use
and extend it. The expectations are written by hand against
`docs/grue-semantics.md`; they are not recorded output of any implementation.

## A case

```scheme
(case "defn/with-args-true"                 ; unique id, "area/name"
  :src   "(defn is-takeable? (obj) (:takeable obj)) (is-takeable? @flashlight)"
  :setup mock-room                          ; fixture name, or nil (the default)
  :tags  (:quirk)                           ; optional
  :expect true)                             ; OR :error KIND
```

| Field | Meaning |
|---|---|
| `:src` | Source text: one or more forms. |
| `:setup` | `nil` (default) is a bare evaluator with only the builtins. A name loads `fixtures/NAME.grue` into a fresh runtime for each case. |
| `:op` | `eval` (default): evaluate the forms in order in one evaluator and report the last value. `read`: report the list of forms read, without evaluating. `roundtrip`: read one form and print it back with reader sugar (`'x`, `` `x ``, `,x`, `,@x`); `:expect` is then the printed text as a string. |
| `:tags` | Optional. `:quirk` (below). No case carries it right now. |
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
| symbols | `foo` (bare) |
| lists | `(a b c)`, `()` |
| maps | `{k v k v}` (no case produces one yet) |
| functions | `<fn/N>` where N is the parameter count |

`:open`, `"open"`, `@open`, `open` (a symbol) and `(:open)` are five different
results. `()` is not `nil`.

## Error kinds

Errors are a kind, never message text. The kinds are the closed set of
`docs/grue-semantics.md` section 8:

`unbound`, `unknown-entity`, `type-error`, `arity`, `undeclared-property`,
`bad-effect`, `div-by-zero`, `overflow`, `recursion-limit`, `index`, plus
`parse-error` from the reader.

The driver maps the Rust error enum straight to the kinds; there is no message
table. `recursion/` cases use `world-deep.grue`, `const/` cases
`world-consts.grue`, and cases that name made-up entities (`@a`, `@key`)
`effects-world.grue`: `@name` is an `unknown-entity` error unless the world
defines it. `desc/` cases use `desc-world.grue`, whose objects have computed
descriptions.

## `:quirk`: behaviour recorded on purpose

A `:quirk` case records what the runtime does today but the language should not
keep. Do not edit its expectation to be "right" without changing the runtime. When
a semantics-cleanup yak changes the behaviour, **flip the `:expect`/`:error`, drop
`:quirk`, and keep the case**. Find them with
`grep -n ':quirk' crates/grue/tests/conformance/eval.grue`.

The last family, `:self-evaluating-names` (an unbound `@name` evaluating to
itself), was flipped to `unknown-entity` errors by gnusto-ab9e; its cases are
now `entity/*`. A new quirk adds a tag to `TAGS` in the driver.

Some non-quirk cases pin things that are easy to get wrong: `and`/`or` return the
deciding operand, `0`/`""`/`()` are truthy, `/` and `mod` floor toward negative
infinity.

## Fixtures

`fixtures/mock-room.grue` is a small world (rooms, objects and properties,
`@`-named). Property reads are strict, so every property a case reads is declared
there. Keep fixtures small and add a new one rather than growing `mock-room` for
one case.

## Walkthrough steps

`games/lurkinghorror/walkthrough-steps.test.grue` (27 short steps, run by
`grue-test`) sits next to the end-to-end `walkthrough.test.grue`.
