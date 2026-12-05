//! The state graph the kernel found, as Graphviz DOT.
//!
//! Each node is a state, labelled with the player's room and whatever differs
//! from the initial state (an object that moved, a property that changed, the
//! event queue); each edge carries the actions that lead between its states.
//! The shape follows Python's `generate_state_graph_dot`.

use std::fmt::Write as _;
use std::ptr;

use frotz_explore::{ActionId, Fingerprint, StateGraph, StateId};
use grue::Game;
use rustc_hash::{FxHashMap, FxHashSet};

/// How many differences from the initial state a node label lists.
const LABEL_ITEMS: usize = 8;

fn html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Escapes text for a quoted DOT string.
fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn bare(text: &str) -> String {
    text.replace('@', "")
}

/// What differs between `state` and `initial`, one short item each.
fn differences(
    game: &Game,
    graph: &StateGraph,
    state: &Fingerprint,
    initial: &Fingerprint,
) -> Vec<String> {
    let names = game.names();
    let player = game.index_of(game.player());
    let mut items = Vec::new();
    for (i, (&now, &was)) in state.forms().iter().zip(initial.forms()).enumerate() {
        if now == was || Some(i) == player {
            continue;
        }
        let (now, was) = (graph.table.form(now), graph.table.form(was));
        let entity = bare(names.resolve(now.entity));
        if now.location != was.location {
            let at = now.location.map_or("nil", |n| names.resolve(n));
            items.push(format!("{entity}@{}", bare(at)));
        }
        for (slot, value) in &now.props {
            if was.props.iter().all(|(s, v)| s != slot || v != value) {
                items.push(format!(
                    "{entity}.{}={}",
                    names.resolve(*slot),
                    grue::display(value, names)
                ));
            }
        }
    }
    if graph.table.queue(state.queue()) != graph.table.queue(initial.queue()) {
        let queue: Vec<String> = graph
            .table
            .queue(state.queue())
            .iter()
            .map(|(event, countdown)| {
                let event = bare(names.resolve(*event));
                countdown.map_or_else(|| event.clone(), |n| format!("{event}:{n}"))
            })
            .collect();
        items.push(format!("queue=[{}]", queue.join(" ")));
    }
    items
}

/// The states and actions along the path from the initial state to `to`.
fn path_of(graph: &StateGraph, to: StateId) -> (FxHashSet<StateId>, FxHashSet<(StateId, StateId)>) {
    let mut nodes = FxHashSet::default();
    let mut edges = FxHashSet::default();
    let mut at = graph.initial_id();
    nodes.insert(at);
    for action in graph.path_to(to) {
        let edge = graph
            .edges
            .iter()
            .find(|e| e.from == at && ptr::eq(&graph.actions[e.action as usize], action))
            .expect("a path step is an edge of the graph");
        edges.insert((edge.from, edge.to));
        nodes.insert(edge.to);
        at = edge.to;
    }
    (nodes, edges)
}

/// The DOT text of `graph`. Goal states are filled green and titled
/// `goal_title`; the path to `to` (when given) is highlighted.
#[must_use]
pub fn state_graph_dot(
    game: &Game,
    graph: &StateGraph,
    goal_title: &str,
    to: Option<StateId>,
) -> String {
    let names = game.names();
    let (path_nodes, path_edges) = to.map_or_else(Default::default, |t| path_of(graph, t));
    let goals: FxHashSet<StateId> = graph.goal_ids.iter().copied().collect();
    let initial = &graph.states[0];
    let player = game.index_of(game.player());

    let mut out = String::from(
        "digraph states {\n  rankdir=LR;\n  node [shape=box fontsize=10];\n  edge [fontsize=9];\n\n",
    );
    let (mut starts, mut terminals) = (Vec::new(), Vec::new());
    for (id, state) in graph.states.iter().enumerate() {
        let id = StateId::try_from(id).expect("fewer than 2^32 states");
        let mut lines = Vec::new();
        if let Some(form) = player.map(|p| graph.table.form(state.forms()[p])) {
            let room = form.location.map_or("nil", |n| names.resolve(n));
            lines.push(format!("<b>player.loc={}</b>", html(&bare(room))));
        }
        let mut items = differences(game, graph, state, initial);
        let more = items.len().saturating_sub(LABEL_ITEMS);
        items.truncate(LABEL_ITEMS);
        lines.extend(items.iter().map(|i| html(i)));
        if more > 0 {
            lines.push(format!("+{more} more"));
        }
        let style = if goals.contains(&id) {
            lines.insert(0, format!("<b>{}</b>", html(goal_title)));
            terminals.push(format!("s{id}"));
            "style=filled fillcolor=green"
        } else if id == graph.initial_id() {
            lines.insert(0, "<b>START</b>".to_owned());
            starts.push(format!("s{id}"));
            "style=filled fillcolor=lightblue"
        } else if path_nodes.contains(&id) {
            "style=filled fillcolor=lightyellow"
        } else {
            ""
        };
        let _ = writeln!(out, "  s{id} [label=<{}> {style}];", lines.join("<br/>"));
    }

    out.push('\n');
    if !starts.is_empty() {
        let _ = writeln!(out, "  {{ rank=min; {}; }}", starts.join("; "));
    }
    if !terminals.is_empty() {
        let _ = writeln!(out, "  {{ rank=max; {}; }}", terminals.join("; "));
    }
    out.push('\n');

    let mut order: Vec<(StateId, StateId)> = Vec::new();
    let mut by_pair: FxHashMap<(StateId, StateId), Vec<ActionId>> = FxHashMap::default();
    for edge in &graph.edges {
        by_pair
            .entry((edge.from, edge.to))
            .or_insert_with(|| {
                order.push((edge.from, edge.to));
                Vec::new()
            })
            .push(edge.action);
    }
    for pair in order {
        let (from, to) = pair;
        let actions = &by_pair[&pair];
        let mut label: Vec<String> = actions
            .iter()
            .take(3)
            .map(|a| escape(&bare(&graph.actions[*a as usize].render(names))))
            .collect();
        if actions.len() > 3 {
            label.push(format!("+{} more", actions.len() - 3));
        }
        let label = label.join("\\n");
        let style = if from == to {
            " style=dashed color=gray"
        } else if path_edges.contains(&pair) {
            " penwidth=2 color=blue"
        } else {
            ""
        };
        let _ = writeln!(out, "  s{from} -> s{to} [label=\"{label}\"{style}];");
    }
    out.push_str("}\n");
    out
}
