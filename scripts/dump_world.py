"""Dump a canonical JSON description of each loaded game world, for the Rust loader test.

For every directory directly under ``games/`` that holds ``.grue`` files this
loads it with ``grue.load_grue`` and writes the world as JSON (sorted keys) to
``crates/grue/tests/fixtures/<game>.json``. The ``grue`` test ``world_dump``
loads the same directories with ``grue::load_dir`` and requires the same JSON.

The dump is a test artifact, not an API; its conventions are documented in
``crates/grue/src/dump.rs`` and followed here:

- code (bodies, conditions, descriptions, ``def`` values) is ``to_string`` text;
- data values (properties, ``:context``, ``:rdesc`` maps, ``:visual-style``) are
  JSON lowered like ``sexpr_to_value``, one shape per Grue type: nil is null,
  strings, integers and booleans are themselves, a keyword is ``{"kw": name}``,
  an entity ``{"entity": "@name"}``, any other symbol ``{"sym": name}``, a list
  an array and a map ``{"map": [[key, value], ...]}``;
- insertion-ordered tables are arrays of ``[key, value]`` pairs;
- entity-scoped ``def``/``defn`` forms are read with the same handlers as
  top-level ones.

``scripts/check`` regenerates the fixtures first; run by hand with::

    uv run python scripts/dump_world.py
"""

import json
import shutil
import sys
from pathlib import Path
from typing import Any

from grue import load_grue
from grue.forms import GrueWorld, _parse_def, _parse_defn
from grue.gmap import GrueMap
from grue.sexpr import Entity, Keyword, SList, Symbol, to_string

ROOT = Path(__file__).resolve().parent.parent
GAMES = ROOT / "games"
OUT = ROOT / "crates" / "grue" / "tests" / "fixtures"


def code(e: Any) -> str | None:
    return None if e is None else to_string(e)


def value(v: Any) -> Any:
    """A value produced by ``sexpr_to_value`` (or a raw SExpr inside one) as JSON."""
    if isinstance(v, Entity):  # a str subclass: test before str
        return {"entity": str(v)}
    if isinstance(v, Keyword):
        return {"kw": v.name}
    if isinstance(v, Symbol):
        return {"sym": v.name}
    if isinstance(v, GrueMap):
        return {"map": [[value(k), value(x)] for k, x in v.items()]}
    if isinstance(v, (list, SList)):
        return [value(x) for x in (v.items if isinstance(v, SList) else v)]
    if isinstance(v, dict):
        return pairs(v, value)
    return v  # None, str, int, bool


def pairs(d: dict, f=lambda x: x) -> list:
    return [[k, f(v)] for k, v in d.items()]


def rdesc(r: Any) -> Any:
    return r if r is None or isinstance(r, str) else pairs(r, value)


def context(ctx: list) -> list:
    return [[k, value(v)] for k, v in ctx]


def behavior(b) -> dict:
    return {
        "verb": b.verb,
        "params": [{"name": p, "type": b.param_types.get(p)} for p in b.params],
        "body": code(b.body),
    }


def function(f) -> dict:
    return {"name": f.name, "params": list(f.params), "body": code(f.body)}


def scope(nested: list) -> list:
    out = []
    for form in nested:
        scratch = GrueWorld()
        if form.items[0].name == "def":
            _parse_def(form, scratch)
            ((name, val),) = scratch.constants.items()
            out.append({"def": {"name": name, "value": code(val)}})
        else:
            _parse_defn(form, scratch)
            ((_, fn),) = scratch.functions.items()
            out.append({"defn": function(fn)})
    return out


def exit_(e) -> dict:
    return {
        "direction": e.direction,
        "to": e.to,
        "blocked": e.blocked,
        "via": e.via,
        "when": code(e.when),
    }


def room(r) -> dict:
    return {
        "name": r.name,
        "description": code(r.description),
        "ldesc": code(r.ldesc),
        "flags": r.flags,
        "exits": [exit_(e) for e in r.exits],
        "properties": pairs(r.properties, value),
        "behaviors": [behavior(b) for b in r.behaviors],
        "visible": r.visible,
        "scope": scope(r.nested_forms),
        "render": code(r.render),
        "rdesc": rdesc(r.rdesc),
    }


def obj(o) -> dict:
    return {
        "name": o.name,
        "description": code(o.description),
        "ldesc": code(o.ldesc),
        "location": o.location,
        "flags": o.flags,
        "properties": pairs(o.properties, value),
        "behaviors": [behavior(b) for b in o.behaviors],
        "scope": scope(o.nested_forms),
        "render": code(o.render),
        "rdesc": rdesc(o.rdesc),
    }


def event(e) -> dict:
    return {
        "name": e.name,
        "location": e.location,
        "body": code(e.body),
        "scope": scope(e.nested_forms),
        "rdesc": rdesc(e.rdesc),
    }


def visual_style(vs: dict) -> dict:
    vs = dict(vs)
    swatches = vs.pop("swatches", None)
    kinds = vs.pop("kinds", None)
    return {
        "properties": pairs(vs, value),
        "swatches": None if swatches is None else pairs(swatches, value),
        "kinds": None if kinds is None else pairs(kinds, lambda k: pairs(k, value)),
    }


def dump(w) -> dict:
    return {
        "name": w.name,
        "description": w.description,
        "intro": w.intro,
        "player": w.player,
        "dark_message": w.dark_message,
        "start_events": w.start_events,
        "visual_style": visual_style(w.visual_style),
        "rooms": pairs(w.rooms, room),
        "objects": pairs(w.objects, obj),
        "events": pairs(w.events, event),
        "victory": None
        if w.victory is None
        else {"when": code(w.victory.when), "context": context(w.victory.context)},
        "defeat": pairs(
            w.defeat,
            lambda d: {"name": d.name, "when": code(d.when), "context": context(d.context)},
        ),
        "defaults": pairs(w.defaults, behavior),
        "constants": pairs(w.constants, code),
        "functions": pairs(w.functions, function),
    }


def main() -> int:
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    dirs = sorted(d for d in GAMES.iterdir() if d.is_dir() and any(d.glob("*.grue")))
    for d in dirs:
        text = json.dumps(dump(load_grue(d)), sort_keys=True, indent=1, ensure_ascii=False)
        (OUT / f"{d.name}.json").write_text(text + "\n", encoding="utf-8")
    print(f"wrote {len(dirs)} world dumps to {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
