//! `frotz kernel` and `frotz differential`: the kernel's answer key, and a
//! production analysis checked against it.

use std::time::Instant;

use frotz_explore::{
    Analysis, Atom, DEFAULT_MAX_STATES, DiffResult, Disagreement, KernelAnalysis, kernel_report,
    render_answer_key, static_atoms,
};

use crate::goal::ReachAnalysis;
use crate::load::{Io, game_label, load_game};

/// The state cap of `frotz differential` unless `--cap` says otherwise: one
/// search per probed atom, so it is much lower than the kernel's.
pub const DIFFERENTIAL_DEFAULT_CAP: usize = 1_000;

/// How many atoms `frotz differential` probes unless `--atoms` says otherwise
/// (a game like Zork has thousands, and each unreached one costs a search to
/// the cap).
pub const DIFFERENTIAL_DEFAULT_ATOMS: usize = 200;

/// At most `limit` of `atoms`, evenly spread over the list (all of them for a
/// limit of 0 or one the list does not exceed).
#[must_use]
pub fn sample(atoms: Vec<Atom>, limit: usize) -> Vec<Atom> {
    if limit == 0 || atoms.len() <= limit {
        return atoms;
    }
    let total = atoms.len();
    atoms
        .into_iter()
        .enumerate()
        .filter(|(i, _)| i * limit / total != (i + 1) * limit / total)
        .map(|(_, a)| a)
        .collect()
}

/// Compares `reach` with the kernel over `atoms`: the atoms they label
/// differently.
///
/// # Errors
/// Whatever stops either analysis running the game.
pub fn compare(
    name: &str,
    game: &std::rc::Rc<grue::Game>,
    atoms: &[Atom],
    cap: usize,
) -> Result<DiffResult, grue::GrueError> {
    let reference = KernelAnalysis { max_states: cap }.reachable(game, atoms)?;
    let candidate = ReachAnalysis { max_states: cap }.reachable(game, atoms)?;
    let disagreements = atoms
        .iter()
        .filter(|a| reference[*a] != candidate[*a])
        .map(|a| Disagreement {
            atom: a.clone(),
            reference: reference[a],
            candidate: candidate[a],
        })
        .collect();
    Ok(DiffResult {
        game: name.to_owned(),
        n_atoms: atoms.len(),
        disagreements,
    })
}

/// The options of `frotz kernel`.
#[derive(Clone, Debug)]
pub struct KernelOptions {
    /// The game path.
    pub game: String,
    /// `--cap`: the state cap.
    pub cap: usize,
    /// `--full`: list every atom, not the first 40 of each answer.
    pub full: bool,
}

impl KernelOptions {
    /// The defaults: the kernel's own cap, 40 atoms per answer.
    #[must_use]
    pub fn new(game: &str) -> Self {
        Self {
            game: game.to_owned(),
            cap: DEFAULT_MAX_STATES,
            full: false,
        }
    }
}

/// Runs `frotz kernel`: the answer key, with the cap flag up front.
pub fn kernel(options: &KernelOptions, io: &mut Io) -> u8 {
    let game = match load_game(&options.game) {
        Ok(g) => g,
        Err(e) => {
            io.complain(&e);
            return 1;
        }
    };
    let label = game_label(game.world(), &options.game);
    let start = Instant::now();
    let report = match kernel_report(&label, &game, options.cap) {
        Ok(r) => r,
        Err(e) => {
            io.complain(&format!("Error running game: {e}"));
            return 1;
        }
    };
    let elapsed = start.elapsed().as_secs_f64();
    if report.hit_limit {
        io.sayln(&format!(
            "!!! hit_limit=true: the search stopped at its cap of {} states and is INCOMPLETE !!!",
            options.cap
        ));
        io.sayln("    Atoms seen are reachable (YES); atoms not seen are unknown (?), not NO.\n");
    } else {
        io.sayln(&format!(
            "hit_limit=false: the search ran to a fixpoint ({} states); YES and NO are exact.\n",
            report.num_states
        ));
    }
    let shown = if options.full { usize::MAX } else { 40 };
    io.sayln(&render_answer_key(&report, &game, shown));
    io.sayln(&format!("\nTime: {elapsed:.2}s"));
    0
}

/// The options of `frotz differential`.
#[derive(Clone, Debug)]
pub struct DifferentialOptions {
    /// The game path.
    pub game: String,
    /// `--cap`: the state cap of the kernel and of every `reach` search.
    pub cap: usize,
    /// `--atoms`: how many atoms to probe (0: all).
    pub atoms: usize,
}

/// Runs `frotz differential`: `reach` on every static atom against the
/// kernel. Fails (status 1) on an unsound disagreement.
pub fn differential_cmd(options: &DifferentialOptions, io: &mut Io) -> u8 {
    let game = match load_game(&options.game) {
        Ok(g) => g,
        Err(e) => {
            io.complain(&e);
            return 1;
        }
    };
    let label = game_label(game.world(), &options.game);
    let start = Instant::now();
    let all_atoms = static_atoms(&game);
    let total_atoms = all_atoms.len();
    let atoms = sample(all_atoms, options.atoms);
    let result = match compare(&label, &game, &atoms, options.cap) {
        Ok(r) => r,
        Err(e) => {
            io.complain(&format!("Error running game: {e}"));
            return 1;
        }
    };
    let elapsed = start.elapsed().as_secs_f64();
    let unsound: Vec<String> = result
        .disagreements
        .iter()
        .filter(|d| d.unsound())
        .map(|d| d.render(&game))
        .collect();
    let imprecise: Vec<String> = result
        .disagreements
        .iter()
        .filter(|d| !d.unsound())
        .map(|d| d.render(&game))
        .collect();
    io.sayln(&format!(
        "=== {label}: reach vs kernel (cap {} states, {} of {} static atoms) ===",
        options.cap,
        atoms.len(),
        total_atoms
    ));
    io.sayln(&format!(
        "{}/{} atoms agree  ({} unsound, {} imprecise)",
        result.agreements(),
        result.n_atoms,
        unsound.len(),
        imprecise.len()
    ));
    for (title, lines) in [
        ("Unsound (reach says NO, the kernel reached it):", &unsound),
        (
            "Imprecise (reach and the kernel differ, no false NO):",
            &imprecise,
        ),
    ] {
        if !lines.is_empty() {
            io.sayln(&format!("\n{title}"));
            let mut lines = lines.clone();
            lines.sort();
            for line in lines {
                io.sayln(&format!("  {line}"));
            }
        }
    }
    io.sayln(&format!("\nTime: {elapsed:.2}s"));
    u8::from(!unsound.is_empty())
}
