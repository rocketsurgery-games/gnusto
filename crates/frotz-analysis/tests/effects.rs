//! The tests that pin the effect analysis to the runtime's effect vocabulary.
//!
//! The drift guard is the compiler (every `match` over `MutationKind`,
//! `Mutation` and `EngineAction` in the crate has no `_` arm) plus
//! [`every_mutation_agrees`]: for every kind the source-level walker and
//! `writes_of` on the evaluated value must describe the same effect.

use std::rc::Rc;

use frotz_analysis::{
    BehaviorRef, EngineAction, StateRef, Val, ValueSet, analyze_effects, writes_of,
};
use grue::{Game, GrueWorld, MutationKind, Runtime, Value};

fn world(source: &str) -> GrueWorld {
    grue::parse_sources(&[("case.grue", source)]).unwrap()
}

// --- the effect vocabulary --------------------------------------------------

/// A world with one entity of every sort a mutation can name.
const VOCAB_WORLD: &str = "
(world :name \"V\" :player @player)
(room @r :description \"R\")
(object @player :location @r)
(object @b :location @r)
(event ev :on-turn (success))
";

/// For every kind of mutation, a call that makes it, with the variants that
/// differ (an optional amount, a nil destination, each literal type).
fn samples(kind: MutationKind) -> &'static [&'static str] {
    match kind {
        MutationKind::Move => &["(move @a @b)", "(move @a nil)"],
        MutationKind::Take => &["(take @a)"],
        MutationKind::Set => &[
            "(set @a :p 5)",
            "(set @a :p true)",
            "(set @a :p \"s\")",
            "(set @a :p @b)",
            "(set @a :p :open)",
            "(set @a :p nil)",
        ],
        MutationKind::SetIn => &["(set-in @a '(:p :k) 1)"],
        MutationKind::Inc => &["(inc @a :p)", "(inc @a :p 2)"],
        MutationKind::Dec => &["(dec @a :p)", "(dec @a :p 2)"],
        MutationKind::Queue => &["(queue @ev 2)", "(queue @ev)"],
        MutationKind::Dequeue => &["(dequeue @ev)"],
        MutationKind::Expose => &["(expose @a)"],
    }
}

/// The walker (source text) and `writes_of` (the evaluated value) describe the
/// same effect for every call of every kind: the same one state written, the
/// same values, the same read.
#[test]
fn every_mutation_agrees() {
    let mut seen = Vec::new();
    let mut calls = 0;
    for kind in MutationKind::ALL {
        for sample in samples(kind) {
            let source = format!(
                "{VOCAB_WORLD}(object @a :location @r :behaviors (:poke (fn () (effects {sample} (success)))))"
            );
            let w = world(&source);
            let fx = analyze_effects(&w);
            let poke = BehaviorRef::new("@a", "poke");

            let game = Game::new(grue::load_sources(&[("case.grue", &source)]).unwrap()).unwrap();
            let mut rt = Runtime::new(Rc::new(game)).unwrap();
            let interp = rt.interp();
            let Value::Effect(effect) = interp.eval_source(sample).unwrap() else {
                panic!("{sample}: not an effect");
            };
            let grue::Effect::Mutation(m) = &*effect else {
                panic!("{sample}: not a mutation");
            };
            assert_eq!(m.kind(), kind, "{sample}");
            seen.push(kind);
            let want = writes_of(m, interp.names());

            // The only state `poke` modifies is the one written, to those values.
            let modified: Vec<&StateRef> = fx
                .modifies
                .iter()
                .filter(|(_, bs)| bs.contains(&poke))
                .map(|(s, _)| s)
                .collect();
            assert_eq!(modified, [&want.state], "{sample}");
            let mut expected = ValueSet::default();
            expected.extend(want.targets.clone());
            assert_eq!(fx.modifies_to[&want.state][&poke], expected, "{sample}");
            let read = fx
                .reads
                .get(&want.state)
                .is_some_and(|bs| bs.contains(&poke));
            assert_eq!(read, want.reads, "{sample}");
            calls += 1;
        }
    }
    for kind in MutationKind::ALL {
        assert!(seen.contains(&kind), "no sample for {kind:?}");
    }
    println!("{calls} mutation calls agree");
}

/// The engine's four default actions each leave their `runtime:` behavior in the
/// analysis of a world that has something for it to act on.
#[test]
fn every_engine_action_is_modeled() {
    let w = world(
        "(world :name \"E\" :player @player)
         (room @a :description \"A\" :exits ((north :to @b)))
         (room @b :description \"B\")
         (object @player :location @a)
         (object @chest :location @a :properties (:container true))
         (object @gem :location @a :properties (:takeable true))",
    );
    let fx = analyze_effects(&w);
    for action in EngineAction::ALL {
        let behavior = action.behavior();
        assert_eq!(behavior, BehaviorRef::new("runtime", action.as_str()));
        let acts_on = |state: &StateRef| {
            fx.modifies
                .get(state)
                .is_some_and(|bs| bs.contains(&behavior))
        };
        let state = match action {
            EngineAction::Go => StateRef::location("@player"),
            EngineAction::Take | EngineAction::Drop | EngineAction::Put => {
                StateRef::location("@gem")
            }
        };
        assert!(acts_on(&state), "{action:?} does not modify {state}");
    }
    let gem = StateRef::location("@gem");
    let put = &fx.modifies_to[&gem][&EngineAction::Put.behavior()];
    assert_eq!(put.iter().collect::<Vec<_>>(), [&Val::str("@chest")]);
    assert!(fx.modifies_to[&gem][&EngineAction::Drop.behavior()].has_unknown());
}

#[test]
fn references_print_as_paths_and_labels() {
    assert_eq!(
        StateRef::property("@door", "locked").to_string(),
        "@door:locked"
    );
    assert_eq!(StateRef::location("@key").to_string(), "@key:location");
    assert_eq!(StateRef::queue("tick").to_string(), "queue:tick");
    assert_eq!(StateRef::held("@key").to_string(), "@key:held");
    assert_eq!(
        StateRef::property("@door", "locked").path(),
        "prop(@door,locked)"
    );
    assert_eq!(StateRef::location("@key").path(), "loc(@key)");
    assert_eq!(StateRef::queue("tick").path(), "queue(tick)");
    assert_eq!(StateRef::held("@key").path(), "held(@key)");
    assert_eq!(BehaviorRef::new("runtime", "go").to_string(), "runtime:go");
}

#[test]
fn a_value_set_merges_equal_values_across_types() {
    let mut s = ValueSet::default();
    s.extend([
        Val::Int(1),
        Val::Bool(true),
        Val::Bool(false),
        Val::Int(0),
        Val::Nil,
    ]);
    assert_eq!(
        s.iter().collect::<Vec<_>>(),
        [&Val::Int(1), &Val::Bool(false), &Val::Nil]
    );
    assert!(s.has_unknown());
    assert!(!Val::str("a").py_eq(&Val::Nil));
    assert_eq!(Val::Bool(true).to_string(), "True");
    assert_eq!(Val::Nil.to_string(), "None");
}
