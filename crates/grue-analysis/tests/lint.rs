//! Conformance for the lints against Python's `grue.lint` and `frotz lint`.
//!
//! `tests/fixtures/lint/` (gitignored, written by `scripts/analysis_fixtures.py`)
//! holds `cases.json` (lint sources with Python's findings and the exact
//! `frotz lint` text and status, with and without `--strict`) and `games.json`
//! (`frotz lint games/<game>` for every game). The Rust side prints through
//! [`lint_report`], the same text `frotz lint` will print.

use std::fs;
use std::path::{Path, PathBuf};

use grue_analysis::{
    LintFinding, Severity, lint_entity_refs, lint_events, lint_property_reads,
    lint_property_writes, lint_report, lint_world,
};
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> Value {
    let path = root()
        .join("crates/grue-analysis/tests/fixtures/lint")
        .join(name);
    assert!(
        path.is_file(),
        "no fixtures: run `uv run python scripts/analysis_fixtures.py` (scripts/check does it)"
    );
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// What `frotz lint <path>` prints and returns, as (stdout, exit status).
fn frotz_lint(world: &grue::GrueWorld, path: &str, strict: bool) -> (String, i64) {
    let label = if world.name.is_empty() {
        path
    } else {
        &world.name
    };
    let (text, fails) = lint_report(label, &lint_world(world), strict);
    (text, i64::from(fails))
}

#[test]
fn cases_match_python() {
    let cases = fixture("cases.json");
    let cases = cases.as_array().unwrap();
    let mut failures = Vec::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let source = case["source"].as_str().unwrap();

        // Findings from a world without the built-ins, as `parse_grue` builds.
        let bare = grue::parse_sources(&[("case.grue", source)]).unwrap();
        let findings: Vec<[String; 3]> = lint_world(&bare)
            .into_iter()
            .map(|f| [f.entity, f.severity.as_str().to_owned(), f.message])
            .collect();
        let expected: Vec<[String; 3]> = case["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                let f = f.as_array().unwrap();
                [0, 1, 2].map(|i| f[i].as_str().unwrap().to_owned())
            })
            .collect();
        if findings != expected {
            failures.push(format!("{name}: findings {findings:#?} vs {expected:#?}"));
        }

        // The CLI text, from a world with the built-ins merged in.
        let loaded = grue::load_sources(&[("case.grue", source)]).unwrap();
        for (strict, stdout, status) in [
            (false, "stdout", "status"),
            (true, "strict_stdout", "strict_status"),
        ] {
            let (text, code) = frotz_lint(&loaded, "case.grue", strict);
            if text != case[stdout].as_str().unwrap() || code != case[status].as_i64().unwrap() {
                failures.push(format!("{name} (strict={strict}): {text:?} {code}"));
            }
        }
    }
    println!("{} lint cases compared", cases.len());
    assert!(failures.is_empty(), "lint differs:\n{failures:#?}");
}

#[test]
fn games_match_python() {
    let games = fixture("games.json");
    let games = games.as_object().unwrap();
    assert!(!games.is_empty());
    let mut failures = Vec::new();
    for (name, runs) in games {
        let rel = format!("games/{name}");
        let world = grue::load_dir(root().join(&rel)).unwrap();
        for (strict, key) in [(false, "normal"), (true, "strict")] {
            let (text, code) = frotz_lint(&world, &rel, strict);
            let want = &runs[key];
            if text != want["stdout"].as_str().unwrap() || code != want["status"].as_i64().unwrap()
            {
                failures.push(format!("{name} (strict={strict}): {text:?} {code}"));
            }
        }
    }
    println!("{} games linted, identical", games.len());
    assert!(failures.is_empty(), "lint differs:\n{failures:#?}");
}

// --- the unit tests of tests/grue/test_lint.py ---------------------------------

const BROKEN: &str = r#"
(world :name "t" :player @p)
(room @r :description "R")
(object @p :location @r :properties (:comp-cnt 0))
(object @paper :location @r
  :behaviors (:read (fn () (effects (queue @compulsion 2) (success)))))
(event compulsion :location @r
  :on-turn (condp = (:comp-cnt @p)
    0 (effects (set @p :comp-cnt 1) (narrate "page1") (success))
    1 (effects (set @p :comp-cnt 2) (narrate "page2") (success))
    (effects (dequeue @compulsion) (success))))
"#;

fn world(source: &str) -> grue::GrueWorld {
    grue::parse_sources(&[("t.grue", source)]).unwrap()
}

#[test]
fn flags_finite_counter_event_without_requeue() {
    let findings = lint_events(&world(BROKEN));
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].entity, "compulsion");
    assert!(findings[0].message.contains("fires once"));
    assert_eq!(findings[0].severity, Severity::Warning);
}

#[test]
fn self_requeue_clears_the_warning() {
    let fixed = BROKEN
        .replace(
            r#"(set @p :comp-cnt 1) (narrate "page1")"#,
            r#"(set @p :comp-cnt 1) (queue @compulsion 1) (narrate "page1")"#,
        )
        .replace(
            r#"(set @p :comp-cnt 2) (narrate "page2")"#,
            r#"(set @p :comp-cnt 2) (queue @compulsion 1) (narrate "page2")"#,
        );
    assert!(lint_events(&world(&fixed)).is_empty());
}

#[test]
fn indefinite_queue_clears_the_warning() {
    let indefinite = BROKEN.replace("(queue @compulsion 2)", "(queue @compulsion)");
    assert!(lint_events(&world(&indefinite)).is_empty());
}

const BAD_WRITES: &str = r#"
(world :name "t" :player @p)
(room @r :description "R")
(object @p :location @r :properties (:comp-cnt 0))
(object @npc :location @r :properties (:person true))
(object @door :location @r :properties (:openable true)
  :behaviors (:kick (fn () (effects (set ?self :dented true) (success)))))
(event surprise :location @r
  :on-turn (effects (set @npc :invisible true) (success)))
"#;

#[test]
fn flags_undeclared_literal_and_self_writes() {
    let findings = lint_property_writes(&world(BAD_WRITES));
    let flagged: Vec<(&str, bool)> = findings
        .iter()
        .map(|f| (f.entity.as_str(), f.message.contains("(:invisible @npc)")))
        .collect();
    assert!(flagged.contains(&("@npc", true))); // literal @entity in an event
    assert!(
        findings
            .iter()
            .any(|f| f.entity == "@door" && f.message.contains(":dented"))
    );
    assert!(findings.iter().all(|f| f.severity == Severity::Error));
}

#[test]
fn declared_and_implied_properties_are_clean() {
    let src = r#"
    (world :name "t" :player @p)
    (room @r :description "R")
    (object @p :location @r)
    (object @door :location @r :properties (:openable true :dented false)
      :behaviors (:kick (fn () (effects (set ?self :dented true) (set ?self :open true) (success)))))
    "#;
    assert!(lint_property_writes(&world(src)).is_empty());
}

#[test]
fn unresolvable_targets_are_skipped() {
    let src = r#"
    (world :name "t" :player @p)
    (room @r :description "R")
    (object @p :location @r)
    (object @thing :location @r
      :behaviors (:zap (fn () (effects (set ?actor :zapped true) (success)))))
    "#;
    assert!(lint_property_writes(&world(src)).is_empty());
}

#[test]
fn lurking_horror_is_lint_clean() {
    let world = grue::load_dir(root().join("games/lurkinghorror")).unwrap();
    let findings = lint_world(&world);
    assert!(
        findings.is_empty(),
        "{}",
        findings
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}

const READ_WORLD: &str = r#"
(world :player @p)
(room @r :description "r")
(object @p :location @r)
(object @a :location @r :properties (:open true)
  :behaviors (:look (fn () (success (str EXPR)))))
(object @b :location @r :properties (:open false))
"#;

fn read_lint(expr: &str) -> Vec<LintFinding> {
    lint_property_reads(&world(&READ_WORLD.replace("EXPR", expr)))
}

#[test]
fn read_lint_flags_a_literal_undeclared_read() {
    let findings = read_lint("(:locked @b)");
    assert_eq!(findings.len(), 1);
    assert_eq!(
        (findings[0].entity.as_str(), findings[0].severity),
        ("@b", Severity::Error)
    );
    assert!(
        findings[0]
            .message
            .contains("reads undeclared property (:locked @b)")
    );
}

#[test]
fn read_lint_flags_an_undeclared_self_read_in_own_behavior() {
    let entities: Vec<_> = read_lint("(:locked ?self)")
        .into_iter()
        .map(|f| f.entity)
        .collect();
    assert_eq!(entities, ["@a"]);
}

#[test]
fn read_lint_accepts_declared_defaulted_and_unverifiable_reads() {
    assert!(read_lint("(:open @a)").is_empty());
    assert!(read_lint("(:locked @b false)").is_empty()); // default given
    assert!(read_lint("(:locked ?actor)").is_empty()); // not verifiable
    assert!(read_lint("(:locked {:locked 1})").is_empty()); // a map, not an entity
}

#[test]
fn entity_refs_split_errors_from_quoted_warnings() {
    let src = r#"
    (world :player @p)
    (room @r :description "r")
    (object @p :location @r)
    (def friends '(@alice))
    (object @a :location @r :behaviors (:look (fn () (move @ghost @r))))
    "#;
    let findings = lint_entity_refs(&world(src));
    let summary: Vec<_> = findings
        .iter()
        .map(|f| (f.entity.as_str(), f.severity))
        .collect();
    assert_eq!(
        summary,
        [("@a", Severity::Error), ("def friends", Severity::Warning)]
    );
}
