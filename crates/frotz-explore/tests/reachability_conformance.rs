//! Conformance with Python's `frotz.reachability`, over the room graph of
//! every game, and against petgraph's own SCC algorithms.
//!
//! The gitignored `fixtures/reach/<game>.json` come from
//! `scripts/frotz_fixtures.py`: rooms, edges, barriers and dark rooms; and,
//! from the player's start room under three gate states (all open, only
//! ungated edges, every other barrier closed), the reachable rooms, the SCC
//! partition, and the required barriers of every target. Python's component
//! order is arbitrary (it iterates a set), so partitions are compared as sets
//! of sets.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use frotz_explore::reachability::{
    RoomEdge, RoomGraph, build_room_graph, dark_rooms, is_reachable, reachable_rooms,
    required_barriers, sccs,
};
use petgraph::algo::{kosaraju_scc, tarjan_scc};
use petgraph::visit::EdgeFiltered;
use serde_json::Value;

type Gate = Box<dyn Fn(&RoomEdge) -> bool>;

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

fn partition(comps: Vec<BTreeSet<String>>) -> BTreeSet<BTreeSet<String>> {
    comps.into_iter().collect()
}

fn gates(graph: &RoomGraph) -> Vec<(&'static str, Gate)> {
    let closed: BTreeSet<String> = graph.barriers().into_iter().step_by(2).collect();
    vec![
        ("open", Box::new(|_| true)),
        ("ungated", Box::new(|e| e.via.is_none())),
        (
            "half",
            Box::new(move |e| e.via.as_ref().is_none_or(|v| !closed.contains(v))),
        ),
    ]
}

#[test]
fn room_graphs_match_pythons_on_every_game() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("tests/fixtures/reach");
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e} (run scripts/frotz_fixtures.py)", dir.display()))
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    let (mut rooms_total, mut required_total, mut queries) = (0, 0, 0);
    for file in &files {
        let game = file.file_stem().unwrap().to_str().unwrap();
        let want: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        let world = grue::load_dir(root.join("../../games").join(game)).unwrap();
        let graph = build_room_graph(&world);

        let mut rooms: Vec<String> = graph.rooms().map(str::to_owned).collect();
        rooms.sort();
        assert_eq!(rooms, strings(&want["rooms"]), "{game}: rooms");
        let mut edges: Vec<Value> = graph
            .edges()
            .map(|e| serde_json::json!([e.src, e.dst, e.direction, e.via]))
            .collect();
        edges.sort_by_key(ToString::to_string);
        let mut want_edges = want["edges"].as_array().unwrap().clone();
        want_edges.sort_by_key(ToString::to_string);
        assert_eq!(edges, want_edges, "{game}: edges");
        let barriers: Vec<String> = graph.barriers().into_iter().collect();
        assert_eq!(barriers, strings(&want["barriers"]), "{game}: barriers");
        let dark: Vec<String> = dark_rooms(&world).into_iter().collect();
        assert_eq!(dark, strings(&want["dark"]), "{game}: dark rooms");

        // Every room as a start, all edges open.
        for (room, count) in want["reach_counts"].as_object().unwrap() {
            let got = reachable_rooms(&graph, room, |_| true).len();
            assert_eq!(
                got as u64,
                count.as_u64().unwrap(),
                "{game}: reach from {room}"
            );
            queries += 1;
        }

        // From the player's start, under each gate state.
        let gates = gates(&graph);
        if let Some(start) = want["start"].as_str() {
            for (name, gate) in &gates {
                assert_eq!(
                    reachable_rooms(&graph, start, gate)
                        .into_iter()
                        .collect::<Vec<_>>(),
                    strings(&want["reach"][name]),
                    "{game}: reach from {start} under {name}"
                );
                queries += 1;
            }
            let unreachable: Vec<&str> = rooms
                .iter()
                .map(String::as_str)
                .filter(|r| !is_reachable(&graph, start, r, |_| true))
                .collect();
            assert_eq!(
                unreachable,
                strings(&want["unreachable"]),
                "{game}: unreachable from {start}"
            );
            let mut required = BTreeMap::new();
            for room in &rooms {
                if room != start && !unreachable.contains(&room.as_str()) {
                    let barriers = required_barriers(&graph, start, room);
                    if !barriers.is_empty() {
                        required.insert(room.clone(), barriers.into_iter().collect::<Vec<_>>());
                    }
                }
            }
            let want_required: BTreeMap<String, Vec<String>> = want["required"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), strings(v)))
                .collect();
            assert_eq!(
                required, want_required,
                "{game}: required barriers from {start}"
            );
            required_total += required.len();
            queries += rooms.len();
        }

        // The SCC partition under each gate state, and against petgraph.
        for (name, gate) in &gates {
            let got = partition(sccs(&graph, gate));
            let want_sccs: BTreeSet<BTreeSet<String>> = want["sccs"][name]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| strings(c).into_iter().collect())
                .collect();
            assert_eq!(got, want_sccs, "{game}: sccs under {name}");
            assert_eq!(
                got.len(),
                sccs(&graph, gate).len(),
                "{game}: a room in two components"
            );

            let pg = graph.as_petgraph();
            let open = EdgeFiltered::from_fn(pg, |e| gate(e.weight()));
            let named = |comps: Vec<Vec<petgraph::graph::NodeIndex>>| {
                partition(
                    comps
                        .into_iter()
                        .map(|c| c.into_iter().map(|n| pg[n].clone()).collect())
                        .collect(),
                )
            };
            assert_eq!(
                got,
                named(tarjan_scc(&open)),
                "{game}: petgraph tarjan under {name}"
            );
            assert_eq!(
                got,
                named(kosaraju_scc(&open)),
                "{game}: petgraph kosaraju under {name}"
            );
            queries += 1;
        }
        rooms_total += rooms.len();
    }
    println!(
        "reachability fixtures: {} games, {rooms_total} rooms, {required_total} required-barrier \
         entries, {queries} queries compared",
        files.len()
    );
    assert_eq!(files.len(), 4, "mini, testgame, zork1, lurkinghorror");
}
