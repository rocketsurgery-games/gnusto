//! Tests for the gated room-graph reachability core. A port of
//! `tests/frotz/test_reachability.py`.

use std::collections::BTreeSet;

use frotz_explore::reachability::{
    RoomGraph, build_room_graph, dark_rooms, is_reachable, reachable_rooms, regions,
    required_barriers, sccs,
};

fn world(source: &str) -> grue::GrueWorld {
    grue::parse_sources(&[("rg.grue", source)]).unwrap()
}

fn set(rooms: &[&str]) -> BTreeSet<String> {
    rooms.iter().map(|r| (*r).to_owned()).collect()
}

// Linear map with one gated middle edge and an alternative bypass:
//   a --north--> b --east[via @gate]--> c
//   a --------up------------> c            (bypass, ungated)
// plus a one-way drop d -> a, and a dark room e off c.
const WORLD: &str = r#"
(world :name "RG" :player @player)
(room @a :description "A"
  :exits ((north :to @b) (up :to @c) (down :to @d)))
(room @b :description "B"
  :exits ((south :to @a) (east :to @c :via @gate)))
(room @c :description "C"
  :exits ((west :to @b) (in :to @e)))
(room @d :description "D")            ; d is a sink: no way back up (one-way a->d)
(room @e :description "E dark" :properties (:lit false))
(object @player :location @a)
(object @gate :location @b :properties (:door true))
"#;

fn graph() -> RoomGraph {
    build_room_graph(&world(WORLD))
}

#[test]
fn build_skips_blocked_and_dangling() {
    let g = build_room_graph(&world(
        r#"
        (world :name "X" :player @player)
        (room @a :description "A"
          :exits ((north :to @b) (west :blocked "wall") (east :to @ghost)))
        (room @b :description "B" :exits ((south :to @a)))
        (object @player :location @a)
        "#,
    ));
    let dirs: BTreeSet<(&str, &str, &str)> = g
        .edges()
        .map(|e| (e.src.as_str(), e.dst.as_str(), e.direction.as_str()))
        .collect();
    assert!(dirs.contains(&("@a", "@b", "north")));
    assert!(dirs.contains(&("@b", "@a", "south")));
    // The blocked exit (no :to) and the dangling @ghost are excluded.
    assert_eq!(dirs.len(), 2);
}

#[test]
fn reachable_all_open() {
    let g = graph();
    // From @a everything is reachable (including via the gate, treated open).
    assert_eq!(
        reachable_rooms(&g, "@a", |_| true),
        set(&["@a", "@b", "@c", "@d", "@e"])
    );
    // @d is a sink: only itself reachable.
    assert_eq!(reachable_rooms(&g, "@d", |_| true), set(&["@d"]));
}

#[test]
fn reachable_respects_gate_predicate() {
    let g = graph();
    // Only ungated edges: still reach c via the ungated `up` bypass, then e;
    // b via north; d via down.
    assert_eq!(
        reachable_rooms(&g, "@a", |e| e.via.is_none()),
        set(&["@a", "@b", "@c", "@d", "@e"])
    );
    // From b with the gate closed and no way back to a, c cannot be reached
    // directly: the gate really blocks.
    assert_eq!(
        reachable_rooms(&g, "@b", |e| e.via.is_none() && e.dst != "@a"),
        set(&["@b"])
    );
}

#[test]
fn an_unknown_start_reaches_only_itself() {
    assert_eq!(
        reachable_rooms(&graph(), "@nowhere", |_| true),
        set(&["@nowhere"])
    );
}

#[test]
fn required_barriers_none_when_bypass_exists() {
    let g = graph();
    // c is reachable from a without the gate (via `up`), so @gate is NOT
    // required.
    assert!(is_reachable(&g, "@a", "@c", |_| true));
    assert!(required_barriers(&g, "@a", "@c").is_empty());
}

#[test]
fn required_barriers_when_gate_dominates() {
    // Remove the bypass: now the only route a->...->c is through the gate.
    let g = build_room_graph(&world(
        r#"
        (world :name "RG2" :player @player)
        (room @a :description "A" :exits ((north :to @b)))
        (room @b :description "B" :exits ((south :to @a) (east :to @c :via @gate)))
        (room @c :description "C" :exits ((west :to @b)))
        (object @player :location @a)
        (object @gate :location @b :properties (:door true))
        "#,
    ));
    assert!(is_reachable(&g, "@a", "@c", |_| true));
    assert_eq!(required_barriers(&g, "@a", "@c"), set(&["@gate"]));
    assert!(required_barriers(&g, "@a", "@a").is_empty());
}

#[test]
fn sccs_and_one_way_edges() {
    let g = graph();
    let comps: BTreeSet<BTreeSet<String>> = sccs(&g, |_| true).into_iter().collect();
    // a<->b (north/south), b<->c (east via gate / west): a, b, c together.
    // e is reachable from c but not back: its own SCC. d is a sink.
    let reg = regions(&g, |_| true);
    assert_eq!(reg["@b"], reg["@c"]); // b and c are mutually reachable
    assert_eq!(reg["@a"], reg["@b"]); // a joins them (a<->b)
    assert_ne!(reg["@e"], reg["@c"]); // one-way c->e: separate region
    assert_ne!(reg["@d"], reg["@a"]); // one-way a->d: separate region
    // Every room classified.
    assert_eq!(
        reg.keys().map(String::as_str).collect::<Vec<_>>(),
        ["@a", "@b", "@c", "@d", "@e"]
    );
    assert_eq!(
        comps,
        BTreeSet::from([set(&["@a", "@b", "@c"]), set(&["@e"]), set(&["@d"])])
    );
}

#[test]
fn sccs_follow_the_gate_state() {
    let g = graph();
    // With the gate shut: b->c is gone, but c->b (west) and a->c (up) are not
    // gated, so a, b and c are still one region.
    let comps: BTreeSet<BTreeSet<String>> = sccs(&g, |e| e.via.is_none()).into_iter().collect();
    assert!(comps.contains(&set(&["@a", "@b", "@c"])));
    // Also closing the bypass leaves c unreachable from a and b: it splits off.
    let comps: BTreeSet<BTreeSet<String>> = sccs(&g, |e| e.via.is_none() && e.direction != "up")
        .into_iter()
        .collect();
    assert!(comps.contains(&set(&["@a", "@b"])));
    assert!(comps.contains(&set(&["@c"])));
}

#[test]
fn dark_rooms_are_the_unlit_ones() {
    assert_eq!(dark_rooms(&world(WORLD)), set(&["@e"]));
}

#[test]
fn a_deep_corridor_does_not_overflow_the_stack() {
    // 20 000 rooms in a ring: Tarjan and BFS are not recursive.
    let n = 20_000;
    let mut source = String::from("(world :name \"Ring\" :player @player)\n");
    for i in 0..n {
        source.push_str(&format!(
            "(room @r{i} :description \"R\" :exits ((east :to @r{})))\n",
            (i + 1) % n
        ));
    }
    source.push_str("(object @player :location @r0)\n");
    let g = build_room_graph(&world(&source));
    assert_eq!(g.num_rooms(), n);
    assert_eq!(sccs(&g, |_| true).len(), 1);
    assert_eq!(reachable_rooms(&g, "@r0", |_| true).len(), n);
}
