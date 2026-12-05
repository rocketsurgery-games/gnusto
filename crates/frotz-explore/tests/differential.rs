//! Differential-test harness and corpus (comparison mode A: multi-goal
//! reachability). A port of `tests/frotz/test_differential.py`.
//!
//! Three things are asserted here:
//!
//! 1. **Anchors**: the kernel's answer key matches the hand-verified facts on
//!    every corpus game (pins the concrete truth independently of the kernel,
//!    so a kernel regression is caught).
//! 2. **Self-differential**: the kernel agrees with itself on every atom of
//!    every game (validates the harness plumbing and the kernel's
//!    determinism).
//! 3. **Teeth**: a deliberately wrong analysis is *caught*: a false NO is
//!    flagged unsound, an over-approximation imprecise but sound. Without this,
//!    "the layer agrees with the kernel" would be an untested claim.

use std::rc::Rc;

use frotz_explore::corpus::{CorpusGame, Fact, corpus};
use frotz_explore::{
    Analysis, Answer, Atom, KernelAnalysis, differential, kernel_report, static_atoms,
};
use grue::{Game, GrueError};

fn game(name: &str) -> CorpusGame {
    corpus().into_iter().find(|g| g.name == name).unwrap()
}

#[test]
fn kernel_matches_hand_verified_anchors() {
    for g in corpus() {
        let game = g.game();
        let report = kernel_report(g.name, &game, 100_000).unwrap();
        assert!(!report.hit_limit, "{} exceeded the concrete kernel", g.name);
        assert_eq!(report.goal_reachable, g.goal_reachable, "{}", g.name);
        for (fact, expected) in &g.anchors {
            let atom = fact.atom(&game);
            assert_eq!(
                report.answers.get(&atom),
                Some(&Some(*expected)),
                "{}: {} expected {expected}",
                g.name,
                atom.render(&game)
            );
        }
    }
}

#[test]
fn self_differential_agrees_everywhere() {
    for g in corpus() {
        let game = g.game();
        let result = differential(
            g.name,
            &game,
            &KernelAnalysis::default(),
            &KernelAnalysis::default(),
        )
        .unwrap();
        assert!(result.ok(), "{}", result.render(&game));
        assert_eq!(result.agreements(), result.n_atoms);
    }
}

// --- The harness must catch a wrong layer ---

/// A mock analysis: the kernel's answers, with chosen atoms forced to a value.
/// Stands in for a buggy abstraction layer so we can prove the differential
/// detects it.
struct Mislabel {
    force: Vec<(Atom, Option<bool>)>,
}

impl Analysis for Mislabel {
    fn name(&self) -> &str {
        "mislabel"
    }

    fn reachable(&self, game: &Rc<Game>, atoms: &[Atom]) -> Result<Answer, GrueError> {
        let mut answer = KernelAnalysis::default().reachable(game, atoms)?;
        for (atom, value) in &self.force {
            if let Some(slot) = answer.get_mut(atom) {
                *slot = *value;
            }
        }
        Ok(answer)
    }
}

#[test]
fn harness_flags_a_false_no_as_unsound() {
    // Claim a genuinely reachable atom (the gem, in the solvable Mini) is
    // unreachable: the exact "over-collapsed, lost a state" failure mode.
    let game = game("mini").game();
    let gem = Fact::Held("@gem").atom(&game);
    let bad = Mislabel {
        force: vec![(gem.clone(), Some(false))],
    };
    let result = differential("mini", &game, &KernelAnalysis::default(), &bad).unwrap();
    assert!(!result.ok());
    assert!(!result.sound(), "a false NO is a soundness violation");
    assert!(
        result
            .disagreements
            .iter()
            .any(|d| d.atom == gem && d.unsound())
    );
    assert!(
        result
            .render(&game)
            .contains("[UNSOUND] held?(@gem): ref=true cand=false")
    );
}

#[test]
fn harness_flags_over_approximation_as_imprecise_but_sound() {
    // Claim an unreachable atom (the gem, behind the never-opening sealed
    // door) IS reachable: an over-approximation, not exact, but no false NO.
    let game = game("sealed").game();
    let over = Mislabel {
        force: vec![(Fact::Held("@gem").atom(&game), Some(true))],
    };
    let result = differential("sealed", &game, &KernelAnalysis::default(), &over).unwrap();
    assert!(!result.ok(), "disagrees on that atom...");
    assert!(result.sound(), "...but commits no false NO");
    assert!(result.unsound().is_empty());
}

#[test]
fn unknown_agrees_only_with_unknown() {
    let game = game("mini").game();
    let gem = Fact::Held("@gem").atom(&game);
    let shrug = Mislabel {
        force: vec![(gem, None)],
    };
    let result = differential("mini", &game, &KernelAnalysis::default(), &shrug).unwrap();
    assert_eq!(result.disagreements.len(), 1);
    assert!(result.sound());
}

#[test]
fn static_atoms_has_both_reachable_and_unreachable() {
    // Mode A only has teeth if the probe set contains real NOs as well as
    // YESes.
    let game = game("mini").game();
    let report = kernel_report("mini", &game, 100_000).unwrap();
    let values: Vec<_> = report.answers.values().collect();
    assert!(values.contains(&&Some(true)) && values.contains(&&Some(false)));
    assert_eq!(static_atoms(&game).len(), report.answers.len());
}

#[test]
fn capped_search_answers_unknown_not_no() {
    // A cap makes an unobserved atom unknown: an incomplete search never
    // claims unreachability.
    let game = game("mini").game();
    let report = kernel_report("mini", &game, 3).unwrap();
    assert!(report.hit_limit);
    assert!(report.answers.values().all(|v| *v != Some(false)));
    assert!(report.answers.values().any(Option::is_none));
}
