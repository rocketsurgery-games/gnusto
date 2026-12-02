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
    function  expr.GrueFn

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
    from .expr import GrueFn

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
    if isinstance(v, dict):
        return "map"
    if isinstance(v, GrueFn):
        return "function"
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
        return len(a) == len(b) and all(
            k in b and values_equal(v, b[k]) for k, v in a.items()
        )
    if ta == "function":
        return a is b
    if ta in ("entity", "string"):
        return str.__eq__(a, b)
    return a == b
