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
"""

import json
import shutil
import sys
from pathlib import Path

from frotz.effects import analyze_effects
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


def main() -> int:
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    dirs = game_dirs()
    for line in [gen_effects(dirs)]:
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
