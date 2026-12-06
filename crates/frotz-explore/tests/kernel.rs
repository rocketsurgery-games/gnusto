//! The reference kernel, proven on the hand-enumerable Mini game.
//!
//! These assertions are the anchor for every future abstraction: an
//! abstraction is sound iff it agrees with this concrete oracle on
//! goal-reachability for games small enough to enumerate. A port of
//! `tests/frotz/test_kernel.py`. Games are loaded with the runtime's default
//! behaviors (`take`, `drop`, `put`, `go`), exactly as in real play.

use std::collections::BTreeSet;

use frotz_explore::corpus::{CorpusGame, corpus};
use frotz_explore::{Action, Kernel, explore, explore_to};
use grue::Value;

fn game(name: &str) -> CorpusGame {
    corpus().into_iter().find(|g| g.name == name).unwrap()
}

fn action_texts(g: &CorpusGame) -> (Vec<Action>, BTreeSet<String>) {
    let game = g.game();
    let mut kernel = Kernel::new(game.clone()).unwrap();
    let actions = kernel.enumerate_actions().unwrap();
    let texts = actions.iter().map(|a| a.render(game.names())).collect();
    (actions, texts)
}

#[test]
fn mini_goal_is_reachable() {
    let graph = explore(&game("mini").game(), None, 100_000).unwrap();
    assert!(!graph.hit_limit);
    assert!(graph.goal_reachable());
}

#[test]
fn mini_is_small_and_finite() {
    // Finite only because engine bookkeeping (the move counter) is projected
    // out; otherwise the state space is infinite. See BOOKKEEPING_PROPS.
    let graph = explore(&game("mini").game(), None, 100_000).unwrap();
    assert!(!graph.hit_limit);
    assert!((4..=64).contains(&graph.num_states()));
    // Python's 20, less the nine states after the victory (holding the gem
    // ends the game, gnusto-cd92): 11.
    assert_eq!(graph.num_states(), 11);
}

#[test]
fn permanently_locked_door_blocks_goal() {
    // The door can never open, so the gem behind it is genuinely
    // unreachable: the oracle must say NO, not a false YES.
    let graph = explore(&game("sealed").game(), None, 100_000).unwrap();
    assert!(!graph.goal_reachable());
}

#[test]
fn fingerprint_excludes_bookkeeping_and_is_exact() {
    let game = game("mini").game();
    let mut kernel = Kernel::new(game.clone()).unwrap();
    let start = kernel.runtime().snapshot();
    let fp0 = kernel.fingerprint_of(&start);

    // Taking the key and dropping it again leaves every tracked variable as
    // it was, but bumps the move counter: the fingerprint must not move.
    let key = game.names().get("@key").unwrap();
    let act = |verb: &str| Action::Do {
        target: key,
        verb: verb.into(),
        args: vec![],
    };
    let (take, drop) = (act("take"), act("drop"));
    let held = kernel.step(&start, &take).expect("take succeeds");
    let back = kernel.step(&held, &drop).expect("drop succeeds");
    let moves = game.names().get("moves").unwrap();
    let player = game.player();
    let moves_at = |kernel: &mut Kernel| match kernel.runtime().raw_property(player, moves) {
        Some(Value::Int(n)) => n,
        other => panic!("moves is {other:?}"),
    };
    assert_eq!(moves_at(&mut kernel), 2, "the counter did move");
    assert_eq!(kernel.fingerprint_of(&back), fp0);

    // ...but moving the key must.
    assert_ne!(kernel.fingerprint_of(&held), fp0);
}

#[test]
fn enumerate_actions_is_nonempty_superset() {
    let (_, acts) = action_texts(&game("mini"));
    assert!(acts.iter().any(|a| a.starts_with("go ")));
    assert!(acts.contains("take @key"));
    assert!(acts.contains("open @door"));
}

#[test]
fn enumeration_order_is_exits_then_behaviors_then_defaults_then_wait() {
    let (actions, _) = action_texts(&game("mini"));
    let game = game("mini").game();
    let texts: Vec<String> = actions.iter().map(|a| a.render(game.names())).collect();
    assert_eq!(
        texts,
        [
            "go @hall east",
            "open @door",
            "take @key",
            "drop @key",
            "wait _wait"
        ]
    );
}

// --- Oracle honesty: value-argument and multi-argument enumeration ---
//
// `enumerate_actions` claims to be a sound *superset* (never omit an action
// that could succeed). Two gaps used to violate that: value arguments (drawn
// from neither scope nor anywhere) and multi-arg behaviors (only one argument
// supplied). Both would make the oracle report a false NO (gnusto-266.5.1).

#[test]
fn value_argument_action_is_enumerated() {
    // The winning value "4271" never appears in object scope; it is only
    // enumerable because it is a literal in the guard.
    let (_, acts) = action_texts(&game("combo"));
    assert!(acts.contains("enter-code @safe 4271"));
}

#[test]
fn value_argument_goal_is_reachable() {
    let graph = explore(&game("combo").game(), None, 100_000).unwrap();
    assert!(!graph.hit_limit);
    assert!(graph.goal_reachable());
}

#[test]
fn multiarg_action_is_enumerated() {
    let (actions, acts) = action_texts(&game("twoarg"));
    // The specific winning pair must be present...
    assert!(acts.contains("connect @panel @wire @bulb"));
    // ...and it must be a genuine 2-arg action, not a truncated 1-arg one.
    assert!(actions.iter().all(|a| match a {
        Action::Do { verb, args, .. } if &**verb == "connect" => args.len() == 2,
        _ => true,
    }));
    // Python's pool: 3 entities plus the literals `true` and "no", squared.
    assert_eq!(
        acts.iter().filter(|a| a.starts_with("connect ")).count(),
        25
    );
}

#[test]
fn multiarg_goal_is_reachable() {
    let graph = explore(&game("twoarg").game(), None, 100_000).unwrap();
    assert!(!graph.hit_limit);
    assert!(graph.goal_reachable());
}

#[test]
fn hit_limit_stops_at_exactly_the_cap() {
    let graph = explore(&game("mini").game(), None, 7).unwrap();
    assert!(graph.hit_limit);
    assert_eq!(graph.num_states(), 7);
}

#[test]
fn a_custom_goal_replaces_victory() {
    let mut at_hall = |rt: &mut grue::Runtime| {
        let hall = rt.interp().intern("@hall");
        rt.player_room() == Some(hall)
    };
    let graph = explore(&game("sealed").game(), Some(&mut at_hall), 100_000).unwrap();
    assert!(
        !graph.goal_reachable(),
        "the sealed door keeps the hall out"
    );
    let mut in_cell = |rt: &mut grue::Runtime| {
        let cell = rt.interp().intern("@cell");
        rt.player_room() == Some(cell)
    };
    let graph = explore(&game("sealed").game(), Some(&mut in_cell), 100_000).unwrap();
    // The initial state qualifies, and so does every state with the player
    // still in the cell (the key taken or dropped), and no other.
    assert_eq!(graph.goal_ids, [0, 1]);
    assert_eq!(graph.num_states(), 2);
}

#[test]
fn path_to_a_goal_state_is_a_shortest_witness() {
    let game = game("mini").game();
    let graph = explore(&game, None, 100_000).unwrap();
    let goal = graph.goal_ids[0];
    let path: Vec<String> = graph
        .path_to(goal)
        .iter()
        .map(|a| a.render(game.names()))
        .collect();
    assert_eq!(
        path,
        ["take @key", "open @door", "go @hall east", "take @gem"]
    );
}

/// `stop_at_goal` ends the search at the first goal state, which is on a
/// shortest path (the full search finds the same first goal state, later).
#[test]
fn explore_to_stops_at_the_first_goal() {
    let game = game("mini").game();
    let full = explore(&game, None, 100_000).unwrap();
    let first = explore_to(&game, None, 100_000, true).unwrap();
    assert!(!first.hit_limit);
    assert_eq!(first.goal_ids, vec![*full.goal_ids.first().unwrap()]);
    assert_eq!(first.goal_ids.last(), first.goal_ids.first());
    assert!(first.num_states() < full.num_states());
    let goal = first.goal_ids[0];
    assert_eq!(first.path_to(goal), full.path_to(goal));
    assert_eq!(first.path_to(goal).len(), 4);
    // Without stopping, `explore_to` is `explore`.
    let all = explore_to(&game, None, 100_000, false).unwrap();
    assert_eq!(all.num_states(), full.num_states());
    assert_eq!(all.goal_ids, full.goal_ids);
}

// --- Event-queue order is part of a state (gnusto-4755) ---
//
// `docs/grue-semantics.md` section 7: events fire in queue order, so two
// states that differ only in the order of their queue behave differently. The
// kernel used to fingerprint the queue as a set, merging them.

fn pull(game: &grue::Game, lever: &str) -> Action {
    Action::Do {
        target: game.names().get(lever).unwrap(),
        verb: "pull".into(),
        args: vec![],
    }
}

/// The search as it was before gnusto-4755 (but with terminal states, as
/// after gnusto-cd92): the queue is a *set* of (event, countdown) in the
/// fingerprint. Returns whether the victory was
/// reached and how many states were found. A re-implementation on the
/// kernel's public parts, to show what the old fingerprint answered.
fn explore_with_queue_as_a_set(game: &std::rc::Rc<grue::Game>) -> (bool, usize) {
    use std::collections::{BTreeSet, HashSet, VecDeque};
    let mut kernel = Kernel::new(game.clone()).unwrap();
    let key = |kernel: &mut Kernel, state: &grue::GameState| {
        let fp = kernel.fingerprint_of(state);
        let table = kernel.table();
        let queue: BTreeSet<_> = table
            .queue(fp.queue())
            .iter()
            .map(|(e, n)| (game.names().resolve(*e).to_owned(), *n))
            .collect();
        (fp.forms().to_vec(), queue)
    };
    let start = kernel.runtime().snapshot();
    let mut seen = HashSet::from([key(&mut kernel, &start)]);
    let mut reached = kernel.runtime().check_victory();
    let mut frontier = VecDeque::new();
    if kernel.terminal().is_none() {
        frontier.push_back(start);
    }
    while let Some(state) = frontier.pop_front() {
        kernel.runtime().restore(state.clone());
        for action in kernel.enumerate_actions().unwrap() {
            let Some(next) = kernel.step(&state, &action) else {
                continue;
            };
            if seen.insert(key(&mut kernel, &next)) {
                reached |= kernel.runtime().check_victory();
                if kernel.terminal().is_none() {
                    frontier.push_back(next);
                }
            }
        }
    }
    (reached, seen.len())
}

#[test]
fn queue_order_is_part_of_the_fingerprint() {
    let game = game("eventorder").game();
    let mut kernel = Kernel::new(game.clone()).unwrap();
    let start = kernel.runtime().snapshot();
    let arm = Action::Do {
        target: game.names().get("@machine").unwrap(),
        verb: "arm".into(),
        args: vec![],
    };
    let after = |kernel: &mut Kernel, first: &str, second: &str| {
        let s = kernel.step(&start, &pull(&game, first)).unwrap();
        kernel.step(&s, &pull(&game, second)).unwrap()
    };
    let ab = after(&mut kernel, "@lever-a", "@lever-b");
    let ba = after(&mut kernel, "@lever-b", "@lever-a");
    let (fp_ab, fp_ba) = (kernel.fingerprint_of(&ab), kernel.fingerprint_of(&ba));

    // Every entity is the same, and so is the queue as a set...
    assert_eq!(fp_ab.forms(), fp_ba.forms());
    let table = kernel.table();
    let (q_ab, q_ba) = (table.queue(fp_ab.queue()), table.queue(fp_ba.queue()));
    let (ev_a, ev_b) = (
        game.names().get("@ev-a").unwrap(),
        game.names().get("@ev-b").unwrap(),
    );
    assert_eq!(q_ab, [(ev_a, None), (ev_b, None)]);
    assert_eq!(q_ba, [(ev_b, None), (ev_a, None)]);
    // ...but the states are not the same state:
    assert_ne!(fp_ab, fp_ba);

    // and they behave differently: arming fires the events in queue order.
    let armed_ab = kernel.step(&ab, &arm).unwrap();
    assert!(
        !kernel.runtime().check_victory(),
        "a, b: set, then toggled off"
    );
    let armed_ba = kernel.step(&ba, &arm).unwrap();
    assert!(
        kernel.runtime().check_victory(),
        "b, a: toggled on, then set"
    );
    assert_ne!(
        kernel.fingerprint_of(&armed_ab),
        kernel.fingerprint_of(&armed_ba)
    );
}

#[test]
fn a_queue_blind_fingerprint_makes_a_false_no_and_the_kernel_does_not() {
    let game = game("eventorder").game();

    // The old fingerprint merges the two pull orders, keeps the first met
    // (a, then b: the levers are enumerated by name), and so never sees the
    // victory that only b, a reaches: a false NO.
    let (reached, states) = explore_with_queue_as_a_set(&game);
    assert!(!reached, "the old fingerprint answers NO");
    assert_eq!(states, 5, "start, a, b, a+b (b+a merged), armed");

    let graph = explore(&game, None, 100_000).unwrap();
    assert!(!graph.hit_limit);
    assert!(graph.goal_reachable(), "the kernel answers YES");
    assert_eq!(graph.num_states(), 7);
    let path: Vec<String> = graph
        .path_to(graph.goal_ids[0])
        .iter()
        .map(|a| a.render(game.names()))
        .collect();
    assert_eq!(
        path,
        ["pull @lever-b", "pull @lever-a", "arm @machine"],
        "the witness is the order the old fingerprint lost"
    );
}

#[test]
fn queue_blind_and_queue_ordered_searches_agree_where_order_cannot_matter() {
    // The other corpus games queue no events, so the change is invisible.
    for g in corpus().into_iter().filter(|g| g.name != "eventorder") {
        let game = g.game();
        let graph = explore(&game, None, 100_000).unwrap();
        let (reached, states) = explore_with_queue_as_a_set(&game);
        assert_eq!(
            (reached, states),
            (graph.goal_reachable(), graph.num_states()),
            "{}",
            g.name
        );
    }
}

// --- Victory and defeat end the game (gnusto-cd92) ---
//
// A state in which the player has won or lost is recorded (and the goal is
// tested in it) but nothing is explored from it: a dead player cannot walk on.

use frotz_explore::Terminal;

fn load_source(name: &str, source: &str) -> std::rc::Rc<grue::Game> {
    let world = grue::load_sources(&[(name, source)]).unwrap();
    std::rc::Rc::new(grue::Game::new(world).unwrap())
}

#[test]
fn terminal_states_have_no_outgoing_edges() {
    for g in corpus() {
        let game = g.game();
        let graph = explore(&game, None, 100_000).unwrap();
        for edge in &graph.edges {
            assert!(
                !graph.victory_ids.contains(&edge.from) && !graph.defeat_ids.contains(&edge.from),
                "{}: an edge leaves terminal state {}",
                g.name,
                edge.from
            );
        }
        // With the world's victory as the goal, the goal states are exactly
        // the victory states (none of these games declares `:won`).
        assert_eq!(graph.goal_ids, graph.victory_ids, "{}", g.name);
    }
    let graph = explore(&game("mini").game(), None, 100_000).unwrap();
    assert_eq!(
        graph.victory_ids.len(),
        3,
        "gem held, in the hall, with and without the key"
    );
    assert!(graph.defeat_ids.is_empty());
}

/// The kernel's search with no state terminal: what it did before gnusto-cd92.
fn victory_reachable_through_terminal_states(game: &std::rc::Rc<grue::Game>) -> bool {
    use std::collections::{HashSet, VecDeque};
    let mut kernel = Kernel::new(game.clone()).unwrap();
    let start = kernel.runtime().snapshot();
    let mut seen = HashSet::from([kernel.fingerprint_of(&start)]);
    let mut reached = kernel.runtime().check_victory();
    let mut frontier = VecDeque::from([start]);
    while let Some(state) = frontier.pop_front() {
        kernel.runtime().restore(state.clone());
        for action in kernel.enumerate_actions().unwrap() {
            if let Some(next) = kernel.step(&state, &action)
                && seen.insert(kernel.fingerprint_of(&next))
            {
                reached |= kernel.runtime().check_victory();
                frontier.push_back(next);
            }
        }
    }
    reached
}

#[test]
fn defeat_ends_the_search_and_the_victory_behind_it_is_unreachable() {
    let game = game("deathtrap").game();
    // Walking on through the pit finds the crown...
    assert!(victory_reachable_through_terminal_states(&game));
    // ...but the player is dead in the pit, so the kernel answers NO.
    let graph = explore(&game, None, 100_000).unwrap();
    assert!(!graph.hit_limit);
    assert!(!graph.goal_reachable());
    assert_eq!(graph.num_states(), 2, "the ledge and the pit");
    assert_eq!(graph.defeat_ids, [1]);
    assert!(graph.victory_ids.is_empty());
    assert_eq!(
        graph.edges.len(),
        2,
        "waiting on the ledge and the way into the pit; none out of the pit"
    );
}

#[test]
fn the_death_and_victory_flags_end_the_game_without_a_declared_condition() {
    // No `(victory ...)` or `(defeat ...)`: the games end only through the
    // `(death true)` / `(victory true)` context an action reports, which the
    // runtime records as `:dead` / `:won` on the player.
    let game = load_source(
        "flags.grue",
        r#"
(world :name "Flags" :player @player)
(room @hall :description "Hall" :properties (:lit true))
(object @player :location @hall)
(object @cliff :location @hall
  :behaviors (:jump (fn () (effects (success :context {:death true})))))
(object @bell :location @hall
  :behaviors (:ring (fn () (effects (success :context {:victory true})))))
"#,
    );
    let mut kernel = Kernel::new(game.clone()).unwrap();
    assert_eq!(kernel.terminal(), None);
    let graph = kernel.explore(None, 100_000).unwrap();
    // The hall, dead, won: nothing is explored from the last two (a dead
    // player cannot ring the bell, nor a winner jump).
    assert_eq!(graph.num_states(), 3);
    assert_eq!(graph.defeat_ids.len(), 1);
    assert_eq!(graph.victory_ids.len(), 1);
    assert_eq!(graph.edges.len(), 3, "jump, ring, and waiting in the hall");
    assert!(
        !graph.goal_reachable(),
        "there is no world victory to reach"
    );

    // `terminal` reads the runtime's own state.
    let mut kernel = Kernel::new(game.clone()).unwrap();
    let start = kernel.runtime().snapshot();
    let jump = Action::Do {
        target: game.names().get("@cliff").unwrap(),
        verb: "jump".into(),
        args: vec![],
    };
    kernel.step(&start, &jump).unwrap();
    assert_eq!(kernel.terminal(), Some(Terminal::Defeat));
}
