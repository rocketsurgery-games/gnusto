# Grue semantics

This is the normative definition of how Grue evaluates. `docs/grue.md` is the
reference for forms and the standard library; where the two disagree, this
document wins and `grue.md` is a bug. Both the Python runtime and the Rust port
implement exactly this, and neither VM's host-language behaviour is part of the
language. The conformance suite (`tests/conformance/`, `docs/conformance.md`)
is the executable form of this document.

Status: **implemented**. The Python runtime follows every rule here; the Rust
port implements the same. A future change to the language changes this
document first, in the same commit as the runtime and the games.

The guiding rule: Grue is a small, pure, Clojure-flavoured Lisp. When this
document is silent, do what Clojure does, unless Clojure relies on syntax or
host features Grue does not have, in which case do what Scheme/Racket does.

## 1. Values

Every value has exactly one type:

| Type | Literal | Notes |
|---|---|---|
| nil | `nil` | the absence of a value |
| boolean | `true`, `false` | |
| integer | `42`, `-7` | signed 64-bit |
| string | `"text"` | immutable, Unicode |
| keyword | `:name` | self-evaluating; names properties and options |
| symbol | `'name` | only as data (quoted); a bare symbol is a variable reference |
| entity | `@name` | a reference to a room, object, event or known topic; self-evaluating |
| list | `'(1 2)`, `(list 1 2)` | immutable sequence |
| map | `{:a 1 :b 2}` | immutable, insertion-ordered; keys are any value, usually keywords |
| function | `(fn (?x) ...)` | closure; also builtins |
| effect | `(move @k @player)` | a description of one state change or one output; see §6 |
| outcome | `(success)`, `(blocked ...)` | how an action ends; see §6 |

There are no floating-point numbers. The literals `true`, `false` and `nil`
are read case-insensitively (`TRUE` reads as `true`).

### Equality

`=` is true only for values of the same type that are structurally equal:

- `(= 1 true)` is `false`; `(= 'foo "foo")` is `false`;
  `(= @door "@door")` is `false`; `(= :a ":a")` is `false`.
- Lists are equal when they have equal elements in the same order; maps when
  they have the same keys with equal values (order does not matter).
- `(= nil '())` is `false`, and `(= nil false)` is `false`.
- Functions are equal only to themselves.

`=` is variadic: `(= a b c)` is true when all are equal. `(not= ...)` is its
negation.

### Ordering

`<`, `>`, `<=`, `>=` are variadic and accept **integers only**: `(< 1 2 3)`.
Comparing anything else is a `type-error`. There is no implicit ordering of
strings, entities or mixed types.

### Truthiness

Only `nil` and `false` are falsy. Everything else, including `0`, `""`, `'()`
and `{}`, is truthy. `and`/`or` return the deciding operand's value; `not`
returns a strict boolean.

## 2. Names and binding

### Symbols

A bare symbol in code is a variable reference, resolved in this order:

1. the lexical environment (`let`, function parameters, `for`/`doseq`)
2. the entity scope (`def`/`defn` inside the enclosing room, object or event)
3. the action bindings, if the symbol is one of them (below)
4. global constants and functions (top-level `def`/`defn`, builtins)

An unresolved symbol is an `unbound` error. Nothing evaluates to its own name:
the old fallback that made unknown ALL-CAPS symbols evaluate to themselves is
gone.

`score` and `moves` are not globals: a bare `score` is unbound. They are
properties of the player, read as `(:score @player)` and `(:moves @player)`.

### Functions are values

Every function is a value, the builtins included: `(map first xs)`,
`(reduce + 0 xs)` and `(map is-open? doors)` pass a builtin or a global function
by its bare name, and `(let ((?f rest)) (?f xs))` binds one. A builtin is equal
only to itself, and its arity is checked when it is called.

The **head** of a call is resolved like any other symbol, in the order above. So
a lexical binding that holds a function shadows a global function or builtin of
the same name: `(let ((first (fn (?x) :mine))) (first xs))` calls the local, and
outside the `let` `first` is the builtin again. A lexical binding that holds
something that is not a function is a `type-error` when called. A global
`defn` shadows a builtin of the same name.

The **special forms** are not variables, so a bare `if` is `unbound`, no
binding can shadow one, and none can be passed as a value. They are the forms
whose arguments are not all evaluated first: `fn`, `defn`, `if`, `when`, `cond`,
`let`, `match`, `condp`, `and`, `or`, `do`, `->`, `->>`, `cond->`, `cond->>`,
`quote`, `quasiquote`, `for`, `doseq`, `prop` and `queued?`. Every other builtin
is an ordinary function (`not` included).

### Function bodies

`(fn (params) FORM ...)` takes one or more body forms. Several are an implicit
`do`: all are evaluated in order, the last one's value is the result, and no
form is ever dropped. The same holds for a behavior's `(fn ...)`, a computed
`:ldesc` and a top-level `defn`. A `fn` with no body form is an `arity` error.

### Computed descriptions

`(desc X)` and `(ldesc X)` evaluate a computed `:description` or `:ldesc`,
`(fn () ...)`, in a fresh environment in which `?self` is `X` and nothing else
is bound. The variables of the code that called `desc` are not visible to it.

`@name` is not a symbol: it is an entity literal and evaluates to that entity.
Referring to an entity the world does not define is an `unknown-entity` error
at runtime and is reported statically by `frotz lint`. The entities a world
defines are its rooms, objects and events, plus the engine's own (`@movement`,
the target of a movement redirect).

### The `?` prefix

`?` is an ordinary character in a name, so `?x` and `x` are **different
variables**. By convention, behavior and function
parameters and `let` bindings use `?x`.

The **action bindings** are the only implicitly bound names:

`?self`, `?actor`, `?with`, `?on`, `?in`, `?to`, `?topic`, `?direction`, `?value`

Each is bound while an action or event runs, and reads as `nil` when the action
did not supply it. Any other unbound `?name` is an `unbound` error, like any
other symbol.

### Definitions

`def` and `defn` are declarations, not expressions. They appear only at top
level or directly inside a room, object or event body (entity scope). A
top-level `def` is a constant: its value expression is evaluated **once**, at
load, in file and definition order, may refer only to constants and functions
defined before it, and must be pure. A forward reference is an `unbound` error
at load, and reading the constant later returns the stored value.

A `def` or `defn` in entity scope is read with exactly the rules of a top-level
one: `(defn name (params) FORM ...)` with an optional docstring, where several
body forms are an implicit `do`, and `(def name value)`. A malformed one (no
body, a name that is not a symbol, a bad parameter list, a `def` without exactly
one value) is an error when the world loads. It is never skipped.

Functions defined with `defn` see globals and their parameters; `fn` closes
over its lexical environment.

## 3. Numbers

Integers are signed 64-bit. Arithmetic that overflows is an `overflow` error.

- `+`, `-`, `*` are variadic; `(+)` is `0`, `(*)` is `1`, `(- x)` negates.
- `/` is floor division and `mod` is floor modulo (the result takes the sign
  of the divisor): `(/ -7 2)` is `-4`, `(mod -7 2)` is `1`. Dividing by zero is
  a `div-by-zero` error.
- Every arithmetic operator accepts integers only; `(+ 1 "a")`, `(+ true 1)`
  and `(* "ab" 2)` are `type-error`s.

## 4. Strings and printing

There are two printed forms of a value:

- **display** (`str`, `join`, text in output effects): strings appear raw
  and `nil` appears as nothing.
- **readable** (REPL, traces, error messages): the form the reader would read
  back. Strings are quoted and escaped.

| Value | display | readable |
|---|---|---|
| `nil` | `` (empty) | `nil` |
| `true` | `true` | `true` |
| `42` | `42` | `42` |
| `"hi"` | `hi` | `"hi"` |
| `:k` | `:k` | `:k` |
| `'foo` | `foo` | `foo` |
| `@door` | `@door` | `@door` |
| `(1 "a" :k)` | `(1 "a" :k)` | `(1 "a" :k)` |
| `{:a 1}` | `{:a 1}` | `{:a 1}` |
| function | `#<fn>` | `#<fn>` |

Collections always print their elements in readable form, as Clojure does.

`str`, `join` and the text of output effects use display; `pr-str`, `print`, the
REPL, traces and error messages use readable.

## 5. Collections

Lists and maps are immutable; every "update" returns a new value.

- A **map** is written `{:k v ...}` and built with `(hash-map :k v ...)`.
  Maps keep insertion order for printing and iteration; re-associating an
  existing key keeps its position.
- `(:k m)` and `(:k m default)` look a key up in a map; `get`, `get-in`,
  `assoc`, `assoc-in`, `dissoc`, `keys`, `vals`, `contains?` work as in
  Clojure.
- A list is not a map: `(:k '(:k 1))` is a `type-error`. (Nothing
  in the games used keyword lists as maps.)
- Sequence functions (`first`, `rest`, `count`, `empty?`, `map`, `filter`,
  `remove`, `keep`, `reduce`, `some`, `every?`, `for`, `doseq`, `nth`,
  `list-set`, ...) accept lists, and `nil` as the empty sequence. `(map f nil)`,
  `(filter f nil)`, `(remove f nil)` and `(keep f nil)` are `()`, `(rest nil)` is
  `()`, `(reduce f init nil)` is `init`, `(some f nil)` is `nil`, `(every? f nil)`
  is `true`, and `for` and `doseq` over `nil` run no iterations. `nil` is
  *empty*, not an empty list (`(= nil '())` is `false`): `(nth nil 0)` and
  `(list-set nil 0 x)` are `index` errors, and `(nth nil 0 d)` is `d`. Any
  other non-sequence is a `type-error`. Strings are not sequences; use string
  functions.

### Pattern matching

`(match (EXPR ...) (PATTERN RESULT) ...)` compares the values of its
expressions with each clause's pattern, element by element, and evaluates the
result of the first clause that matches (`nil` if none does). A pattern element
is `_` (anything), `?name` (anything, bound to the name in the result),
`true`, `false`, `nil`, an entity, or a literal; a literal matches an equal
value (`=`). `nil` matches only `nil`: `(match (nil) ((nil) :yes) ((_) :no))`
is `:yes`, and `false` does not match a `nil` pattern.

### Entity properties

`(:p @obj)` reads property `:p` of an entity. Properties must be declared on the
entity (or by its kind); reading an undeclared property is an
`undeclared-property` error unless a default is given: `(:p @obj default)`
returns `default` when `:p` is undeclared. Writing an undeclared property is
always an error.

## 6. Effects and outcomes

Grue code is pure: evaluating an expression never changes the world. A
behavior or event body evaluates to an **effect list**, a value describing what
should happen, and the runtime applies it.

### Constructors

Each effect and outcome is built by an ordinary function call whose arguments
are ordinary, evaluated expressions:

```scheme
(effects
  (move ?self ?actor)
  (set ?self :open true)
  (narrate (str "You take the " (:name ?self) "."))
  (success))
```

- **Mutations:** `move`, `take`, `set`, `set-in`, `inc`, `dec`, `queue`,
  `dequeue`, `expose`. Their exact signatures are in `docs/grue.md`.
- **Output:** `narrate`, `say`, `focus`, `reveal`, `emphasize`, `splash`, `sfx`.
- **Outcomes (terminators):** `success`, `blocked`, `redirect`, `default`,
  `victory`.

`(effects E ...)` builds an effect list from effect and outcome values,
splicing in any nested effect lists and dropping `nil` (so `(when c (set ...))`
works inside it). A body may also return a single outcome, e.g. `(success)`,
which is the effect list containing only that outcome.

An effect list must contain **exactly one** outcome. Zero or several is a
`bad-effect` error, as is anything in it that is not an effect or outcome.

There is no quoting in effect lists and no evaluation inside quotes. A quoted
list is plain data: quoting `(move @k @player)` gives a list of a symbol and two
entities, not an effect.

Argument rules: object, destination, speaker and event arguments are entities
(events are entities too: `(queue @dam-flood 2)`); a property is a keyword;
output text is a string; `inc`/`dec` amounts and `queue` countdowns are integers
(`queue` also accepts `nil` for indefinite). A wrong type is a `type-error`, a
wrong argument count an `arity` error, both raised where the constructor is
called.

The outcomes share one signature, `[message] [:context {...}]` for `success`,
`blocked` and `victory` (the message string becomes the context entry
`:message`, and `victory` also adds `:victory true`), and `[:context {...}]` for
`default`. `(redirect TARGET :verb ARG ...)` redirects to the action `(do TARGET
:verb ARG ...)`; `(redirect :to ROOM)` reroutes a movement from a `:through`
behavior. There are no reason codes.

### Application

The runtime applies an effect list's mutations and collects its output in list
order, then interprets its outcome. Mutations are the only way state changes,
whether in behaviors, events, test setup or the REPL: there is exactly one
effect engine. Test `:setup` blocks, inline test setup forms and the REPL's
effect commands are ordinary constructor calls too: their results go through
the same application code, minus the outcome requirement (an outcome or output
effect in setup is a `bad-effect` error).

`inc` and `dec` require the property to hold an integer; `nil` is not treated
as `0`, and anything else is a `type-error`.

### Describing is a query

Describing the world changes nothing. A room's or object's `:describe` behavior
is evaluated for the `:description` in its context, but its effect list is not
applied: mutations in it are ignored, and describing twice gives the same state
as describing never. (A room description in a test's `(room-description)` assert
does not change the state either.)

### Atomicity

An action, and each event, is atomic: if evaluation or application raises any
error, every state change it made is rolled back and the result is an `error`
outcome.

## 7. Events and ordering

Observable order is part of the language:

- **Contents and inventory** list entities in world-definition order.
- **The event queue** fires events in queue-insertion order. `(queue X n)` on
  an already-queued event resets its countdown and keeps its position; a
  dequeued and re-queued event moves to the end.
- **`moves` counts player actions.** Each successful `do` or `go` the player
  makes adds one to the player's `moves` property, however many behaviors it
  ran. Nothing else counts: not a room's `:before-action` or `:on-enter`, not a
  `:through` barrier, not a redirect's intermediate steps, not an event firing
  and not a behavior's own success inside a larger action. An action that does
  not succeed (`blocked`, `default`, `error`) is not counted.
- **Countdowns** follow the ZIL `CLOCKER` contract (see `docs/grue.md`, Event
  Queues): a finite `n` is one-shot and auto-dequeues when it fires; `nil` or a
  negative count is indefinite.

## 8. Errors

Every runtime error has one of these kinds, and a message the runtime owns:

| Kind | Raised by |
|---|---|
| `unbound` | an unresolved symbol |
| `unknown-entity` | an `@name` the world does not define |
| `type-error` | an operation applied to a value of the wrong type |
| `arity` | a function called with the wrong number of arguments |
| `undeclared-property` | reading (without a default) or writing an undeclared property |
| `bad-effect` | a malformed effect list or effect |
| `div-by-zero` | `/` or `mod` by zero |
| `overflow` | integer overflow |
| `recursion-limit` | call depth over 1000 |
| `index` | `nth` out of range without a default |

Tests and the conformance suite match on the kind, never on message text. The
reader's errors (an unbalanced list, an integer literal out of range) have the
kind `parse-error`. No host-language exception is ever a Grue error: an
operation checks its inputs and raises one of these kinds.

An action or event that raises reports the kind with its `error` outcome
(`ActionResult.error_kind`), and a trace records the kind, not the message.

**Call depth.** A call made while 1000 function calls are already active is a
`recursion-limit` error, whatever the host's own stack allows. A redirect chain
that loops or runs past its limit is `recursion-limit` too.

## 9. Saves

Saving and loading is the identity on every value Grue can hold: types,
keywords inside collections, empty maps and keyword-led lists all round-trip
exactly, as do the integers at both ends of the 64-bit range and strings with
quotes, newlines and non-ASCII text.

A save is a single `(save ...)` form in the language's own syntax. It is
written with the readable printer (§4) and read back with the ordinary reader,
as quoted data; a save has no syntax or parser of its own. It records every
entity's location and property map, the event queue in firing order with each
countdown (`nil` for indefinite), and optionally the agent's history and
summaries. It carries a `:version`; a file of any other version is rejected
(no migration), and so is a file that is not a well-formed save. A bad file is
rejected before the running game is touched.

Only data is saved: nil, booleans, integers, strings, keywords, symbols,
entities, and lists and maps of those. A function, an effect, or a symbol or
keyword the reader would not read back as itself is a `SaveError`, raised
before anything is written; a save is never silently altered. The text is a
function of the state alone (no timestamp), so saving, loading and saving again
produces identical bytes.
