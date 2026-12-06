//! Saves: the format's rules on small worlds, and save/load round trips on
//! the initial state of every game.

use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use grue::{
    Game, Runtime, SaveError, Value, canonical_json, dump_state, load_dir, load_sources, load_text,
    render_save, turn_map,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn runtime(src: &str) -> Runtime {
    let world = load_sources(&[("t.grue", src)]).unwrap();
    Runtime::new(Rc::new(Game::new(world).unwrap())).unwrap()
}

const WORLD: &str = r#"
(world :name "Test Game" :player @me :start-events (tick))
(room @hall :description "A hall." :properties (:lit true))
(room @vault :description "A vault.")
(object @me :location @hall :properties (:score 0 :moves 0))
(object @coin :location @vault :properties (:shiny true :tags '(:a "b") :empty {} :nothing nil))
(event tick :on-turn (effects (success)))
(event once :on-turn (effects (success)))
"#;

fn eval_setup(rt: &mut Runtime, src: &str) {
    let v = rt.interp().eval_source(&format!("(list {src})")).unwrap();
    rt.apply_setup(&v).unwrap();
}

#[test]
fn save_load_save_is_byte_identical_and_exact() {
    let mut rt = runtime(WORLD);
    eval_setup(
        &mut rt,
        r#"(set @coin :tags '(:a "b" 'sym @me nil (1 2) {:k "v"}))
           (set @coin :empty {})
           (set @coin :nothing "line\nbreak \"quoted\" é 日本")
           (set @me :score 9223372036854775807)
           (set @me :moves -9223372036854775808)
           (queue @once 3)"#,
    );
    let before = canonical_json(&dump_state(&rt));
    let text = render_save(&rt, &[], &[]).unwrap();
    let mut other = runtime(WORLD);
    let loaded = load_text(&mut other, &text).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    assert_eq!(canonical_json(&dump_state(&other)), before);
    assert_eq!(render_save(&other, &[], &[]).unwrap(), text);
    // The saved text is a function of the state alone.
    assert!(text.starts_with("; Grue save file\n(save\n  :version 2\n  :game \"Test Game\"\n"));
}

#[test]
fn history_and_summaries_round_trip() {
    let mut rt = runtime(WORLD);
    let turn = turn_map(
        "@hall",
        "look",
        &["look @hall".to_owned()],
        &["Done.".to_owned()],
        "narr \"x\"",
        rt.interp().names_mut(),
    );
    let text = render_save(&rt, &[turn], &["a summary".to_owned()]).unwrap();
    let mut other = runtime(WORLD);
    let loaded = load_text(&mut other, &text).unwrap();
    assert_eq!(loaded.history.len(), 1);
    assert_eq!(loaded.summaries, ["a summary"]);
    let history: Vec<Value> = loaded.history.iter().cloned().map(Value::Map).collect();
    assert_eq!(
        render_save(&other, &history, &loaded.summaries).unwrap(),
        text
    );
}

#[test]
fn a_function_or_effect_cannot_be_saved() {
    let mut rt = runtime(WORLD);
    for bad in ["(fn () 1)", "(success)"] {
        // A property can hold any value, so the engine lets these in.
        let list = rt
            .interp()
            .eval_source(&format!("(effects (set @coin :shiny {bad}) (success))"))
            .unwrap();
        let Value::EffectList(list) = list else {
            panic!()
        };
        for m in list.mutations() {
            rt.apply_mutation(m).unwrap();
        }
        let err = render_save(&rt, &[], &[]).unwrap_err();
        assert!(matches!(err, SaveError::Invalid(_)), "{bad}");
    }
}

#[test]
fn a_bad_file_is_rejected_and_leaves_the_game_alone() {
    let mut rt = runtime(WORLD);
    eval_setup(&mut rt, "(move @coin @hall)");
    let coin = rt.interp().intern("@coin");
    let hall = rt.interp().intern("@hall");
    for bad in [
        "",
        "(save :version 1 :game \"x\" :objects () :queues ())",
        "(save :version 3 :game \"x\" :objects () :queues ())",
        "(save :game \"x\" :objects () :queues ())",
        "(save :version 2 :game \"x\" :objects ())",
        "(save :version 2 :game 5 :objects () :queues ())",
        "(save :version 2 :game \"x\" :objects () :queues () :extra 1)",
        "(save :version 2 :game \"x\" :objects () :queues () :version 2)",
        "(save :version 2 :game \"x\" :objects ((@coin :location 3 :properties {})) :queues ())",
        "(save :version 2 :game \"x\" :objects ((@coin :location nil :properties {\"a\" 1})) :queues ())",
        "(save :version 2 :game \"x\" :objects () :queues ((\"tick\" 1.5)))",
        "(save :version 2 :game \"x\" :objects () :queues ((\"tick\" 1) (\"tick\" 2)))",
        "(save :version 2 :game \"x\" :objects () :queues (\"tick\"))",
        "(save :version 2 :game \"x\" :objects ((@coin :location nil :properties {}) (@coin :location nil :properties {})) :queues ())",
        "(save :version 2 :game \"x\"",
        "(save) (save)",
        "(world)",
        "5",
    ] {
        assert!(
            matches!(load_text(&mut rt, bad), Err(SaveError::Invalid(_))),
            "accepted: {bad}"
        );
        assert_eq!(rt.object_location(coin), Some(hall), "touched by: {bad}");
    }
}

#[test]
fn unknown_things_and_other_games_are_warnings() {
    let mut rt = runtime(WORLD);
    let text = "(save :version 2 :game \"Other\" :objects ((@ghost :location nil :properties {})) \
                :queues ((\"nope\" 1) (\"once\" 2) (\"tick\" nil)))";
    let loaded = load_text(&mut rt, text).unwrap();
    assert_eq!(loaded.warnings.len(), 3, "{:?}", loaded.warnings);
    // The queue is exactly the saved one, in saved order.
    let queue: Vec<String> = rt
        .queue()
        .into_iter()
        .map(|(e, c)| format!("{}:{c:?}", rt.names().resolve(e)))
        .collect();
    assert_eq!(queue, ["@once:Some(2)", "@tick:None"]);
}

#[test]
fn files_use_the_slot_directory_and_survive_a_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let rt = runtime(WORLD);
    let path = grue::save_game(&rt, dir.path(), "my slot!", &[], &[]).unwrap();
    assert!(path.ends_with("Test Game/myslot.save.grue"), "{path:?}");
    let default = grue::save_game(&rt, dir.path(), "!!", &[], &[]).unwrap();
    assert!(default.ends_with("default.save.grue"));
    let mut other = runtime(WORLD);
    grue::load_game(&mut other, dir.path(), "myslot").unwrap();
    let missing = grue::load_game(&mut other, dir.path(), "nothing").unwrap_err();
    assert!(matches!(missing, SaveError::NotFound(_)));
    let saves = grue::list_saves(dir.path(), "Test Game").unwrap();
    assert_eq!(saves.len(), 2);
}

/// Every game's starting state saves, loads into a fresh runtime to the same
/// state, and saves again to the very same bytes.
#[test]
fn every_game_round_trips_through_a_save() {
    let mut checked = 0;
    for entry in fs::read_dir(root().join("games")).unwrap() {
        let dir = entry.unwrap().path();
        let has_grue = dir.is_dir()
            && fs::read_dir(&dir)
                .unwrap()
                .any(|e| e.unwrap().path().extension().is_some_and(|x| x == "grue"));
        if !has_grue {
            continue;
        }
        let game = Rc::new(Game::new(load_dir(&dir).unwrap()).unwrap());
        let rt = Runtime::new(game.clone()).unwrap();
        let text = render_save(&rt, &[], &[]).unwrap();
        let mut other = Runtime::new(game).unwrap();
        let loaded = load_text(&mut other, &text).unwrap();
        let name = dir.display();
        assert!(loaded.warnings.is_empty(), "{name}: {:?}", loaded.warnings);
        assert_eq!(
            canonical_json(&dump_state(&other)),
            canonical_json(&dump_state(&rt)),
            "{name}: the loaded state differs"
        );
        assert_eq!(
            render_save(&other, &[], &[]).unwrap(),
            text,
            "{name}: re-saved bytes differ"
        );
        checked += 1;
    }
    assert!(checked >= 4, "only {checked} games checked");
}

/// Which values are saved and which are a `SaveError`: the writer must agree
/// with this table on every one, and what it writes must read back as the same
/// value.
#[test]
fn the_writer_accepts_and_rejects_these_values() {
    use grue::Mutation;
    // (kind, text, saves)
    let cases: &[(&str, &str, bool)] = &[
        ("str", "a\tb", true),
        ("str", "a\rb", true),
        ("str", "a\u{0}b", true),
        ("str", "a\u{a0}b", true),
        ("str", "😀", true),
        ("str", "back\\slash", true),
        ("kw", "a b", false),
        ("kw", "a:b", false),
        ("kw", "", false),
        ("kw", "true", false),
        ("kw", "12", true),
        ("sym", "a(b", false),
        ("sym", "12", false),
        ("sym", "-", true),
        ("sym", "true", false),
        ("sym", "nil", false),
        ("sym", "@x", false),
        ("sym", "'x", false),
        ("sym", "a.b", false),
        ("sym", "a;b", false),
        ("sym", "a,b", false),
        ("sym", "a{b", false),
        ("sym", "a'b", false),
        ("sym", "-5x", true),
        ("sym", "99999999999999999999", false),
        ("sym", "é", true),
        ("ent", "x", false),
        ("ent", "@a b", false),
        ("ent", "@fine-name", true),
    ];
    let mut rt = runtime(
        "(world :name \"E\" :player @me)
         (room @hall)
         (object @me :location @hall :properties (:p nil))",
    );
    let (me, p) = (rt.interp().intern("@me"), rt.interp().intern("p"));
    for (kind, text, saves) in cases {
        let n = rt.interp().intern(text);
        let value = match *kind {
            "str" => Value::str(text),
            "kw" => Value::Keyword(n),
            "sym" => Value::Symbol(n),
            _ => Value::Entity(n),
        };
        rt.apply_mutation(&Mutation::Set {
            obj: me,
            prop: p,
            value: value.clone(),
        })
        .unwrap();
        let saved = render_save(&rt, &[], &[]);
        assert_eq!(saved.is_ok(), *saves, "{kind} {text:?}: {saved:?}");
        if let Ok(saved) = saved {
            let mut other = runtime(
                "(world :name \"E\" :player @me)
                 (room @hall)
                 (object @me :location @hall :properties (:p nil))",
            );
            load_text(&mut other, &saved).unwrap();
            let again = render_save(&other, &[], &[]).unwrap();
            assert_eq!(again, saved, "{kind} {text:?} did not round trip");
            // The value itself came back, with its type.
            let p_other = other.interp().intern("p");
            let back = other.raw_property(me, p_other);
            let shown = |rt: &Runtime, v: &Option<Value>| {
                v.as_ref().map(|v| grue::encode_value(v, rt.names()))
            };
            assert_eq!(
                shown(&other, &back).map(|j| grue::canonical_json(&j)),
                shown(&rt, &Some(value)).map(|j| grue::canonical_json(&j)),
                "{kind} {text:?}"
            );
        }
    }
    // Integers at both ends of the 64-bit range.
    for n in [i64::MIN, i64::MAX, 0, -1] {
        rt.apply_mutation(&Mutation::Set {
            obj: me,
            prop: p,
            value: Value::Int(n),
        })
        .unwrap();
        assert!(render_save(&rt, &[], &[]).unwrap().contains(&n.to_string()));
    }
}
