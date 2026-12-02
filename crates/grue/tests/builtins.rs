//! The standard library against a small world: the queries the conformance
//! table's fixtures do not reach, and the places this port follows the spec
//! where Python does not.

use grue::{ErrorKind, Interp, MemoryWorld, load_sources, readable};

const WORLD: &str = r#"
(world :name "T" :player @me :start-events (tick))
(room @hall :description "A hall."
  :ldesc "The long hall."
  :visible (@mural)
  :exits ((north :to @attic :via @hatch) (east :blocked "No way.") (ne :to @attic)))
(room @attic :description (fn () (str "Attic of " (:name ?self)))
  :properties (:name "gnusto"))
(object @me :location @hall)
(object @hatch :location @hall :description "a hatch")
(object @sack :location @hall :flags (container openable)
  :properties (:name "sack"))
(object @coin :location @sack)
(object @mural :location @attic)
(object @quiet :location @hall :properties (:nodesc true :invisible false))
(object @ghost :location @hall :properties (:invisible true))
(event tick :on-turn (effects (success)))
"#;

fn run(src: &str) -> Result<String, ErrorKind> {
    let world = load_sources(&[("t.grue", WORLD)]).unwrap();
    let mut names = world.names.clone();
    let state = MemoryWorld::new(&world, &mut names);
    let mut interp = Interp::load(&world, &state, names).map_err(|e| e.kind)?;
    let v = interp.eval_source(src).map_err(|e| e.kind)?;
    Ok(readable(&v, interp.names()))
}

fn ok(src: &str) -> String {
    run(src).unwrap_or_else(|k| panic!("{src}: error {k}"))
}

#[test]
fn exits_and_direction_synonyms() {
    assert_eq!(ok("(exits)"), r#"{"north" @attic "ne" @attic}"#);
    assert_eq!(ok("(exit? @me \"north\")"), "true");
    assert_eq!(ok("(exit? @me \"n\")"), "true");
    assert_eq!(ok("(exit-to @me \"northeast\")"), "@attic");
    assert_eq!(ok("(exit-via @me \"north\")"), "@hatch");
    assert_eq!(ok("(exit-via @me \"ne\")"), "nil");
    // A message-only blocked exit exists but leads nowhere.
    assert_eq!(ok("(exit? @me \"east\")"), "true");
    assert_eq!(ok("(exit-to @me \"east\")"), "nil");
    assert_eq!(ok("(exit? @me \"south\")"), "false");
    // A direction that is not a string names no exit.
    assert_eq!(ok("(exit? @me :north)"), "false");
    assert_eq!(ok("(exit? nil \"north\")"), "false");
}

#[test]
fn containment_and_visibility() {
    assert_eq!(ok("(contents @sack)"), "(@coin)");
    assert_eq!(ok("(contents @hall)"), "(@me @hatch @sack @quiet @ghost)");
    assert_eq!(ok("(inside? @coin @hall)"), "true");
    assert_eq!(ok("(inside? @coin @sack)"), "true");
    assert_eq!(ok("(inside? @sack @coin)"), "false");
    assert_eq!(ok("(in-room? @coin @hall @attic)"), "false");
    assert_eq!(ok("(in-room? @sack @attic @hall)"), "true");
    // A closed container hides its contents; the room's :visible list shows
    // scenery from elsewhere; :invisible hides.
    assert_eq!(ok("(visible? @coin)"), "false");
    assert_eq!(ok("(visible? @mural)"), "true");
    assert_eq!(ok("(visible? @ghost)"), "false");
    // The room listing leaves out :nodesc objects.
    assert_eq!(ok("(visible)"), "(@hatch @sack @mural)");
    // `nil` is an unset binding: it names nothing.
    assert_eq!(ok("(loc nil)"), "nil");
    assert_eq!(ok("(visible? nil)"), "false");
    assert_eq!(run("(loc 5)"), Err(ErrorKind::TypeError));
    assert_eq!(run("(contents (list 1))"), Err(ErrorKind::TypeError));
}

#[test]
fn descriptions() {
    assert_eq!(ok("(desc @hatch)"), "\"a hatch\"");
    assert_eq!(ok("(desc @sack)"), "\"\"");
    // A computed description runs with ?self bound to the entity.
    assert_eq!(ok("(desc @attic)"), "\"Attic of gnusto\"");
    assert_eq!(ok("(ldesc @hall)"), "\"The long hall.\"");
    assert_eq!(ok("(room-description)"), "\"The long hall.\"");
    assert_eq!(ok("(room-description @attic)"), "\"\"");
    assert_eq!(run("(room-description @hall @hall)"), Err(ErrorKind::Arity));
}

#[test]
fn queue_and_events() {
    assert_eq!(ok("(queued? @tick)"), "true");
    assert_eq!(ok("(queued? tick)"), "true");
    assert_eq!(ok("(let ((?e @tick)) (queued? ?e))"), "true");
    assert_eq!(ok("(queued? @hatch)"), "false");
    assert_eq!(run("(queued? 5)"), Err(ErrorKind::TypeError));
}

#[test]
fn properties_flags_and_implied_state() {
    assert_eq!(ok("(:container @sack)"), "true");
    // `:openable` implies `:open false`.
    assert_eq!(ok("(:open @sack)"), "false");
    assert_eq!(ok("(prop @sack name)"), "\"sack\"");
    assert_eq!(ok("(prop @sack :name)"), "\"sack\"");
    assert_eq!(ok("(prop @sack \"name\")"), "\"sack\"");
    assert_eq!(run("(prop @sack 5)"), Err(ErrorKind::TypeError));
    assert_eq!(
        run("(prop @sack other)"),
        Err(ErrorKind::UndeclaredProperty)
    );
    assert_eq!(ok("(get-in @sack '(:name))"), "\"sack\"");
    // `description` and `location` are declared on every entity.
    assert_eq!(ok("(:location @coin)"), "nil");
}

#[test]
fn builtins_from_grue_source_and_as_values() {
    // `first`, `empty?`, `inventory`, `held?` come from builtins.grue.
    assert_eq!(ok("(first '(7 8))"), "7");
    assert_eq!(ok("(empty? nil)"), "true");
    assert_eq!(ok("(inventory)"), "()");
    assert_eq!(ok("(held? @sack)"), "false");
    assert_eq!(ok("(here? @sack)"), "true");
    // Builtins and global functions are values.
    assert_eq!(ok("(reduce + 0 '(1 2 3))"), "6");
    assert_eq!(ok("(map first '((1 2) (3)))"), "(1 3)");
    assert_eq!(ok("(filter nil? (list 1 nil 2 nil))"), "(nil nil)");
    assert_eq!(ok("(-> '(5 6) first (+ 1))"), "6");
    // A lexical function shadows a global of the same name.
    assert_eq!(ok("(let ((first (fn (?x) :mine))) (first '(1)))"), ":mine");
}

#[test]
fn nil_is_the_empty_sequence() {
    for src in [
        "(map first nil)",
        "(filter first nil)",
        "(remove first nil)",
        "(keep first nil)",
        "(some first nil)",
        "(for (?x nil) ?x)",
        "(rest nil)",
        "(concat nil nil)",
        "(list-set nil 0 1)",
    ] {
        let want = match src {
            "(some first nil)" => Ok("nil"),
            "(list-set nil 0 1)" => Err(ErrorKind::Index),
            _ => Ok("()"),
        };
        assert_eq!(run(src).as_deref().map_err(|e| *e), want, "{src}");
    }
    assert_eq!(ok("(reduce + 7 nil)"), "7");
    assert_eq!(ok("(every? first nil)"), "true");
    assert_eq!(ok("(nth nil 0 :d)"), ":d");
    assert_eq!(run("(nth nil 0)"), Err(ErrorKind::Index));
}

#[test]
fn match_with_nil_and_symbol_patterns() {
    assert_eq!(ok("(match (nil) ((nil) 1) ((_) 2))"), "1");
    assert_eq!(ok("(match ('a) ((b) 1) ((a) 2))"), "2");
    assert_eq!(
        ok("(match (@sack 5) ((@hatch _) :no) ((@sack ?n) ?n))"),
        "5"
    );
    assert_eq!(run("(match (1) (_ 2))"), Err(ErrorKind::TypeError));
    assert_eq!(run("(match (1 2) ((1) 2))"), Err(ErrorKind::Arity));
}

#[test]
fn threading_and_condp() {
    assert_eq!(ok("(-> 5 (+ 3) (* 2))"), "16");
    assert_eq!(
        ok("(->> (range 5) (filter (fn (?x) (> ?x 2))) (map (fn (?x) (* ?x 2))))"),
        "(6 8)"
    );
    assert_eq!(ok("(cond-> 1 true (+ 10) false (+ 100))"), "11");
    assert_eq!(ok("(cond->> (list) true (cons 1) true (cons 2))"), "(2 1)");
    // Symbols and nil flow through unchanged (no re-evaluation).
    assert_eq!(ok("(-> 'foo (list 1))"), "(foo 1)");
    assert_eq!(ok("(-> nil (list 1))"), "(nil 1)");
    assert_eq!(ok("(condp = :b :a 1 :b 2 3)"), "2");
    assert_eq!(
        ok("(condp = 'low low :is-low high :is-high :none)"),
        ":is-low"
    );
    assert_eq!(ok("(condp = 7 1 :one 2 :two :other)"), ":other");
    assert_eq!(ok("(condp > 5 10 :small 1 :big)"), ":small");
    assert_eq!(ok("(let ((x 3)) (condp = 3 x :same :diff))"), ":same");
}

#[test]
fn strings_and_printing() {
    assert_eq!(ok("(count \"héllo\")"), "5");
    assert_eq!(ok("(nth \"héllo\" 1)"), "\"é\"");
    assert_eq!(ok("(rest \"abc\")"), "(\"b\" \"c\")");
    assert_eq!(ok("(join \", \" '(1 \"a\" :k))"), "\"1, a, :k\"");
    assert_eq!(ok("(pr-str \"tab\\there\")"), "\"\\\"tab\\\\there\\\"\"");
}

#[test]
fn print_records_readable_lines() {
    let mut interp = Interp::bare();
    let v = interp.eval_source("(print 1 \"two\" nil)").unwrap();
    assert_eq!(readable(&v, interp.names()), "nil");
    assert_eq!(interp.take_output(), ["1", "\"two\"", "nil"]);
    assert!(interp.take_output().is_empty());
}

#[test]
fn range_edges() {
    assert_eq!(ok("(range 3 0 -1)"), "(3 2 1)");
    assert_eq!(ok("(range 0 3 5)"), "(0)");
    assert_eq!(run("(range 0 3 0)"), Err(ErrorKind::TypeError));
    assert_eq!(run("(range 1 2 3 4)"), Err(ErrorKind::Arity));
    assert_eq!(
        ok("(range 9223372036854775806 9223372036854775807)"),
        "(9223372036854775806)"
    );
}

#[test]
fn arity_of_builtins_is_checked() {
    assert_eq!(run("(count)"), Err(ErrorKind::Arity));
    assert_eq!(run("(count 1 2)"), Err(ErrorKind::Arity));
    assert_eq!(run("(assoc {} :a)"), Err(ErrorKind::Arity));
    assert_eq!(run("(map first)"), Err(ErrorKind::Arity));
    assert_eq!(run("(map 5 '(1))"), Err(ErrorKind::TypeError));
    assert_eq!(run("(player 1)"), Err(ErrorKind::Arity));
    // Applying a builtin through a variable checks the same way.
    assert_eq!(run("(let ((f count)) (f))"), Err(ErrorKind::Arity));
}
