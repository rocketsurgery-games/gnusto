"""Run the language-neutral eval table (tests/conformance/eval.grue) on the
Python evaluator.

This driver is deliberately thin. Everything that defines the table (case shape,
value printing, error kinds, the :quirk tag) is documented in the header of
eval.grue and in README.md, so the Rust test suite can run the very same file.

Python-specific parts live here and nowhere else:
  * printing a Python value in the table's canonical text (``show_value``), which
    is independent of ``repr``;
  * mapping Python exception classes to the table's error kinds (``error_kind``).
"""

import re
from pathlib import Path

import pytest

from grue import GrueRuntime, load_grue
from grue.effects import Effect, EffectList
from grue.errors import BadEffectError
from grue.expr import (
    EvalError,
    ExprEvaluator,
    GrueFn,
    GrueOverflowError,
    GrueTypeError,
    UnboundVariableError,
    UndeclaredPropertyError,
    _get_cached_builtin_functions,
)
from grue.gmap import GrueMap
from grue.sexpr import Entity, Keyword, SExprError, SList, SMap, Symbol, parse_all, to_string

HERE = Path(__file__).parent
TABLE = HERE / "eval.grue"
FIXTURES = HERE / "fixtures"

ERROR_KINDS = {
    "parse-error",
    "unbound",
    "arity",
    "type-error",
    "div-zero",
    "syntax-error",
    "undeclared-property",
    "overflow",
    "bad-effect",
    "eval-error",
}
TAGS = {
    ":quirk",
    ":self-evaluating-names",
}
OPS = {"eval", "read", "roundtrip"}


# --- Reading the table ---------------------------------------------------------


def _name(x):
    """A keyword's or symbol's name; anything else is a table error."""
    assert isinstance(x, (Keyword, Symbol)), f"expected a name, got {x!r}"
    return x.name


def load_cases():
    cases = []
    for form in parse_all(TABLE.read_text()):
        assert isinstance(form, SList) and form[0] == Symbol("case"), form
        case = {"id": form[1], "setup": None, "op": "eval", "tags": []}
        items = form.items[2:]
        assert len(items) % 2 == 0, f"{case['id']}: odd number of case fields"
        for key, value in zip(items[::2], items[1::2]):
            field = key.name
            if field == "src":
                case["src"] = value
            elif field == "setup":
                case["setup"] = None if value == Symbol("nil") else _name(value)
            elif field == "op":
                case["op"] = _name(value)
            elif field == "tags":
                case["tags"] = [":" + t.name for t in value]
            elif field == "expect":
                case["expect"] = value
            elif field == "error":
                case["error"] = _name(value)
            else:
                raise AssertionError(f"{case['id']}: unknown field :{field}")
        cases.append(case)
    return cases


CASES = load_cases()


# --- Printing (the table's canonical text) -------------------------------------


def _quote(s: str) -> str:
    s = s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")
    return '"' + s.replace("\t", "\\t") + '"'


def show_datum(d) -> str:
    """Canonical text of a reader datum (used for :expect and for :op read)."""
    if isinstance(d, Symbol):
        return d.name
    if isinstance(d, Keyword):
        return f":{d.name}"
    if isinstance(d, bool):
        return "true" if d else "false"
    if isinstance(d, int):
        return str(d)
    if isinstance(d, str):
        return _quote(d)
    if isinstance(d, (SList, list, tuple)):
        return "(" + " ".join(show_datum(x) for x in d) + ")"
    if isinstance(d, SMap):
        return "{" + " ".join(show_datum(x) for x in d.items) + "}"
    raise TypeError(f"cannot print datum {d!r}")


def show_value(v) -> str:
    """Canonical text of an evaluated Python value.

    Entities print as ``@name`` and symbols bare; a string is always quoted.
    """
    if v is None:
        return "nil"
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, Entity):
        return str(v)
    if isinstance(v, str):
        return _quote(v)
    if isinstance(v, Keyword):
        return f":{v.name}"
    if isinstance(v, Symbol):
        return v.name
    if isinstance(v, (list, tuple)):
        return "(" + " ".join(show_value(x) for x in v) + ")"
    if isinstance(v, GrueMap):
        return "{" + " ".join(f"{show_value(k)} {show_value(x)}" for k, x in v.items()) + "}"
    if isinstance(v, GrueFn):
        return f"<fn/{len(v.params)}>"
    if isinstance(v, (Effect, EffectList)):
        return "(" + " ".join([v.name] + [show_value(x) for x in v.args()]) + ")"
    raise TypeError(f"no canonical printing for {type(v).__name__}: {v!r}")


# --- Error kinds ---------------------------------------------------------------

# EvalError is one class for every evaluator error, so its message splits it
# into kinds. First match wins; anything else is a plain eval-error.
_EVAL_ERROR_KINDS = [
    (r"^Unknown function", "unbound"),
    (r"Division by zero|Modulo by zero", "div-zero"),
    (r"expects (at least )?\S+ arguments?\b|requires (at least|exactly) .*argument", "arity"),
    (r"^'(defn|fn)' (name|params|parameter)|^'(for|doseq)' (bindings|requires)"
     r"|binding variable must be", "syntax-error"),
    (r"must be (int|a list|a sequence|a function)|requires a list|expects sequence"
     r"|expects lists|must be a number", "type-error"),
]


def error_kind(exc: BaseException) -> str:
    if isinstance(exc, SExprError):
        return "parse-error"
    if isinstance(exc, BadEffectError):
        return "bad-effect"
    if isinstance(exc, UnboundVariableError):
        return "unbound"
    if isinstance(exc, UndeclaredPropertyError):
        return "undeclared-property"
    if isinstance(exc, GrueOverflowError):
        return "overflow"
    if isinstance(exc, GrueTypeError):
        return "type-error"
    if isinstance(exc, EvalError):
        msg = str(exc)
        for pattern, kind in _EVAL_ERROR_KINDS:
            if re.search(pattern, msg):
                return kind
        return "eval-error"
    if isinstance(exc, ValueError) and "Undeclared property" in str(exc):
        return "undeclared-property"
    raise exc  # unmapped exception class: fail loudly rather than guess


# --- Running a case ------------------------------------------------------------


class _BareState:
    """No world: any global lookup misses, as for a bare evaluator."""

    def get_global(self, name):
        raise KeyError(name)


def make_evaluator(setup):
    if setup is None:
        return ExprEvaluator(_BareState(), dict(_get_cached_builtin_functions()))
    runtime = GrueRuntime(load_grue(FIXTURES / f"{setup}.grue"))
    return ExprEvaluator(runtime, runtime._functions)


def run(case) -> str:
    """Run a case and return its canonical result text; raises on error."""
    op, src = case["op"], case["src"]
    if op == "read":
        return show_datum(parse_all(src))
    if op == "roundtrip":
        forms = parse_all(src)
        assert len(forms) == 1, f"{case['id']}: roundtrip takes one form"
        return _quote(to_string(forms[0]))
    evaluator = make_evaluator(case["setup"])
    result = None
    for form in parse_all(src):
        result = evaluator.eval(form)
    return show_value(result)


@pytest.mark.parametrize("case", CASES, ids=[c["id"] for c in CASES])
def test_eval_case(case):
    if "error" in case:
        with pytest.raises(BaseException) as excinfo:
            run(case)
        assert error_kind(excinfo.value) == case["error"]
    else:
        assert run(case) == show_datum(case["expect"])


# --- Table hygiene -------------------------------------------------------------


def test_table_is_well_formed():
    ids = [c["id"] for c in CASES]
    assert len(ids) == len(set(ids)), "duplicate case ids"
    for c in CASES:
        assert isinstance(c["id"], str) and c["id"]
        assert isinstance(c.get("src"), str), f"{c['id']}: missing :src"
        assert ("expect" in c) != ("error" in c), (
            f"{c['id']}: exactly one of :expect / :error"
        )
        assert c["op"] in OPS, f"{c['id']}: unknown :op"
        assert set(c["tags"]) <= TAGS, f"{c['id']}: unknown tag in {c['tags']}"
        if c["tags"]:
            assert c["tags"][0] == ":quirk", f"{c['id']}: :quirk must come first"
        if "error" in c:
            assert c["error"] in ERROR_KINDS, f"{c['id']}: unknown error kind"
        if c["setup"] is not None:
            assert (FIXTURES / f"{c['setup']}.grue").exists(), f"{c['id']}: no fixture"
        if c["op"] == "roundtrip":
            assert isinstance(c.get("expect"), str)
