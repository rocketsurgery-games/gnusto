//! Times the kernel on a game: `cargo run --release -p frotz-explore --example
//! time_explore -- games/zork1 2000`.
//!
//! Runs [`kernel_report`] (the search plus the answer key), the same work as
//! Python's `scripts/frotz_timing.py` (loading the game included), so the two
//! can be compared under one state cap. A third argument `key` also prints the
//! answer key. Without a game, times the corpus.

use std::rc::Rc;
use std::time::Instant;

use frotz_explore::corpus::corpus;
use frotz_explore::{DEFAULT_MAX_STATES, kernel_report, render_answer_key};
use grue::Game;

fn time(label: &str, load: impl FnOnce() -> Rc<Game>, cap: usize, key: bool) {
    let start = Instant::now();
    let game = load();
    let report = kernel_report(label, &game, cap).expect("the game runs");
    let secs = start.elapsed().as_secs_f64();
    if key {
        println!("{}", render_answer_key(&report, &game, 40));
    }
    println!(
        "{label}: states={} hit_limit={} atoms={} {secs:.3}s",
        report.num_states,
        report.hit_limit,
        report.answers.len()
    );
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
