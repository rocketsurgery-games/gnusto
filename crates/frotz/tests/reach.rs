//! `reach` against the kernel's answer keys.
//!
//! The kernel labels every static atom of a game reachable, unreachable or
//! unknown (cap hit). `reach` (one search per atom, stopping at the first
//! witness) must give the same answer for every atom, so on every atom the
//! kernel labels true or false `reach` agrees; and on a capped search `reach`
//! never says unreachable where the kernel says unknown. The corpus games
//! have hand-verified facts as well, which `reach` must reproduce. Run with
//! `--nocapture` for the counts.

use std::rc::Rc;

use frotz::goal::{Goal, ReachAnalysis, Verdict, reach};
use frotz_explore::corpus::corpus;
use frotz_explore::{Analysis, Atom, kernel_answers, static_atoms};
use grue::Game;

const CAP: usize = 100_000;

fn load(name: &str) -> Rc<Game> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../games")
        .join(name);
    Rc::new(Game::new(grue::load_dir(path).unwrap()).unwrap())
}

/// Tally of one comparison: atoms by kernel answer, and how many `reach`
/// matched.
#[derive(Default, Debug)]
struct Counts {
    atoms: usize,
    yes: usize,
    no: usize,
    unknown: usize,
    agree: usize,
}

fn compare(label: &str, game: &Rc<Game>, atoms: &[Atom], cap: usize, counts: &mut Counts) {
    let (_, kernel) = kernel_answers(game, atoms, cap).unwrap();
    let reached = ReachAnalysis { max_states: cap }
        .reachable(game, atoms)
        .unwrap();
    for atom in atoms {
        counts.atoms += 1;
        match kernel[atom] {
            Some(true) => counts.yes += 1,
            Some(false) => counts.no += 1,
            None => counts.unknown += 1,
        }
        // The soundness line: a capped search must never turn into a NO.
        assert!(
            !(kernel[atom].is_none() && reached[atom] == Some(false)),
            "{label}: {} is unknown to the kernel but reach says NO",
            atom.render(game)
        );
        assert_eq!(
            reached[atom],
            kernel[atom],
            "{label}: reach and the kernel disagree on {}",
            atom.render(game)
        );
        counts.agree += 1;
    }
}

#[test]
fn reach_agrees_with_the_kernel_on_the_corpus() {
    let mut counts = Counts::default();
    for g in corpus() {
        let game = g.game();
        let atoms = static_atoms(&game);
        compare(g.name, &game, &atoms, CAP, &mut counts);
        // The hand-verified anchors, through the public spec path.
        for (fact, expected) in &g.anchors {
            let goal = Goal::from_atom(&game, &fact.atom(&game)).unwrap();
            let found = reach(&game, &goal, CAP).unwrap();
            let want = if *expected {
                Verdict::Reachable
            } else {
                Verdict::Unreachable
            };
            assert_eq!(
                found.verdict,
                want,
                "{}: {}",
                g.name,
                fact.atom(&game).render(&game)
            );
        }
    }
    println!("corpus: {counts:?}");
    assert_eq!(counts.agree, counts.atoms);
    assert!(counts.yes > 0 && counts.no > 0);
    assert_eq!(counts.unknown, 0, "the corpus is fully enumerable");
}

#[test]
fn reach_agrees_with_the_kernel_on_mini() {
    let game = load("mini");
    let mut counts = Counts::default();
    compare("games/mini", &game, &static_atoms(&game), CAP, &mut counts);
    println!("mini: {counts:?}");
    assert_eq!(counts.agree, counts.atoms);
    assert!(counts.yes > 0 && counts.no > 0 && counts.unknown == 0);
}

/// A game the kernel cannot finish: both searches stop at the same cap, find
/// the same atoms, and say unknown, never NO, about the rest.
#[test]
fn reach_agrees_with_the_capped_kernel_on_testgame() {
    let game = load("testgame");
    let atoms = static_atoms(&game);
    let mut counts = Counts::default();
    compare("games/testgame", &game, &atoms, 300, &mut counts);
    println!("testgame (cap 300): {counts:?}");
    assert_eq!(counts.agree, counts.atoms);
    assert!(
        counts.unknown > 0,
        "the cap must bite for this to test anything"
    );
    assert!(counts.yes > 0);
}

/// Zork is far beyond the kernel; a sample of its 12,978 atoms at a small cap
/// still agrees atom for atom (found, or unknown, never NO).
#[test]
fn reach_agrees_with_the_capped_kernel_on_zork() {
    let game = load("zork1");
    let atoms = frotz::explore_cmds::sample(static_atoms(&game), 150);
    let mut counts = Counts::default();
    compare("games/zork1", &game, &atoms, 300, &mut counts);
    println!("zork1 (cap 300, 150 atoms sampled): {counts:?}");
    assert_eq!(counts.agree, 150);
    assert!(counts.unknown > 0 && counts.yes > 0);
}

/// The cap decides `Unknown`: the same goal is found with room to search, and
/// unknown without.
#[test]
fn a_capped_search_is_unknown_not_no() {
    let game = load("zork1");
    let goal = Goal::from_spec(&game, "@lamp@player").unwrap();
    let found = reach(&game, &goal, CAP).unwrap();
    assert_eq!(found.verdict, Verdict::Reachable);
    let steps = found.graph.path_to(found.goal_state.unwrap()).len();
    assert_eq!(steps, 6);
    let capped = reach(&game, &goal, 10).unwrap();
    assert_eq!(capped.verdict, Verdict::Unknown);
    assert!(capped.goal_state.is_none());
}

/// A goal on engine bookkeeping is searched, not projected away.
#[test]
fn bookkeeping_goals_are_not_projected_out() {
    let world = grue::load_sources(&[(
        "m.grue",
        r#"(world :name "M" :player @p)
(room @r :description "R" :properties (:lit true))
(object @p :location @r :properties (:moves 0 :score 0))
(object @rock :location @r :properties (:takeable true))"#,
    )])
    .unwrap();
    let game = Rc::new(Game::new(world).unwrap());
    let goal = Goal::from_spec(&game, "@p:moves>=3").unwrap();
    let found = reach(&game, &goal, 1000).unwrap();
    assert_eq!(found.verdict, Verdict::Reachable);
    assert_eq!(found.graph.path_to(found.goal_state.unwrap()).len(), 3);
    // Unreachable only in the sense that the space is infinite: unknown.
    let goal = Goal::from_spec(&game, "@p:moves>=1000000").unwrap();
    assert_eq!(reach(&game, &goal, 200).unwrap().verdict, Verdict::Unknown);
}

#[test]
fn specs_name_only_what_the_game_has() {
    let game = load("mini");
    for (spec, why) in [
        ("@gem@nowhere", "no entity @nowhere"),
        ("@nothing@player", "no entity @nothing"),
        ("@door:ajar=true", "declares no property :ajar"),
        ("queue:tick=true", "no event tick"),
    ] {
        let err = Goal::from_spec(&game, spec).unwrap_err();
        assert!(err.contains(why), "{spec}: {err}");
    }
    assert!(
        Goal::from_spec(&game, "(bogus")
            .unwrap_err()
            .starts_with("Cannot parse constraint")
    );
}

#[test]
fn queue_goals() {
    let world = grue::load_sources(&[(
        "q.grue",
        r#"(world :name "Q" :player @p)
(room @r :description "R" :properties (:lit true))
(object @p :location @r)
(object @bell :location @r :properties (:rung false)
  :behaviors (:ring (fn () (effects (queue @tick 2) (success)))))
(event tick :on-turn (effects (set @bell :rung true) (success)))"#,
    )])
    .unwrap();
    let game = Rc::new(Game::new(world).unwrap());
    for (spec, want) in [
        ("queue:tick=true", Verdict::Reachable),
        ("@bell:rung=true", Verdict::Reachable),
        (
            "(and (= (:rung @bell) true) (= (:location @bell) @r))",
            Verdict::Reachable,
        ),
        ("(= (:location @bell) @p)", Verdict::Unreachable),
    ] {
        let goal = Goal::from_spec(&game, spec).unwrap();
        assert_eq!(reach(&game, &goal, 1000).unwrap().verdict, want, "{spec}");
    }
}
