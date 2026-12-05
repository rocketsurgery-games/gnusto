//! Differential-test harness: the kernel against an abstraction layer
//! (comparison mode A).
//!
//! A port of `src/frotz/differential.py`. The methodology
//! (`docs/design/state-graph-kernel.md` section 5): every abstraction layer
//! must, on games small enough to enumerate concretely, agree with the
//! concrete reference kernel on the property in question. This module is the
//! machinery that checks that agreement.
//!
//! **Comparison mode A is multi-goal reachability.** Instead of probing a
//! single victory goal, we derive a whole *set* of candidate goal atoms from
//! the game (every object location and every boolean property assignment,
//! [`static_atoms`]) and ask, for each, "is a state satisfying this atom
//! reachable?". The kernel's answers form the **answer key**; a layer is
//! sound-and-exact iff it reproduces that key. Probing many atoms (not just
//! victory) is what catches an abstraction that over-collapses non-bisimilar
//! states: some probed atom will separate them even when victory does not.
//!
//! An [`Analysis`] is anything that, given a game and a set of atoms, labels
//! each `Some(true)` (reachable), `Some(false)` (provably unreachable) or
//! `None` (unknown: its search was incomplete). The kernel is one such
//! analysis ([`KernelAnalysis`]); future layers are others. [`differential`]
//! runs two analyses over the same atoms and reports where they differ,
//! distinguishing a *soundness violation* (the candidate says unreachable
//! where the reference says reachable: a false NO) from mere *imprecision*
//! (the candidate over-approximates, which an over-approximating layer may).

use std::fmt::Write as _;
use std::rc::Rc;

use grue::{Game, GrueError, Name, Value};
use grue_syntax::ExprKind;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::kernel::{StateGraph, explore, has_flag};

// === Goal atoms ===============================================================

/// A single-variable goal predicate: one state variable equals one value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Atom {
    /// `obj` is located at `at`: a room, the player (held), a container, or
    /// `None` for limbo.
    Loc {
        /// The entity.
        obj: Name,
        /// Where it is.
        at: Option<Name>,
    },
    /// `obj`'s property `slot` equals `value`.
    Prop {
        /// The entity.
        obj: Name,
        /// The property.
        slot: Name,
        /// Its value.
        value: Value,
    },
}

impl Atom {
    /// `obj` is held by `player`.
    #[must_use]
    pub fn held(player: Name, obj: Name) -> Atom {
        Atom::Loc {
            obj,
            at: Some(player),
        }
    }

    /// `obj` is at `at`.
    #[must_use]
    pub fn loc(obj: Name, at: Option<Name>) -> Atom {
        Atom::Loc { obj, at }
    }

    /// `obj`'s property `slot` is the boolean `value`.
    #[must_use]
    pub fn prop_bool(obj: Name, slot: Name, value: bool) -> Atom {
        Atom::Prop {
            obj,
            slot,
            value: Value::Bool(value),
        }
    }

    /// The atom as text: `held?(@gem)`, `loc(@gem)=@hall`, `:open(@door)=true`.
    #[must_use]
    pub fn render(&self, game: &Game) -> String {
        let names = game.names();
        match self {
            Atom::Loc { obj, at } if *at == Some(game.player()) => {
                format!("held?({})", names.resolve(*obj))
            }
            Atom::Loc { obj, at } => {
                format!(
                    "loc({})={}",
                    names.resolve(*obj),
                    at.map_or("nil", |a| names.resolve(a))
                )
            }
            Atom::Prop { obj, slot, value } => format!(
                ":{}({})={}",
                names.resolve(*slot),
                names.resolve(*obj),
                grue::display(value, names)
            ),
        }
    }
}

/// The candidate goal atoms probed for a game, derived statically and sorted
/// by their text.
///
/// Locations: every object at every plausible destination (rooms, the player,
/// every container or surface, and limbo); the player at every room.
/// Properties: every declared boolean property at both `true` and `false`.
/// This is a finite probe set that deliberately contains both reachable and
/// unreachable atoms (a room the player cannot get to, a flag that never
/// flips), so the differential has real NO answers to check, not only YESes.
///
/// Restricted to objects (the entities the kernel fingerprints with a
/// location); room properties are not probed. Numeric and enum property
/// domains are out of scope for mode A (they are the concern of the
/// value-domain layer): only booleans are enumerated, and only those written
/// as literals in the object's `:properties`.
#[must_use]
pub fn static_atoms(game: &Game) -> Vec<Atom> {
    let names = game.names();
    let player = game.player();
    let rooms: Vec<Name> = game
        .entities()
        .iter()
        .filter(|d| d.is_room)
        .map(|d| d.name)
        .collect();
    let mut dests: Vec<Option<Name>> = rooms.iter().copied().map(Some).collect();
    dests.push(Some(player));
    dests.extend(
        game.entities()
            .iter()
            .filter(|d| {
                !d.is_room && (has_flag(names, d, "container") || has_flag(names, d, "surface"))
            })
            .map(|d| Some(d.name)),
    );
    dests.push(None);

    let mut atoms: FxHashSet<Atom> = FxHashSet::default();
    for def in game.entities().iter().filter(|d| !d.is_room) {
        if def.name == player {
            for room in &rooms {
                atoms.insert(Atom::loc(def.name, Some(*room)));
            }
            continue;
        }
        for dest in &dests {
            if *dest != Some(def.name) {
                atoms.insert(Atom::loc(def.name, *dest));
            }
        }
    }
    for (name, object) in &game.world().objects {
        let Some(obj) = names.get(name) else {
            continue;
        };
        for (slot, expr) in &object.properties {
            if let (ExprKind::Bool(_), Some(slot)) = (&expr.kind, names.get(slot)) {
                atoms.insert(Atom::prop_bool(obj, slot, true));
                atoms.insert(Atom::prop_bool(obj, slot, false));
            }
        }
    }
    let mut atoms: Vec<(String, Atom)> = atoms.into_iter().map(|a| (a.render(game), a)).collect();
    atoms.sort_by(|a, b| a.0.cmp(&b.0));
    atoms.into_iter().map(|(_, a)| a).collect()
}

// === Analyses =================================================================

/// An answer maps each probed atom to `Some(true)` (reachable),
/// `Some(false)` (provably not), or `None` (unknown: the analysis did not
/// finish).
pub type Answer = FxHashMap<Atom, Option<bool>>;

/// Something that can label atoms by reachability.
pub trait Analysis {
    /// A short name for reports.
    fn name(&self) -> &str;

    /// Labels every atom of `atoms`; the answer has an entry for each.
    ///
    /// # Errors
    /// Whatever stops the analysis running the game.
    fn reachable(&self, game: &Rc<Game>, atoms: &[Atom]) -> Result<Answer, GrueError>;
}

/// Runs the concrete kernel and labels every atom by reachability.
///
/// An atom observed in some reached state is `Some(true)`. If the search hit
/// its cap, an *unobserved* atom is `None` (we cannot claim it is unreachable
/// from an incomplete search): soundness stays honest. Only when the search
/// ran to a fixpoint is an unobserved atom `Some(false)`.
///
/// # Errors
/// See [`explore`].
pub fn kernel_answers(
    game: &Rc<Game>,
    atoms: &[Atom],
    max_states: usize,
) -> Result<(StateGraph, Answer), GrueError> {
    let graph = explore(game, None, max_states)?;
    // An atom holds in some reached state iff it holds of some entity form of
    // some reached state, and every interned form belongs to one.
    let probes: FxHashSet<&Atom> = atoms.iter().collect();
    let mut observed: FxHashSet<Atom> = FxHashSet::default();
    for form in graph.table.forms() {
        let loc = Atom::loc(form.entity, form.location);
        if probes.contains(&loc) {
            observed.insert(loc);
        }
        for (slot, value) in &form.props {
            let prop = Atom::Prop {
                obj: form.entity,
                slot: *slot,
                value: value.clone(),
            };
            if probes.contains(&prop) {
                observed.insert(prop);
            }
        }
    }
    let answer = atoms
        .iter()
        .map(|a| {
            let verdict = if observed.contains(a) {
                Some(true)
            } else if graph.hit_limit {
                None
            } else {
                Some(false)
            };
            (a.clone(), verdict)
        })
        .collect();
    Ok((graph, answer))
}

/// The reference analysis: the concrete kernel itself.
#[derive(Clone, Debug)]
pub struct KernelAnalysis {
    /// The state cap.
    pub max_states: usize,
}

impl Default for KernelAnalysis {
    fn default() -> Self {
        KernelAnalysis {
            max_states: DEFAULT_MAX_STATES,
        }
    }
}

/// The kernel's default state cap.
pub const DEFAULT_MAX_STATES: usize = 100_000;

impl Analysis for KernelAnalysis {
    fn name(&self) -> &str {
        "kernel"
    }

    fn reachable(&self, game: &Rc<Game>, atoms: &[Atom]) -> Result<Answer, GrueError> {
        Ok(kernel_answers(game, atoms, self.max_states)?.1)
    }
}

// === Reports ==================================================================

/// One game's kernel results.
#[derive(Debug)]
pub struct GameReport {
    /// The game's name.
    pub name: String,
    /// How many states the search found.
    pub num_states: usize,
    /// The search stopped at its cap.
    pub hit_limit: bool,
    /// Some found state satisfies the victory condition.
    pub goal_reachable: bool,
    /// The kernel's answer for every probed atom.
    pub answers: Answer,
}

/// Runs the kernel on `game` over its [`static_atoms`].
///
/// # Errors
/// See [`explore`].
pub fn kernel_report(
    name: &str,
    game: &Rc<Game>,
    max_states: usize,
) -> Result<GameReport, GrueError> {
    let (graph, answers) = kernel_answers(game, &static_atoms(game), max_states)?;
    Ok(GameReport {
        name: name.to_owned(),
        num_states: graph.num_states(),
        hit_limit: graph.hit_limit,
        goal_reachable: graph.goal_reachable(),
        answers,
    })
}

/// A human-readable dump of one game's kernel answer key: the text the
/// conformance test compares byte for byte with Python's. At most `max_atoms`
/// atoms are listed per verdict (Python's default is 40).
#[must_use]
pub fn render_answer_key(rep: &GameReport, game: &Game, max_atoms: usize) -> String {
    let sorted = |verdict: Option<bool>| -> Vec<String> {
        let mut atoms: Vec<String> = rep
            .answers
            .iter()
            .filter(|(_, v)| **v == verdict)
            .map(|(a, _)| a.render(game))
            .collect();
        atoms.sort();
        atoms
    };
    let (yes, no, unk) = (sorted(Some(true)), sorted(Some(false)), sorted(None));
    let goal = if rep.goal_reachable {
        "REACHABLE"
    } else {
        "UNREACHABLE"
    };
    let cap = if rep.hit_limit { " (hit_limit)" } else { "" };
    let mut lines = vec![
        format!("=== {} ===", rep.name),
        format!("    states={}{cap}   victory={goal}", rep.num_states),
        format!(
            "    atoms={}  (reachable={} unreachable={} unknown={})",
            rep.answers.len(),
            yes.len(),
            no.len(),
            unk.len()
        ),
    ];
    for (label, atoms) in [("YES", &yes), (" NO", &no), ("  ?", &unk)] {
        for atom in atoms.iter().take(max_atoms) {
            lines.push(format!("      {label} {atom}"));
        }
        if atoms.len() > max_atoms {
            lines.push(format!(
                "      {label} ... (+{} more)",
                atoms.len() - max_atoms
            ));
        }
    }
    lines.join("\n")
}

// === Differential =============================================================

fn fmt_verdict(v: Option<bool>) -> &'static str {
    match v {
        None => "nil",
        Some(true) => "true",
        Some(false) => "false",
    }
}

/// One atom the two analyses label differently.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disagreement {
    /// The atom.
    pub atom: Atom,
    /// The reference's answer.
    pub reference: Option<bool>,
    /// The candidate's answer.
    pub candidate: Option<bool>,
}

impl Disagreement {
    /// A false NO: the candidate calls unreachable what the reference (the
    /// oracle) reached. This is the fatal class: the candidate *lost* a real
    /// state.
    #[must_use]
    pub fn unsound(&self) -> bool {
        self.reference == Some(true) && self.candidate == Some(false)
    }

    /// `[UNSOUND] held?(@gem): ref=true cand=false`.
    #[must_use]
    pub fn render(&self, game: &Game) -> String {
        let kind = if self.unsound() {
            "UNSOUND"
        } else {
            "imprecise"
        };
        format!(
            "[{kind}] {}: ref={} cand={}",
            self.atom.render(game),
            fmt_verdict(self.reference),
            fmt_verdict(self.candidate)
        )
    }
}

/// The result of comparing two analyses over one game's atoms.
#[derive(Clone, Debug)]
pub struct DiffResult {
    /// The game's name.
    pub game: String,
    /// How many atoms were compared.
    pub n_atoms: usize,
    /// The atoms the analyses label differently.
    pub disagreements: Vec<Disagreement>,
}

impl DiffResult {
    /// How many atoms the analyses agree on.
    #[must_use]
    pub fn agreements(&self) -> usize {
        self.n_atoms - self.disagreements.len()
    }

    /// The disagreements that are false NOs.
    #[must_use]
    pub fn unsound(&self) -> Vec<&Disagreement> {
        self.disagreements.iter().filter(|d| d.unsound()).collect()
    }

    /// No disagreement at all.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.disagreements.is_empty()
    }

    /// Sound even if imprecise: no false NOs.
    #[must_use]
    pub fn sound(&self) -> bool {
        self.unsound().is_empty()
    }

    /// The summary line and one line per disagreement, sorted by atom.
    #[must_use]
    pub fn render(&self, game: &Game) -> String {
        let unsound = self.unsound().len();
        let mut out = format!(
            "{}: {}/{} agree  ({unsound} unsound, {} imprecise)",
            self.game,
            self.agreements(),
            self.n_atoms,
            self.disagreements.len() - unsound
        );
        let mut lines: Vec<(String, String)> = self
            .disagreements
            .iter()
            .map(|d| (d.atom.render(game), d.render(game)))
            .collect();
        lines.sort();
        for (_, line) in lines {
            let _ = write!(out, "\n    {line}");
        }
        out
    }
}

/// Compares a candidate analysis against a reference over one game's atoms.
///
/// The reference is normally the kernel. A disagreement where the reference
/// reached an atom the candidate calls unreachable is a *soundness violation*
/// (false NO); the reverse is mere imprecision. An unknown answer agrees only
/// with an unknown answer.
///
/// # Errors
/// Whatever stops either analysis.
pub fn differential(
    name: &str,
    game: &Rc<Game>,
    reference: &dyn Analysis,
    candidate: &dyn Analysis,
) -> Result<DiffResult, GrueError> {
    let atoms = static_atoms(game);
    let ref_ans = reference.reachable(game, &atoms)?;
    let cand_ans = candidate.reachable(game, &atoms)?;
    let disagreements = atoms
        .iter()
        .filter_map(|a| {
            let (r, c) = (ref_ans[a], cand_ans[a]);
            (r != c).then(|| Disagreement {
                atom: a.clone(),
                reference: r,
                candidate: c,
            })
        })
        .collect();
    Ok(DiffResult {
        game: name.to_owned(),
        n_atoms: atoms.len(),
        disagreements,
    })
}
