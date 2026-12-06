//! `frotz requires` (the backward analyzer's text) on Mini, the goal parser,
//! and the constraint operators.

use frotz_analysis::{Op, RequiresOptions, analyze_effects, parse_constraint_expr, requires};

// --- `frotz requires` -------------------------------------------------------

#[test]
fn requires_prints_the_dependency_tree_for_the_victory() {
    let path = format!("{}/../../games/mini", env!("CARGO_MANIFEST_DIR"));
    let world = grue::load_dir(&path).unwrap();
    let effects = analyze_effects(&world);
    let options = RequiresOptions {
        victory: true,
        ..RequiresOptions::default()
    };
    let out = requires(&world, &path, &effects, &options);
    assert_eq!((out.stderr.as_str(), out.status), ("", 0));
    assert_eq!(
        out.stdout,
        "Game: Mini\nTarget: victory\n\n\
         @gem:location = @player\n  via runtime:take\n    \
         @gem:takeable = True  [already true initially]\n    \
         @player:location = @hall  [UNACHIEVABLE \u{2014} nothing can set this]\n\n\
         Satisfiable from initial state: NO\n"
    );
}

// --- the goal parser ------------------------------------------------------------

fn goal(text: &str) -> Vec<String> {
    parse_constraint_expr(text)
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn goals_parse_in_every_supported_form() {
    assert_eq!(goal("@key@player"), ["@key:location = @player"]);
    assert_eq!(goal("  @door:locked=false "), ["@door:locked = False"]);
    assert_eq!(goal("@frob:count>=2"), ["@frob:count >= 2"]);
    assert_eq!(goal("@a:b!=nil"), ["@a:b != None"]);
    assert_eq!(goal("@a:b=7_0"), ["@a:b = 70"]);
    assert_eq!(goal("@a:b=@room"), ["@a:b = @room"]);
    assert_eq!(goal("QUEUE:tick=TRUE"), ["queue:tick = True"]);
    assert_eq!(
        goal("(= (:location @axe) @player)"),
        ["@axe:location = @player"]
    );
    assert_eq!(
        goal("(not (= (:location @axe) @player))"),
        ["@axe:location != @player"]
    );
    assert_eq!(goal("(not (>= (:count @f) 2))"), ["@f:count >= 2"]);
    assert_eq!(
        goal("(and (= (:prop @d locked) false) (< (:n x) 3))"),
        ["@d:locked = False", "@x:n < 3"]
    );
    // A one-form `and` is not a list of constraints.
    assert!(parse_constraint_expr("(and)").is_err());
}

#[test]
fn bad_goals_fail_with_the_parse_message() {
    let err = |text: &str| parse_constraint_expr(text).unwrap_err();
    assert_eq!(
        err("(frob @a)"),
        "Cannot parse constraint: '(frob @a)': Unknown constraint operator: frob"
    );
    assert_eq!(
        err("(= (:location @a))"),
        "Cannot parse constraint: '(= (:location @a))': Comparison needs 2 args: (Symbol(=) (:location Symbol(@a)))"
    );
    assert_eq!(
        err("x"),
        "Cannot parse constraint: 'x': Expected s-expression, got: x"
    );
    assert_eq!(
        err("("),
        "Cannot parse constraint: '(': Unclosed list - expected ')' at line 1, col 1"
    );
}

#[test]
fn operators_flip_and_negate() {
    for op in [Op::Eq, Op::Ne, Op::Ge, Op::Gt, Op::Le, Op::Lt] {
        assert_eq!(Op::from_name(op.as_str()), Some(op));
        assert_eq!(op.swapped().swapped(), op);
    }
    assert_eq!(Op::Ge.swapped(), Op::Le);
    assert_eq!(Op::Eq.negated(), Op::Ne);
    assert_eq!(Op::Ge.negated(), Op::Ge);
}
