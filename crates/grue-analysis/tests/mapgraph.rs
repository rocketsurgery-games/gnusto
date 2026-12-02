//! Conformance for the map graph against `frotz map`.
//!
//! `tests/fixtures/map/` (gitignored, written by `scripts/analysis_fixtures.py`)
//! holds Python's stdout and exit status for `frotz map` plain, `--rooms`,
//! `--dot` (to stdout), `--strict` and `--strict-refs`: `cases.json` for small
//! worlds, `games.json` for every game. [`frotz_map`] below is the test-only
//! stand-in for the CLI; it is the logic `cmd_map` will have in the frotz crate.

use std::fs;
use std::path::{Path, PathBuf};

use grue::GrueWorld;
use grue_analysis::{DanglingKind, MapReport, build_map, format_text, to_dot};
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> Value {
    let path = root()
        .join("crates/grue-analysis/tests/fixtures/map")
        .join(name);
    assert!(
        path.is_file(),
        "no fixtures: run `uv run python scripts/analysis_fixtures.py` (scripts/check does it)"
    );
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// What `frotz map <game> <flags>` prints, as (stdout, exit status).
fn frotz_map(world: &GrueWorld, run: &str) -> (String, i64) {
    let report = build_map(world);
    if run == "dot" {
        return (format!("{}\n", to_dot(world)), 0);
    }
    let text = format!("{}\n", format_text(world, &report, run == "rooms"));
    let fails = report.fails(run == "strict", run == "strict_refs");
    (text, i64::from(fails))
}

fn compare(label: &str, world: &GrueWorld, runs: &Value, failures: &mut Vec<String>) -> usize {
    let runs = runs.as_object().unwrap();
    for (run, want) in runs {
        let (text, status) = frotz_map(world, run);
        if text != want["stdout"].as_str().unwrap() || status != want["status"].as_i64().unwrap() {
            failures.push(format!("{label} ({run}): {text:?} {status}"));
        }
    }
    runs.len()
}

#[test]
fn cases_match_python() {
    let cases = fixture("cases.json");
    let cases = cases.as_array().unwrap();
    let mut failures = Vec::new();
    let mut runs = 0;
    for case in cases {
        let source = case["source"].as_str().unwrap();
        let world = grue::load_sources(&[("case.grue", source)]).unwrap();
        runs += compare(
            case["name"].as_str().unwrap(),
            &world,
            &case["runs"],
            &mut failures,
        );
    }
    println!("{} map cases compared ({runs} outputs)", cases.len());
    assert!(failures.is_empty(), "map differs:\n{failures:#?}");
}

#[test]
fn games_match_python() {
    let games = fixture("games.json");
    let games = games.as_object().unwrap();
    assert!(!games.is_empty());
    let mut failures = Vec::new();
    let mut runs = 0;
    for (name, game_runs) in games {
        let world = grue::load_dir(root().join("games").join(name)).unwrap();
        runs += compare(name, &world, game_runs, &mut failures);
    }
    println!("{} games mapped ({runs} outputs), identical", games.len());
    assert!(failures.is_empty(), "map differs:\n{failures:#?}");
}

// --- the unit tests of tests/frotz/test_map.py ---------------------------------

const CLEAN: &str = r#"
(world :name "Clean" :player @player)
(room @a :description "A" :exits ((north :to @b) (west :blocked "A wall.")))
(room @b :description "B" :exits ((south :to @a) (in :to @a :via @door)))
(object @player :location @a)
(object @door :location @b :properties (:door true))
(object @thing :location @a :properties (:takeable true))
"#;

const DANGLING: &str = r#"
(world :name "Dangling" :player @player)
(room @a :description "A"
  :exits ((north :to @nowhere)          ; dangling exit target
          (east :to @b :via @ghostdoor)) ; dangling :via
  :visible (@phantom))                   ; dangling :visible
(room @b :description "B" :exits ((west :to @a)))
(object @player :location @a)
(object @orphan :location @limbo)        ; object in limbo
"#;

fn world(source: &str) -> GrueWorld {
    grue::parse_sources(&[("map.grue", source)]).unwrap()
}

fn targets(report: &MapReport, kind: DanglingKind) -> Vec<&str> {
    report
        .dangling_of(kind)
        .map(|d| d.target.as_str())
        .collect()
}

#[test]
fn clean_world_has_no_dangling_refs() {
    let report = build_map(&world(CLEAN));
    assert_eq!(report.room_count, 2);
    assert_eq!(report.exit_count, 3); // a->b, b->a, b->a (via door)
    assert_eq!(report.blocked_count, 1); // a west :blocked
    assert!(report.dangling.is_empty());
}

#[test]
fn dangling_exit_target_is_frontier() {
    let report = build_map(&world(DANGLING));
    let exits: Vec<_> = report.dangling_of(DanglingKind::Exit).collect();
    assert_eq!(exits.len(), 1);
    assert_eq!(
        (exits[0].source.as_str(), exits[0].target.as_str()),
        ("@a", "@nowhere")
    );
    assert_eq!(report.frontier(), ["@nowhere"]);
}

#[test]
fn dangling_via_visible_and_limbo() {
    let report = build_map(&world(DANGLING));
    assert_eq!(targets(&report, DanglingKind::Via), ["@ghostdoor"]);
    assert_eq!(targets(&report, DanglingKind::Visible), ["@phantom"]);
    let limbo: Vec<_> = report.dangling_of(DanglingKind::Location).collect();
    assert_eq!(limbo.len(), 1);
    assert_eq!(
        (limbo[0].source.as_str(), limbo[0].target.as_str()),
        ("@orphan", "@limbo")
    );
}

#[test]
fn nil_location_is_not_limbo() {
    let w = world(
        r#"
        (world :name "Scenery" :player @player)
        (room @a :description "A" :visible (@fog))
        (object @player :location @a)
        (object @fog :location nil :properties (:nodesc true))
        "#,
    );
    assert!(build_map(&w).dangling.is_empty());
}

#[test]
fn text_report_lists_frontier() {
    let w = world(DANGLING);
    let text = format_text(&w, &build_map(&w), false);
    assert!(text.contains("Frontier"));
    assert!(text.contains("@nowhere"));
    assert!(text.contains("@ghostdoor"));
}

#[test]
fn dot_marks_frontier_dashed() {
    let dot = to_dot(&world(DANGLING));
    assert!(dot.contains("digraph map"));
    assert!(dot.contains("\"@a\" -> \"@nowhere\""));
    assert!(dot.contains("\"@nowhere\" [style=dashed"));
}

#[test]
fn strict_gates() {
    let report = build_map(&world(DANGLING));
    assert!(report.fails(true, false));
    assert!(report.fails(false, true)); // has :via and :visible typos
    assert!(!report.fails(false, false));
    let clean = build_map(&world(CLEAN));
    assert!(!clean.fails(true, true));
}
