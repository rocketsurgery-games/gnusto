//! The shared conformance table: `tests/conformance/eval.grue`.
//!
//! Every Grue implementation runs this same table (Python runs it with
//! `tests/conformance/test_eval_table.py`); its header and README define the
//! case shape, the canonical printing of values and the error kinds. This is
//! the Rust driver. It reads the table with `grue-syntax`, runs each case and
//! compares by the table's canonical text, or by error kind.
//!
//! # Pending cases
//!
//! A case that needs something the port does not have yet is listed in
//! [`PENDING`] with the reason, and is reported as skipped, never silently. A
//! pending case is still run, and it must fail: when it starts passing, the
//! test fails until its entry is removed, so the list can only shrink. Each
//! run prints the counts; see them with
//! `cargo test -p grue --test conformance -- --nocapture`.

use std::collections::HashSet;
use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

use grue::{ErrorKind, Function, Interp, MemoryWorld, Value, load_sources, quote_string};
use grue_syntax::{Expr, ExprKind, Interner, parse_all};

/// Cases the port cannot pass yet: `(id or id prefix ending in '/', reason)`.
/// Everything pending in yak gnusto-f217 waits on the standard library yak.
const PORT_E662: &str = "gnusto-e662: needs a builtin or world query that is not ported yet";

const PENDING: &[(&str, &str)] = &[
    ("pred/complex-take-precondition", PORT_E662),
    ("obj/player", PORT_E662),
    ("obj/player-in-equality", PORT_E662),
    ("obj/loc-held", PORT_E662),
    ("obj/loc-in-room", PORT_E662),
    ("obj/prop-int", PORT_E662),
    ("obj/prop-bool", PORT_E662),
    ("obj/loc-equality", PORT_E662),
    ("obj/visible-in-room", PORT_E662),
    ("obj/visible-in-inventory", PORT_E662),
    ("obj/not-visible", PORT_E662),
    ("obj/held-true", PORT_E662),
    ("obj/held-false", PORT_E662),
    ("obj/here-true", PORT_E662),
    ("obj/here-false", PORT_E662),
    ("obj/in-true", PORT_E662),
    ("obj/in-false", PORT_E662),
    ("obj/room-true", PORT_E662),
    ("obj/room-false", PORT_E662),
    ("obj/inventory", PORT_E662),
    ("obj/contents", PORT_E662),
    ("quant/some-true", PORT_E662),
    ("quant/some-none-is-nil", PORT_E662),
    ("quant/every-true", PORT_E662),
    ("quant/every-false", PORT_E662),
    ("scenario/take-precondition-chair", PORT_E662),
    ("scenario/take-precondition-already-held", PORT_E662),
    ("scenario/light-check-lamp-on", PORT_E662),
    ("scenario/light-check-lamp-off", PORT_E662),
    ("defn/no-args", PORT_E662),
    ("defn/two-args-true", PORT_E662),
    ("defn/two-args-in-room", PORT_E662),
    ("defn/two-args-false", PORT_E662),
    ("defn/complex-body-takeable-chair", PORT_E662),
    ("defn/complex-body-already-held", PORT_E662),
    ("defn/calls-other-function-person", PORT_E662),
    ("hof/map-double", PORT_E662),
    ("hof/map-first", PORT_E662),
    ("hof/map-empty", PORT_E662),
    ("hof/filter-positive", PORT_E662),
    ("hof/filter-empty", PORT_E662),
    ("hof/remove-positive", PORT_E662),
    ("hof/keep-positive", PORT_E662),
    ("hof/reduce-sum", PORT_E662),
    ("hof/reduce-reverse", PORT_E662),
    ("hof/reduce-empty", PORT_E662),
    ("hof/map-filter-compose", PORT_E662),
    ("for/binding-uses-earlier-binding", PORT_E662),
    ("range/one-arg", PORT_E662),
    ("range/one-arg-zero", PORT_E662),
    ("range/one-arg-one", PORT_E662),
    ("range/two-args", PORT_E662),
    ("range/two-args-from-zero", PORT_E662),
    ("range/two-args-empty", PORT_E662),
    ("range/three-args", PORT_E662),
    ("range/three-args-down", PORT_E662),
    ("range/three-args-short", PORT_E662),
    ("range/with-for", PORT_E662),
    ("range/error-no-args", PORT_E662),
    ("range/error-non-int", PORT_E662),
    ("effects/mutation-prints-as-call", PORT_E662),
    ("effects/arguments-are-evaluated", PORT_E662),
    ("effects/variable-argument", PORT_E662),
    ("effects/inc-default-amount", PORT_E662),
    ("effects/inc-explicit-amount", PORT_E662),
    ("effects/queue-countdown", PORT_E662),
    ("effects/queue-indefinite", PORT_E662),
    ("effects/set-in-needs-a-path-list", PORT_E662),
    ("effects/set-in-prints-path-list", PORT_E662),
    ("effects/output-effects", PORT_E662),
    ("effects/outcomes-print", PORT_E662),
    ("effects/outcome-context-map", PORT_E662),
    ("effects/redirect-action", PORT_E662),
    ("effects/redirect-with-args", PORT_E662),
    ("effects/redirect-needs-a-verb", PORT_E662),
    ("effects/redirect-to-room", PORT_E662),
    ("effects/list-prints-readably", PORT_E662),
    ("effects/list-splices-nested-lists", PORT_E662),
    ("effects/list-splices-plain-lists", PORT_E662),
    ("effects/list-drops-nil", PORT_E662),
    ("effects/list-keeps-conditional-effect", PORT_E662),
    ("effects/list-order-is-kept", PORT_E662),
    ("effects/zero-outcomes", PORT_E662),
    ("effects/empty", PORT_E662),
    ("effects/only-nil", PORT_E662),
    ("effects/two-outcomes", PORT_E662),
    ("effects/same-outcome-twice", PORT_E662),
    ("effects/nested-list-adds-an-outcome", PORT_E662),
    ("effects/not-an-effect-number", PORT_E662),
    ("effects/not-an-effect-quoted-list", PORT_E662),
    ("effects/not-an-effect-string", PORT_E662),
    ("effects/entity-argument-required", PORT_E662),
    ("effects/property-must-be-keyword", PORT_E662),
    ("effects/property-keyword-type", PORT_E662),
    ("effects/text-must-be-a-string", PORT_E662),
    ("effects/amount-must-be-integer", PORT_E662),
    ("effects/speaker-must-be-entity", PORT_E662),
    ("effects/context-must-be-a-map", PORT_E662),
    ("effects/context-keys-are-keywords", PORT_E662),
    ("effects/arity-move", PORT_E662),
    ("effects/arity-expose", PORT_E662),
    ("effects/arity-focus", PORT_E662),
    ("effects/effect-values-equal-structurally", PORT_E662),
    ("effects/effect-is-not-its-printed-list", PORT_E662),
    ("join/display-elements", PORT_E662),
    ("join/strings-raw", PORT_E662),
    ("join/nil-is-empty-list", PORT_E662),
    ("map/duplicate-key-keeps-first-position", PORT_E662),
    ("map/insertion-order", PORT_E662),
    ("map/keys-are-type-strict", PORT_E662),
    ("map/string-key-is-not-keyword-key", PORT_E662),
    ("map/hash-map", PORT_E662),
    ("map/hash-map-empty", PORT_E662),
    ("map/hash-map-odd-args", PORT_E662),
    ("map/get", PORT_E662),
    ("map/get-default", PORT_E662),
    ("map/get-on-nil", PORT_E662),
    ("map/get-on-list-by-index", PORT_E662),
    ("map/get-on-string-is-type-error", PORT_E662),
    ("map/assoc-adds", PORT_E662),
    ("map/assoc-replaces-in-place", PORT_E662),
    ("map/assoc-keeps-position", PORT_E662),
    ("map/assoc-many", PORT_E662),
    ("map/assoc-on-nil", PORT_E662),
    ("map/assoc-does-not-mutate", PORT_E662),
    ("map/assoc-on-list-is-type-error", PORT_E662),
    ("map/assoc-odd-args", PORT_E662),
    ("map/dissoc", PORT_E662),
    ("map/dissoc-missing-key", PORT_E662),
    ("map/dissoc-many", PORT_E662),
    ("map/dissoc-on-nil", PORT_E662),
    ("map/keys", PORT_E662),
    ("map/keys-of-empty-map", PORT_E662),
    ("map/keys-of-nil", PORT_E662),
    ("map/vals", PORT_E662),
    ("map/vals-of-empty-map", PORT_E662),
    ("map/keys-of-list-is-type-error", PORT_E662),
    ("map/contains-true", PORT_E662),
    ("map/contains-false", PORT_E662),
    ("map/contains-nil-value", PORT_E662),
    ("map/contains-on-nil", PORT_E662),
    ("map/count", PORT_E662),
    ("map/count-empty", PORT_E662),
    ("map/get-in", PORT_E662),
    ("map/get-in-missing-is-nil", PORT_E662),
    ("map/get-in-missing-default", PORT_E662),
    ("map/get-in-empty-path-is-the-value", PORT_E662),
    ("map/get-in-through-list-index", PORT_E662),
    ("map/get-in-through-a-scalar-is-type-error", PORT_E662),
    ("map/assoc-in", PORT_E662),
    ("map/assoc-in-creates-maps", PORT_E662),
    ("map/assoc-in-on-nil", PORT_E662),
    ("map/assoc-in-keeps-siblings", PORT_E662),
    ("map/assoc-in-list-index", PORT_E662),
    ("map/assoc-in-empty-path-is-error", PORT_E662),
    ("map/assoc-in-through-scalar-is-type-error", PORT_E662),
    ("map/map-over-keys", PORT_E662),
    ("map/set-in-property", PORT_E662),
    ("entity/loc-of-unknown-entity", PORT_E662),
    ("entity/visible-of-unknown-entity", PORT_E662),
    ("entity/unknown-entity-in-an-effect", PORT_E662),
    ("edge/count-of-nil", PORT_E662),
    ("edge/count-of-int", PORT_E662),
    ("edge/nth-out-of-bounds", PORT_E662),
    ("edge/first-of-empty", PORT_E662),
    ("edge/rest-of-empty", PORT_E662),
    ("edge/undeclared-property-read", PORT_E662),
    ("prop/get-in-undeclared-step-is-not-found", PORT_E662),
    ("prop/prop-form-undeclared-is-an-error", PORT_E662),
    ("errors/bad-effect", PORT_E662),
    ("errors/index", PORT_E662),
    ("errors/index-negative", PORT_E662),
    ("errors/index-string", PORT_E662),
    ("errors/list-set-index", PORT_E662),
    ("errors/nth-default-in-range", PORT_E662),
    ("errors/nth-default-out-of-range", PORT_E662),
    ("recursion/map-callback-depth", PORT_E662),
];

struct Case {
    id: String,
    src: String,
    setup: Option<String>,
    op: Op,
    quirk: bool,
    outcome: Outcome,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Op {
    Eval,
    Read,
    Roundtrip,
}

enum Outcome {
    /// The canonical text of the expected result.
    Expect(String),
    Error(ErrorKind),
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/conformance")
}

// --- reading the table -------------------------------------------------------

/// A keyword's or symbol's name; anything else is a table error.
fn name_of(e: &Expr, names: &Interner) -> String {
    match &e.kind {
        ExprKind::Keyword(n) | ExprKind::Symbol(n) => names.resolve(*n).to_owned(),
        _ => panic!("expected a name, got {}", show_datum(e, names)),
    }
}

fn load_cases() -> Vec<Case> {
    let text = fs::read_to_string(root().join("eval.grue")).expect("the table exists");
    let mut names = Interner::new();
    let forms = parse_all(&text, &mut names).expect("the table reads");
    forms.iter().map(|form| case_of(form, &names)).collect()
}

fn case_of(form: &Expr, names: &Interner) -> Case {
    let ExprKind::List(items) = &form.kind else {
        panic!("a table entry is a list: {}", show_datum(form, names));
    };
    assert_eq!(
        name_of(&items[0], names),
        "case",
        "{}",
        show_datum(form, names)
    );
    let ExprKind::Str(id) = &items[1].kind else {
        panic!("a case id is a string");
    };
    assert!(
        (items.len() - 2) % 2 == 0,
        "{id}: odd number of case fields"
    );
    let mut case = Case {
        id: id.clone(),
        src: String::new(),
        setup: None,
        op: Op::Eval,
        quirk: false,
        outcome: Outcome::Error(ErrorKind::Usage),
    };
    let (mut has_src, mut expect, mut error) = (false, None, None);
    for pair in items[2..].chunks_exact(2) {
        let value = &pair[1];
        match name_of(&pair[0], names).as_str() {
            "src" => {
                let ExprKind::Str(s) = &value.kind else {
                    panic!("{id}: :src is a string");
                };
                case.src.clone_from(s);
                has_src = true;
            }
            "setup" => {
                let setup = name_of(value, names);
                case.setup = (setup != "nil").then_some(setup);
            }
            "op" => {
                case.op = match name_of(value, names).as_str() {
                    "eval" => Op::Eval,
                    "read" => Op::Read,
                    "roundtrip" => Op::Roundtrip,
                    other => panic!("{id}: unknown :op {other}"),
                };
            }
            "tags" => {
                let ExprKind::List(tags) = &value.kind else {
                    panic!("{id}: :tags is a list");
                };
                for tag in tags {
                    assert_eq!(name_of(tag, names), "quirk", "{id}: unknown tag");
                    case.quirk = true;
                }
            }
            "expect" => expect = Some(show_datum(value, names)),
            "error" => {
                let kind = name_of(value, names);
                error = Some(
                    ErrorKind::from_name(&kind)
                        .unwrap_or_else(|| panic!("{id}: unknown error kind {kind}")),
                );
            }
            other => panic!("{id}: unknown field :{other}"),
        }
    }
    assert!(has_src, "{id}: missing :src");
    case.outcome = match (expect, error) {
        (Some(text), None) => Outcome::Expect(text),
        (None, Some(kind)) => Outcome::Error(kind),
        _ => panic!("{id}: exactly one of :expect / :error"),
    };
    if case.op == Op::Roundtrip {
        assert!(
            matches!(case.outcome, Outcome::Expect(ref t) if t.starts_with('"')),
            "{id}: a roundtrip expects a string"
        );
    }
    if let Some(setup) = &case.setup {
        let path = root().join("fixtures").join(format!("{setup}.grue"));
        assert!(path.exists(), "{id}: no fixture {setup}");
    }
    case
}

// --- the canonical text ------------------------------------------------------

/// The canonical text of a datum read from the table or from `:op read`.
fn show_datum(e: &Expr, names: &Interner) -> String {
    match &e.kind {
        ExprKind::Symbol(n) => names.resolve(*n).to_owned(),
        ExprKind::Keyword(n) => format!(":{}", names.resolve(*n)),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Int(i) => i.to_string(),
        ExprKind::Str(s) => quote_string(s),
        ExprKind::List(items) => format!("({})", join_datums(items, names)),
        ExprKind::Map(pairs) => {
            let mut out = String::from("{");
            for (i, (k, v)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                write!(out, "{} {}", show_datum(k, names), show_datum(v, names)).unwrap();
            }
            out.push('}');
            out
        }
    }
}

fn join_datums(items: &[Expr], names: &Interner) -> String {
    items
        .iter()
        .map(|e| show_datum(e, names))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The canonical text of an evaluated value. Functions print as `<fn/N>`.
fn show_value(v: &Value, names: &Interner) -> String {
    match v {
        Value::Nil => "nil".into(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Str(s) => quote_string(s),
        Value::Keyword(n) => format!(":{}", names.resolve(*n)),
        Value::Symbol(n) | Value::Entity(n) => names.resolve(*n).to_owned(),
        Value::List(items) => format!(
            "({})",
            items
                .iter()
                .map(|x| show_value(x, names))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        Value::Map(m) => format!(
            "{{{}}}",
            m.iter()
                .map(|(k, x)| format!("{} {}", show_value(k, names), show_value(x, names)))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        Value::Fn(f) => match &**f {
            Function::Closure(c) => format!("<fn/{}>", c.params.len()),
            Function::Builtin(b) => format!("<builtin {}>", b.name),
        },
    }
}

// --- running a case ----------------------------------------------------------

fn run(case: &Case) -> Result<String, ErrorKind> {
    let fail = |e: grue::GrueError| e.kind;
    match case.op {
        Op::Read => {
            let mut names = Interner::new();
            let forms =
                parse_all(&case.src, &mut names).map_err(|e| grue::GrueError::from(e).kind)?;
            Ok(format!("({})", join_datums(&forms, &names)))
        }
        Op::Roundtrip => {
            let mut names = Interner::new();
            let forms =
                parse_all(&case.src, &mut names).map_err(|e| grue::GrueError::from(e).kind)?;
            assert_eq!(forms.len(), 1, "{}: roundtrip takes one form", case.id);
            Ok(quote_string(&grue_syntax::to_string(&forms[0], &names)))
        }
        Op::Eval => match &case.setup {
            None => {
                let mut interp = Interp::bare();
                let v = interp.eval_source(&case.src).map_err(fail)?;
                Ok(show_value(&v, interp.names()))
            }
            Some(setup) => {
                let path = root().join("fixtures").join(format!("{setup}.grue"));
                let text = fs::read_to_string(&path).unwrap();
                let world = load_sources(&[(&format!("{setup}.grue"), &text)])
                    .unwrap_or_else(|e| panic!("{}: fixture {setup}: {e}", case.id));
                let mut names = world.names.clone();
                let state = MemoryWorld::new(&world, &mut names);
                let mut interp = Interp::load(&world, &state, names).map_err(fail)?;
                let v = interp.eval_source(&case.src).map_err(fail)?;
                Ok(show_value(&v, interp.names()))
            }
        },
    }
}

/// `Ok(())` if the case behaves as its entry says, else what went wrong.
fn check(case: &Case) -> Result<(), String> {
    match (&case.outcome, run(case)) {
        (Outcome::Expect(want), Ok(got)) if *want == got => Ok(()),
        (Outcome::Expect(want), Ok(got)) => Err(format!("expected {want}\n     got {got}")),
        (Outcome::Expect(want), Err(kind)) => {
            Err(format!("expected {want}\n     got error {kind}"))
        }
        (Outcome::Error(want), Err(got)) if *want == got => Ok(()),
        (Outcome::Error(want), Err(got)) => {
            Err(format!("expected error {want}\n     got error {got}"))
        }
        (Outcome::Error(want), Ok(got)) => Err(format!("expected error {want}\n     got {got}")),
    }
}

fn pending_reason(id: &str) -> Option<&'static str> {
    PENDING
        .iter()
        .find(|(p, _)| {
            if p.ends_with('/') {
                id.starts_with(p)
            } else {
                id == *p
            }
        })
        .map(|(_, reason)| *reason)
}

#[test]
fn table_is_well_formed() {
    let cases = load_cases();
    let ids: HashSet<&str> = cases.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids.len(), cases.len(), "duplicate case ids");
    assert!(
        cases.iter().all(|c| !c.quirk),
        "a :quirk case: flip it and drop the tag"
    );
    for (prefix, _) in PENDING {
        assert!(
            cases.iter().any(|c| {
                if prefix.ends_with('/') {
                    c.id.starts_with(prefix)
                } else {
                    c.id == *prefix
                }
            }),
            "PENDING entry {prefix} matches no case"
        );
    }
}

#[test]
fn conformance_table() {
    let cases = load_cases();
    let (mut passed, mut skipped) = (0usize, 0usize);
    let mut failures = Vec::new();
    let mut stale = Vec::new();
    let mut by_reason: Vec<(&str, usize)> = Vec::new();
    for case in &cases {
        let result = check(case);
        match (pending_reason(&case.id), result) {
            (None, Ok(())) => passed += 1,
            (None, Err(why)) => failures.push(format!("FAIL {}\n     {}", case.id, why)),
            (Some(reason), Err(_)) => {
                skipped += 1;
                match by_reason.iter_mut().find(|(r, _)| *r == reason) {
                    Some((_, n)) => *n += 1,
                    None => by_reason.push((reason, 1)),
                }
            }
            (Some(reason), Ok(())) => {
                stale.push(format!("STALE {} passes now ({reason})", case.id));
            }
        }
    }
    let failed = failures.len() + stale.len();
    println!(
        "conformance: {} cases: {passed} passed, {failed} failed, {skipped} skipped",
        cases.len()
    );
    for (reason, n) in &by_reason {
        println!("  skipped {n}: {reason}");
    }
    for line in failures.iter().chain(&stale) {
        println!("{line}");
    }
    assert_eq!(failed, 0, "{failed} conformance cases failed");
}
