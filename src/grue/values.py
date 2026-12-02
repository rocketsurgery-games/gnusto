"""
Grue runtime values (docs/grue-semantics.md section 1).

Every Grue value has exactly one type. The Python representation is:

    nil       None
    boolean   bool
    integer   int (never bool), signed 64-bit
    string    str
    keyword   sexpr.Keyword
    symbol    sexpr.Symbol   (only as quoted data)
    entity    Entity         (a str subclass, see below)
    list      list
    map       gmap.GrueMap   (immutable, insertion-ordered)
    function  expr.GrueFn
    effect    effects.Effect subclasses (mutations and output)
    outcome   effects.Outcome subclasses
    effect-list  effects.EffectList

``Entity`` (defined in ``sexpr`` next to the other value classes) is a ``str`` subclass so that every name-keyed table in the Python
implementation (world definitions, game state, saves, frotz domains, JSON)
keeps working with plain names. Python ``==`` and ``hash`` on an ``Entity``
are therefore the name's, and they are NOT the language's equality. The
language's ``=`` is :func:`values_equal`, which is type-strict: an entity is
equal only to the same entity, never to a string or a symbol with the same
text. Anything that compares Grue values must go through ``values_equal``.
"""

from __future__ import annotations

from typing import Any

from .sexpr import Entity, Keyword, Symbol, entity  # noqa: F401  (re-exported)

# Entities the engine itself defines, which no world declares. ``@movement`` is
# the target of a movement redirect, ``(redirect @movement :go "north")``.
ENGINE_ENTITIES = frozenset({"@movement"})

I64_MIN = -(2**63)
I64_MAX = 2**63 - 1


def is_int(v: Any) -> bool:
    """True for a Grue integer. ``bool`` is a Python int but not a Grue one."""
    return isinstance(v, int) and not isinstance(v, bool)


def in_i64(n: int) -> bool:
    return I64_MIN <= n <= I64_MAX


def type_name(v: Any) -> str:
    """The Grue type of a value, for error messages and equality."""
    # Local import: expr imports this module.
    from .effects import Effect, EffectList, Outcome
    from .expr import GrueFn
    from .gmap import GrueMap

    if v is None:
        return "nil"
    if isinstance(v, bool):
        return "boolean"
    if isinstance(v, int):
        return "integer"
    if isinstance(v, Entity):
        return "entity"
    if isinstance(v, str):
        return "string"
    if isinstance(v, Keyword):
        return "keyword"
    if isinstance(v, Symbol):
        return "symbol"
    if isinstance(v, (list, tuple)):
        return "list"
    if isinstance(v, GrueMap):
        return "map"
    if isinstance(v, GrueFn):
        return "function"
    if isinstance(v, Outcome):
        return "outcome"
    if isinstance(v, EffectList):
        return "effect-list"
    if isinstance(v, Effect):
        return "effect"
    return type(v).__name__


def values_equal(a: Any, b: Any) -> bool:
    """Grue ``=``: same type and structurally equal."""
    ta, tb = type_name(a), type_name(b)
    if ta != tb:
        return False
    if ta == "nil":
        return True
    if ta == "list":
        return len(a) == len(b) and all(values_equal(x, y) for x, y in zip(a, b))
    if ta == "map":
        if len(a) != len(b):
            return False
        for k, v in a.items():
            found, other = b.lookup(k)
            if not found or not values_equal(v, other):
                return False
        return True
    if ta == "function":
        return a is b
    if ta in ("effect", "outcome", "effect-list"):
        return type(a) is type(b) and values_equal(a.args(), b.args())
    if ta in ("entity", "string"):
        return str.__eq__(a, b)
    return a == b


# --- Printing (docs/grue-semantics.md section 4) ------------------------------
#
# One printer, two modes. DISPLAY is for text the player reads (`str`, `join`,
# output effects): strings appear raw and nil appears as nothing. READABLE is the
# form the reader would read back (`pr-str`, the REPL, traces, error messages):
# strings are quoted and escaped. Collections print their elements READABLE in
# both modes, as Clojure does.


def quote_string(s: str) -> str:
    """A string in readable form: double quotes, escapes ``\\\\ \\" \\n \\t``."""
    s = s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")
    return '"' + s.replace("\t", "\\t") + '"'


def readable(v: Any) -> str:
    """The readable form of any value."""
    return _print(v, display_mode=False)


def display(v: Any) -> str:
    """The display form of any value."""
    return _print(v, display_mode=True)


def _print(v: Any, display_mode: bool) -> str:
    from .sexpr import SList, to_string

    t = type_name(v)
    if t == "nil":
        return "" if display_mode else "nil"
    if t == "boolean":
        return "true" if v else "false"
    if t == "integer":
        return str(int(v))
    if t == "string":
        return str(v) if display_mode else quote_string(str(v))
    if t == "entity":
        return str(v)
    if t == "keyword":
        return f":{v.name}"
    if t == "symbol":
        return v.name
    if t == "list":
        return "(" + " ".join(readable(x) for x in v) + ")"
    if t == "map":
        return "{" + " ".join(f"{readable(k)} {readable(x)}" for k, x in v.items()) + "}"
    if t == "function":
        return "#<fn>"
    if t in ("effect", "outcome", "effect-list"):
        # Printed as the constructor call that builds it, readable inside.
        return "(" + " ".join([v.name] + [readable(x) for x in v.args()]) + ")"
    if isinstance(v, SList):  # an unevaluated form carried as data
        return to_string(v)
    return str(v)
