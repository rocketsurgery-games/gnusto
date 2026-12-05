//! Conformance for the backward analyzer and `frotz requires` against Python's
//! `frotz.backward` and `frotz requires`.
//!
//! `tests/fixtures/requires/` (gitignored, written by
//! `scripts/frotz_analysis_fixtures.py`) holds `cases.json` (small worlds) and
//! `<game>.json` (every game). Each entry has `runs`, the arguments of one
//! `frotz requires` run with its stdout, stderr and exit status (the Rust text
//! must be byte-identical), and `trees`, the victory and defeat constraint trees
//! node by node, which must be identical too.
//!
//! The fixture script runs Python with a fixed iteration order (see the module
//! docs of `backward.rs`): Python's own is hash-dependent.

use std::fs;
use std::path::{Path, PathBuf};

use frotz_analysis::{
    BackwardAnalyzer, Constraint, ConstraintTree, EffectAnalysis, Op, RequiresOptions, StateRef,
    Val, analyze_effects, build_defeat_constraints, build_victory_constraints,
    collect_constraint_refs, collect_navigation_refs, parse_constraint_expr, requires,
};
use grue::GrueWorld;
use serde_json::{Value as Json, json};

fn fixtures() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/requires");
    assert!(
        dir.is_dir(),
        "no fixtures: run `uv run python scripts/frotz_analysis_fixtures.py` (scripts/check does it)"
    );
    dir
}

fn read(path: &Path) -> Json {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

// --- `frotz requires` -------------------------------------------------------

/// The options `frotz requires ARGS... GAME` parses from `args` (without GAME).
fn options(args: &[&str]) -> RequiresOptions {
    let mut options = RequiresOptions::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match *arg {
            "--to" => options.to = Some((*args.next().unwrap()).to_owned()),
            "--victory" => options.victory = true,
            "--max-depth" => options.max_depth = args.next().unwrap().parse().unwrap(),
            "-q" => options.quiet = true,
            other => panic!("unexpected argument {other}"),
        }
    }
    options
}

/// Compares every run of `runs` against `world`; returns how many.
fn compare_runs(
    label: &str,
    world: &GrueWorld,
    game_path: &str,
    runs: &Json,
    failures: &mut Vec<String>,
) -> usize {
    let effects = analyze_effects(world);
    let runs = runs.as_array().unwrap();
    for run in runs {
        let args: Vec<&str> = run["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap())
            .collect();
        // The last argument is the game path.
        let out = requires(
            world,
            game_path,
            &effects,
            &options(&args[..args.len() - 1]),
        );
        let want_out = run["stdout"].as_str().unwrap();
        let want_err = run["stderr"].as_str().unwrap();
        let want_status = run["status"].as_i64().unwrap();
        if out.stdout != want_out || out.stderr != want_err || i64::from(out.status) != want_status
        {
            failures.push(format!(
                "{label} {args:?}:\n--- rust ({}) {:?}\n{}--- python ({want_status}) {want_err:?}\n{want_out}",
                out.status, out.stderr, out.stdout
            ));
        }
    }
    runs.len()
}

#[test]
fn cases_match_python() {
    let cases = read(&fixtures().join("cases.json"));
    let cases = cases.as_array().unwrap();
    let mut failures = Vec::new();
    let mut goals = 0;
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let world = grue::load_sources(&[("case.grue", case["source"].as_str().unwrap())]).unwrap();
        goals += compare_runs(name, &world, "case.grue", &case["runs"], &mut failures);
        let effects = analyze_effects(&world);
        failures.extend(diff_trees(
            name,
            &dump_trees(&world, &effects),
            &case["trees"],
        ));
    }
    println!("{} cases, {goals} goals compared", cases.len());
    assert!(
        failures.is_empty(),
        "requires differs:\n{}",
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
    let mut goals = 0;
    for path in &files {
        let game = path.file_stem().unwrap().to_string_lossy().into_owned();
        let rel = format!("games/{game}");
        let world = grue::load_dir(root.join(&rel)).unwrap();
        let fixture = read(path);
        goals += compare_runs(&game, &world, &rel, &fixture["runs"], &mut failures);
        let effects = analyze_effects(&world);
        failures.extend(diff_trees(
            &game,
            &dump_trees(&world, &effects),
            &fixture["trees"],
        ));
    }
    println!("{} games, {goals} goals compared", files.len());
    assert!(
        failures.is_empty(),
        "requires differs:\n{}",
        failures.join("\n")
    );
}

// --- the trees ----------------------------------------------------------------

fn val_json(v: &Val) -> Json {
    match v {
        Val::Nil => Json::Null,
        Val::Bool(b) => json!(b),
        Val::Int(n) => json!(n),
        Val::Str(s) => json!(s),
        Val::Other => unreachable!("a constraint never holds an opaque value"),
    }
}

fn constraint_json(c: &Constraint) -> Json {
    json!([c.state.path(), c.op.as_str(), val_json(&c.value)])
}

fn tree_json(tree: &ConstraintTree, initial: &frotz_analysis::StateValues) -> Json {
    let nodes: Vec<Json> = tree
        .nodes()
        .map(|(constraint, node)| {
            json!({
                "constraint": constraint_json(constraint),
                "achievers": node.achievers.iter().map(|a| json!({
                    "behavior": [a.behavior.object, a.behavior.verb],
                    "preconditions": a.preconditions.iter().map(constraint_json).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
                "is_initial": node.is_initial,
                "is_constant": node.is_constant,
                "children": node.children().map(constraint_json).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "root": constraint_json(&tree.root().constraint),
        "nodes": nodes,
        "satisfiable": tree.is_satisfiable(initial),
        "unsatisfied": tree.get_unsatisfied_leaves(initial).iter().map(constraint_json).collect::<Vec<_>>(),
        "state_refs": sorted_paths(tree.get_all_state_refs().iter()),
    })
}

fn sorted_paths<'a>(refs: impl Iterator<Item = &'a StateRef>) -> Vec<String> {
    let mut paths: Vec<String> = refs.map(StateRef::path).collect();
    paths.sort();
    paths
}

fn dump_trees(world: &GrueWorld, effects: &EffectAnalysis) -> Json {
    let analyzer = BackwardAnalyzer::new(world, effects);
    let initial = analyzer.initial_state();
    let victory = build_victory_constraints(world, effects);
    let defeat = build_defeat_constraints(world, effects);
    let refs = |trees: &[ConstraintTree], abstract_held| {
        sorted_paths(collect_constraint_refs(trees, abstract_held).iter())
    };
    let mut initial_rows: Vec<(&String, Json)> = initial
        .iter()
        .filter(|(_, v)| **v != Val::Other)
        .map(|(k, v)| (k, val_json(v)))
        .collect();
    initial_rows.sort_by(|a, b| a.0.cmp(b.0));
    json!({
        "victory": victory.iter().map(|t| tree_json(t, initial)).collect::<Vec<_>>(),
        "defeat": defeat.iter().map(|t| tree_json(t, initial)).collect::<Vec<_>>(),
        "refs": {
            "victory": [refs(&victory, true), refs(&victory, false)],
            "defeat": [refs(&defeat, true), refs(&defeat, false)],
        },
        "navigation": sorted_paths(collect_navigation_refs(effects).iter()),
        "initial": initial_rows.into_iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
    })
}

fn diff_trees(label: &str, got: &Json, want: &Json) -> Option<String> {
    if got == want {
        return None;
    }
    for key in ["victory", "defeat", "refs", "navigation", "initial"] {
        if got[key] != want[key] {
            let (g, w) = (got[key].to_string(), want[key].to_string());
            let at = g.chars().zip(w.chars()).take_while(|(a, b)| a == b).count();
            let near = |s: &str| {
                s.chars()
                    .skip(at.saturating_sub(60))
                    .take(160)
                    .collect::<String>()
            };
            return Some(format!(
                "{label}: trees {key} differ near {at}:\n rust:   {}\n python: {}",
                near(&g),
                near(&w)
            ));
        }
    }
    Some(format!("{label}: trees differ"))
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
fn goals_parse_as_cli_py_does() {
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
    // A one-form `and` is not a list of constraints, as in Python.
    assert!(parse_constraint_expr("(and)").is_err());
}

#[test]
fn bad_goals_fail_with_pythons_text() {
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
