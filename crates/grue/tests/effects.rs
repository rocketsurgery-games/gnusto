//! Effect and outcome values beyond the conformance table: the typed shape of
//! what the constructors build, validation, and the closed vocabulary.

use std::thread;

use grue::{
    CONSTRUCTORS, Effect, EffectList, ErrorKind, Interp, MemoryWorld, Mutation, MutationKind,
    Outcome, Value, as_effect_list, load_sources, readable,
};

const WORLD: &str = r#"
(world :name "T" :player @me)
(room @hall :description "A hall.")
(object @me :location @hall)
(object @key :location @hall)
(object @door :location @hall)
(event alarm :on-turn (effects (success)))
"#;

/// Evaluates `src` in the small world and hands the value and the evaluator's
/// interner to `check`.
fn with<R>(src: &str, check: impl FnOnce(Result<Value, ErrorKind>, &Interp<'_>) -> R) -> R {
    let world = load_sources(&[("t.grue", WORLD)]).unwrap();
    let mut names = world.names.clone();
    let state = MemoryWorld::new(&world, &mut names);
    let mut interp = Interp::load(&world, &state, names).unwrap();
    let result = interp.eval_source(src).map_err(|e| e.kind);
    check(result, &interp)
}

fn list(src: &str) -> EffectList {
    with(src, |v, _| match v.unwrap() {
        Value::EffectList(l) => (*l).clone(),
        other => panic!("{src}: not an effect list: {other:?}"),
    })
}

fn kind(src: &str) -> ErrorKind {
    with(src, |v, _| v.expect_err(src))
}

#[test]
fn every_mutation_kind_is_a_constructor_and_round_trips_by_name() {
    for kind in MutationKind::ALL {
        assert!(CONSTRUCTORS.contains(&kind.as_str()), "{kind:?}");
        assert_eq!(MutationKind::from_name(kind.as_str()), Some(kind));
    }
    assert_eq!(MutationKind::ALL.len(), 9);
    assert_eq!(CONSTRUCTORS.len(), 21);
    assert_eq!(MutationKind::from_name("narrate"), None);
}

#[test]
fn mutations_are_typed() {
    let l = list(
        "(effects (move @key @me) (take @key) (set @key :n 5) (set-in @key '(:m :k) 1) \
         (inc @key :n) (dec @key :n 3) (queue @alarm 2) (queue @alarm) (dequeue @alarm) \
         (expose @door) (success))",
    );
    let kinds: Vec<MutationKind> = l.mutations().map(Mutation::kind).collect();
    assert_eq!(
        kinds,
        [
            MutationKind::Move,
            MutationKind::Take,
            MutationKind::Set,
            MutationKind::SetIn,
            MutationKind::Inc,
            MutationKind::Dec,
            MutationKind::Queue,
            MutationKind::Queue,
            MutationKind::Dequeue,
            MutationKind::Expose,
        ]
    );
    let mutations: Vec<&Mutation> = l.mutations().collect();
    assert!(matches!(mutations[4], Mutation::Inc { amount: None, .. }));
    assert!(matches!(
        mutations[5],
        Mutation::Dec {
            amount: Some(3),
            ..
        }
    ));
    assert!(matches!(
        mutations[6],
        Mutation::Queue {
            countdown: Some(2),
            ..
        }
    ));
    assert!(matches!(
        mutations[7],
        Mutation::Queue {
            countdown: None,
            ..
        }
    ));
    // `(queue @e nil)` is indefinite too.
    let l = list("(effects (queue @alarm nil) (success))");
    assert!(matches!(
        l.mutations().next(),
        Some(Mutation::Queue {
            countdown: None,
            ..
        })
    ));
}

#[test]
fn move_accepts_a_nil_destination() {
    let l = list("(effects (move @key nil) (success))");
    assert!(matches!(
        l.mutations().next(),
        Some(Mutation::Move { dest: None, .. })
    ));
    assert_eq!(kind("(move @key 5)"), ErrorKind::TypeError);
}

#[test]
fn an_effect_list_has_exactly_one_outcome_and_exposes_it() {
    let l = list("(effects (narrate \"a\") (blocked \"no\") (set @key :x 1))");
    assert!(matches!(l.outcome(), Outcome::Blocked { .. }));
    assert_eq!(l.items().len(), 3);
    assert_eq!(l.outputs().count(), 1);
    assert_eq!(kind("(effects (narrate \"a\"))"), ErrorKind::BadEffect);
    assert_eq!(kind("(effects (success) (default))"), ErrorKind::BadEffect);
    // The invariant holds for the type, not just for the evaluator.
    assert!(EffectList::validate(Vec::new()).is_err());
}

#[test]
fn a_body_may_be_a_bare_outcome() {
    with("(success \"ok\")", |v, _| {
        let list = as_effect_list(&v.unwrap()).expect("an outcome is an effect list");
        assert_eq!(list.items().len(), 1);
        assert!(matches!(list.outcome(), Outcome::Success { .. }));
    });
    // A lone mutation, a number, or nil is not an effect-list body.
    with("(move @key @me)", |v, _| {
        assert!(as_effect_list(&v.unwrap()).is_none());
    });
    with("5", |v, _| assert!(as_effect_list(&v.unwrap()).is_none()));
    with("nil", |v, _| assert!(as_effect_list(&v.unwrap()).is_none()));
}

#[test]
fn outcome_message_and_context_forms() {
    with(
        "(list (success \"m\" :context {:a 1}) (success :context {:a 1}) (default :context {:b 2}) (victory))",
        |v, interp| {
            let text = readable(&v.unwrap(), interp.names());
            assert_eq!(
                text,
                "((success \"m\" :context {:a 1}) (success :context {:a 1}) \
                 (default :context {:b 2}) (victory))"
            );
        },
    );
    assert_eq!(kind("(success 5)"), ErrorKind::TypeError);
    assert_eq!(kind("(success \"a\" \"b\")"), ErrorKind::Arity);
    assert_eq!(kind("(success \"a\" :context)"), ErrorKind::Arity);
    assert_eq!(kind("(success :other {})"), ErrorKind::Arity);
    assert_eq!(kind("(default \"x\")"), ErrorKind::Arity);
    assert_eq!(kind("(redirect :to)"), ErrorKind::Arity);
    assert_eq!(kind("(redirect @door \"open\")"), ErrorKind::TypeError);
    assert_eq!(kind("(redirect :to \"x\")"), ErrorKind::TypeError);
}

#[test]
fn set_in_needs_a_keyword_property_first() {
    assert_eq!(kind("(set-in @key '(1 2) 3)"), ErrorKind::TypeError);
    assert_eq!(kind("(set-in @key '() 3)"), ErrorKind::TypeError);
    // Later path keys may be any value (they index into maps and lists).
    with("(set-in @key '(:m 1 \"s\") 3)", |v, _| assert!(v.is_ok()));
}

#[test]
fn effects_are_values_that_compare_hash_and_nest() {
    with(
        "(let ((?e (move @key @me))) (list (= ?e (move @key @me)) (= (list ?e) (list (move @key @me))) \
         (= (effects ?e (success)) (effects (move @key @me) (success))) \
         (= (success) (success \"x\"))))",
        |v, interp| {
            assert_eq!(
                readable(&v.unwrap(), interp.names()),
                "(true true true false)"
            );
        },
    );
    // An effect works as a map key.
    with("(get {(success) 1} (success))", |v, interp| {
        assert_eq!(readable(&v.unwrap(), interp.names()), "1");
    });
    // An effect holds any value, a list of effects included.
    with("(set @key :x (list (move @key @me)))", |v, interp| {
        assert_eq!(
            readable(&v.unwrap(), interp.names()),
            "(set @key :x ((move @key @me)))"
        );
    });
}

#[test]
fn types_are_effect_and_outcome() {
    let ty = |src: &str| with(src, |v, _| v.unwrap().type_name());
    assert_eq!(ty("(move @key @me)"), "effect");
    assert_eq!(ty("(narrate \"x\")"), "effect");
    assert_eq!(ty("(success)"), "outcome");
    assert_eq!(ty("(redirect :to @hall)"), "outcome");
    assert_eq!(ty("(effects (success))"), "effect-list");
}

#[test]
fn constructors_are_functions_and_check_arity_everywhere() {
    // A constructor is a value like any builtin.
    with("(map success '(\"a\" \"b\"))", |v, interp| {
        assert_eq!(
            readable(&v.unwrap(), interp.names()),
            "((success \"a\") (success \"b\"))"
        );
    });
    assert_eq!(kind("(map move '(1))"), ErrorKind::Arity);
    assert_eq!(kind("(take)"), ErrorKind::Arity);
    assert_eq!(kind("(splash)"), ErrorKind::Arity);
    assert_eq!(kind("(splash @key \"a\" \"b\")"), ErrorKind::Arity);
    assert_eq!(kind("(inc @key)"), ErrorKind::Arity);
    assert_eq!(kind("(queue @alarm 1 2)"), ErrorKind::Arity);
    assert_eq!(kind("(queue @alarm \"x\")"), ErrorKind::TypeError);
}

#[test]
fn deeply_nested_effects_are_safe_to_compare_hash_print_and_drop() {
    thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let interp = Interp::bare();
            let names = interp.names();
            let (obj, prop) = (names.get("do").unwrap(), names.get("fn").unwrap());
            // (set @o :p (list (set @o :p (list ...)))), 50,000 levels, built twice.
            let nest = |depth: usize| {
                let mut v = Value::Nil;
                for _ in 0..depth {
                    let set = Effect::Mutation(Mutation::Set {
                        obj,
                        prop,
                        value: Value::list(vec![v]),
                    });
                    v = Value::from(set);
                }
                v
            };
            let (a, b) = (nest(50_000), nest(50_000));
            assert!(a == b);
            let map = grue::Map::new().assoc(a.clone(), Value::Int(1));
            assert_eq!(map.get(&b), Some(&Value::Int(1)));
            assert!(grue::readable(&a, names).len() > 50_000);
            drop((a, b, map));
        })
        .unwrap()
        .join()
        .unwrap();
}
