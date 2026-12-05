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

lint (``fixtures/lint/``)
    ``cases.json``: lint sources (the cases of ``tests/grue/test_lint.py`` plus
    cases for every lint rule) with the exact ``frotz lint`` text and failure
    status for ``--strict`` off and on. ``games.json``: ``frotz lint`` run
    through ``frotz.cli.main`` on every directory under ``games/``: stdout and
    exit status for both ``--strict`` settings.

map (``fixtures/map/``)
    ``cases.json``: map sources (the cases of ``tests/frotz/test_map.py`` plus
    more) and ``games.json`` (every game directory): the exact stdout and exit
    status of ``frotz map`` plain, ``--rooms``, ``--dot`` (to stdout),
    ``--strict`` and ``--strict-refs`` through ``frotz.cli.main``.

render (``fixtures/render/``)
    ``cases.json``: render sources (the cases of ``tests/grue/test_render.py``
    plus more) with the asset files they sit beside, and for each the exact
    stdout and exit status of ``frotz render`` plain, ``--briefs``, ``--json``,
    ``--strict``, ``-q`` and ``-v``, the assembled style/brief/aspect per kind,
    and ``resolve_asset_key`` for every selector. ``games.json``: the same for
    every game directory. The scratch directory a case runs in is written
    ``<DIR>`` in the recorded text.
"""

import contextlib
import io
import json
import os
import shutil
import sys
import tempfile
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


@contextlib.contextmanager
def chdir(path):
    old = os.getcwd()
    os.chdir(path)
    try:
        yield
    finally:
        os.chdir(old)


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


# --- lint -------------------------------------------------------------------

_LINT_BROKEN = """
(world :name "t" :player @p)
(room @r :description "R")
(object @p :location @r :properties (:comp-cnt 0))
(object @paper :location @r
  :behaviors (:read (fn () (effects (queue @compulsion 2) (success)))))
(event compulsion :location @r
  :on-turn (condp = (:comp-cnt @p)
    0 (effects (set @p :comp-cnt 1) (narrate "page1") (success))
    1 (effects (set @p :comp-cnt 2) (narrate "page2") (success))
    (effects (dequeue @compulsion) (success))))
"""
_LINT_FIXED = _LINT_BROKEN.replace(
    '(set @p :comp-cnt 1) (narrate "page1")',
    '(set @p :comp-cnt 1) (queue @compulsion 1) (narrate "page1")',
).replace(
    '(set @p :comp-cnt 2) (narrate "page2")',
    '(set @p :comp-cnt 2) (queue @compulsion 1) (narrate "page2")',
)
_LINT_BAD_WRITES = """
(world :name "t" :player @p)
(room @r :description "R")
(object @p :location @r :properties (:comp-cnt 0))
(object @npc :location @r :properties (:person true))
(object @door :location @r :properties (:openable true)
  :behaviors (:kick (fn () (effects (set ?self :dented true) (success)))))
(event surprise :location @r
  :on-turn (effects (set @npc :invisible true) (success)))
"""
_LINT_READ_WORLD = """
(world :player @p)
(room @r :description "r")
(object @p :location @r)
(object @a :location @r :properties (:open true)
  :behaviors (:look (fn () (success (str %s)))))
(object @b :location @r :properties (:open false))
"""

LINT_CASES: list[tuple[str, str]] = [
    ("events: broken chain", _LINT_BROKEN),
    ("events: self requeue", _LINT_FIXED),
    ("events: indefinite queue", _LINT_BROKEN.replace("(queue @compulsion 2)", "(queue @compulsion)")),
    ("events: negative countdown", _LINT_BROKEN.replace("(queue @compulsion 2)", "(queue @compulsion -1)")),
    ("events: computed countdown", _LINT_BROKEN.replace("(queue @compulsion 2)", "(queue @compulsion ?n)")),
    ("events: never queued", _LINT_BROKEN.replace("(queue @compulsion 2)", "(success)")),
    (
        "events: queued only from victory",
        _LINT_BROKEN.replace("(queue @compulsion 2)", "(success)")
        + "(victory :when (queue @compulsion 3))",
    ),
    (
        "events: one finite site among indefinite",
        _LINT_BROKEN
        + "(object @pen :location @r :behaviors (:read (fn () (queue @compulsion))))",
    ),
    (
        "events: counter not advanced",
        _LINT_BROKEN.replace("(set @p :comp-cnt 1)", "(set @p :other 1)").replace(
            "(set @p :comp-cnt 2)", "(set @p :other 2)"
        ),
    ),
    ("writes: undeclared", _LINT_BAD_WRITES),
    (
        "writes: declared and implied",
        """
(world :name "t" :player @p)
(room @r :description "R")
(object @p :location @r)
(object @door :location @r :properties (:openable true :dented false)
  :behaviors (:kick (fn () (effects (set ?self :dented true) (set ?self :open true) (success)))))
""",
    ),
    (
        "writes: implied by flag, falsy capability, inc and dec",
        """
(world :name "t" :player @p)
(room @r :description "R" :flags (lightable))
(object @p :location @r)
(object @coat :location @r :flags (wearable) :properties (:openable false)
  :behaviors (:wear (fn () (effects (set ?self :worn true) (inc ?self :open 1) (dec @r :lit 1) (dec @r :zap 1) (success)))))
""",
    ),
    (
        "writes: unresolvable targets skipped",
        """
(world :name "t" :player @p)
(room @r :description "R")
(object @p :location @r)
(object @thing :location @r
  :behaviors (:zap (fn () (effects (set ?actor :zapped true) (set @nowhere :x 1) (success)))))
""",
    ),
    (
        "writes: owner scoped, duplicates reported once, nested defn and exit when",
        """
(world :name "t" :player @p)
(room @r :description "R"
  (defn helper () (set ?self :helped true))
  :exits ((north :to @r :when (set ?self :gated true))))
(object @p :location @r)
(object @box :location @r
  :description (fn () (set ?self :d 1))
  (def shared '(set @p :nope 1))
  :behaviors (:look (fn () (effects (set ?self :a 1) (set ?self :a 2) (set @p :a 3)))))
(defn free-fn () (set ?self :ignored 1))
(default poke (set ?self :ignored 1))
""",
    ),
    ("reads: literal", _LINT_READ_WORLD % "(:locked @b)"),
    ("reads: self", _LINT_READ_WORLD % "(:locked ?self)"),
    ("reads: declared", _LINT_READ_WORLD % "(:open @a)"),
    ("reads: default given", _LINT_READ_WORLD % "(:locked @b false)"),
    ("reads: actor", _LINT_READ_WORLD % "(:locked ?actor)"),
    ("reads: map", _LINT_READ_WORLD % "(:locked {:locked 1})"),
    ("reads: room property", _LINT_READ_WORLD % "(:dark @r)"),
    (
        "refs: unknown evaluated and quoted",
        """
(world :player @p)
(room @r :description "r")
(object @p :location @r)
(def friends '(@alice @bob))
(def boss @carol)
(object @a :location @r
  :behaviors (:look (fn () (effects (move @ghost @r) (move @ghost @r) (queue @tick 1) (redirect @movement :go "north") `(@quasi ,@dave)))))
(event tick :on-turn (success))
""",
    ),
    (
        "refs: all known",
        """
(world :player @p)
(room @r :description "r")
(object @p :location @r)
(event tick :on-turn (move @p @r))
(victory :when (= (:location @p) @r))
""",
    ),
    (
        "mixed: errors and warnings together",
        _LINT_BAD_WRITES
        + "(def friends '(@alice))\n"
        + "(object @paper :location @r :behaviors (:read (fn () (queue @compulsion 2))))\n"
        + "(event compulsion :on-turn (condp = (:comp-cnt @p) 0 (set @p :comp-cnt 1) (success)))\n",
    ),
]


def run_frotz_lint(game: str, strict: bool) -> dict:
    from frotz.cli import main as frotz_main

    argv = ["lint", game] + (["--strict"] if strict else [])
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        status = frotz_main(argv)
    assert err.getvalue() == "", err.getvalue()
    return {"stdout": out.getvalue(), "status": status}


def gen_lint(dirs: list[Path]) -> str:
    from grue.lint import lint_world

    cases = []
    for name, source in LINT_CASES:
        world = parse_grue(source)
        findings = lint_world(world)
        # Write the source to a temp file so the real CLI produces the text.
        # Run from a scratch directory with a relative path, so a world
        # without a :name prints the label ``case.grue``.
        with tempfile.TemporaryDirectory() as tmp, chdir(tmp):
            Path("case.grue").write_text(source, encoding="utf-8")
            normal = run_frotz_lint("case.grue", False)
            strict = run_frotz_lint("case.grue", True)
        cases.append(
            {
                "name": name,
                "source": source,
                "findings": [
                    [f.entity, f.severity, f.message] for f in findings
                ],
                "stdout": normal["stdout"],
                "status": normal["status"],
                "strict_stdout": strict["stdout"],
                "strict_status": strict["status"],
            }
        )
    write_json(OUT / "lint" / "cases.json", cases)

    games = {}
    with chdir(ROOT):
        for d in dirs:
            rel = f"games/{d.name}"
            games[d.name] = {
                "normal": run_frotz_lint(rel, False),
                "strict": run_frotz_lint(rel, True),
            }
    write_json(OUT / "lint" / "games.json", games)
    n_findings = sum(len(c["findings"]) for c in cases)
    return f"lint: {len(cases)} cases ({n_findings} findings), {len(games)} games"


# --- map --------------------------------------------------------------------

MAP_CASES: list[tuple[str, str]] = [
    (
        "clean",
        """
(world :name "Clean" :player @player)
(room @a :description "A" :exits ((north :to @b) (west :blocked "A wall.")))
(room @b :description "B" :exits ((south :to @a) (in :to @a :via @door)))
(object @player :location @a)
(object @door :location @b :properties (:door true))
(object @thing :location @a :properties (:takeable true))
""",
    ),
    (
        "dangling",
        """
(world :name "Dangling" :player @player)
(room @a :description "A"
  :exits ((north :to @nowhere)          ; dangling exit target
          (east :to @b :via @ghostdoor)) ; dangling :via
  :visible (@phantom))                   ; dangling :visible
(room @b :description "B" :exits ((west :to @a)))
(object @player :location @a)
(object @orphan :location @limbo)        ; object in limbo
""",
    ),
    (
        "nil location",
        """
(world :name "Scenery" :player @player)
(room @a :description "A" :visible (@fog))
(object @player :location @a)
(object @fog :location nil :properties (:nodesc true))
""",
    ),
    (
        "unnamed, dark rooms, odd directions, frontier from several rooms",
        """
(world :player @p)
(room @cellar :description "Cellar" :properties (:lit false)
  :exits ((up :to @hall) (out :to @yard :via @grate) (sw :to @maze-1) (down :to @maze-1)
          (xyzzy :to @maze-2) (north :blocked "Wall." :via @phantom-door)))
(room @hall :description "Hall" :properties (:lit true)
  :exits ((down :to @cellar) (nw :to @maze-1) (se :to @maze-3)))
(room @yard :description "Yard" :properties (:lit 0) :flags (outdoors)
  :exits ((in :to @cellar :via @grate)))
(room @zeta :description "Zeta")
(object @p :location @hall)
(object @grate :location @yard)
(object @b-lost :location @b-limbo)
(object @a-lost :location @a-limbo)
""",
    ),
    (
        "dangling via and visible sort order",
        """
(world :name "Sorted" :player @p)
(room @b :description "B" :exits ((east :to @a :via @zz) (west :to @a :via @aa)) :visible (@y @x))
(room @a :description "A" :exits ((north :to @b :via @aa)) :visible (@x))
(object @p :location @a)
""",
    ),
    ("empty world", '(world :name "Empty" :player @p)'),
]


def run_frotz_map(target: str, *flags: str) -> dict:
    from frotz.cli import main as frotz_main

    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        status = frotz_main(["map", target, *flags])
    assert err.getvalue() == "", err.getvalue()
    return {"stdout": out.getvalue(), "status": status}


MAP_RUNS = {
    "plain": [],
    "rooms": ["--rooms"],
    "dot": ["--dot"],
    "strict": ["--strict"],
    "strict_refs": ["--strict-refs"],
}


def gen_map(dirs: list[Path]) -> str:
    cases = []
    for name, source in MAP_CASES:
        with tempfile.TemporaryDirectory() as tmp, chdir(tmp):
            Path("case.grue").write_text(source, encoding="utf-8")
            runs = {k: run_frotz_map("case.grue", *f) for k, f in MAP_RUNS.items()}
        cases.append({"name": name, "source": source, "runs": runs})
    write_json(OUT / "map" / "cases.json", cases)
    games = {}
    with chdir(ROOT):
        for d in dirs:
            rel = f"games/{d.name}"
            games[d.name] = {k: run_frotz_map(rel, *f) for k, f in MAP_RUNS.items()}
    write_json(OUT / "map" / "games.json", games)
    return f"map: {len(cases)} cases, {len(games)} games x {len(MAP_RUNS)} runs"


# --- render -----------------------------------------------------------------

_RENDER_STYLE = (
    '(world :name "Styled" :player @player\n'
    '  :visual-style (:prompt "Color graphic-novel horror." :palette "dark blues"\n'
    '                 :aspect-ratio "16:9" :swatches (:bg "#080d10")\n'
    '                 :kinds (:room (:aspect-ratio "2:1" :prompt "Wide stage.")\n'
    '                         :object (:prompt "On black."))))\n'
    "(object @player :description \"you\")\n"
)

# (name, source, asset files). Sources are bare worlds (no builtins merged by
# `parse_grue`, but `load_grue` merges them for the frotz run).
RENDER_CASES: list[tuple[str, str, list[str]]] = [
    ("empty world", '(world :name "E" :player @player)\n(object @player)', []),
    (
        "microwave pipeline",
        _RENDER_STYLE
        + """
(object @microwave
  :description "microwave oven"
  :properties (:open false :nodesc true)
  :render (fn () (cond ((:open ?self) :open) ((queued? @cooking) :running) (true :closed)))
  :rdesc (:open "A microwave, door open, above a counter."
          :closed "A microwave, door closed, above a counter."
          :running "A microwave, humming."))
(event cooking :on-turn (success))
(room @kitchen :description "Kitchen" :rdesc "A dingy kitchen." :properties (:lit true))
""",
        ["microwave-open.jpg", "microwave-closed.PNG", "kitchen.webp", "old-art.jpg", "notes.txt", "README", "a.b.png"],
    ),
    (
        "shared alias key deduped",
        """
(world :name "T" :player @player)
(object @player :description "you")
(room @elevator :description "Elevator" :rdesc "An elevator interior.")
(object @elevator-door :render "elevator")
(object @panel :render "elevator" :rdesc "never used")
""",
        ["elevator.jpeg"],
    ),
    (
        "description fallback and literal keyword render",
        """
(world :player @player)
(object @player :description "you")
(object @key :description "a brass key" :render "key.png")
(object @lamp :description (fn () "dynamic") :render "lamp")
(object @gate :description "a gate" :render :open)
(object @plain :description "no art")
""",
        ["key.png"],
    ),
    (
        "locality violations and unbounded selectors",
        """
(world :name "Loc" :player @player)
(object @player :description "you")
(object @fridge :description "fridge" :properties (:open false))
(object @magnet
  :render (fn () (if (:open @fridge) :on :off))
  :rdesc (:on "on" :off "off"))
(object @sleeper
  :render (fn () (str "variant-" (:n ?self)))
  :properties (:n 1)
  :rdesc (:a "a"))
(object @ghost :render (fn () (if (held? @fridge) :x :y)) :rdesc (:x "x" :y "y"))
(room @kitchen :description "Kitchen"
  :render (fn () (if (:open @fridge) :open :closed))
  :rdesc (:open "k open" :closed "k closed"))
(room @hall :description "Hall"
  :render (fn () (cond ((in-room? @fridge) :a) ((queued? tick) :b) (true :c)))
  :rdesc (:a "h" :b "hb"))
""",
        [],
    ),
    (
        "selector shapes: when, unless, do, nil, strings, nested",
        """
(world :name "Shapes" :player @player)
(object @player :description "you")
(object @a :render (fn () (when (:on ?self) :lit)) :properties (:on true) :rdesc (:lit "lit"))
(object @b :render (fn () (unless (:on ?self) :dark)) :properties (:on true) :rdesc (:dark "dark"))
(object @c :render (fn () (do (:on ?self) (if (:on ?self) "verbatim" nil))) :properties (:on true) :rdesc (:x "x"))
(object @d :render (fn () (if (:on ?self) :p (if (:off ?self) :q :r))) :properties (:on true :off false) :rdesc (:p "p" :q "q" :r "r"))
(object @e :render (fn () (if (:on ?self))) :properties (:on true) :rdesc (:p "p"))
(object @f :render (fn () (cond (true) (false :a))) :rdesc (:a "a"))
(object @g :render (fn () (when)) :rdesc (:a "a"))
""",
        [],
    ),
    (
        "event beats",
        """
(world :name "Beats" :player @player)
(object @player :description "you")
(event ritual
  :on-turn (cond ((= a 0) (success "m" :context {:render :a}))
                 (true (effects (blocked :context {:render :c :death true}) (victory :context {:render :b}))))
  :rdesc (:a "beat a" :b "beat b" :never "beat n"))
(event bad
  :on-turn (success :context {:render some-var})
  :rdesc (:z "beat z"))
(event emitter :on-turn (success :context {:render :q}))
(event quiet :on-turn (success))
(event catalog-only :on-turn (success) :rdesc "just one brief")
""",
        [],
    ),
    (
        "unicode and escapes in briefs",
        """
(world :name "Café — Ünï" :player @player
  :visual-style (:prompt "Pâle \\"quoted\\" style" :palette "rose \\\\ gold"))
(object @player :description "you")
(object @fig :rdesc "A figure 🙂 with \\ttabs and a \\"quote\\".\\nSecond line.")
(object @quoted :rdesc (:it "it's a \\"test\\"" :other "o'k"))
""",
        [],
    ),
    (
        "style hooks: falsy and odd values",
        """
(world :name "Odd" :player @player
  :visual-style (:prompt "" :palette nil :aspect-ratio 2
                 :kinds (:room (:prompt "R only" :aspect-ratio false) :object (:aspect-ratio "3:2"))))
(object @player :description "you")
(room @r :rdesc "A room.")
(object @o :rdesc "An object.")
(event e :on-turn (success :context {:render :t}) :rdesc (:t "A beat."))
""",
        [],
    ),
    (
        "only orphans and missing",
        """
(world :player @player)
(object @player :description "you")
(object @shown :rdesc "shown")
(object @hidden :rdesc "hidden")
""",
        ["shown.jpg", "stray.png", "stray2.JPEG", "Shown.png", "x.gif"],
    ),
]

RENDER_RUNS = {
    "plain": [],
    "briefs": ["--briefs"],
    "json": ["--json"],
    "strict": ["--strict"],
    "quiet": ["-q"],
    "verbose": ["-v"],
    "verbose_briefs_strict": ["-v", "--briefs", "--strict"],
}


def run_frotz_render(target: str, *flags: str, scrub: str = "") -> dict:
    from frotz.cli import main as frotz_main

    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        status = frotz_main(["render", target, *flags])
    assert err.getvalue() == "", err.getvalue()
    text = out.getvalue()
    if scrub:
        text = text.replace(scrub, "<DIR>")
    return {"stdout": text, "status": status}


def render_api(world, rt) -> dict:
    """Python's results for the render functions the CLI does not print."""
    from grue.render import (
        _iter_renderable,
        assemble_brief,
        assemble_style,
        build_render_manifest,
        render_aspect,
        resolve_asset_key,
    )

    vs = world.visual_style
    kinds = [None, "room", "object", "event", "other"]
    entries = build_render_manifest(world)
    out = {
        "style": {str(k): assemble_style(vs, k) for k in kinds},
        "aspect": {str(k): render_aspect(vs, k) for k in kinds},
        "assembled": [
            [e.key, assemble_brief(vs, e.brief, e.kind), render_aspect(vs, e.kind)]
            for e in entries
        ],
    }
    # resolve_asset_key for every entity that has a selector, run against the
    # initial state of a real runtime with every world function visible.
    keys = []
    if rt is not None:
        for name, entity, kind in _iter_renderable(world):
            if kind == "event" or entity.render is None:
                continue
            try:
                keys.append([name, {"ok": resolve_asset_key(name, entity.render, rt, rt._functions)}])
            except Exception as e:  # noqa: BLE001
                keys.append([name, {"error": getattr(e, "kind", "render-error")}])
    out["keys"] = keys
    out["runtime"] = rt is not None
    return out


def gen_render(dirs: list[Path]) -> str:
    from grue.runtime import GrueRuntime

    cases = []
    for name, source, files in RENDER_CASES:
        with tempfile.TemporaryDirectory() as tmp:
            tmp = str(Path(tmp))
            Path(tmp, "case.grue").write_text(source, encoding="utf-8")
            if files:
                Path(tmp, "assets").mkdir()
                for f in files:
                    Path(tmp, "assets", f).write_text("", encoding="utf-8")
            target = str(Path(tmp, "case.grue"))
            runs = {
                k: run_frotz_render(target, *f, scrub=tmp) for k, f in RENDER_RUNS.items()
            }
            world = load_grue(target)
            try:
                rt = GrueRuntime(world)
            except Exception:  # noqa: BLE001  (a case without a valid player)
                rt = None
        cases.append(
            {
                "name": name,
                "source": source,
                "files": files,
                "runs": runs,
                "api": render_api(world, rt),
            }
        )
    write_json(OUT / "render" / "cases.json", cases)

    games = {}
    with chdir(ROOT):
        for d in dirs:
            rel = f"games/{d.name}"
            world = load_grue(rel)
            try:
                rt = GrueRuntime(world)
            except Exception:  # noqa: BLE001
                rt = None
            games[d.name] = {
                "runs": {k: run_frotz_render(rel, *f) for k, f in RENDER_RUNS.items()},
                "api": render_api(world, rt),
            }
    write_json(OUT / "render" / "games.json", games)
    n_keys = sum(len(c["api"]["keys"]) for c in cases) + sum(
        len(g["api"]["keys"]) for g in games.values()
    )
    return (
        f"render: {len(cases)} cases, {len(games)} games x {len(RENDER_RUNS)} runs, "
        f"{n_keys} selector resolutions"
    )


def main() -> int:
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    dirs = game_dirs()
    for line in [gen_reduce(dirs), gen_lint(dirs), gen_map(dirs), gen_render(dirs)]:
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
