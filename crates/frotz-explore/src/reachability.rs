//! Gated room-graph reachability.
//!
//! A port of `src/frotz/reachability.py`, on [`petgraph`]. The movement
//! instance of the reversibility quotient described in
//! `docs/design/reachability-quotient.md`. Player movement is a reversible,
//! local operator, so instead of tracking `@player:location` as one of ~110
//! concrete rooms we reason about it as a graph-reachability question,
//! decoupled from the puzzle state space. This module is the shared primitive
//! behind three consumers:
//!
//! * `requires` / `depgraph`, backward: which barriers are *required* to reach
//!   a target room (the barriers on every path);
//! * `map` connectivity, forward: which rooms are reachable from here under
//!   the current gate state;
//! * the explorer's location abstraction (yak gnusto-otr.14): the SCC/region
//!   quotient of the movement graph.
//!
//! All queries operate on the static room graph built from the rooms' exits.
//! Message-only `:blocked` exits and exits whose `:to` is a dangling
//! (undefined) room are excluded (the map lint reports those separately).
//!
//! Nothing here is wired into the kernel or the CLI yet; the design yaks that
//! own the consumers do that.
//!
//! ```
//! use frotz_explore::reachability::{build_room_graph, is_reachable, required_barriers};
//!
//! let world = grue::parse_sources(&[(
//!     "g.grue",
//!     "(world :name \"G\" :player @player)
//!      (room @a :description \"A\" :exits ((north :to @b)))
//!      (room @b :description \"B\" :exits ((east :to @c :via @gate)))
//!      (room @c :description \"C\")
//!      (object @player :location @a)",
//! )])
//! .unwrap();
//! let graph = build_room_graph(&world);
//! assert!(is_reachable(&graph, "@a", "@c", |_| true));
//! assert!(required_barriers(&graph, "@a", "@c").contains("@gate"));
//! ```

use std::collections::{BTreeMap, BTreeSet};

use grue::{ExitTarget, GrueWorld};
use grue_syntax::{Expr, ExprKind};
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::visit::{Bfs, EdgeFiltered, EdgeRef};
use rustc_hash::FxHashMap;

/// A directed, possibly gated movement edge between two rooms.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RoomEdge {
    /// The room it leaves.
    pub src: String,
    /// The room it enters.
    pub dst: String,
    /// The direction word, as authored.
    pub direction: String,
    /// The barrier object gating this edge, if any.
    pub via: Option<String>,
}

/// The static room graph: one node per room, one edge per traversable exit.
#[derive(Clone, Debug, Default)]
pub struct RoomGraph {
    graph: DiGraph<String, RoomEdge>,
    index: FxHashMap<String, NodeIndex>,
}

impl RoomGraph {
    /// Every room, in the world's definition order.
    pub fn rooms(&self) -> impl Iterator<Item = &str> {
        self.graph.node_weights().map(String::as_str)
    }

    /// The underlying `petgraph` graph, for algorithms this module does not
    /// wrap. Nodes are room names in the world's definition order.
    #[must_use]
    pub fn as_petgraph(&self) -> &DiGraph<String, RoomEdge> {
        &self.graph
    }

    /// The number of rooms.
    #[must_use]
    pub fn num_rooms(&self) -> usize {
        self.graph.node_count()
    }

    /// Whether `room` is a room of the graph.
    #[must_use]
    pub fn contains(&self, room: &str) -> bool {
        self.index.contains_key(room)
    }

    /// Every edge, in the order of the world's rooms and their exits.
    pub fn edges(&self) -> impl Iterator<Item = &RoomEdge> {
        self.graph.edge_weights()
    }

    /// The edges leaving `room`, in exit order (none for an unknown room).
    pub fn out_edges(&self, room: &str) -> impl Iterator<Item = &RoomEdge> {
        let mut out: Vec<&RoomEdge> = self
            .index
            .get(room)
            .into_iter()
            .flat_map(|n| self.graph.edges(*n).map(|e| e.weight()))
            .collect();
        // petgraph lists a node's edges most recent first.
        out.reverse();
        out.into_iter()
    }

    /// All distinct `:via` barrier objects appearing on some edge.
    #[must_use]
    pub fn barriers(&self) -> BTreeSet<String> {
        self.edges().filter_map(|e| e.via.clone()).collect()
    }
}

/// Builds the directed room graph from the world's exits.
///
/// Only real, traversable exits become edges: a message-only `:blocked` exit
/// or an exit whose destination is not a defined room is skipped.
#[must_use]
pub fn build_room_graph(world: &GrueWorld) -> RoomGraph {
    let mut graph = RoomGraph::default();
    for name in world.rooms.keys() {
        let node = graph.graph.add_node(name.clone());
        graph.index.insert(name.clone(), node);
    }
    for (name, room) in &world.rooms {
        for exit in &room.exits {
            let ExitTarget::To(to) = &exit.target else {
                continue;
            };
            let Some(&dst) = graph.index.get(to) else {
                continue;
            };
            let src = graph.index[name];
            graph.graph.add_edge(
                src,
                dst,
                RoomEdge {
                    src: name.clone(),
                    dst: to.clone(),
                    direction: exit.direction.clone(),
                    via: exit.via.clone(),
                },
            );
        }
    }
    graph
}

/// Rooms reachable from `start` (inclusive) following the edges `is_open`
/// accepts, by breadth-first search.
///
/// `is_open(edge)` decides traversability; `|_| true` gives pure topological
/// connectivity. For a sound *deadend* use, pass a predicate that
/// over-approximates passability (unknown means open), so that a room absent
/// from the result is provably unreachable. A `start` that is not a room
/// reaches only itself.
pub fn reachable_rooms(
    graph: &RoomGraph,
    start: &str,
    is_open: impl Fn(&RoomEdge) -> bool,
) -> BTreeSet<String> {
    let mut seen = BTreeSet::from([start.to_owned()]);
    if let Some(&from) = graph.index.get(start) {
        let open = EdgeFiltered::from_fn(&graph.graph, |e| is_open(e.weight()));
        let mut bfs = Bfs::new(&open, from);
        while let Some(node) = bfs.next(&open) {
            seen.insert(graph.graph[node].clone());
        }
    }
    seen
}

/// Whether `target` is reachable from `start` through the edges `is_open`
/// accepts.
pub fn is_reachable(
    graph: &RoomGraph,
    start: &str,
    target: &str,
    is_open: impl Fn(&RoomEdge) -> bool,
) -> bool {
    reachable_rooms(graph, start, is_open).contains(target)
}

/// The barriers whose edges form a directed cut between `start` and `target`.
///
/// A barrier `B` is returned iff removing all edges gated by `B` makes
/// `target` unreachable from `start` in the directed graph.
///
/// **Soundness caveat** (see `docs/design/reachability-quotient.md`,
/// conditions 1, 2 and 4, and the gnusto-otr.14 findings). This is only a
/// sound "must get past B" answer when the graph's edges reflect *actual
/// directional traversability*. It does not on a naive static exit graph,
/// because games declare edges that are dynamically one-way or
/// state-asymmetric as ordinary bidirectional exits: the trap door that slams
/// shut on descent, a grate that only unlocks from below, a one-way chimney.
/// Those spurious reverse edges create cycles that let the cut test route
/// *around* a barrier that is physically unavoidable, so on such a graph this
/// under-reports required barriers (empirically, on Zork it misses the
/// kitchen window and trap door). Treat the result as a *lower bound* until
/// the movement model carries directional/gate-state honesty. The forward
/// [`reachable_rooms`] over-approximation is unaffected and remains sound for
/// "provably unreachable" (deadend) claims.
///
/// Assumes `target` is reachable with all edges open; callers should check
/// [`is_reachable`] first (an unreachable target vacuously has no *required*
/// barrier, which would otherwise be indistinguishable from "no barriers").
#[must_use]
pub fn required_barriers(graph: &RoomGraph, start: &str, target: &str) -> BTreeSet<String> {
    if start == target {
        return BTreeSet::new();
    }
    graph
        .barriers()
        .into_iter()
        .filter(|barrier| {
            !is_reachable(graph, start, target, |e| e.via.as_deref() != Some(barrier))
        })
        .collect()
}

/// Strongly connected components over the currently passable edges
/// (Tarjan), each a set of rooms; every room is in exactly one.
///
/// These are the movement *regions*: within an SCC the player can move freely
/// both ways, so the region collapses to a single abstract location; edges
/// between SCCs are one-way (irreversible) and stay real transitions. The
/// result is the region quotient the explorer uses to abstract player
/// location. Only edges accepted by `is_open` are considered, so the quotient
/// is parameterized by the current gate state (the design doc's soundness
/// condition 4).
///
/// Components come out in the order Tarjan completes them, which is reverse
/// topological order of the condensation (a component before any that reaches
/// it), and deterministic for a given world.
///
/// The search is iterative, as the Python one is, so a long corridor of rooms
/// cannot overflow the stack: `petgraph::algo::tarjan_scc` recurses once per
/// room of the deepest path (the tests check this against it, and against
/// `kosaraju_scc`, on every room graph).
pub fn sccs(graph: &RoomGraph, is_open: impl Fn(&RoomEdge) -> bool) -> Vec<BTreeSet<String>> {
    const UNVISITED: usize = usize::MAX;

    /// Tarjan's bookkeeping for one run.
    struct Run {
        index: Vec<usize>,
        low: Vec<usize>,
        on_stack: Vec<bool>,
        stack: Vec<NodeIndex>,
        counter: usize,
    }
    impl Run {
        fn enter(&mut self, node: NodeIndex) {
            self.index[node.index()] = self.counter;
            self.low[node.index()] = self.counter;
            self.counter += 1;
            self.stack.push(node);
            self.on_stack[node.index()] = true;
        }
    }

    let g = &graph.graph;
    let n = g.node_count();
    let mut run = Run {
        index: vec![UNVISITED; n],
        low: vec![0; n],
        on_stack: vec![false; n],
        stack: Vec::new(),
        counter: 0,
    };
    let mut result = Vec::new();

    // A frame is a room and the open successors still to look at.
    let open_successors = |node: NodeIndex| -> Vec<NodeIndex> {
        let mut out: Vec<NodeIndex> = g
            .edges(node)
            .filter(|e| is_open(e.weight()))
            .map(|e| e.target())
            .collect();
        // petgraph lists a node's edges most recent first; visit in exit order.
        out.reverse();
        out
    };
    for root in g.node_indices() {
        if run.index[root.index()] != UNVISITED {
            continue;
        }
        run.enter(root);
        let mut work = vec![(root, open_successors(root), 0)];
        while let Some((node, succs, pos)) = work.last_mut() {
            let node = *node;
            if let Some(&succ) = succs.get(*pos) {
                *pos += 1;
                if run.index[succ.index()] == UNVISITED {
                    run.enter(succ);
                    work.push((succ, open_successors(succ), 0));
                } else if run.on_stack[succ.index()] {
                    run.low[node.index()] = run.low[node.index()].min(run.index[succ.index()]);
                }
                continue;
            }
            // Done with the room: if it roots a component, pop the component.
            if run.low[node.index()] == run.index[node.index()] {
                let mut comp = BTreeSet::new();
                while let Some(member) = run.stack.pop() {
                    run.on_stack[member.index()] = false;
                    comp.insert(g[member].clone());
                    if member == node {
                        break;
                    }
                }
                result.push(comp);
            }
            work.pop();
            if let Some((parent, _, _)) = work.last() {
                run.low[parent.index()] = run.low[parent.index()].min(run.low[node.index()]);
            }
        }
    }
    result
}

/// Maps each room to a region id (its index in [`sccs`]) under `is_open`.
pub fn regions(graph: &RoomGraph, is_open: impl Fn(&RoomEdge) -> bool) -> BTreeMap<String, usize> {
    let mut mapping = BTreeMap::new();
    for (id, comp) in sccs(graph, is_open).into_iter().enumerate() {
        for room in comp {
            mapping.insert(room, id);
        }
    }
    mapping
}

/// Rooms that are unlit by default (ZIL rooms lacking `ONBIT`).
///
/// Entering one without a carried light source is lethal, so reaching a dark
/// room carries a light precondition (design-doc soundness condition 3).
/// Callers that care about survival should treat edges into these rooms as
/// gated by "player has a lit light source". A room is dark when its
/// `:lit` property is present and falsy (Python truthiness: `false`, `0`, `""`
/// and `()`); a room with no `:lit` is lit.
#[must_use]
pub fn dark_rooms(world: &GrueWorld) -> BTreeSet<String> {
    world
        .rooms
        .iter()
        .filter(|(_, room)| room.properties.get("lit").is_some_and(|v| !truthy(v)))
        .map(|(name, _)| name.clone())
        .collect()
}

/// Python truthiness of a property literal as the Python reader yields it.
fn truthy(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Bool(b) => *b,
        ExprKind::Int(i) => *i != 0,
        ExprKind::Str(s) => !s.is_empty(),
        ExprKind::List(items) => !items.is_empty(),
        ExprKind::Symbol(_) | ExprKind::Keyword(_) | ExprKind::Map(_) => true,
    }
}
