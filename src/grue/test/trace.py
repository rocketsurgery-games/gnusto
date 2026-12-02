"""
Golden per-step trace of `grue-test` runs (the conformance oracle).

`grue-test PATHS --trace DIR` writes one deterministic ``.jsonl`` per test file.
Every line is one JSON object describing one step of one test: what was run,
what the runtime reported, and a digest of the full game state afterwards. The
format is specified in ``docs/conformance.md``; the Rust port must emit exactly
the same bytes, so everything here is canonical: sorted keys, compact
separators, ASCII-only escapes, no timestamps, no absolute paths.

Values are converted to JSON by :func:`encode_value`, which tags every
non-JSON-native kind of value (``{"kw": ...}``, ``{"ent": ...}``, ...) so the
trace keeps types distinct rather than hiding them.
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
from typing import IO, Any

from ..expr import GrueFn
from ..gmap import GrueMap
from ..runtime import ActionResult, GrueRuntime
from ..sexpr import Entity, Keyword, SExpr, SList, Symbol, to_string


# --- Canonical JSON ---------------------------------------------------------


def canonical_json(obj: Any) -> str:
    """Compact, key-sorted, ASCII-only JSON. The one serialization of the format."""
    return json.dumps(
        obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True, allow_nan=False
    )


def encode_value(v: Any) -> Any:
    """Convert a runtime value to JSON-safe data, keeping Grue types distinct.

    JSON-native: ``nil`` -> null, bool -> true/false, int -> number, string ->
    string, list -> array. Everything else is a single-key tagged object::

        {"ent": "@key"}                entity reference (an Entity value)
        {"kw": "open"}                 keyword  :open
        {"sym": "foo"}                 raw symbol leaked into data
        {"float": "1.5"}               float (repr, so NaN/inf/exactness survive)
        {"tuple": [...]}               tuple (distinct from list)
        {"set": [...]}                 set, elements sorted by canonical JSON
        {"map": [[k, v], ...]}         map, pairs in insertion order
        {"dict": [[k, v], ...]}        a raw Python dict (never a Grue value)
        {"form": "(+ 1 2)"}            unevaluated S-expression, as Grue text
        {"fn": {"params": [...], "body": "..."}}   function value
        {"opaque": "TypeName"}         anything else (type name only)
    """
    if v is None:
        return None
    if isinstance(v, bool):  # before int: bool is an int subclass
        return v
    if isinstance(v, int):
        return v
    if isinstance(v, float):
        return {"float": repr(v)}
    if isinstance(v, Entity):  # before str: Entity is a str subclass
        return {"ent": str(v)}
    if isinstance(v, str):
        return v
    if isinstance(v, Keyword):
        return {"kw": v.name}
    if isinstance(v, Symbol):
        return {"sym": v.name}
    if isinstance(v, SList):
        return {"form": to_string(v)}
    if isinstance(v, GrueFn):
        return {"fn": {"params": list(v.params), "body": form_text(v.body)}}
    if isinstance(v, list):
        return [encode_value(x) for x in v]
    if isinstance(v, tuple):
        return {"tuple": [encode_value(x) for x in v]}
    if isinstance(v, (set, frozenset)):
        return {"set": sorted((encode_value(x) for x in v), key=canonical_json)}
    if isinstance(v, GrueMap):  # insertion order is part of the value
        return {"map": [[encode_value(k), encode_value(x)] for k, x in v.items()]}
    if isinstance(v, dict):
        pairs = [[encode_value(k), encode_value(x)] for k, x in v.items()]
        return {"dict": sorted(pairs, key=lambda kv: canonical_json(kv[0]))}
    return {"opaque": type(v).__name__}


def form_text(form: SExpr | Any) -> str:
    """A form printed as Grue text (``to_string``), tolerant of odd values."""
    try:
        return to_string(form)
    except ValueError:
        return f"<{type(form).__name__}>"


# --- State dump and digest --------------------------------------------------


def dump_state(runtime: GrueRuntime) -> dict[str, Any]:
    """Canonical dump of the full mutable game state.

    ``objects``: every object and room by name, with its location (a plain
    entity-name string, or null for rooms) and *all* properties (values via
    :func:`encode_value`). ``queue``: the event queue as an ordered list of
    ``[event, countdown]`` (countdown null = indefinite). The order is
    significant, because events fire in queue order, so it is NOT sorted.
    ``score`` / ``moves`` are copied from the player's properties for
    convenience. Everything else is sorted by key.
    """
    state = runtime.state
    player = state.objects.get(runtime.player_name)
    pprops = player.properties if player is not None else {}
    return {
        "player": runtime.player_name,
        "score": encode_value(pprops.get("score", 0)),
        "moves": encode_value(pprops.get("moves", 0)),
        "objects": {
            name: {
                "location": obj.location,
                "properties": {k: encode_value(v) for k, v in obj.properties.items()},
            }
            for name, obj in state.objects.items()
        },
        "rooms": sorted(state.rooms),
        "queue": [[event, countdown] for event, countdown in state.queues.items()],
    }


def state_digest(dump: dict[str, Any]) -> str:
    """sha256 (hex) of the canonical JSON of a state dump."""
    return hashlib.sha256(canonical_json(dump).encode("ascii")).hexdigest()


# --- Step records -----------------------------------------------------------


def encode_result(result: ActionResult) -> dict[str, Any]:
    """Every observable field of an ActionResult."""
    return {
        "outcome": result.outcome,
        "reason": result.reason,
        "error": result.error_kind,
        "context": [[k, encode_value(v)] for k, v in result.context],
        "output": [
            {"type": t, "entity": e, "text": text} for (t, e, text) in result.output
        ],
        "effects_applied": list(result.effects_applied),
        "redirects": [form_text(r) for r in result.redirects],
        "default_action": (
            None if result.default_action is None else form_text(result.default_action)
        ),
        "event_name": result.event_name,
    }


def trace_relpath(test_path: str | Path) -> Path:
    """Test file path relative to the cwd, with no `..` or root components.

    Used both as the ``test_file`` field and as the path mirrored under the
    trace directory, so traces never contain absolute paths.
    """
    rel = Path(os.path.relpath(test_path))
    return Path(*[p for p in rel.parts if p != ".."])


class TraceWriter:
    """Writes the step records of one test file as JSON Lines.

    Protocol: ``begin_test(name)``, then ``attach(runtime)`` once the test's
    runtime exists, then any number of ``record(...)`` calls, then
    ``end_test(result)``. Each record gets the next step index and, if a runtime
    is attached, the digest of the state *after* the step.
    """

    def __init__(self, fp: IO[str], test_file: str, full_state: bool = False):
        self._fp = fp
        self._test_file = test_file
        self._full_state = full_state
        self._test = ""
        self._step = 0
        self._runtime: GrueRuntime | None = None
        # Position of the step within the test body, set by the runner:
        # "3" = body form 3, "4.2" = item 2 of the (run ...) / (until ...) at
        # form 4. `iter` is the 1-based (until ...) iteration, else null.
        self.at: str | None = None
        self.iter: int | None = None

    def begin_test(self, name: str) -> None:
        self._test = name
        self._step = 0
        self._runtime = None
        self.at = None
        self.iter = None

    def attach(self, runtime: GrueRuntime) -> None:
        self._runtime = runtime

    def record(self, kind: str, form: Any = None, **fields: Any) -> None:
        line: dict[str, Any] = {
            "test_file": self._test_file,
            "test": self._test,
            "step": self._step,
            "kind": kind,
            "at": self.at,
            "iter": self.iter,
        }
        if form is not None:
            line["form"] = form_text(form)
        line.update(fields)
        if self._runtime is None:
            line["state_sha256"] = None
        else:
            dump = dump_state(self._runtime)
            line["state_sha256"] = state_digest(dump)
            if self._full_state:
                line["state"] = dump
        self._step += 1
        self._fp.write(canonical_json(line) + "\n")

    def end_test(self, passed: bool, failures: list[str], error: str | None) -> None:
        """``error`` is the kind of a test-level exception, else None."""
        self.at = None
        self.iter = None
        self.record("end", passed=passed, failures=list(failures), error=error)
