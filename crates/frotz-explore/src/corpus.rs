//! A corpus of tiny, hand-enumerable games for differential testing.
//!
//! A port of `tests/frotz/corpus.py`. Each [`CorpusGame`] is a small Grue
//! source plus a handful of *hand-verified* anchor facts (goal reachability and
//! specific atom reachabilities). The anchors pin down the concrete truth
//! independently of the kernel, so a kernel regression that silently redefined
//! "reachable" would fail them, and every abstraction layer is then
//! differential-tested against the kernel across the same corpus
//! ([`crate::differential`]).
//!
//! The corpus is seeded to exercise the essentials *and* the shapes that stress
//! each planned abstraction layer, so a layer can be checked the moment it
//! exists:
//!
//! * `mini` / `sealed`: movement plus a gated edge and a boolean gate; solvable
//!   versus permanently locked (a real NO).
//! * `combo`: a value-argument action (a combination lock); exercises the
//!   oracle's source-literal argument pool.
//! * `twoarg`: a two-argument behavior; exercises multi-argument cartesian
//!   enumeration.
//! * `counter`: a numeric counter gate; stresses value-domain / numeric-interval
//!   abstraction (layer 4.2).
//! * `oneway` / `oneway_ok`: an irreversible descent; stresses the
//!   reversibility/directionality quotient (layer 4.3). The soft-locked variant
//!   is a genuine unwinnable state the oracle must detect.
//! * `independent`: two order-independent takes; stresses partial-order
//!   reduction (commuting operators, layer 4.3).
//!
//! * `eventorder` (Rust only): two events whose firing order decides the
//!   outcome; stresses the fingerprint's queue order (`docs/grue-semantics.md`
//!   section 7, gnusto-4755).
//!
//! * `deathtrap` (Rust only): the only way to the crown leads through a
//!   defeat state, which ends the game (gnusto-cd92).
//!
//! The sources of the Python corpus are also written out by
//! `scripts/frotz_fixtures.py`, and the conformance test checks these copies
//! against Python's. `eventorder` is not in Python's corpus (Python is
//! frozen), see [`CorpusGame::in_python`].

use std::rc::Rc;

use grue::{Game, Name};

use crate::differential::Atom;

/// A fact about one game, named by text so it can be written before the game
/// is loaded.
#[derive(Clone, Copy, Debug)]
pub enum Fact {
    /// The object is held by the player.
    Held(&'static str),
    /// The object is at the entity (`None`: nowhere).
    Loc(&'static str, Option<&'static str>),
    /// The object's boolean property has the value.
    Prop(&'static str, &'static str, bool),
}

impl Fact {
    /// The fact as an [`Atom`] of `game`.
    ///
    /// # Panics
    /// If the game does not mention a name the fact uses.
    #[must_use]
    pub fn atom(&self, game: &Game) -> Atom {
        let name = |text: &str| -> Name {
            game.names()
                .get(text)
                .unwrap_or_else(|| panic!("the game has no {text}"))
        };
        match *self {
            Fact::Held(obj) => Atom::held(game.player(), name(obj)),
            Fact::Loc(obj, at) => Atom::loc(name(obj), at.map(name)),
            Fact::Prop(obj, slot, value) => Atom::prop_bool(name(obj), name(slot), value),
        }
    }
}

/// A tiny game with its hand-verified facts.
#[derive(Clone, Debug)]
pub struct CorpusGame {
    /// The game's name.
    pub name: &'static str,
    /// Its Grue source.
    pub source: String,
    /// Whether the victory condition is reachable.
    pub goal_reachable: bool,
    /// Atoms and whether each is reachable.
    pub anchors: Vec<(Fact, bool)>,
    /// Whether `tests/frotz/corpus.py` has this game too (its source is then
    /// checked against Python's). Python is frozen, so later games are Rust
    /// only.
    pub in_python: bool,
}

impl CorpusGame {
    /// Loads the game, with the runtime's default behaviors (`take`, `drop`,
    /// `put`, `go`) from `builtins.grue`, exactly as in real play.
    ///
    /// # Panics
    /// If the source does not load (a bug in the corpus).
    #[must_use]
    pub fn game(&self) -> Rc<Game> {
        let file = format!("{}.grue", self.name);
        let world = grue::load_sources(&[(file.as_str(), self.source.as_str())])
            .unwrap_or_else(|e| panic!("corpus game {}: {e}", self.name));
        Rc::new(Game::new(world).unwrap_or_else(|e| panic!("corpus game {}: {e}", self.name)))
    }
}

const MINI_TEMPLATE: &str = r#"
(world :name "Mini" :player @player)
(victory :when (held? @gem))
(room @cell :description "Cell" :properties (:lit true)
  :exits ((east :to @hall :via @door)))
(room @hall :description "Hall" :properties (:lit true)
  :exits ((west :to @cell :via @door)))
(object @player :location @cell)
(object @key :location @cell :properties (:takeable true))
(object @gem :location @hall :properties (:takeable true))
(object @door :location @cell :properties (:openable true :open false)
  :behaviors (
    :through (fn () (if (:open @door) (success)
                        (blocked "shut")))
    :open (fn ()
      (cond
        ((:open @door) (blocked "open"))
        {SOLVE}
        (true (blocked "locked"))))))
"#;

const ONEWAY_TEMPLATE: &str = r#"
(world :name "OneWay" :player @player)
(victory :when (:offered @altar))
(room @cliff :description "Cliff" :properties (:lit true)
  :exits ((down :to @cave)))
(room @cave :description "Cave" :properties (:lit true){CAVE_EXIT})
(object @player :location @cliff)
(object @altar :location @cliff :properties (:offered false)
  :behaviors (
    :offer (fn ()
      (if (held? @crystal)
        (effects (set @altar :offered true) (success))
        (blocked "need the crystal")))))
(object @crystal :location @cave :properties (:takeable true))
"#;

const COMBO: &str = r#"
(world :name "Combo" :player @player)
(victory :when (:unlocked @safe))
(room @vault :description "Vault" :properties (:lit true))
(object @player :location @vault)
(object @safe :location @vault :properties (:unlocked false)
  :behaviors (
    :enter-code (fn (?code)
      (if (= ?code "4271")
        (effects (set @safe :unlocked true) (success))
        (blocked "nope")))))
"#;

const TWOARG: &str = r#"
(world :name "TwoArg" :player @player)
(victory :when (:joined @panel))
(room @lab :description "Lab" :properties (:lit true))
(object @player :location @lab)
(object @wire :location @lab :properties (:takeable true))
(object @bulb :location @lab :properties (:takeable true))
(object @panel :location @lab :properties (:joined false)
  :behaviors (
    :connect (fn (?a ?b)
      (if (and (= ?a @wire) (= ?b @bulb))
        (effects (set @panel :joined true) (success))
        (blocked "no")))))
"#;

const COUNTER: &str = r#"
(world :name "Counter" :player @player)
(victory :when (:open @gate))
(room @start :description "Start" :properties (:lit true))
(object @player :location @start)
(object @gate :location @start :properties (:open false))
(object @lever :location @start :properties (:pulls 0)
  :behaviors (
    :pull (fn ()
      (if (>= (:pulls @lever) 3)
        (effects (set @gate :open true) (success))
        (effects (inc @lever :pulls) (success))))))
"#;

const INDEPENDENT: &str = r#"
(world :name "Independent" :player @player)
(victory :when (and (held? @coin) (held? @gem)))
(room @room :description "Room" :properties (:lit true))
(object @player :location @room)
(object @coin :location @room :properties (:takeable true))
(object @gem :location @room :properties (:takeable true))
"#;

// Two indefinite events and two levers that queue them. Pulling a lever
// queues its event, so the order of the pulls is the queue's order; the
// events do nothing until the machine is armed, which needs both pulled and
// locks the levers, so *nothing but queue order* tells the two pull orders
// apart. Then both fire in one turn: `ev-a` sets `:x`, `ev-b` toggles it, so
// `:x` ends false after a, b and true after b, a. A fingerprint that forgets
// the queue's order merges the two states after the second pull, keeps
// whichever the search met first (a, b: levers are enumerated by name), and
// answers NO to the victory that only b, a reaches.
const EVENTORDER: &str = r#"
(world :name "EventOrder" :player @player)
(victory :when (:x @machine))
(room @hall :description "Hall" :properties (:lit true))
(object @player :location @hall)
(object @lever-a :location @hall :properties (:pulled false)
  :behaviors (
    :pull (fn ()
      (if (:armed @machine)
        (blocked "stuck")
        (effects (set @lever-a :pulled true) (queue @ev-a) (success))))))
(object @lever-b :location @hall :properties (:pulled false)
  :behaviors (
    :pull (fn ()
      (if (:armed @machine)
        (blocked "stuck")
        (effects (set @lever-b :pulled true) (queue @ev-b) (success))))))
(object @machine :location @hall :properties (:armed false :x false)
  :behaviors (
    :arm (fn ()
      (if (and (:pulled @lever-a) (:pulled @lever-b) (not (:armed @machine)))
        (effects (set @machine :armed true) (success))
        (blocked "not wired")))))
(event ev-a
  :on-turn (if (:armed @machine)
    (effects (set @machine :x true) (dequeue @ev-a) (success))
    (success)))
(event ev-b
  :on-turn (if (:armed @machine)
    (effects (set @machine :x (not (:x @machine))) (dequeue @ev-b) (success))
    (success)))
"#;

// The only way to the crown is through the pit, and standing in the pit is a
// defeat: a dead player cannot walk on. A kernel that explores past defeat
// finds the crown (a false YES for "can the player win?").
const DEATHTRAP: &str = r#"
(world :name "Deathtrap" :player @player)
(victory :when (held? @crown))
(defeat fell :when (= (loc @player) @pit))
(room @ledge :description "Ledge" :properties (:lit true)
  :exits ((east :to @pit)))
(room @pit :description "Pit" :properties (:lit true)
  :exits ((east :to @vault)))
(room @vault :description "Vault" :properties (:lit true))
(object @player :location @ledge)
(object @crown :location @vault :properties (:takeable true))
"#;

/// The corpus, in a fixed order.
#[must_use]
pub fn corpus() -> Vec<CorpusGame> {
    use Fact::{Held, Loc, Prop};
    let mini_with = |solve: &str| MINI_TEMPLATE.replace("{SOLVE}", solve);
    let oneway_with = |cave_exit: &str| ONEWAY_TEMPLATE.replace("{CAVE_EXIT}", cave_exit);
    vec![
        // Movement + gate: solvable vs. sealed.
        CorpusGame {
            name: "mini",
            source: mini_with("((held? @key) (effects (set @door :open true) (success)))"),
            goal_reachable: true,
            anchors: vec![
                (Held("@gem"), true),
                (Held("@key"), true),
                (Loc("@player", Some("@hall")), true),
                (Prop("@door", "open", true), true),
            ],
            in_python: true,
        },
        CorpusGame {
            name: "sealed",
            // Nothing ever opens the door.
            source: mini_with(""),
            goal_reachable: false,
            anchors: vec![
                // Behind a door that never opens.
                (Held("@gem"), false),
                (Loc("@player", Some("@hall")), false),
                (Prop("@door", "open", true), false),
                // The key is still takeable.
                (Held("@key"), true),
            ],
            in_python: true,
        },
        // A value-argument action: a combination lock.
        CorpusGame {
            name: "combo",
            source: COMBO.to_owned(),
            goal_reachable: true,
            anchors: vec![
                (Prop("@safe", "unlocked", true), true),
                (Prop("@safe", "unlocked", false), true),
            ],
            in_python: true,
        },
        // A two-argument behavior.
        CorpusGame {
            name: "twoarg",
            source: TWOARG.to_owned(),
            goal_reachable: true,
            anchors: vec![(Prop("@panel", "joined", true), true)],
            in_python: true,
        },
        // A numeric counter gate (stresses value-domain abstraction, 4.2).
        CorpusGame {
            name: "counter",
            source: COUNTER.to_owned(),
            goal_reachable: true,
            anchors: vec![
                (Prop("@gate", "open", true), true),
                (Prop("@gate", "open", false), true),
            ],
            in_python: true,
        },
        // An irreversible descent (stresses the directionality quotient, 4.3).
        //
        // Descending to the cave is one-way. The crystal is in the cave; the
        // altar (which wins) is on the cliff. In the soft-locked variant there
        // is no way back up, so you can never hold the crystal AND be at the
        // altar: victory is genuinely unreachable, and the oracle must say so.
        CorpusGame {
            name: "oneway",
            // The cave is a dead end: no way back up.
            source: oneway_with(""),
            goal_reachable: false,
            anchors: vec![
                // Can never offer.
                (Prop("@altar", "offered", true), false),
                // But you CAN grab the crystal (then you are trapped).
                (Held("@crystal"), true),
                (Loc("@player", Some("@cave")), true),
            ],
            in_python: true,
        },
        CorpusGame {
            name: "oneway_ok",
            source: oneway_with("\n  :exits ((up :to @cliff))"),
            goal_reachable: true,
            anchors: vec![
                (Prop("@altar", "offered", true), true),
                (Held("@crystal"), true),
            ],
            in_python: true,
        },
        // Order-independent takes (stresses partial-order reduction, 4.3).
        CorpusGame {
            name: "independent",
            source: INDEPENDENT.to_owned(),
            goal_reachable: true,
            anchors: vec![(Held("@coin"), true), (Held("@gem"), true)],
            in_python: true,
        },
        // Two events whose firing order decides the outcome (Rust only).
        CorpusGame {
            name: "eventorder",
            source: EVENTORDER.to_owned(),
            goal_reachable: true,
            anchors: vec![
                // Only the pulls b, a make `:x` true; a, b leave it false.
                (Prop("@machine", "x", true), true),
                (Prop("@machine", "x", false), true),
                (Prop("@machine", "armed", true), true),
                (Prop("@lever-a", "pulled", true), true),
                (Prop("@lever-b", "pulled", true), true),
            ],
            in_python: false,
        },
        // A defeat on the only way to the victory (Rust only).
        CorpusGame {
            name: "deathtrap",
            source: DEATHTRAP.to_owned(),
            goal_reachable: false,
            anchors: vec![
                // The pit is reachable (and fatal)...
                (Loc("@player", Some("@pit")), true),
                // ...but nothing lies beyond it, for a dead player.
                (Loc("@player", Some("@vault")), false),
                (Held("@crown"), false),
                (Loc("@crown", Some("@vault")), true),
            ],
            in_python: false,
        },
    ]
}
