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
/// Pending until yak gnusto-0183 adds the effect constructors and `(effects ...)`.
const PORT_0183: &str = "gnusto-0183: needs the effect and outcome constructors";

const PENDING: &[(&str, &str)] = &[
    ("effects/mutation-prints-as-call", PORT_0183),
    ("effects/arguments-are-evaluated", PORT_0183),
    ("effects/variable-argument", PORT_0183),
    ("effects/inc-default-amount", PORT_0183),
    ("effects/inc-explicit-amount", PORT_0183),
    ("effects/queue-countdown", PORT_0183),
    ("effects/queue-indefinite", PORT_0183),
    ("effects/set-in-needs-a-path-list", PORT_0183),
    ("effects/set-in-prints-path-list", PORT_0183),
    ("effects/output-effects", PORT_0183),
    ("effects/outcomes-print", PORT_0183),
    ("effects/outcome-context-map", PORT_0183),
    ("effects/redirect-action", PORT_0183),
    ("effects/redirect-with-args", PORT_0183),
    ("effects/redirect-needs-a-verb", PORT_0183),
    ("effects/redirect-to-room", PORT_0183),
    ("effects/list-prints-readably", PORT_0183),
    ("effects/list-splices-nested-lists", PORT_0183),
    ("effects/list-splices-plain-lists", PORT_0183),
    ("effects/list-drops-nil", PORT_0183),
    ("effects/list-keeps-conditional-effect", PORT_0183),
    ("effects/list-order-is-kept", PORT_0183),
    ("effects/zero-outcomes", PORT_0183),
    ("effects/empty", PORT_0183),
    ("effects/only-nil", PORT_0183),
    ("effects/two-outcomes", PORT_0183),
    ("effects/same-outcome-twice", PORT_0183),
    ("effects/nested-list-adds-an-outcome", PORT_0183),
    ("effects/not-an-effect-number", PORT_0183),
    ("effects/not-an-effect-quoted-list", PORT_0183),
    ("effects/not-an-effect-string", PORT_0183),
    ("effects/entity-argument-required", PORT_0183),
    ("effects/property-must-be-keyword", PORT_0183),
    ("effects/property-keyword-type", PORT_0183),
    ("effects/text-must-be-a-string", PORT_0183),
    ("effects/amount-must-be-integer", PORT_0183),
    ("effects/speaker-must-be-entity", PORT_0183),
    ("effects/context-must-be-a-map", PORT_0183),
    ("effects/context-keys-are-keywords", PORT_0183),
    ("effects/arity-move", PORT_0183),
    ("effects/arity-expose", PORT_0183),
    ("effects/arity-focus", PORT_0183),
    ("effects/effect-values-equal-structurally", PORT_0183),
    ("effects/effect-is-not-its-printed-list", PORT_0183),
    ("entity/unknown-entity-in-an-effect", PORT_0183),
    ("errors/bad-effect", PORT_0183),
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
