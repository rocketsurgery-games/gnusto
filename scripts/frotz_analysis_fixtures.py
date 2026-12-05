"""Python's results for the `frotz-analysis` conformance tests.

Writes the gitignored ``crates/frotz-analysis/tests/fixtures/``; the Rust tests
compare their own output with the files here. ``scripts/check`` regenerates them
first; run by hand with::

    uv run python scripts/frotz_analysis_fixtures.py

effects (``fixtures/effects/``)
    ``cases.json``: small worlds (each head of the effect vocabulary, the
    engine's default actions, navigation through doors, function inlining,
    ``?self``, value extraction) and ``<game>.json`` for every game directory:
    ``frotz.effects.analyze_effects`` as canonical JSON. A state reference is its
    ``StatePath`` string (``loc(@key)``, ``prop(@door,locked)``, ``queue(ev)``);
    a behavior is ``[object, verb]``; a target value is its JSON (``null`` is
    Python's ``None``). Every set is a list sorted by its JSON text and every
    map a list of ``[key, value]`` pairs sorted by key, so the dump does not
    depend on Python's hash order; ``summary`` is ``EffectAnalysis.summary()``.

requires (``fixtures/requires/``)
    ``frotz requires`` run through ``frotz.cli.main`` for a set of goals: stdout,
    stderr and exit status. ``cases.json``: small worlds (blocking conditions,
    ``cond``/``if``/``when`` paths, ``and``/``not`` decomposition, events, doors,
    ``?self``, engine take/drop/put, scenery visibility, cycles, depth limits,
    constants), each with its own goals. ``<game>.json``: for every game the goals
    of ``game_goals``: ``--victory`` (and ``-q``); the goals of ``docs/frotz.md``;
    ``@obj@player``, deposit (``@obj@container``) and room goals for takeable
    objects; goals for properties and events the effect analysis says are
    modified (every kind of value, ``>=`` and ``<=`` on counters, ``queue:``
    goals); s-expression forms (``not``, ``and``, ``!=``, ``nil``); depth limits;
    and malformed goals, whose error text is golden too. Each entry also has
    ``trees``: the victory and defeat constraint trees node by node (constraint,
    achievers with their preconditions, flags, children), their
    ``is_satisfiable``/``get_unsatisfied_leaves``/``get_all_state_refs``, and
    ``collect_constraint_refs`` (both ways) and ``collect_navigation_refs``.

    Python builds the tree in the iteration order of ``set``s of behaviors and
    doors, which depends on string hashing (``PYTHONHASHSEED``) and changes
    which branch a cycle or the depth limit cuts, so ``frotz requires`` does not
    give the same text twice. The Rust port fixes the order (behaviors as the
    effect analysis found them, doors as the rooms name them); this script runs
    Python in that order, by ``install_deterministic_order`` below, which changes
    nothing else.
"""

import contextlib
import io
import json
import os
import shutil
import sys
import tempfile
from pathlib import Path

import frotz.backward as backward
import frotz.cli as cli
import frotz.effects as effects
from frotz.effects import BehaviorRef, PropertyRef, analyze_effects
from frotz.state import state_ref_to_path
from grue import load_grue
from grue.parser import parse_grue

ROOT = Path(__file__).resolve().parent.parent
GAMES = ROOT / "games"
OUT = ROOT / "crates" / "frotz-analysis" / "tests" / "fixtures"


def game_dirs() -> list[Path]:
    return sorted(d for d in GAMES.iterdir() if d.is_dir() and any(d.glob("*.grue")))


def write_json(path: Path, data) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(data, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )


# --- effects ----------------------------------------------------------------


def jkey(value) -> str:
    return json.dumps(value, ensure_ascii=False)


def sorted_json(values) -> list:
    return sorted(values, key=jkey)


def path(ref) -> str:
    return state_ref_to_path(ref).path


def behavior(b) -> list[str]:
    return [b.object, b.verb]


def dump_effects(fx) -> dict:
    def by_path(table, f):
        return sorted(([path(r), f(v)] for r, v in table.items()), key=lambda p: p[0])

    return {
        "all_state": sorted(path(r) for r in fx.all_state),
        "constants": sorted(path(r) for r in fx.constants),
        "modifies": by_path(
            fx.modifies, lambda bs: sorted_json(behavior(b) for b in bs)
        ),
        "modifies_to": by_path(
            fx.modifies_to,
            lambda per: sorted_json(
                [behavior(b), sorted_json(vals)] for b, vals in per.items()
            ),
        ),
        "reads": by_path(fx.reads, lambda bs: sorted_json(behavior(b) for b in bs)),
        "required_args": sorted_json(
            [behavior(b), sorted(names)] for b, names in fx.required_args.items()
        ),
        "summary": fx.summary(),
    }


HEAD = '(world :name "T" :player @player)\n(room @room :description "Room")\n'

# (name, source). Each is a world exercising one corner of the analyzer.
EFFECT_CASES: list[tuple[str, str]] = [
    (
        "every property-writing head",
        HEAD
        + """
(object @player :location @room)
(object @widget :location @room
  :properties (:count 0 :size 3 :known false :data 0)
  :behaviors (
    :poke (fn ()
      (effects (inc @widget :count)
               (dec @widget :size 2)
               (set-in @widget '(:data) 5)
               (expose @widget)
               (success)))))
""",
    ),
    (
        "deposit goal: put into a container and a surface",
        HEAD
        + """
(object @player :location @room)
(object @case :location @room :properties (:container true :open true))
(object @shelf :location @room :properties (:surface true :takeable true))
(object @gem :location @room :properties (:takeable true))
(object @bag :location @room :properties (:container 0 :takeable true))
""",
    ),
    (
        "takeable with a custom take and one without a destination",
        HEAD
        + """
(object @player :location @room)
(object @lamp :location @room :properties (:takeable true)
  :behaviors (:take (fn () (effects (move @lamp @player) (success)))))
(object @rock :location @room :properties (:takeable true))
(object @box :location @room :properties (:container true :takeable true))
""",
    ),
    (
        "move and take, with cond and if destinations",
        HEAD
        + """
(room @cave :description "Cave")
(object @player :location @room)
(object @key :location @room :properties (:takeable true)
  :behaviors (
    :kick (fn () (effects (move @key (if (:open ?self) @cave @room)) (success)))
    :zap (fn () (effects (move ?self (cond ((:a ?self) @cave) ((:b ?self) nil) (true @player))) (success)))
    :grab (fn () (effects (take ?self) (take @rock) (success)))
    :vanish (fn () (effects (move ?self nil) (success)))
    :fling (fn () (effects (move ?self (find-place)) (success)))))
(object @rock :location @room)
(defn find-place () @cave)
""",
    ),
    (
        "queue, dequeue and queued? with @, bare and computed names",
        HEAD
        + """
(object @player :location @room)
(object @clock :location @room
  :behaviors (
    :wind (fn () (effects (queue @tick 2) (queue tock) (dequeue @tick) (queue "str") (queue 5) (success)))
    :look (fn () (if (queued? @tick) (success "ticking") (if (queued? tock) (success "t") (success))))))
(event tick :on-turn (effects (queue @tick 1) (success)))
(event tock :on-turn (success))
""",
    ),
    (
        "set with literal, symbol, keyword, string and computed values",
        HEAD
        + """
(object @player :location @room :properties (:score 0))
(object @thing :location @room :properties (:state :closed :flag false :name "x" :pal @room)
  :behaviors (
    :a (fn () (effects (set ?self :flag true) (set ?self :name "y") (set ?self :state :open)
                       (set ?self :pal @player) (set @player :score 5) (success)))
    :b (fn () (effects (set ?self :flag nil) (set ?self :name (str "a" "b")) (set ?self :state false) (success)))
    :c (fn () (effects (set ?self :n 1) (set ?self :n true) (set ?self :n 1) (set ?self :n @room) (set ?self :n "@room") (success)))
    :d (fn () (effects (set ?self flag-sym 1) (set ?actor :x 1) (set @player) (success)))))
""",
    ),
    (
        "?self in a room behavior, reads and keyword-as-function",
        HEAD.replace(
            '(room @room :description "Room")',
            '(room @room :description "Room" :properties (:lit false :dark true)\n'
            "  :behaviors (:enter (fn () (if (:lit ?self) (effects (set ?self :dark false) (success)) (success \"dark\")))))",
        )
        + """
(object @player :location @room)
(object @lamp :location @room :properties (:on false)
  :behaviors (
    :light (fn ()
      (cond ((:on ?self) (blocked "on"))
            ((held? ?self) (effects (set ?self :on true) (set @room :lit true) (success)))
            ((in-room? ?self @room) (success))
            ((= (loc @player) @room) (success))
            (true (success (str (:on @lamp true) (:on)))))
      )))
""",
    ),
    (
        "argument constraints (= ?arg @obj)",
        HEAD
        + """
(object @player :location @room)
(object @axe :location @room :properties (:takeable true))
(object @tree :location @room
  :behaviors (
    :cut (fn (?tool) (if (= ?tool @axe) (success "chop") (blocked "no")))
    :burn (fn (?tool) (if (= @axe ?tool) (success) (success)))
    :poke (fn (?tool) (if (= ?tool ?self) (success) (if (= ?tool @tree) (success) (success))))
    :nope (fn (?a ?b) (if (= ?a ?b) (success) (success)))))
""",
    ),
    (
        "function inlining: nested, recursive and constant-folded",
        HEAD
        + """
(def LIMIT 3)
(object @player :location @room :properties (:n 0))
(defn bump (o) (effects (inc @player :n) (loop-it)))
(defn loop-it () (if (> (:n @player) LIMIT) (success) (bump 1)))
(defn gate () (if (:open @door) (effects (set @door :open false) (success)) (success)))
(defn deep (x) (effects (set @door :seen true) (gate)))
(object @door :location @room :properties (:open true :seen false)
  :behaviors (
    :shut (fn () (deep 1))
    :cycle (fn () (bump 1))
    :const (fn () (if (= 1 2) (set @door :never true) (effects (set @door :always true) (success))))))
(object @other :location @room :behaviors (:go (fn () (undefined-fn @door))))
""",
    ),
    (
        "navigation: doors with :through behaviors",
        """
(world :name "Nav" :player @player)
(room @a :description "A" :exits ((north :to @b :via @gate) (east :to @c :via @gate) (west :to @c :via @ghost)))
(room @b :description "B" :exits ((south :to @a)))
(room @c :description "C")
(object @player :location @a)
(object @guard :location @b :properties (:asleep true))
(object @gate :location @a :properties (:locked true)
  :behaviors (
    :through (fn ()
      (cond ((:locked ?self) (blocked "locked"))
            ((= (loc @guard) @b) (blocked "guard"))
            (true (effects (set ?self :used true) (success)))))
    :unlock (fn () (effects (set ?self :locked false) (success)))))
(object @plain :location @a)
""",
    ),
    (
        "no player: no runtime:go",
        """
(world :name "NoPlayer")
(room @a :description "A")
(object @thing :location @a :properties (:takeable true))
""",
    ),
    (
        "events and set-in paths",
        HEAD
        + """
(object @player :location @room :properties (:log {:a 1}))
(event e1 :on-turn (effects (set-in @player '(:log :a) 2) (set-in @player (:log) 3)
                            (set-in @player '() 4) (set-in @player '(:m 1) 5)
                            (set-in @player (quote (:log 1)) 5) (set-in @player '(1 :a) 6)
                            (set-in @player '(x y) 7) (set-in ?self '(:log) 8) (success)))
(event e2 :on-turn (effects (queue @e1 1) (move @player @room) (success)))
(event e3 :location @room :on-turn (if (:open @player) (success) (dequeue @e2)))
""",
    ),
    (
        "expressions: maps, quasiquote and nested forms",
        HEAD
        + """
(object @player :location @room :properties (:n 1 :m {:k 2}))
(object @thing :location @room
  :behaviors (
    :a (fn () (effects (narrate (str {:x (:n @player) :y (held? @thing)})) (set @thing :q {:z (:n @thing)}) (success)))
    :b (fn () (let ((?v (:n @player))) (effects (set @thing :v ?v) (inc @thing :v ?v) (success))))
    :c (fn () (effects (inc @thing n) (dec @thing :n (:n @player)) (inc @thing "s") (inc ?self :c) (success)))
    :d (fn () (fn-call (set @thing :nested true)))
    :e (fn () `(effects (set @thing :quasi true)))
    :f (fn () (in-room? @player (loc @thing)))
    :g (fn () (loc))))
""",
    ),
    (
        "unreduced forms the walker sees: falsy event body, short arities",
        HEAD
        + """
(object @player :location @room)
(object @thing :location @room
  :behaviors (
    :a (fn () (effects (set @thing :x) (move @thing) (take) (queue) (dequeue) (inc @thing) (dec) (set-in @thing '(:a)) (expose) (success)))
    :b (fn () (effects (loc) (held?) (queued?) (in-room?) (= ?a) (= ?a @thing @player) (success)))))
(event nothing :on-turn ())
""",
    ),
    (
        "1 and true are one value, a string and an entity too",
        HEAD
        + """
(object @player :location @room)
(object @thing :location @room
  :behaviors (
    :a (fn () (effects (set @thing :v 1) (set @thing :v true) (set @thing :w true) (set @thing :w 1) (set @thing :w 0) (set @thing :w false) (success)))
    :b (fn () (effects (set @thing :s "@room") (set @thing :s @room) (move @thing "@room") (move @thing @room) (success)))))
""",
    ),
    (
        "a property named location, shared behaviors and defaults",
        HEAD
        + """
(def shared '(:look (fn () (effects (set ?self :seen true) (success)))))
(object @player :location @room)
(object @thing :location @room :properties (:location "here" :seen false) :behaviors shared)
(object @twin :location @room :properties (:seen false) :behaviors shared)
(default poke (effects (set @thing :poked true) (success)))
""",
    ),
]


def gen_effects(dirs: list[Path]) -> str:
    cases = []
    for name, source in EFFECT_CASES:
        world = parse_grue(source)
        cases.append(
            {"name": name, "source": source, "effects": dump_effects(analyze_effects(world))}
        )
    write_json(OUT / "effects" / "cases.json", cases)
    for d in dirs:
        write_json(
            OUT / "effects" / f"{d.name}.json",
            dump_effects(analyze_effects(load_grue(d))),
        )
    return f"effects: {len(cases)} cases, {len(dirs)} games"


# --- requires ---------------------------------------------------------------


class OrderedSet:
    """The part of ``set`` the analyzers use, in insertion order."""

    def __init__(self, items=()):
        self._d = dict.fromkeys(items)

    def add(self, item):
        self._d[item] = None

    def update(self, items):
        for item in items:
            self._d[item] = None

    def discard(self, item):
        self._d.pop(item, None)

    def copy(self):
        return OrderedSet(self._d)

    def __contains__(self, item):
        return item in self._d

    def __iter__(self):
        return iter(self._d)

    def __len__(self):
        return len(self._d)


def _doors_in_room_order(world) -> list[str]:
    doors: dict[str, None] = {}
    for room in world.rooms.values():
        for exit_info in room.exits:
            if hasattr(exit_info, "via") and exit_info.via:
                doors[exit_info.via] = None
    return list(doors)


def install_deterministic_order() -> None:
    """Make Python's iteration over behaviors and doors insertion-ordered."""

    def add_modify_values(self, state, behavior, target_values):
        self.all_state.add(state)
        self.modifies.setdefault(state, OrderedSet()).add(behavior)
        self.modifies_to.setdefault(state, {}).setdefault(behavior, set()).update(
            target_values
        )

    def add_modify(self, state, behavior, target_value=None):
        add_modify_values(self, state, behavior, [target_value])

    effects.EffectAnalysis.add_modify_values = add_modify_values
    effects.EffectAnalysis.add_modify = add_modify

    def collect_navigation_dependencies(self):
        runtime_go = BehaviorRef("runtime", "go")
        for door_name in _doors_in_room_order(self.world):
            if door_name in self.world.objects:
                door = self.world.objects[door_name]
                if hasattr(door, "behaviors") and door.behaviors:
                    for behavior in door.behaviors:
                        if behavior.verb == "through":
                            self._current_behavior = runtime_go
                            self._current_self = door_name
                            self._walk_expr(behavior.body)
                            self._current_self = None

    effects.EffectAnalyzer._collect_navigation_dependencies = (
        collect_navigation_dependencies
    )

    def extract_go_preconditions(self):
        preconditions = []
        for door_name in _doors_in_room_order(self.world):
            if door_name in self.world.objects:
                door = self.world.objects[door_name]
                if hasattr(door, "behaviors") and door.behaviors:
                    for behavior in door.behaviors:
                        if behavior.verb == "through":
                            blocking = self._extract_blocking_conditions(behavior.body)
                            for condition, was_negated in blocking:
                                constraint = self._condition_to_constraint(
                                    condition, was_negated
                                )
                                if constraint is not None:
                                    preconditions.append(constraint)
        return preconditions

    backward.BackwardAnalyzer._extract_go_preconditions = extract_go_preconditions

    original = backward.BackwardAnalyzer._filter_modifiers_by_target

    def filter_modifiers_by_target(self, ref, target_value, modifiers, operator="="):
        result = original(self, ref, target_value, modifiers, operator)
        return [b for b in modifiers if b in result]

    backward.BackwardAnalyzer._filter_modifiers_by_target = filter_modifiers_by_target


def cval(v):
    return v  # None, bool, int, str are their own JSON


def cjson(c) -> list:
    return [path(c.ref), c.operator, cval(c.value)]


def dump_trees(world, fx) -> dict:
    """The victory and defeat trees, node by node, and what is derived from them."""
    initial = backward.BackwardAnalyzer(world, fx)._initial_state

    def tree_json(tree) -> dict:
        nodes = []
        for constraint, node in tree.all_nodes.items():
            nodes.append(
                {
                    "constraint": cjson(constraint),
                    "achievers": [
                        {
                            "behavior": behavior(a.behavior),
                            "preconditions": [cjson(p) for p in a.preconditions],
                        }
                        for a in node.achievers
                    ],
                    "is_initial": node.is_initial,
                    "is_constant": node.is_constant,
                    "children": [cjson(c) for c in node.children],
                }
            )
        return {
            "root": cjson(tree.root.constraint),
            "nodes": nodes,
            "satisfiable": tree.is_satisfiable(initial),
            "unsatisfied": [cjson(c) for c in tree.get_unsatisfied_leaves(initial)],
            "state_refs": sorted(path(r) for r in tree.get_all_state_refs()),
        }

    victory = backward.build_victory_constraints(world, fx)
    defeat = backward.build_defeat_constraints(world, fx)

    def refs(trees, abstract_held):
        return sorted(
            path(r) for r in backward.collect_constraint_refs(trees, abstract_held)
        )

    return {
        "victory": [tree_json(t) for t in victory],
        "defeat": [tree_json(t) for t in defeat],
        "refs": {
            "victory": [refs(victory, True), refs(victory, False)],
            "defeat": [refs(defeat, True), refs(defeat, False)],
        },
        "navigation": sorted(path(r) for r in backward.collect_navigation_refs(fx)),
        "initial": sorted(
            [k, v if isinstance(v, (type(None), bool, int, str)) else "<value>"]
            for k, v in initial.items()
            if isinstance(v, (type(None), bool, int, str))
        ),
    }


def run_requires(*args: str) -> dict:
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        status = cli.main(["requires", *args])
    return {"args": list(args), "stdout": out.getvalue(), "stderr": err.getvalue(), "status": status}


def pick(seq: list, n: int) -> list:
    """``n`` items spread evenly over ``seq``."""
    if len(seq) <= n:
        return list(seq)
    return [seq[i * len(seq) // n] for i in range(n)]


DOC_GOALS = {
    "testgame": ["@key@player"],
    "lurkinghorror": [
        "(= (:location @axe) @player)",
        "(= (:location @player) @lair)",
    ],
}

ERROR_GOALS = [
    "garbage",
    "(frob @a)",
    "(= (:location @a))",
    "(",
    ")",
    "   ",
    "(= 1 2)",
    "(= (:location x) y)",
    "(= (:prop @a) 1)",
    "(= (:prop @a 5) 1)",
    "(= (:location @a) (b))",
    "(= (:location @a) :open)",
    "(not)",
    "(and)",
    "(not (and))",
    "@a:b>=1.5",
    "@a:b=+7",
    "@a:b=1_0",
    '"str',
    "{",
    "(= (:location @a) @b) extra",
    "(= @player (:location @b))",
    "(foo)",
    "42",
    ":kw",
    "(:location @a)",
    "(= (:prop @a x) nil)",
    "(= (:count @a) 3)",
    "(>= (:count @a) 2)",
    "(< (:size @a) 5)",
    "queue:tick=TRUE",
    "queue:a b=true",
    "@a@b@c",
    "@a:=1",
    "#",
    ":",
    ": x",
    "-",
    "~",
    "@",
    "\\",
    "'",
    "`",
    ",",
    ",@",
    "}",
    "(}",
    "{)",
    "{:a}",
    "{:a 1}",
    "(= (:location @a) 'x)",
    "(= (:location @a) 99999999999999999999)",
    "(= (:n @a) -5)",
    "(= (:n @a) \"s\")",
    "(= (:n @a) \"it's\")",
    "(= (:location @a) @b)\n(extra)",
    "\"a\nb",
    "(= (:location @a) @b",
    "é",
    "(= (:location @é) @b)",
    "@é@b",
    "'(= (:location @a) @b)",
    "(not (frob))",
    "(and (= (:location @a) @b) (frob))",
]


def shorthand_value(v):
    if v is True:
        return "true"
    if v is False:
        return "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, str) and v and all(c.isalnum() or c in "_-@" for c in v):
        return v if not v.lstrip("+-").isdigit() and v.lower() not in ("true", "false", "nil", "none", "null") else None
    return None


def game_goals(world, fx) -> list[list[str]]:
    goals: list[list[str]] = [["--victory"], ["--victory", "-q"]]

    def to(goal: str, *extra: str):
        goals.append(["--to", goal, *extra])

    name = Path(world.name).name if world.name else ""
    for key, docs in DOC_GOALS.items():
        if key in (world.name or "").lower().replace(" ", ""):
            for g in docs:
                to(g)
    takeables = [n for n, o in world.objects.items() if o.properties.get("takeable")]
    holders = [
        n
        for n, o in world.objects.items()
        if o.properties.get("container") or o.properties.get("surface")
    ]
    rooms = list(world.rooms)
    for t in pick(takeables, 12):
        to(f"{t}@player")
    for t in pick(takeables, 4):
        for c in holders[:2]:
            to(f"{t}{c}")
    for t in pick(takeables, 4):
        for r in pick(rooms, 2):
            to(f"{t}{r}")
    for r in pick(rooms, 4):
        to(f"{world.player}{r}")
    # Properties the effect analysis says some behavior sets to a known value.
    candidates = []
    for ref, per in fx.modifies_to.items():
        if isinstance(ref, PropertyRef):
            values = set().union(*per.values())
            for v in sorted(values, key=jkey):
                sv = shorthand_value(v) if v is not None else None
                if sv is not None:
                    candidates.append(f"{ref.object}:{ref.property}={sv}")
    for g in pick(candidates, 16):
        to(g)
    counters = [
        (ref, world.objects[ref.object].properties[ref.property])
        for ref in fx.modifies
        if isinstance(ref, PropertyRef)
        and ref.object in world.objects
        and isinstance(world.objects[ref.object].properties.get(ref.property), int)
        and not isinstance(world.objects[ref.object].properties.get(ref.property), bool)
    ]
    for ref, init in pick(counters, 3):
        to(f"{ref.object}:{ref.property}>={init + 2}")
        to(f"{ref.object}:{ref.property}<={init}")
        to(f"{ref.object}:{ref.property}!={init}")
    events = list(world.events)
    for e in pick(events, 4):
        to(f"queue:{e}=true")
    for e in pick(events, 2):
        to(f"queue:{e}=false")
    if takeables:
        t = takeables[0]
        t2 = takeables[-1]
        to(f"(not (= (:location {t}) @player))")
        to(f"(and (= (:location {t}) @player) (not (= (:location {t2}) @player)))")
        to(f"(!= (:location {t}) @player)")
        to(f"(= (:location {t}) nil)")
        to(f"(= (:takeable {t}) true)")
        to(f"(= (:prop {t} takeable) false)")
        to(f"(= (:location {t}) @player)", "-q")
        for depth in ("0", "1", "3", "20"):
            to(f"{t}@player", "--max-depth", depth)
    for g in ERROR_GOALS:
        to(g)
    goals.append([])
    goals.append(["--victory", "--to", "x"])
    return goals


RHEAD = '(world :name "R" :player @player)\n(room @hall :description "Hall")\n(room @cave :description "Cave")\n'


def to(goal, *extra):
    return ["--to", goal, *extra]


# (name, source, goals as argument lists)
REQUIRES_CASES: list[tuple[str, str, list[list[str]]]] = [
    (
        "blocking conditions become preconditions",
        RHEAD
        + """
(object @player :location @hall)
(object @door :location @hall :properties (:locked true :open false)
  :behaviors (
    :open (fn ()
      (cond ((:locked ?self) (blocked "locked"))
            ((:open ?self) (blocked "already"))
            (true (effects (set ?self :open true) (success)))))
    :unlock (fn () (if (held? @key) (effects (set ?self :locked false) (success)) (blocked "no key")))))
(object @key :location @cave :properties (:takeable true))
""",
        [
            to("@door:open=true"),
            to("@door:locked=false"),
            to("(= (:open @door) true)"),
            to("@door:open=false"),
            to("@key@player"),
            to("@door:open=true", "--max-depth", "2"),
            ["--victory"],
        ],
    ),
    (
        "effect paths: cond, if, when and their negations",
        RHEAD
        + """
(object @player :location @hall)
(object @lever :location @hall :properties (:a false :b false :c false :out 0 :flag false :seen false))
(object @light :location @hall :properties (:on false))
(object @gem :location @hall :properties (:takeable true))
(object @panel :location @hall
  :behaviors (
    :push (fn ()
      (cond ((and (:a @lever) (not (:b @lever))) (effects (set @light :on true) (success)))
            ((not (:a @lever)) (effects (set @lever :flag true) (success)))
            ((held? @gem) (effects (set @lever :seen true) (success)))
            (true (effects (set @light :on false) (success)))))
    :pull (fn ()
      (if (not (:c @lever))
          (effects (set @lever :c true) (success))
          (if (and (:a @lever) (:b @lever)) (effects (set @lever :out 1) (success)) (effects (set @lever :out 2) (success)))))
    :twist (fn () (when (:a @lever) (set @lever :b true) (set @lever :seen true)))
    :wiggle (fn () (when (not (and (:a @lever) (:b @lever))) (set @light :on true)))))
""",
        [
            to("@light:on=true"),
            to("@light:on=false"),
            to("@lever:flag=true"),
            to("@lever:seen=true"),
            to("@lever:c=true"),
            to("@lever:out=1"),
            to("@lever:out=2"),
            to("@lever:out>=1"),
            to("@lever:b=true"),
            to("(not (= (:a @lever) true))"),
            to("(and (= (:on @light) true) (= (:c @lever) true))"),
        ],
    ),
    (
        "events: the implicit queued precondition and chains",
        RHEAD
        + """
(object @player :location @hall :properties (:comp 0))
(object @paper :location @hall :properties (:takeable true)
  :behaviors (:read (fn () (effects (queue @compulsion 2) (set @player :comp 1) (success)))))
(object @altar :location @cave
  :behaviors (:pray (fn () (if (queued? @compulsion) (effects (dequeue @compulsion) (success)) (blocked "no")))))
(event compulsion :location @hall
  :on-turn (cond ((= (:comp @player) 1) (effects (set @player :comp 2) (queue @compulsion 1) (success)))
                 (true (effects (set @player :comp 3) (success)))))
(event ghost :on-turn (effects (queue @ghost 1) (move @paper @cave) (success)))
""",
        [
            to("queue:compulsion=true"),
            to("queue:compulsion=false"),
            to("@player:comp=2"),
            to("@player:comp=3"),
            to("@player:comp>=2"),
            to("@paper@cave"),
            to("queue:ghost=true"),
            to("queue:nothing=true"),
        ],
    ),
    (
        "doors: runtime:go and :through behaviors",
        """
(world :name "Doors" :player @player)
(room @a :description "A" :exits ((north :to @b :via @gate) (east :to @c :via @hatch)))
(room @b :description "B" :exits ((south :to @a)))
(room @c :description "C")
(object @player :location @a)
(object @guard :location @b :properties (:asleep true))
(object @gate :location @a :properties (:locked true)
  :behaviors (
    :through (fn ()
      (cond ((:locked ?self) (blocked "locked"))
            ((= (loc @guard) @b) (blocked "guard"))
            (true (success))))
    :unlock (fn () (effects (set ?self :locked false) (success)))))
(object @hatch :location @a :properties (:open false)
  :behaviors (:through (fn () (if (not (:open ?self)) (blocked "shut") (success)))))
(object @lamp :location @a :properties (:takeable true))
""",
        [
            to("(= (:location @player) @b)"),
            to("@player@b"),
            to("@player@c"),
            to("@player@a"),
            to("@gate:locked=false"),
            to("@guard@a"),
            to("@lamp@b"),
            ["--victory"],
        ],
    ),
    (
        "engine actions: take, drop and put",
        RHEAD
        + """
(object @player :location @hall)
(object @case :location @hall :properties (:container true :open false)
  :behaviors (:open (fn () (effects (set ?self :open true) (success)))))
(object @shelf :location @cave :properties (:surface true))
(object @gem :location @hall :properties (:takeable true))
(object @ring :location @case :properties (:takeable true))
(object @statue :location @cave :properties (:takeable false))
(object @amulet :location @cave :properties (:takeable true)
  :behaviors (:take (fn () (if (:cursed ?self) (blocked "cursed") (effects (move ?self @player) (success))))))
(object @orb :location @player :properties (:takeable true))
(object @void :properties (:takeable true))
""",
        [
            to("@gem@player"),
            to("@gem@case"),
            to("@gem@shelf"),
            to("@gem@cave"),
            to("@gem@hall"),
            to("@ring@player"),
            to("@ring@hall"),
            to("@statue@player"),
            to("@amulet@player"),
            to("@orb@player"),
            to("@orb@hall"),
            to("@void@player"),
            to("@gem@nowhere"),
            to("(!= (:location @gem) @player)"),
            to("(= (:location @gem) nil)"),
        ],
    ),
    (
        "visibility: scenery, containers and held objects",
        RHEAD
        + """
(room @attic :description "Attic" :visible (@star @moon))
(object @player :location @hall)
(object @star :location nil :properties (:lit false)
  :behaviors (:wish (fn () (effects (set ?self :lit true) (success)))))
(object @moon :location @cave :properties (:phase 0)
  :behaviors (:watch (fn () (effects (inc ?self :phase) (success)))))
(object @chest :location @attic :properties (:container true))
(object @coin :location @chest :properties (:shiny false)
  :behaviors (:polish (fn () (effects (set ?self :shiny true) (success)))))
(object @pearl :location @player :properties (:shiny false)
  :behaviors (:polish (fn () (effects (set ?self :shiny true) (success)))))
(object @loop-a :location @loop-b :properties (:v false)
  :behaviors (:poke (fn () (effects (set ?self :v true) (success)))))
(object @loop-b :location @loop-a)
""",
        [
            to("@star:lit=true"),
            to("@moon:phase>=1"),
            to("@moon:phase>=3"),
            to("@coin:shiny=true"),
            to("@pearl:shiny=true"),
            to("@loop-a:v=true"),
        ],
    ),
    (
        "required arguments, ?self and takeable equality",
        RHEAD
        + """
(object @player :location @hall)
(object @axe :location @cave :properties (:takeable true))
(object @statue :location @hall :properties (:takeable false))
(object @tree :location @hall :properties (:cut false :chopped false)
  :behaviors (
    :cut (fn (?tool) (if (= ?tool @axe) (effects (set ?self :cut true) (success)) (blocked "no")))
    :chop (fn (?tool) (if (= @axe ?tool) (effects (set ?self :chopped true) (success)) (blocked "no")))
    :bless (fn (?tool) (if (= ?tool @statue) (effects (set ?self :cut true) (success)) (blocked "no")))
    :nope (fn (?tool) (if (not (= ?tool @axe)) (effects (set @tree :cut true) (success)) (blocked "no")))
    :self (fn (?tool) (if (= ?tool ?self) (effects (set ?self :chopped true) (success)) (blocked "no")))))
""",
        [
            to("@tree:cut=true"),
            to("@tree:chopped=true"),
            to("(= (:cut @tree) true)", "--max-depth", "1"),
            to("(= (:cut @tree) false)"),
        ],
    ),
    (
        "location comparisons, nil and inlined functions",
        RHEAD
        + """
(def LIMIT 2)
(object @player :location @hall :properties (:n 0))
(object @thing :location @hall :properties (:takeable true))
(object @plate :location @hall :properties (:pressed false :count 0)
  :behaviors (
    :press (fn () (if (at-hall? @thing) (effects (set ?self :pressed true) (success)) (blocked "not here")))
    :stamp (fn () (cond ((= (loc @thing) nil) (blocked "gone")) ((= (loc @thing) @cave) (effects (inc ?self :count) (success))) (true (success))))
    :recurse (fn () (effects (loop-it) (success)))
    :weird (fn () (if (= (loc @thing) ?x) (effects (set ?self :pressed true) (success)) (blocked "x")))))
(defn at-hall? (o) (= (loc ?o) @hall))
(defn loop-it () (if (> (:n @player) LIMIT) (set @plate :count 9) (loop-it)))
""",
        [
            to("@plate:pressed=true"),
            to("@plate:count>=1"),
            to("@plate:count=9"),
            to("(= (:location @thing) @cave)"),
            to("(= (:location @thing) nil)"),
        ],
    ),
    (
        "initial state, constants and unreachable values",
        RHEAD
        + """
(object @player :location @hall)
(object @box :location @hall :properties (:open false :weight 3 :label "red" :ref @hall :none nil :flag 0 :opts (a b)))
(object @gem :location @hall :properties (:takeable true))
(object @sealed :location @hall :properties (:locked true))
(object @opener :location @hall :properties (:done false)
  :behaviors (:open (fn () (effects (set @box :open true) (set @box :weight 5) (set @box :label "blue") (set @box :ref @cave) (set @box :none 1) (set @box :flag true) (success)))))
""",
        [
            to("@box:open=false"),
            to("@box:open=true"),
            to("@box:open=nil"),
            to("@box:weight=3"),
            to("@box:weight=5"),
            to("@box:weight>=3"),
            to("@box:weight<=3"),
            to("@box:weight>=9"),
            to("@box:label=red"),
            to("@box:label=blue"),
            to("@box:ref=@hall"),
            to("@box:ref=@cave"),
            to("@box:none=nil"),
            to("@box:none=1"),
            to("@box:none=false"),
            to("@box:flag=false"),
            to("@box:flag=true"),
            to("@box:opts=a"),
            to("@sealed:locked=false"),
            to("@sealed:locked=true"),
            to("@sealed:missing=true"),
            to("@ghost:x=true"),
            to("@gem@hall"),
            to("@gem@player"),
            to("@player@hall"),
            to("@player@cave"),
        ],
    ),
    (
        "victory with several constraints, and defeats",
        RHEAD
        + """
(object @player :location @hall :properties (:score 0 :dead false))
(object @crown :location @cave :properties (:takeable true :polished false))
(object @cloth :location @hall :properties (:takeable true)
  :behaviors (:rub (fn () (if (held? @crown) (effects (set @crown :polished true) (inc @player :score 5) (success)) (blocked "no")))))
(object @trap :location @cave :behaviors (:spring (fn () (effects (set @player :dead true) (success)))))
(victory :when (and (held? @crown) (:polished @crown) (>= (:score @player) 5) (= (loc @cloth) @hall) (not (:dead @player))))
(defeat dead :when (:dead @player))
(defeat lost :when (= (loc @crown) nil))
""",
        [
            ["--victory"],
            ["--victory", "-q"],
            to("@crown:polished=true"),
            to("@player:dead=true"),
            to("@player:score>=5"),
        ],
    ),
    (
        "victory comparisons in every shape",
        RHEAD
        + """
(object @player :location @hall :properties (:score 0 :done false))
(object @gem :location @hall :properties (:takeable true :n 3))
(object @fn-thing :location @hall)
(victory :when (and (= (:location @gem) @cave) (= @cave (loc @gem)) (> (:score @player) 1) (!= (:n @gem) 3) (< 2 (:score @player))
                    (:done @player) (held? @gem) (held? ?x) (= (:n @gem) "three") (= (:n @gem) :kw) (= (:n @gem) (:score @player))
                    (= (loc @gem) @hall) (= (loc @player) nil) (= (:n @gem) true) (= (:n @gem) false)
                    (or (:done @player)) (= (:n) 1) (= (loc) 1) (= (:n x) 1) (= 1 2) (:done) (:done @player extra)))
""",
        [["--victory"], to("@gem:n=3"), to("@gem:n>=3")],
    ),
    (
        "put needs held; drop; cycles",
        RHEAD
        + """
(object @player :location @hall)
(object @bin :location @hall :properties (:container true))
(object @bag :location @hall :properties (:container true :takeable true))
(object @leaf :location @hall :properties (:takeable true :dry false)
  :behaviors (:dry (fn () (if (held? @leaf) (effects (set ?self :dry true) (success)) (blocked "hold it")))))
""",
        [
            to("@leaf@bin"),
            to("@leaf@bag"),
            to("@bag@bin"),
            to("@bin@bag"),
            to("@leaf:dry=true"),
            to("@leaf@player", "--max-depth", "2"),
        ],
    ),
    (
        "no player and no name",
        """
(room @r :description "R")
(object @thing :location @r :properties (:takeable true :hot false)
  :behaviors (:cool (fn () (effects (set ?self :hot false) (success)))))
""",
        [
            to("@thing@player"),
            to("@thing:hot=false"),
            to("@thing@r"),
            ["--victory"],
        ],
    ),
    (
        "maps, quasiquote and odd bodies",
        RHEAD
        + """
(object @player :location @hall)
(object @gadget :location @hall :properties (:a false :b false :c false)
  :behaviors (
    :one (fn () (effects (narrate (str {:k (:a @gadget)})) (set @gadget :a true) (success)))
    :two (fn () (cond ((:a @gadget)) (true (effects (set @gadget :b true) (success)))))
    :three (fn () (cond (false-ish) (x y z) ((:a @gadget) (set @gadget :c true) (success))))
    :four (fn () (if (:a @gadget) (set @gadget :c true) ()))
    :five (fn () (when))
    :six (fn () (queue @tick 1))
    :seven (fn () (take @gadget))
    :eight (fn () (inc @gadget :c))
    :nine (fn () (set-in @gadget '(:c) 1))
    :ten (fn () (expose @gadget))))
(event tick :on-turn (success))
""",
        [
            to("@gadget:a=true"),
            to("@gadget:b=true"),
            to("@gadget:c=true"),
            to("queue:tick=true"),
            to("@gadget@player"),
            to("@gadget:known=true"),
        ],
    ),
]



def gen_requires(dirs: list[Path]) -> str:
    install_deterministic_order()

    real_load = cli.load_grue
    worlds: dict = {}

    def cached_load(p):
        if p not in worlds:
            worlds[p] = real_load(p)
        return worlds[p]

    analyses: dict = {}

    def cached_analyze(world):
        if id(world) not in analyses:
            analyses[id(world)] = analyze_effects(world)
        return analyses[id(world)]

    cli.load_grue = cached_load
    cli.analyze_effects = cached_analyze

    cases = []
    for name, source, goals in REQUIRES_CASES:
        with tempfile.TemporaryDirectory() as tmp:
            old = os.getcwd()
            os.chdir(tmp)
            try:
                # Every case is the file `case.grue`: do not reuse the last one.
                worlds.clear()
                analyses.clear()
                Path("case.grue").write_text(source, encoding="utf-8")
                runs = [run_requires(*g, "case.grue") for g in goals]
                world = real_load("case.grue")
                trees = dump_trees(world, analyze_effects(world))
            finally:
                os.chdir(old)
        cases.append({"name": name, "source": source, "runs": runs, "trees": trees})
    write_json(OUT / "requires" / "cases.json", cases)

    n_goals = sum(len(c["runs"]) for c in cases)
    os.chdir(ROOT)
    for d in dirs:
        rel = f"games/{d.name}"
        world = cached_load(rel)
        fx = cached_analyze(world)
        runs = [run_requires(*g, rel) for g in game_goals(world, fx)]
        n_goals += len(runs)
        write_json(
            OUT / "requires" / f"{d.name}.json",
            {"runs": runs, "trees": dump_trees(world, fx)},
        )
    return f"requires: {len(cases)} cases, {len(dirs)} games, {n_goals} goals"


def main() -> int:
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    dirs = game_dirs()
    for line in [gen_effects(dirs), gen_requires(dirs)]:
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
