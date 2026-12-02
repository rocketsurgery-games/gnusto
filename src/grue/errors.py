"""Grue errors (docs/grue-semantics.md section 8).

One hierarchy. Every error the runtime raises is an ``EvalError`` subclass that
carries a ``kind`` from a closed set; messages are free text owned by the
runtime, and nothing outside the runtime should match on them. Tests, the
conformance table and traces match on ``kind``.

``EvalError`` itself is abstract: raising it directly is a ``TypeError``. A host
exception (``KeyError``, ``AttributeError``, ``RecursionError``, ...) is never a
Grue error: the evaluator checks its inputs and raises the right kind, or wraps
the exception where it cannot (``RecursionError`` becomes ``recursion-limit``).

The errors live in their own module so that value types (``effects``) and the
evaluator (``expr``) can both raise them without importing each other.
"""

from typing import ClassVar

# The closed set of kinds. docs/grue-semantics.md section 8 is the definition.
KINDS = (
    "unbound",
    "unknown-entity",
    "type-error",
    "arity",
    "undeclared-property",
    "bad-effect",
    "div-by-zero",
    "overflow",
    "recursion-limit",
    "index",
    "parse-error",
)

# Front ends (the REPL, the test DSL) report their own usage mistakes with this
# kind. It is not part of the language: no Grue program can raise it.
USAGE_KIND = "usage"

# The deepest chain of active function calls. A call made while MAX_CALL_DEPTH
# calls are already active raises ``recursion-limit``.
MAX_CALL_DEPTH = 1000


class EvalError(Exception):
    """Base of every Grue error. Abstract: raise a subclass."""

    kind: ClassVar[str]

    def __init__(self, *args: object):
        if type(self) is EvalError:
            raise TypeError("EvalError is abstract; raise a subclass with a kind")
        super().__init__(*args)


class UnboundVariableError(EvalError):
    """An unresolved symbol, or a call of a function that does not exist."""

    kind = "unbound"

    def __init__(self, name: str, what: str = "variable"):
        super().__init__(f"Unbound {what}: {name}")
        self.name = name


class UnknownEntityError(EvalError):
    """An ``@name`` the world does not define."""

    kind = "unknown-entity"

    def __init__(self, name: str):
        super().__init__(f"Unknown entity: {name}")
        self.name = name


class GrueTypeError(EvalError):
    """An operation applied to a value (or form) of the wrong type."""

    kind = "type-error"


class ArityError(EvalError):
    """A function, form or constructor given the wrong number of arguments."""

    kind = "arity"


class UndeclaredPropertyError(EvalError):
    """A property read (without a default) or write on an undeclared property."""

    kind = "undeclared-property"


class BadEffectError(EvalError):
    """A malformed effect list or effect."""

    kind = "bad-effect"


class DivByZeroError(EvalError):
    """``/`` or ``mod`` by zero."""

    kind = "div-by-zero"


class GrueOverflowError(EvalError):
    """Integer arithmetic left the signed 64-bit range."""

    kind = "overflow"


class RecursionLimitError(EvalError):
    """More than MAX_CALL_DEPTH active calls (or a redirect chain that long)."""

    kind = "recursion-limit"


class IndexBoundsError(EvalError):
    """``nth`` (or ``list-set``) out of range without a default."""

    kind = "index"


class UsageError(EvalError):
    """A front-end usage mistake (REPL command, test form). Not a language error."""

    kind = USAGE_KIND


def error_kind(exc: BaseException) -> str | None:
    """The kind of a Grue error (an ``EvalError``, or the reader's
    ``SExprError``), or None for anything else (a host exception)."""
    kind = getattr(exc, "kind", None)
    return kind if isinstance(kind, str) else None
