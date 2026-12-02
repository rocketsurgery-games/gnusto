"""Python's results for the `grue-analysis` conformance tests.

Writes the gitignored ``crates/grue-analysis/tests/fixtures/``; each module of
the Rust crate compares its own output with the files for it here.
``scripts/check`` regenerates them first; run by hand with::

    uv run python scripts/analysis_fixtures.py

reduce (``fixtures/reduce/``)
    ``cases.json``: the cases of ``tests/grue/test_reduce.py`` as golden
    input/output pairs. A case is a game source (``defs``: ``defn``/``def``
    forms), an expression and an inline depth; its result is the reduced
    expression as ``to_string`` text and the four ``ReductionStats`` counters.
    ``<game>.json``: for every game, every body frotz's effect analysis would
    reduce (behaviors, events, defaults, functions, victory, defeat), reduced
    in order by one shared ``Reducer`` as frotz does, with the cumulative
    counters after each.
"""

import json
import shutil
import sys
from pathlib import Path

from grue import load_grue
from grue.parser import parse_grue
from grue.reduce import Reducer
from grue.sexpr import parse, to_string

ROOT = Path(__file__).resolve().parent.parent
GAMES = ROOT / "games"
OUT = ROOT / "crates" / "grue-analysis" / "tests" / "fixtures"


def game_dirs() -> list[Path]:
    return sorted(d for d in GAMES.iterdir() if d.is_dir() and any(d.glob("*.grue")))


def write_json(path: Path, data) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(data, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )


# --- reduce ---------------------------------------------------------------

WAXER_FULL = """
(defn waxer-next-loc (loc going-west)
  (cond
    (?going-west
      (cond
        ((= ?loc @inf-5) @inf-4)
        ((= ?loc @inf-4) @inf-3)
        ((= ?loc @inf-3) @inf-2)
        ((= ?loc @inf-2) @inf-1)
        (true @inf-1)))
    (true
      (cond
        ((= ?loc @inf-1) @inf-2)
        ((= ?loc @inf-2) @inf-3)
        ((= ?loc @inf-3) @inf-4)
        ((= ?loc @inf-4) @inf-5)
        (true @inf-5)))))
"""

WAXER_SHORT = """
(defn waxer-next-loc (loc going-west)
  (cond
    (?going-west
      (cond
        ((= ?loc @inf-5) @inf-4)
        ((= ?loc @inf-4) @inf-3)
        (true @inf-1)))
    (true
      (cond
        ((= ?loc @inf-1) @inf-2)
        (true @inf-5)))))
"""

# (name, defs, expr, max_depth). Names follow tests/grue/test_reduce.py;
# the ``quirk:`` cases pin behavior the tests do not cover.
REDUCE_CASES: list[tuple[str, str, str, int]] = [
    ("literal_int", "", "42", 10),
    ("literal_string", "", '"hello"', 10),
    ("literal_true", "", "true", 10),
    ("literal_false", "", "false", 10),
    ("symbol", "", "@player", 10),
    ("empty_list", "", "()", 10),
    ("constant_numeric", "(def MAX_ITEMS 10)", "MAX_ITEMS", 10),
    ("constant_string", '(def GAME_NAME "Lurking Horror")', "GAME_NAME", 10),
    ("constant_list", "(def ROOMS '(@room1 @room2))", "ROOMS", 10),
    ("constant_in_expression", "(def LIMIT 5)", "(> x LIMIT)", 10),
    ("if_true", "", "(if true @a @b)", 10),
    ("if_false", "", "(if false @a @b)", 10),
    ("if_false_no_else", "", "(if false @a)", 10),
    ("if_unknown", "", "(if (held? @key) @a @b)", 10),
    ("cond_first_true", "", "(cond (true @first) (other @second))", 10),
    ("cond_skip_false", "", "(cond (false @skip) (true @keep))", 10),
    ("cond_all_false", "", "(cond (false @a) (false @b))", 10),
    ("cond_preserves_unknown", "", "(cond ((= x 1) @a) ((= x 2) @b))", 10),
    ("and_short_circuit_false", "", "(and false (expensive-call))", 10),
    ("and_skip_true", "", "(and true true @remaining)", 10),
    ("and_all_true", "", "(and true true)", 10),
    ("and_empty", "", "(and)", 10),
    ("or_short_circuit_true", "", "(or true (expensive-call))", 10),
    ("or_skip_false", "", "(or false false @remaining)", 10),
    ("or_all_false", "", "(or false false)", 10),
    ("or_empty", "", "(or)", 10),
    ("not_true", "", "(not true)", 10),
    ("not_false", "", "(not false)", 10),
    ("not_unknown", "", "(not (held? @key))", 10),
    ("inline_simple", "(defn double (x) (+ ?x ?x))", "(double 5)", 10),
    (
        "inline_object_ref",
        "(defn at-room (room) (= (loc @player) ?room))",
        "(at-room @lobby)",
        10,
    ),
    (
        "inline_nested",
        "(defn inc (x) (+ ?x 1))\n(defn double-inc (x) (inc (inc ?x)))",
        "(double-inc 3)",
        10,
    ),
    ("inline_with_cond_known", WAXER_SHORT, "(waxer-next-loc @inf-5 true)", 10),
    (
        "inline_parameter_names",
        "(defn swap-check (a b) (and (= (loc ?a) @room) (= (loc ?b) @other)))",
        "(swap-check @first @second)",
        10,
    ),
    (
        "direct_recursion_limited",
        "(defn countdown (n) (if (= ?n 0) done (countdown (- ?n 1))))",
        "(countdown 100)",
        5,
    ),
    (
        "mutual_recursion_limited",
        "(defn even (n) (if (= ?n 0) true (odd (- ?n 1))))\n"
        "(defn odd (n) (if (= ?n 0) false (even (- ?n 1))))",
        "(even 20)",
        3,
    ),
    (
        "non_recursive_deep_nesting",
        "(defn f1 (x) (f2 ?x))\n(defn f2 (x) (f3 ?x))\n"
        "(defn f3 (x) (f4 ?x))\n(defn f4 (x) (+ ?x 1))",
        "(f1 10)",
        10,
    ),
    ("let_basic", "", "(let ((x 5)) (+ x 1))", 10),
    ("let_question_mark", "", "(let ((?x @room)) ?x)", 10),
    ("let_shadows_constant", "(def x 100)", "(let ((x 5)) x)", 10),
    ("quote_not_reduced", "(def x 100)", "'(x y z)", 10),
    ("quasiquote_reduces_unquote", "(def val 42)", "`(list ,val)", 10),
    ("fn_body_reduced", "(def MAX 10)", "(fn (?x) (< ?x MAX))", 10),
    ("fn_param_not_replaced", "(def x 100)", "(fn (?x) (+ ?x 1))", 10),
    ("waxer_going_west", WAXER_FULL, "(waxer-next-loc @inf-3 true)", 10),
    ("waxer_going_east", WAXER_FULL, "(waxer-next-loc @inf-3 false)", 10),
    ("waxer_unknown_location", WAXER_SHORT, "(waxer-next-loc ?current-loc true)", 10),
    (
        "elevator_floor_lookup",
        "(def floor-rooms '(@cs-basement @comp-center @cs-2nd @cs-3rd))\n"
        "(defn elevator-at-floor? (floor) (= (:floor @elevator) ?floor))",
        "(elevator-at-floor? 2)",
        10,
    ),
    ("missing_function_preserved", "", "(unknown-fn @arg)", 10),
    ("malformed_if_preserved", "", "(if)", 10),
    ("deeply_nested", "", "(if true " * 20 + "@result" + ")" * 20, 10),
    ("nil_handling", "", "nil", 10),
    (
        "function_missing_args",
        "(defn needs-two (a b) (+ ?a ?b))",
        "(needs-two 5)",
        10,
    ),
    ("stats_functions_inlined", "(defn f () @result)", "(and (f) (f) (f))", 10),
    (
        "stats_constants_propagated",
        "(def A 1)\n(def B 2)\n(def C 3)",
        "(+ A B C)",
        10,
    ),
    (
        "stats_conditionals_simplified",
        "",
        "(and true (or false true) (not false))",
        10,
    ),
    # Behavior the tests do not cover.
    (
        "quirk: ?-parameters of a real defn are never found",
        "(defn at? (?obj ?room) (= (loc ?obj) ?room))",
        "(at? @key @lobby)",
        10,
    ),
    ("quirk: falsy else is no else", "", "(if ?x @a 0)", 10),
    ("quirk: falsy else of a known test", "", "(if false @a \"\")", 10),
    ("quirk: 1 equals true", "", "(= 1 true)", 10),
    ("quirk: different literals", "", '(= 1 "1")', 10),
    ("quirk: different entities", "", "(= @a @b)", 10),
    ("quirk: equal unknowns", "", "(= (loc ?x) (loc ?x))", 10),
    ("quirk: ternary equality kept", "", "(= ?a ?b ?c)", 10),
    (
        "quirk: cond keeps a true catch-all after unknowns",
        "",
        "(cond ((= x 1) @a) (true @b) ((= x 2) @c))",
        10,
    ),
    ("quirk: cond keeps malformed clause", "", "(cond (x) (true @a))", 10),
    ("quirk: fn keeps first body only", "", "(fn (?x) (+ ?x 1) (+ ?x 2))", 10),
    ("quirk: let sequential", "", "(let ((a 1) (b a)) (+ a b))", 10),
    ("quirk: map literal", "(def K 1)", "{:a K :b (if true 1 2)}", 10),
    (
        "quirk: quasiquote splicing",
        "(def v 7)",
        "`(a (unquote-splicing v) {:k ,v})",
        10,
    ),
    (
        "quirk: inlined body sees caller bindings",
        "(defn g (y) (+ ?y ?z))",
        "(let ((z 3)) (g 1))",
        10,
    ),
    ("quirk: call with extra args", "(defn one (x) ?x)", "(one 1 2)", 10),
    (
        "quirk: recursion cut after two nested inlines",
        "(defn loop (n) (loop ?n))",
        "(loop 1)",
        10,
    ),
    ("quirk: depth zero never inlines", "(defn f (x) ?x)", "(f 1)", 0),
]


def stats_list(s) -> list[int]:
    return [
        s.functions_inlined,
        s.conditionals_simplified,
        s.constants_propagated,
        s.recursion_limits_hit,
    ]


def reduce_cases() -> list[dict]:
    out = []
    for name, defs, expr, depth in REDUCE_CASES:
        world = parse_grue(defs)
        reducer = Reducer(world=world, max_inline_depth=depth)
        result = reducer.reduce(parse(expr))
        out.append(
            {
                "name": name,
                "defs": defs,
                "expr": expr,
                "max_depth": depth,
                "result": to_string(result),
                "stats": stats_list(reducer.stats),
            }
        )
    return out


def reduce_bodies(world):
    """(label, body) for every body frotz's effect analysis reduces, and more."""
    for name, obj in world.objects.items():
        for b in obj.behaviors:
            yield f"object {name} :{b.verb}", b.body
    for name, room in world.rooms.items():
        for b in room.behaviors:
            yield f"room {name} :{b.verb}", b.body
    for name, event in world.events.items():
        yield f"event {name}", event.body
    for verb, b in world.defaults.items():
        yield f"default {verb}", b.body
    for name, fn in world.functions.items():
        yield f"defn {name}", fn.body
    if world.victory is not None:
        yield "victory", world.victory.when
    for name, d in world.defeat.items():
        yield f"defeat {name}", d.when


def reduce_game(world) -> list:
    reducer = Reducer(world=world)
    rows = []
    for label, body in reduce_bodies(world):
        if body is None:
            continue
        text = to_string(reducer.reduce(body))
        rows.append([label, text, stats_list(reducer.stats)])
    return rows


def gen_reduce(dirs: list[Path]) -> str:
    write_json(OUT / "reduce" / "cases.json", reduce_cases())
    bodies = 0
    for d in dirs:
        rows = reduce_game(load_grue(d))
        bodies += len(rows)
        write_json(OUT / "reduce" / f"{d.name}.json", rows)
    return f"reduce: {len(REDUCE_CASES)} cases, {bodies} bodies in {len(dirs)} games"


def main() -> int:
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    dirs = game_dirs()
    for line in [gen_reduce(dirs)]:
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
