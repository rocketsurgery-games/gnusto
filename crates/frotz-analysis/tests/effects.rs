//! Conformance for the effect analysis against Python's `frotz.effects`, and the
//! tests that pin it to the runtime's effect vocabulary.
//!
//! `tests/fixtures/effects/` (gitignored, written by
//! `scripts/frotz_analysis_fixtures.py`) holds `cases.json` (small worlds) and
//! `<game>.json` (every game): Python's analysis as canonical JSON. The Rust
//! analysis must produce the identical JSON.
//!
//! The drift guard that replaces `tests/frotz/test_effects_completeness.py` is
//! the compiler (every `match` over `MutationKind`, `Mutation` and
//! `EngineAction` in the crate has no `_` arm) plus [`every_mutation_agrees`]:
//! for every kind the source-level walker and `writes_of` on the evaluated value
//! must describe the same effect.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use frotz_analysis::{
    BehaviorRef, EffectAnalysis, EngineAction, StateRef, Val, ValueSet, analyze_effects, writes_of,
};
use grue::{Game, GrueWorld, MutationKind, Runtime, Value};
use serde_json::{Value as Json, json};

fn fixtures() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects");
    assert!(
        dir.is_dir(),
        "no fixtures: run `uv run python scripts/frotz_analysis_fixtures.py` (scripts/check does it)"
    );
    dir
}

fn read(path: &Path) -> Json {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

// --- the canonical JSON the fixture script writes ---------------------------

fn val_json(v: &Val) -> Json {
    match v {
        Val::Nil => Json::Null,
        Val::Bool(b) => json!(b),
        Val::Int(n) => json!(n),
        Val::Str(s) => json!(s),
        Val::Other => unreachable!("an analysis never holds an opaque value"),
    }
}

fn behavior_json(b: &BehaviorRef) -> Json {
    json!([b.object, b.verb])
}

/// Python sorts every set by the text of each element's JSON.
fn sorted_json(mut items: Vec<Json>) -> Json {
    items.sort_by_key(ToString::to_string);
    Json::Array(items)
}

fn by_path<'a, V: 'a>(
    table: impl Iterator<Item = (&'a StateRef, &'a V)>,
    f: impl Fn(&V) -> Json,
) -> Json {
    let mut rows: Vec<(String, Json)> = table.map(|(r, v)| (r.path(), f(v))).collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    Json::Array(rows.into_iter().map(|(p, v)| json!([p, v])).collect())
}

fn behaviors<'a>(bs: impl Iterator<Item = &'a BehaviorRef>) -> Json {
    sorted_json(bs.map(behavior_json).collect())
}

fn dump(fx: &EffectAnalysis) -> Json {
    let mut all_state: Vec<String> = fx.all_state.iter().map(StateRef::path).collect();
    all_state.sort();
    let mut constants: Vec<String> = fx.constants.iter().map(StateRef::path).collect();
    constants.sort();
    json!({
        "all_state": all_state,
        "constants": constants,
        "modifies": by_path(fx.modifies.iter(), |bs| behaviors(bs.iter())),
        "modifies_to": by_path(fx.modifies_to.iter(), |per| {
            sorted_json(
                per.iter()
                    .map(|(b, vals)| {
                        json!([behavior_json(b), sorted_json(vals.iter().map(val_json).collect())])
                    })
                    .collect(),
            )
        }),
        "reads": by_path(fx.reads.iter(), |bs| behaviors(bs.iter())),
        "required_args": sorted_json(
            fx.required_args
                .iter()
                .map(|(b, names)| {
                    let mut names: Vec<&String> = names.iter().collect();
                    names.sort();
                    json!([behavior_json(b), names])
                })
                .collect(),
        ),
        "summary": fx.summary(),
    })
}

fn world(source: &str) -> GrueWorld {
    grue::parse_sources(&[("case.grue", source)]).unwrap()
}

/// The first difference between two dumps, by section.
fn diff(label: &str, got: &Json, want: &Json) -> Option<String> {
    if got == want {
        return None;
    }
    for key in [
        "all_state",
        "constants",
        "modifies",
        "modifies_to",
        "reads",
        "required_args",
        "summary",
    ] {
        if got[key] != want[key] {
            return Some(format!(
                "{label}: {key}\n rust:   {}\n python: {}",
                got[key], want[key]
            ));
        }
    }
    Some(format!("{label}: differs"))
}

#[test]
fn cases_match_python() {
    let cases = read(&fixtures().join("cases.json"));
    let cases = cases.as_array().unwrap();
    let mut failures = Vec::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let w = world(case["source"].as_str().unwrap());
        let got = dump(&analyze_effects(&w));
        failures.extend(diff(name, &got, &case["effects"]));
    }
    println!("{} effect cases compared", cases.len());
    assert!(
        failures.is_empty(),
        "effects differ:\n{}",
        failures.join("\n")
    );
}

#[test]
fn games_match_python() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files: Vec<_> = fs::read_dir(fixtures())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().is_some_and(|n| n != "cases.json"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    let mut failures = Vec::new();
    for path in &files {
        let game = path.file_stem().unwrap().to_string_lossy().into_owned();
        let w = grue::load_dir(root.join("games").join(&game)).unwrap();
        let got = dump(&analyze_effects(&w));
        failures.extend(diff(&game, &got, &read(path)));
    }
    println!("{} games compared", files.len());
    assert!(
        failures.is_empty(),
        "effects differ:\n{}",
        failures.join("\n")
    );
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
fn references_print_as_python_does() {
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
fn a_value_set_is_a_python_set() {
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
