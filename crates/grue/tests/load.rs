//! Loader behavior that no game exercises: error reporting, file order,
//! built-in merging, and the places this port is stricter than Python.

use grue::{ExitTarget, LoadError, ParamType, Rdesc, ScopedForm, load_dir, load_sources};

fn err(src: &str) -> String {
    load_sources(&[("t.grue", src)]).unwrap_err().to_string()
}

#[test]
fn errors_carry_file_line_and_column() {
    assert_eq!(err("(room)"), "t.grue:1:1: room requires a name");
    assert_eq!(
        err("\n(room @a :exits ((north)))"),
        "t.grue:2:18: Exit north missing :to destination"
    );
    assert_eq!(
        err("(bogus 1)"),
        "t.grue:1:2: Unknown top-level form: bogus"
    );
    assert_eq!(err("42"), "t.grue:1:1: Expected top-level form, got 42");
}

#[test]
fn syntax_errors_name_the_file() {
    let e = load_sources(&[("a.grue", "(room @a)"), ("b.grue", "\n(room @b")]).unwrap_err();
    assert!(matches!(e, LoadError::Syntax(_)));
    let d = e.diagnostic().unwrap();
    assert_eq!(d.file, "b.grue");
    assert_eq!(d.pos.line, 2);
}

#[test]
fn form_errors_in_a_later_file_point_into_it() {
    let e = load_sources(&[
        ("a.grue", "(room @a)\n(room @b)\n"),
        ("b.grue", "\n\n  (object)"),
    ])
    .unwrap_err();
    assert_eq!(e.to_string(), "b.grue:3:3: object requires a name");
}

#[test]
fn form_names_are_case_insensitive_and_test_forms_skipped() {
    let w = load_sources(&[("t.grue", "(ROOM @a) (test whatever (do 1))")]).unwrap();
    assert_eq!(w.rooms.len(), 1);
}

#[test]
fn definition_order_is_kept_and_redefinition_replaces_in_place() {
    let w = load_sources(&[(
        "t.grue",
        "(room @a) (room @b :flags (X)) (room @a :flags (Y))",
    )])
    .unwrap();
    let names: Vec<_> = w.rooms.keys().collect();
    assert_eq!(names, ["@a", "@b"]);
    assert_eq!(w.rooms["@a"].flags, ["Y"]);
    assert_eq!(w.warnings.len(), 1);
    assert!(w.warnings[0].message.contains("defined again"));
}

#[test]
fn builtins_are_merged_without_overriding_the_game() {
    let w = load_sources(&[("t.grue", "(defn held? (?o) true) (default take true)")]).unwrap();
    assert_eq!(w.functions["held?"].span.start, 0);
    assert!(w.functions.contains_key("here?"));
    let take = &w.defaults["take"];
    assert_eq!(w.sources.text(take.body.span), Some("true"));
    assert!(w.defaults.contains_key("drop"));
}

#[test]
fn exits_behaviors_and_scope() {
    let w = load_sources(&[(
        "t.grue",
        r#"(def shared '(:look (fn () (success))))
           (room @a
             (def c 1)
             (defn f (?x) ?x)
             :exits ((north :to @b :via @door :when (:open @door))
                     (south :blocked "No."))
             :behaviors shared
             :rdesc (:lit "bright"))
           (object @o :location nil
             :behaviors (:take (fn (?n :number) (success)) :look helper)
             :rdesc "an o")"#,
    )])
    .unwrap();
    let a = &w.rooms["@a"];
    assert_eq!(a.exits[0].target, ExitTarget::To("@b".into()));
    assert_eq!(a.exits[0].via.as_deref(), Some("@door"));
    assert!(a.exits[0].when.is_some());
    assert_eq!(a.exits[1].target, ExitTarget::Blocked("No.".into()));
    assert_eq!(a.behaviors[0].verb, "look");
    assert!(matches!(a.scope[0], ScopedForm::Def { .. }));
    assert!(matches!(a.scope[1], ScopedForm::Defn(_)));
    assert!(matches!(a.rdesc, Some(Rdesc::Variants(_))));
    let o = &w.objects["@o"];
    assert_eq!(o.location, None);
    assert_eq!(o.behaviors[0].params[0].name, "?n");
    assert_eq!(o.behaviors[0].params[0].ty, Some(ParamType::Number));
    assert!(o.behaviors[1].params.is_empty());
}

#[test]
fn defn_docstring_and_multiple_bodies() {
    let w = load_sources(&[("t.grue", r#"(defn f "doc" (?x) "also doc" (a) (b))"#)]).unwrap();
    let body = &w.functions["f"].body;
    assert_eq!(w.sources.text(body.span), Some("(a) (b)"));
}

#[test]
fn a_behavior_with_several_body_forms_runs_them_all() {
    let w = load_sources(&[("t.grue", "(object @a :behaviors (:x (fn () (a) (b))))")]).unwrap();
    let body = &w.objects["@a"].behaviors[0].body;
    assert_eq!(w.sources.text(body.span), Some("(a) (b)"));
}

#[test]
fn stricter_than_python_where_python_dropped_input_silently() {
    // Python's `:properties` skipped non-keyword items in a keyword list.
    assert!(err("(room @a :properties (:x 1 stray))").contains("Expected property keyword"));
    // A behavior's `(fn ())` has no body to run.
    assert!(err("(object @a :behaviors (:x (fn ())))").contains("Expected (fn (params) body)"));
    // Python's `parse_kwargs` stopped at the first positional item.
    assert!(err("(victory :when true stray)").contains("Expected a keyword argument"));
    // An undefined behaviors reference.
    assert!(err("(room @a :behaviors nope)").contains("Unknown behavior reference: nope"));
}

#[test]
fn unknown_keywords_warn_but_load() {
    let w = load_sources(&[("t.grue", "(room @a :wibble 1)")]).unwrap();
    assert_eq!(w.warnings.len(), 1);
    assert_eq!(
        w.warnings[0].to_string(),
        "t.grue:1:10: Unknown keyword :wibble in room @a (ignored)"
    );
}

#[test]
fn load_dir_orders_files_and_skips_tests() {
    let dir = std::env::temp_dir().join(format!("grue-load-dir-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    for (name, text) in [
        ("zzz.grue", "(room @z)"),
        ("aaa.grue", "(room @a)"),
        ("rooms.grue", "(room @r)"),
        ("world.grue", "(world :name \"W\")"),
        ("x.test.grue", "(do-not-load)"),
        ("sub/s.grue", "(do-not-load)"),
    ] {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let w = load_dir(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(w.name, "W");
    let names: Vec<_> = w.rooms.keys().collect();
    assert_eq!(names, ["@r", "@a", "@z"]);
    let files: Vec<_> = w
        .sources
        .files()
        .iter()
        .map(|f| f.name.rsplit('/').next().unwrap().to_owned())
        .collect();
    assert_eq!(
        files[..4],
        ["world.grue", "rooms.grue", "aaa.grue", "zzz.grue"]
    );
}

#[test]
fn missing_directory_is_an_io_error() {
    assert!(matches!(
        load_dir("/definitely/not/here"),
        Err(LoadError::Io { .. })
    ));
}

#[test]
fn context_is_a_keyword_map() {
    let w = load_sources(&[(
        "t.grue",
        "(victory :when true :context {:ending \"won\" :n 2})",
    )])
    .unwrap();
    let keys: Vec<_> = w
        .victory
        .unwrap()
        .context
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    assert_eq!(keys, ["ending", "n"]);

    // The old `((key value))` list form and non-keyword keys are errors.
    assert!(
        err("(victory :when true :context ((ending \"won\")))").contains("Expected a context map")
    );
    assert!(
        err("(victory :when true :context {ending \"won\"})")
            .contains("Context keys must be keywords")
    );
    assert!(err("(defeat @d :when true :context {1 2})").contains("Context keys must be keywords"));
}

#[test]
fn property_values_dump_one_shape_per_type() {
    let w = load_sources(&[(
        "t.grue",
        "(object @o :properties (:m {:a 1 :b @x :a 3} :e @x :s foo :k :bar :n nil :l (1 \"s\")))",
    )])
    .unwrap();
    let dump = w.to_json();
    let props = &dump["objects"][0][1]["properties"];
    let get = |key: &str| {
        props
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p[0] == key)
            .unwrap()[1]
            .clone()
    };
    // A repeated map key keeps its first position and its last value.
    assert_eq!(
        get("m"),
        serde_json::json!({"map": [[{"kw": "a"}, 3], [{"kw": "b"}, {"entity": "@x"}]]})
    );
    assert_eq!(get("e"), serde_json::json!({"entity": "@x"}));
    assert_eq!(get("s"), serde_json::json!({"sym": "foo"}));
    assert_eq!(get("k"), serde_json::json!({"kw": "bar"}));
    assert_eq!(get("n"), serde_json::Value::Null);
    assert_eq!(get("l"), serde_json::json!([1, "s"]));
}

#[test]
fn params_keep_their_question_mark() {
    let w = load_sources(&[("t.grue", "(defn f (?x ?y) ?x)")]).unwrap();
    let names: Vec<_> = w.functions["f"]
        .params
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(names, ["?x", "?y"]);
}

#[test]
fn definitions_keep_def_and_defn_in_source_order() {
    use grue::DefKind::{Def, Defn};
    let world = load_sources(&[(
        "t.grue",
        "(def a 1) (defn f () a) (def b (f)) (defn f () 2)",
    )])
    .unwrap();
    let names: Vec<_> = world
        .definitions
        .iter()
        .map(|(k, n)| (*k, n.as_str()))
        .collect();
    // A name defined twice appears twice; the built-ins are not listed.
    assert_eq!(names, [(Def, "a"), (Defn, "f"), (Def, "b"), (Defn, "f")]);
}
