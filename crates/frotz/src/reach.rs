//! `frotz reach --to SPEC GAME`: can the goal hold in some reachable state?
//!
//! One breadth-first search on the exact kernel ([`crate::goal::reach`]).
//! `Reachable: YES` comes with a shortest witness path; `NO` means the whole
//! state space was searched; a search that hit the state cap says `unknown`
//! (exit status 3) and never `NO`.

use std::fmt::Write as _;
use std::fs;
use std::time::Instant;

use frotz_analysis::parse_constraint_expr;
use frotz_explore::StateId;
use grue::Game;

use crate::dot::state_graph_dot;
use crate::goal::{Goal, Verdict, reach};
use crate::load::{Io, game_label, load_game};

/// The exit status of a reachability answer: 0 reachable, 1 unreachable, 3
/// unknown (the state cap was hit).
#[must_use]
pub fn status_of(verdict: Verdict) -> u8 {
    match verdict {
        Verdict::Reachable => 0,
        Verdict::Unreachable => 1,
        Verdict::Unknown => 3,
    }
}

/// The options of `frotz reach`.
#[derive(Clone, Debug)]
pub struct ReachOptions {
    /// `--to`: the goal state spec.
    pub to: String,
    /// The game path.
    pub game: String,
    /// `--max-states`: the search cap.
    pub max_states: usize,
    /// `-q`: no header and no path.
    pub quiet: bool,
    /// `-v`: also the transition count.
    pub verbose: bool,
    /// `--dot`: where to write the state graph.
    pub dot: Option<String>,
}

/// The numbered steps of a path, as `reach` and `analyze --walkthrough` print
/// them: ` 1. take key`.
#[must_use]
pub fn numbered_path(game: &Game, path: &[&frotz_explore::Action]) -> String {
    let mut out = String::new();
    for (i, action) in path.iter().enumerate() {
        let _ = writeln!(
            out,
            "{:2}. {}",
            i + 1,
            action.render(game.names()).replace('@', "")
        );
    }
    out
}

/// Writes the DOT graph of a search to `file` and says so.
pub(crate) fn write_dot(
    io: &mut Io,
    file: &str,
    game: &Game,
    graph: &frotz_explore::StateGraph,
    goal_title: &str,
    to: Option<StateId>,
) -> bool {
    match fs::write(file, state_graph_dot(game, graph, goal_title, to)) {
        Ok(()) => {
            io.sayln(&format!("\nState graph written to: {file}"));
            true
        }
        Err(e) => {
            io.complain(&format!("Error writing {file}: {e}"));
            false
        }
    }
}

/// Runs `frotz reach`; returns the exit status.
pub fn run(options: &ReachOptions, io: &mut Io) -> u8 {
    let constraints = match parse_constraint_expr(&options.to) {
        Ok(c) => c,
        Err(e) => {
            io.complain(&format!("Error parsing --to constraint: {e}"));
            return 1;
        }
    };
    let game = match load_game(&options.game) {
        Ok(g) => g,
        Err(e) => {
            io.complain(&e);
            return 1;
        }
    };
    let goal = match Goal::from_constraints(&game, constraints) {
        Ok(g) => g,
        Err(e) => {
            io.complain(&format!("Error: {e}"));
            return 1;
        }
    };
    if !options.quiet {
        io.sayln(&format!(
            "Game: {}",
            game_label(game.world(), &options.game)
        ));
        io.sayln(&format!("Target: {}", options.to));
        io.sayln("");
    }

    let start = Instant::now();
    let found = match reach(&game, &goal, options.max_states) {
        Ok(f) => f,
        Err(e) => {
            io.complain(&format!("Error running game: {e}"));
            return 1;
        }
    };
    let elapsed = start.elapsed().as_secs_f64();
    let graph = &found.graph;
    let timing = |io: &mut Io| {
        io.sayln(&format!("States explored: {}", graph.num_states()));
        if options.verbose {
            io.sayln(&format!("Transitions: {}", graph.edges.len()));
        }
        io.sayln(&format!("Time: {elapsed:.2}s"));
    };

    match found.verdict {
        Verdict::Reachable => {
            let goal_state = found.goal_state.expect("a reachable goal has a state");
            let path = graph.path_to(goal_state);
            io.sayln("Reachable: YES");
            io.sayln(&format!("Steps: {}", path.len()));
            timing(io);
            if !options.quiet && !path.is_empty() {
                io.sayln("\nPath:");
                for (i, action) in path.iter().enumerate() {
                    io.sayln(&format!(
                        "  {:2}. {}",
                        i + 1,
                        action.render(game.names()).replace('@', "")
                    ));
                }
            }
            if let Some(file) = &options.dot
                && !write_dot(io, file, &game, graph, "GOAL", Some(goal_state))
            {
                return 1;
            }
        }
        Verdict::Unreachable => {
            io.sayln("Reachable: NO");
            timing(io);
            if let Some(file) = &options.dot
                && !write_dot(io, file, &game, graph, "GOAL", None)
            {
                return 1;
            }
        }
        Verdict::Unknown => {
            io.sayln(&format!(
                "Reachable: unknown (hit state cap {})",
                options.max_states
            ));
            timing(io);
            if !options.quiet {
                io.sayln(
                    "\nThe search stopped at the state cap before finding the goal or \
                     exhausting the state space; raise --max-states to search further.",
                );
            }
            if let Some(file) = &options.dot
                && !write_dot(io, file, &game, graph, "GOAL", None)
            {
                return 1;
            }
        }
    }
    status_of(found.verdict)
}
