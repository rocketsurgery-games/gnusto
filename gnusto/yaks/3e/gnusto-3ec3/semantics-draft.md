# Grue semantics audit: findings and proposed rules (draft)

Method: I probed the Python evaluator directly with about 120 expressions, and ran all 693 `grue-test` tests with the evaluator instrumented to count every time a game actually depends on a Python quirk. The instrumentation script is attached as `quirks.py`. The counts below are what the games really use, as opposed to what the evaluator happens to allow.

## What the games actually rely on

| Quirk | Hits in 693 tests | Where |
|---|---|---|
| ALL-CAPS symbols evaluating to themselves | **0** | None. The "ZIL"/"PHASE" matches are inside comments and strings. |
| `bool` = `int` in `=`/arithmetic | **0** | |
| Mixed-type `=`/`<` (e.g. symbol vs string) | **0** at runtime | `(= ?level 'warm)` (kitchen) and `(= ?verb "go")` (LH): each compares like with like once types are distinct |
| Keyword lookup on a keyword-list or dict "map" | **0** | |
| `str` of a non-string | 40, all `int` | `(str mins ":" ...)`. Unaffected by any proposed rule. |
| Effect argument that is a nested call, evaluated by the string-head heuristic | 18 | `(move ?self (loc @player))` and similar |
| Inline mutation in a non-effect body | 15 | `pick-direction` in `lurkinghorror/elevator.grue`, the only one |
| Constants re-evaluated on every read | 80 reads | All constants are quoted data (`floor-rooms`, `floor-names`, ...) |
| `EffectExecutor` (the second effect engine) | 2,188 | Test `:setup` and inline setup forms, plus the REPL. No game code. |

Shape of the code: 751 effect lists use `'(...)`, 164 use backquote, and 78 quoted effect lists rely on `?var` being substituted *inside a quote*.

## Proposed rules

### Values

The value types are: `nil`, `true`/`false`, integer, string, keyword, symbol, entity, list, map, function, plus the outcome and effect values. Each type is distinct, so values of different types are never `=` to each other. Concretely:

- `true` ≠ `1`
- `'foo` ≠ `"foo"`
- `@door` ≠ `"@door"` ≠ `'@door`

Equality is structural on lists and maps. `nil` ≠ `'()`.

### Symbols

- A bare symbol is a variable reference; unbound is an error.
- `@name` is an entity literal and evaluates to itself.
- The ALL-CAPS fallback is removed.
- `?x` and `x` are **different names**. There is no more double binding. `?` is just a naming convention, except for the action bindings (`?self`, `?actor`, `?with`, ...), which read as `nil` when unset. Any other unbound `?foo` is an error, not a silent `nil`.

### Numbers

- Numbers are `i64`, and overflow is an error.
- Arithmetic and `<`/`>` accept integers only. Anything else is a `type-error`. Today `(* "ab" 2)` gives `"abab"`.
- `=`, `<` and friends become variadic, as in Clojure.

### Printing

`str` follows Clojure:

- `nil` prints as `""`.
- `true` prints as `"true"`.
- Strings are printed raw.
- Keywords print as `:k`, symbols as `foo`, entities as `@x`.
- Collections print readably, e.g. `(1 "a" :k)`.

The REPL and traces use the readable form. Today's output is `"NoneTrue[1, 'a', :k]"`.

### Maps

- A real map literal, `{:k v}`, is added to the reader.
- Keyword lookup works on maps and entities only. Keyword lists stop acting as maps; nothing uses that.
- Entity property values may be maps.

### Properties

`(:p @obj)` on an undeclared property is an error unless a default is given. Today it returns `nil` silently, while reading `score` raises, which is inconsistent and contradicts AGENTS.md.

### Constants

Top-level `def`s are evaluated once at load, in definition order, and must be pure.

### Definitions

`def`/`defn` are declarative only: top level or entity scope. They're no longer expressions that rewrite the global function table at runtime.

### Effects

There is one effect engine, used by behaviors, events, test setup and the REPL. Effect lists are ordinary values built by ordinary evaluation, so there's no substitution or evaluation inside quotes. See ask item 1 for the surface syntax.

### Errors

Errors fall into a closed set of kinds: `unbound`, `type-error`, `arity`, `undeclared-property`, `unknown-entity`, `bad-effect`, `div-by-zero`, `overflow`, `recursion-limit`. The runtime owns the message text. Call depth is capped, with 1,000 as a proposed limit.

### Order

Contents, inventory and the event queue keep definition or insertion order. `(queue X n)` on an already-queued event keeps its position and resets its count. This needs checking against `runtime.py:587`: today a re-queue assigns `queues[event]`, which keeps its position in a Python dict.
