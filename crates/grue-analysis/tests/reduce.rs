//! Conformance for the partial evaluator against Python's `grue.reduce`.
//!
//! `tests/fixtures/reduce/` (gitignored, written by `scripts/analysis_fixtures.py`)
//! holds `cases.json`, the cases of `tests/grue/test_reduce.py` plus pinned
//! quirks as input/output pairs, and `<game>.json`, every body of each game
//! reduced in order by one shared reducer. Output text and all four counters
//! must be identical.

use std::fs;
use std::path::{Path, PathBuf};

use grue::GrueWorld;
use grue_analysis::{Reducer, reduce_expr};
use serde_json::Value;

fn fixtures() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reduce");
    assert!(
        dir.is_dir(),
        "no fixtures: run `uv run python scripts/analysis_fixtures.py` (scripts/check does it)"
    );
    dir
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn stats_array(s: &grue_analysis::ReductionStats) -> Vec<u64> {
    [
        s.functions_inlined,
        s.conditionals_simplified,
        s.constants_propagated,
        s.recursion_limits_hit,
    ]
    .iter()
    .map(|&n| n as u64)
    .collect()
}

fn json_stats(v: &Value) -> Vec<u64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap())
        .collect()
}

fn world(defs: &str) -> GrueWorld {
    grue::parse_sources(&[("case.grue", defs)]).unwrap()
}

/// Reduces `expr` against `defs` with the given depth: (text, counters).
fn reduce(defs: &str, expr: &str, depth: usize) -> (String, Vec<u64>) {
    let mut w = world(defs);
    let e = grue_syntax::parse(expr, &mut w.names).unwrap();
    let r = reduce_expr(&w, &e, depth);
    (r.text(), stats_array(&r.stats))
}

#[test]
fn cases_match_python() {
    let cases = read(&fixtures().join("cases.json"));
    let cases = cases.as_array().unwrap();
    let mut failures = Vec::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let (text, stats) = reduce(
            case["defs"].as_str().unwrap(),
            case["expr"].as_str().unwrap(),
            case["max_depth"].as_u64().unwrap() as usize,
        );
        let want = case["result"].as_str().unwrap();
        let want_stats = json_stats(&case["stats"]);
        if text != want || stats != want_stats {
            failures.push(format!(
                "{name}: rust {text} {stats:?}, python {want} {want_stats:?}"
            ));
        }
    }
    println!("{} reduce cases compared", cases.len());
    assert!(failures.is_empty(), "reduce differs:\n{failures:#?}");
}

#[test]
fn game_bodies_match_python() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut fixture_files: Vec<_> = fs::read_dir(fixtures())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().is_some_and(|n| n != "cases.json"))
        .collect();
    fixture_files.sort();
    assert!(!fixture_files.is_empty());

    let mut bodies = 0;
    let mut failures = Vec::new();
    for path in &fixture_files {
        let game = path.file_stem().unwrap().to_string_lossy().into_owned();
        let w = grue::load_dir(root.join("games").join(&game)).unwrap();
        let mut reducer = Reducer::new(&w);
        let expected = read(path);
        let mut rows = expected.as_array().unwrap().iter();
        for (label, body) in all_bodies(&w) {
            let row = rows
                .next()
                .unwrap_or_else(|| panic!("{game}: Rust has more bodies than Python ({label})"));
            let reduced = reducer.reduce(body);
            let text = reducer.to_string(&reduced);
            let stats = stats_array(reducer.stats());
            bodies += 1;
            let want_label = row[0].as_str().unwrap();
            let want_text = row[1].as_str().unwrap();
            let want_stats = json_stats(&row[2]);
            if label != want_label || text != want_text || stats != want_stats {
                failures.push(format!("{game}: {label}: rust {text}, python {want_text}"));
            }
        }
        assert!(
            rows.next().is_none(),
            "{game}: Python has more bodies than Rust"
        );
    }
    println!("{bodies} bodies compared in {} games", fixture_files.len());
    assert!(failures.is_empty(), "reduce differs:\n{failures:#?}");
}

/// The bodies `analysis_fixtures.py` reduces, in the same order and labels.
fn all_bodies(w: &GrueWorld) -> Vec<(String, &grue_syntax::Expr)> {
    let mut out = Vec::new();
    for (name, obj) in &w.objects {
        for b in &obj.behaviors {
            out.push((format!("object {name} :{}", b.verb), &b.body));
        }
    }
    for (name, room) in &w.rooms {
        for b in &room.behaviors {
            out.push((format!("room {name} :{}", b.verb), &b.body));
        }
    }
    for (name, event) in &w.events {
        out.push((format!("event {name}"), &event.body));
    }
    for (verb, b) in &w.defaults {
        out.push((format!("default {verb}"), &b.body));
    }
    for (name, f) in &w.functions {
        out.push((format!("defn {name}"), &f.body));
    }
    if let Some(v) = &w.victory {
        out.push(("victory".to_owned(), &v.when));
    }
    for (name, d) in &w.defeat {
        out.push((format!("defeat {name}"), &d.when));
    }
    out
}

// The behaviors `tests/grue/test_reduce.py` asserts, stated directly. The
// golden table above holds the exact text for each; these are the readable
// statements of intent.

#[test]
fn folds_known_conditionals() {
    assert_eq!(
        reduce("", "(if true @a @b)", 10),
        ("@a".into(), vec![0, 1, 0, 0])
    );
    assert_eq!(reduce("", "(if false @a)", 10).0, "nil");
    assert_eq!(
        reduce("", "(cond (false @skip) (true @keep))", 10).0,
        "@keep"
    );
    assert_eq!(reduce("", "(and true true @rest)", 10).0, "@rest");
    assert_eq!(reduce("", "(or)", 10).0, "false");
    assert_eq!(reduce("", "(not (held? @key))", 10).0, "(not (held? @key))");
    let deep = format!("{}@result{}", "(if true ".repeat(20), ")".repeat(20));
    assert_eq!(reduce("", &deep, 10), ("@result".into(), vec![0, 20, 0, 0]));
}

#[test]
fn inlines_functions_and_propagates_constants() {
    let defs = "(def LIMIT 5)\n(defn inc (x) (+ ?x 1))\n(defn double-inc (x) (inc (inc ?x)))";
    assert_eq!(reduce(defs, "(> x LIMIT)", 10).0, "(> x 5)");
    let (text, stats) = reduce(defs, "(double-inc 3)", 10);
    assert_eq!(text, "(+ (+ 3 1) 1)");
    assert_eq!(stats[0], 3);
}

#[test]
fn recursion_is_cut_off() {
    let defs = "(defn countdown (n) (if (= ?n 0) done (countdown (- ?n 1))))";
    let (text, stats) = reduce(defs, "(countdown 100)", 5);
    assert!(text.contains("countdown"));
    assert!(stats[3] > 0);
}

#[test]
fn quote_is_opaque_and_fn_parameters_shadow() {
    let defs = "(def x 100)";
    assert_eq!(reduce(defs, "'(x y z)", 10).0, "'(x y z)");
    assert_eq!(
        reduce(defs, "(fn (?x) (+ ?x 1))", 10).0,
        "(fn (?x) (+ ?x 1))"
    );
    assert_eq!(reduce(defs, "`(list ,x)", 10).0, "`(list ,100)");
    assert_eq!(reduce(defs, "(let ((x 5)) x)", 10).0, "(let ((x 5)) 5)");
}
