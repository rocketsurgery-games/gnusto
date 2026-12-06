//! The partial evaluator: folding, inlining, constant propagation and the
//! recursion cut-off, as (reduced text, counters) on small definitions.

use grue::GrueWorld;
use grue_analysis::reduce_expr;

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
