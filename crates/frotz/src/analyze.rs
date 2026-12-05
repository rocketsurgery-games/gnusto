//! `frotz analyze GAME`: is the game winnable, and how?
//!
//! The same kernel search as `reach`, with the world's victory condition as
//! the goal. By default the search covers every state up to the cap, for the
//! totals; `--fast` and `--walkthrough` stop at the first victory (breadth
//! first, so the first victory found is on a shortest path). A search that
//! hit its cap without finding victory is `UNKNOWN`, never "no victory".

use std::time::Instant;

use frotz_analysis::analyze_effects;
use grue::Runtime;

use crate::goal::{Verdict, run_on};
use crate::load::{Io, game_label, load_game};
use crate::reach::{numbered_path, status_of, write_dot};

/// The options of `frotz analyze`.
#[derive(Clone, Debug)]
pub struct AnalyzeOptions {
    /// The game path.
    pub game: String,
    /// `--max-states`: the search cap.
    pub max_states: usize,
    /// `--dot`: where to write the state graph.
    pub dot: Option<String>,
    /// `-q`: less output.
    pub quiet: bool,
    /// `-v`: also the effect analysis.
    pub verbose: bool,
    /// `--walkthrough`: print only the victory path.
    pub walkthrough: bool,
    /// `--fast`: stop at the first victory.
    pub fast: bool,
}

const RULE: &str = "============================================================";

/// Runs `frotz analyze`; returns the exit status.
pub fn run(options: &AnalyzeOptions, io: &mut Io) -> u8 {
    let game = match load_game(&options.game) {
        Ok(g) => g,
        Err(e) => {
            io.complain(&e);
            return 1;
        }
    };
    let world = game.world();
    let chatty = !options.quiet && !options.walkthrough;
    if chatty {
        io.sayln(&format!(
            "Frotz - Analyzing: {}",
            game_label(world, &options.game)
        ));
    }
    if options.verbose {
        io.sayln(&format!("\n{RULE}\nEffect Analysis\n{RULE}"));
        io.sayln(&analyze_effects(world).summary());
    }
    if world.victory.is_none() {
        io.sayln("\nNo victory condition defined - skipping exploration");
        return 0;
    }
    if chatty {
        io.sayln(&format!(
            "\nExploring state space (max states: {})...",
            options.max_states
        ));
    }

    let stop_at_victory = options.fast || options.walkthrough;
    let start = Instant::now();
    let kernel = match frotz_explore::Kernel::new(game.clone()) {
        Ok(k) => k,
        Err(e) => {
            io.complain(&format!("Error running game: {e}"));
            return 1;
        }
    };
    let mut victory = |rt: &mut Runtime| rt.check_victory();
    let found = match run_on(
        kernel,
        options.max_states,
        stop_at_victory,
        !options.walkthrough,
        &mut victory,
    ) {
        Ok(f) => f,
        Err(e) => {
            io.complain(&format!("Error running game: {e}"));
            return 1;
        }
    };
    let elapsed = start.elapsed().as_secs_f64();
    let graph = &found.graph;
    let path = found.goal_state.map(|s| graph.path_to(s));

    if options.walkthrough {
        match (&path, found.verdict) {
            (Some(path), _) => {
                io.sayln(&format!("# Walkthrough ({} steps)\n", path.len()));
                io.say(&numbered_path(&game, path));
            }
            (None, Verdict::Unknown) => io.complain(&format!(
                "No victory path found within the state cap (hit state cap {}).",
                options.max_states
            )),
            (None, _) => io.complain("No victory path found."),
        }
        return status_of(found.verdict);
    }

    io.sayln(&format!("\n{RULE}\nResults\n{RULE}"));
    let partial = if stop_at_victory {
        " (stopped at the first victory)"
    } else {
        ""
    };
    match (found.verdict, &path) {
        (Verdict::Reachable, Some(path)) => {
            io.sayln(&format!(
                "WINNABLE - Victory reachable in {} steps",
                path.len()
            ));
            io.sayln(&format!("  States: {}{partial}", graph.num_states()));
        }
        (Verdict::Unknown, _) => {
            io.sayln(&format!(
                "UNKNOWN - no victory in the first {} states (hit state cap {})",
                graph.num_states(),
                options.max_states
            ));
            io.sayln(&format!("  States explored: {}", graph.num_states()));
        }
        _ => {
            io.sayln("NO VICTORY PATH FOUND");
            io.sayln(&format!(
                "  States explored: {} (the whole state space)",
                graph.num_states()
            ));
        }
    }
    io.sayln(&format!("  Transitions: {}", graph.edges.len()));
    io.sayln(&format!("  Time: {elapsed:.2}s"));
    if found.defeats > 0 {
        io.sayln(&format!("  Defeat states: {}", found.defeats));
    }
    if let Some(file) = &options.dot
        && !write_dot(io, file, &game, graph, "VICTORY", found.goal_state)
    {
        return 1;
    }
    status_of(found.verdict)
}
