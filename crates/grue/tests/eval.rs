//! Evaluator behavior beyond the conformance table: stack safety, the shape of
//! errors, and the value model.

use std::thread;

use grue::{ErrorKind, Interp, Value};

/// Runs `f` on a thread with a deliberately small native stack, so that a
/// program that relied on the native stack would overflow it.
fn on_stack<R: Send + 'static>(bytes: usize, f: impl FnOnce() -> R + Send + 'static) -> R {
    thread::Builder::new()
        .stack_size(bytes)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap()
}

fn eval(src: &str) -> Result<String, ErrorKind> {
    let mut interp = Interp::bare();
    let v = interp.eval_source(src).map_err(|e| e.kind)?;
    Ok(grue::readable(&v, interp.names()))
}

#[test]
fn recursion_limit_never_overflows_the_native_stack() {
    // Each Grue call is several native frames; 1000 of them in 256 KiB would
    // not fit without `stacker`. Also the error path, past the cap.
    let kinds = on_stack(256 * 1024, || {
        let defs = "(defn down (?n) (if (= ?n 0) 0 (+ 1 (down (- ?n 1)))))";
        [
            eval(&format!("{defs} (down 998)")),
            eval(&format!("{defs} (down 1001)")),
            eval("(defn spin (?f) (?f ?f)) (spin (fn (?f) (?f ?f)))"),
        ]
    });
    assert_eq!(kinds[0], Ok("998".into()));
    assert_eq!(kinds[1], Err(ErrorKind::RecursionLimit));
    assert_eq!(kinds[2], Err(ErrorKind::RecursionLimit));
}

#[test]
fn deeply_nested_forms_do_not_overflow() {
    // The reader caps nesting at 400; read and evaluate right up to it. The
    // debug-build reader itself needs about 1 MiB for that, so this one is
    // not run on a tiny stack.
    let result = on_stack(2 * 1024 * 1024, || {
        let n = 390;
        let src = format!("{}1{}", "(+ 1 ".repeat(n), ")".repeat(n));
        eval(&src)
    });
    assert_eq!(result, Ok("391".into()));
}

#[test]
fn deeply_nested_values_are_safe_to_compare_hash_print_and_drop() {
    on_stack(256 * 1024, || {
        let nest = |depth: usize| {
            let mut v = Value::Nil;
            for _ in 0..depth {
                v = Value::list(vec![v]);
            }
            v
        };
        let a = nest(200_000);
        let b = nest(200_000);
        assert!(a == b);
        let mut map = grue::Map::new();
        map = map.assoc(a.clone(), Value::Int(1));
        assert_eq!(map.get(&b), Some(&Value::Int(1)));
        let text = grue::readable(&a, &grue::Interp::bare().names().clone());
        assert_eq!(text.len(), 2 * 200_000 + 3);
        drop((a, b, map));
    });
}

#[test]
fn errors_carry_the_span_of_the_form_that_failed() {
    let mut interp = Interp::bare();
    let err = interp.eval_source("(list 1 (+ 1 \"a\") 3)").unwrap_err();
    assert_eq!(err.kind, ErrorKind::TypeError);
    // The innermost form, `(+ 1 "a")`, not the whole call.
    assert_eq!(err.span.map(|s| (s.start, s.end)), Some((8, 17)));
    let err = interp.eval_source("(list nope)").unwrap_err();
    assert_eq!(err.kind, ErrorKind::Unbound);
    assert_eq!(err.span.map(|s| (s.start, s.end)), Some((6, 10)));
    let err = interp.eval_source("(list 1").unwrap_err();
    assert_eq!(err.kind, ErrorKind::ParseError);
    assert!(err.span.is_some());
}

#[test]
fn error_kinds_round_trip_through_their_names() {
    for kind in ErrorKind::ALL {
        assert_eq!(ErrorKind::from_name(kind.as_str()), Some(kind));
    }
    assert_eq!(ErrorKind::from_name("usage"), Some(ErrorKind::Usage));
    assert_eq!(ErrorKind::from_name("nope"), None);
}

#[test]
fn integer_arithmetic_is_checked() {
    assert_eq!(eval("(/ -7 2)"), Ok("-4".into()));
    assert_eq!(eval("(mod -7 2)"), Ok("1".into()));
    assert_eq!(eval("(mod 7 -2)"), Ok("-1".into()));
    assert_eq!(eval("(* 4611686018427387904 2)"), Err(ErrorKind::Overflow));
    assert_eq!(eval("(- -9223372036854775808)"), Err(ErrorKind::Overflow));
    assert_eq!(eval("(/ 1 0)"), Err(ErrorKind::DivByZero));
}

#[test]
fn display_and_readable_differ_only_for_strings_and_nil() {
    let mut interp = Interp::bare();
    let v = interp
        .eval_source("(list nil \"a\\\"b\" :k 'sym (list true 1))")
        .unwrap();
    let names = interp.names();
    assert_eq!(
        grue::readable(&v, names),
        "(nil \"a\\\"b\" :k sym (true 1))"
    );
    // Elements stay readable inside a collection, even in display mode.
    assert_eq!(grue::display(&v, names), "(nil \"a\\\"b\" :k sym (true 1))");
    assert_eq!(grue::display(&Value::Nil, names), "");
    assert_eq!(grue::display(&Value::str("raw"), names), "raw");
    assert_eq!(grue::readable(&Value::str("raw"), names), "\"raw\"");
}

#[test]
fn a_constant_sees_only_earlier_definitions() {
    let load = |src: &str| {
        let world = grue::load_sources(&[("t.grue", src)]).unwrap();
        let mut names = world.names.clone();
        let state = grue::MemoryWorld::new(&world, &mut names);
        Interp::load(&world, &state, names)
            .map(|_| ())
            .map_err(|e| e.kind)
    };
    assert_eq!(load("(def a 1) (def b (+ a 1))"), Ok(()));
    // A forward reference is `unbound` at load, whether to a constant or a
    // function defined later.
    assert_eq!(load("(def b (+ a 1)) (def a 1)"), Err(ErrorKind::Unbound));
    assert_eq!(load("(def b (f)) (defn f () 1)"), Err(ErrorKind::Unbound));
}
