//! Times the kernel on a game: `cargo run --release -p frotz-explore --example
//! time_explore -- games/zork1 2000`.
//!
//! Runs [`kernel_report`] (the search plus the answer key), the same work as
//! Python's `scripts/frotz_timing.py` (loading the game included), so the two
//! can be compared under one state cap. A third argument `key` also prints the
//! answer key. Without a game, times the corpus.
//!
//! Also prints how many of the states found are `victory` and `defeat` states
//! (terminal: nothing is explored from them, gnusto-cd92) and
//! `queue_order_merges`: how many of the states found differ from
//! another only in the order of the event queue (before gnusto-4755 the kernel
//! fingerprinted the queue as a set and would have merged them; when this is 0
//! the old and the new search are the same graph).

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Instant;

use frotz_explore::corpus::corpus;
use frotz_explore::{DEFAULT_MAX_STATES, explore, kernel_report, render_answer_key};
use grue::Game;

fn time(label: &str, load: impl FnOnce() -> Rc<Game>, cap: usize, key: bool) {
    let start = Instant::now();
    let game = load();
    let report = kernel_report(label, &game, cap).expect("the game runs");
    let secs = start.elapsed().as_secs_f64();
    if key {
        println!("{}", render_answer_key(&report, &game, 40));
    }
    let merges = queue_order_merges(&game, cap);
    let graph = explore(&game, None, cap).expect("the game runs");
    println!(
        "{label}: states={} hit_limit={} atoms={} victory={} defeat={} queue_order_merges={merges} {secs:.3}s",
        report.num_states,
        report.hit_limit,
        report.answers.len(),
        graph.victory_ids.len(),
        graph.defeat_ids.len()
    );
}

/// The number of states of the search that another state equals once the
/// queue's order is forgotten.
fn queue_order_merges(game: &Rc<Game>, cap: usize) -> usize {
    let graph = explore(game, None, cap).expect("the game runs");
    let distinct: HashSet<_> = graph
        .states
        .iter()
        .map(|fp| {
            let mut queue: Vec<_> = graph
                .table
                .queue(fp.queue())
                .iter()
                .map(|(e, n)| (game.names().resolve(*e), *n))
                .collect();
            queue.sort();
            (fp.forms(), queue)
        })
        .collect();
    graph.num_states() - distinct.len()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next();
    let cap = args
        .next()
        .map_or(DEFAULT_MAX_STATES, |c| c.parse().expect("a state cap"));
    let key = args.next().is_some_and(|a| a == "key");
    match path {
        Some(path) => {
            let load = || {
                let world = grue::load_dir(&path).expect("the game loads");
                Rc::new(Game::new(world).unwrap())
            };
            time(&path.clone(), load, cap, key);
        }
        None => {
            for game in corpus() {
                time(game.name, || game.game(), cap, key);
            }
        }
    }
}
