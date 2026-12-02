"""Grue evaluation errors (docs/grue-semantics.md section 8).

They live in their own module so that value types (``effects``) and the
evaluator (``expr``) can both raise them without importing each other.
"""


class EvalError(Exception):
    """Error during expression evaluation."""

    pass


class GrueTypeError(EvalError):
    """An operation applied to a value of the wrong type."""


class GrueOverflowError(EvalError):
    """Integer arithmetic left the signed 64-bit range."""


class UndeclaredPropertyError(EvalError, ValueError):
    """A property read (without a default) or write on an undeclared property."""


class UnboundVariableError(EvalError):
    """Raised when referencing an unbound variable."""

    def __init__(self, name: str):
        super().__init__(f"Unbound variable: {name}")
        self.name = name


class BadEffectError(EvalError):
    """A malformed effect list or effect (kind ``bad-effect``)."""

