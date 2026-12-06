//! The map graph: dangling references, the frontier, the text and DOT output
//! and the strict gates, on small worlds.

use grue::GrueWorld;
use grue_analysis::{DanglingKind, MapReport, build_map, format_text, to_dot};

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
