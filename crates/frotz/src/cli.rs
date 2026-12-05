//! Argument parsing and the commands that only wrap library calls (`map`,
//! `lint`, `render`, `requires`). `reach`, `analyze`, `kernel` and
//! `differential` live in their own modules.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use clap::{Args, Parser, Subcommand};
use frotz_analysis::{RequiresOptions, analyze_effects, requires};
use frotz_explore::DEFAULT_MAX_STATES;
use grue_analysis::{
    RenderOptions, build_map, format_text, lint_report, lint_world, render_json, render_report,
    to_dot,
};

use crate::analyze::{self, AnalyzeOptions};
use crate::explore_cmds::{
    DIFFERENTIAL_DEFAULT_ATOMS, DIFFERENTIAL_DEFAULT_CAP, DifferentialOptions, KernelOptions,
    differential_cmd, kernel,
};
use crate::load::{Io, game_label, load_world, path_label};
use crate::reach::{self, ReachOptions};

/// IF design tools: game validation and analysis.
#[derive(Parser, Debug)]
#[command(name = "frotz", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Check if a state is reachable
    Reach(ReachArgs),
    /// Show the static dependency tree for a goal
    Requires(RequiresArgs),
    /// Full state space analysis: is the game winnable?
    Analyze(AnalyzeArgs),
    /// Enumerate the render manifest and run the explosion-guard lint
    Render(RenderArgs),
    /// Run static game-logic lints
    Lint(LintArgs),
    /// Dump room topology and the dangling-reference report
    Map(MapArgs),
    /// Print the kernel's answer key for a game
    Kernel(KernelArgs),
    /// Compare `reach` with the kernel on every static atom
    Differential(DifferentialArgs),
}

#[derive(Args, Debug)]
struct ReachArgs {
    /// Target state: Grue syntax or shorthand (`@key@player`, `@door:locked=false`)
    #[arg(long)]
    to: String,
    /// Path to game directory or .grue file
    game: String,
    /// Maximum states to search; past it the answer is "unknown", never "NO"
    #[arg(long, default_value_t = DEFAULT_MAX_STATES)]
    max_states: usize,
    /// Minimal output
    #[arg(short, long)]
    quiet: bool,
    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
    /// Output the searched state graph in DOT format
    #[arg(long, value_name = "FILE")]
    dot: Option<String>,
}

#[derive(Args, Debug)]
struct RequiresArgs {
    /// Goal state: Grue syntax or shorthand
    #[arg(long)]
    to: Option<String>,
    /// Use the game's victory condition as the goal
    #[arg(long)]
    victory: bool,
    /// Path to game directory or .grue file
    game: String,
    /// Maximum dependency depth
    #[arg(long, default_value_t = 12)]
    max_depth: usize,
    /// Minimal output
    #[arg(short, long)]
    quiet: bool,
}

#[derive(Args, Debug)]
struct AnalyzeArgs {
    /// Path to game directory or .grue file
    game: String,
    /// Maximum states to search; past it the answer is "unknown", never "NO"
    #[arg(long, default_value_t = DEFAULT_MAX_STATES)]
    max_states: usize,
    /// Output the searched state graph in DOT format
    #[arg(long, value_name = "FILE")]
    dot: Option<String>,
    /// Minimal output
    #[arg(short, long)]
    quiet: bool,
    /// Verbose output (the effect analysis)
    #[arg(short, long)]
    verbose: bool,
    /// Output just the victory path as a walkthrough
    #[arg(long)]
    walkthrough: bool,
    /// Stop at the first victory (the counts are then partial)
    #[arg(long)]
    fast: bool,
}

#[derive(Args, Debug)]
struct RenderArgs {
    /// Path to game directory or .grue file
    game: String,
    /// Print the assembled generation brief for each key
    #[arg(long)]
    briefs: bool,
    /// Emit the manifest and lint results as JSON
    #[arg(long)]
    json: bool,
    /// Also fail on missing or orphaned assets, not just lint errors
    #[arg(long)]
    strict: bool,
    /// Minimal output
    #[arg(short, long)]
    quiet: bool,
    /// List missing keys and orphan files
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Args, Debug)]
struct LintArgs {
    /// Path to game directory or .grue file
    game: String,
    /// Exit non-zero on warnings too (not just errors)
    #[arg(long)]
    strict: bool,
}

#[derive(Args, Debug)]
struct MapArgs {
    /// Path to game directory or .grue file
    game: String,
    /// Also list every room with its exits
    #[arg(long)]
    rooms: bool,
    /// Emit the room graph as Graphviz DOT (to FILE, or stdout if omitted)
    #[arg(long, value_name = "FILE", num_args = 0..=1, default_missing_value = "")]
    dot: Option<String>,
    /// Exit non-zero if ANY dangling reference exists (incl. the exit frontier)
    #[arg(long)]
    strict: bool,
    /// Exit non-zero only on typo-prone dangling :via/:visible refs
    #[arg(long)]
    strict_refs: bool,
}

#[derive(Args, Debug)]
struct KernelArgs {
    /// Path to game directory or .grue file
    game: String,
    /// State cap of the search
    #[arg(long, default_value_t = DEFAULT_MAX_STATES)]
    cap: usize,
    /// List every atom of each answer, not the first 40
    #[arg(long)]
    full: bool,
}

#[derive(Args, Debug)]
struct DifferentialArgs {
    /// Path to game directory or .grue file
    game: String,
    /// State cap of the kernel and of each `reach` search
    #[arg(long, default_value_t = DIFFERENTIAL_DEFAULT_CAP)]
    cap: usize,
    /// How many static atoms to probe, evenly spread (0: all)
    #[arg(long, default_value_t = DIFFERENTIAL_DEFAULT_ATOMS)]
    atoms: usize,
}

fn cmd_requires(args: &RequiresArgs, io: &mut Io) -> u8 {
    let world = match load_world(&args.game) {
        Ok(w) => w,
        Err(e) => {
            io.complain(&e);
            return 1;
        }
    };
    let effects = analyze_effects(&world);
    let options = RequiresOptions {
        to: args.to.clone(),
        victory: args.victory,
        max_depth: args.max_depth,
        quiet: args.quiet,
    };
    let label = path_label(&args.game).display().to_string();
    let out = requires(&world, &label, &effects, &options);
    io.say(&out.stdout);
    let _ = io.err.write_all(out.stderr.as_bytes());
    u8::try_from(out.status).unwrap_or(1)
}

fn cmd_lint(args: &LintArgs, io: &mut Io) -> u8 {
    let world = match load_world(&args.game) {
        Ok(w) => w,
        Err(e) => {
            io.complain(&e);
            return 1;
        }
    };
    let label = game_label(&world, &args.game);
    let (text, fails) = lint_report(&label, &lint_world(&world), args.strict);
    io.say(&text);
    u8::from(fails)
}

fn cmd_map(args: &MapArgs, io: &mut Io) -> u8 {
    let world = match load_world(&args.game) {
        Ok(w) => w,
        Err(e) => {
            io.complain(&e);
            return 1;
        }
    };
    let report = build_map(&world);
    if let Some(file) = &args.dot {
        let dot = to_dot(&world);
        if file.is_empty() {
            io.sayln(&dot);
        } else if let Err(e) = fs::write(file, &dot) {
            io.complain(&format!("Error writing {file}: {e}"));
            return 1;
        } else {
            io.sayln(&format!(
                "Wrote DOT graph to {file} ({} rooms)",
                report.room_count
            ));
        }
        return 0;
    }
    io.sayln(&format_text(&world, &report, args.rooms));
    u8::from(report.fails(args.strict, args.strict_refs))
}

fn cmd_render(args: &RenderArgs, io: &mut Io) -> u8 {
    let world = match load_world(&args.game) {
        Ok(w) => w,
        Err(e) => {
            io.complain(&e);
            return 1;
        }
    };
    let path = path_label(&args.game);
    let (text, fails) = if args.json {
        render_json(&world, Path::new(&path))
    } else {
        let options = RenderOptions {
            briefs: args.briefs,
            strict: args.strict,
            quiet: args.quiet,
            verbose: args.verbose,
        };
        render_report(&world, Path::new(&path), options)
    };
    io.say(&text);
    u8::from(fails)
}

/// Runs the `frotz` command line `args` (program name first), writing to
/// `out` and `err`; returns the exit status.
pub fn run<I, T>(args: I, out: &mut dyn Write, err: &mut dyn Write) -> u8
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            let text = e.render().to_string();
            let status = u8::try_from(e.exit_code()).unwrap_or(2);
            let _ = if e.use_stderr() {
                err.write_all(text.as_bytes())
            } else {
                out.write_all(text.as_bytes())
            };
            return status;
        }
    };
    let mut io = Io { out, err };
    match cli.command {
        Command::Reach(a) => reach::run(
            &ReachOptions {
                to: a.to,
                game: a.game,
                max_states: a.max_states,
                quiet: a.quiet,
                verbose: a.verbose,
                dot: a.dot,
            },
            &mut io,
        ),
        Command::Requires(a) => cmd_requires(&a, &mut io),
        Command::Analyze(a) => analyze::run(
            &AnalyzeOptions {
                game: a.game,
                max_states: a.max_states,
                dot: a.dot,
                quiet: a.quiet,
                verbose: a.verbose,
                walkthrough: a.walkthrough,
                fast: a.fast,
            },
            &mut io,
        ),
        Command::Render(a) => cmd_render(&a, &mut io),
        Command::Lint(a) => cmd_lint(&a, &mut io),
        Command::Map(a) => cmd_map(&a, &mut io),
        Command::Kernel(a) => kernel(
            &KernelOptions {
                game: a.game,
                cap: a.cap,
                full: a.full,
            },
            &mut io,
        ),
        Command::Differential(a) => differential_cmd(
            &DifferentialOptions {
                game: a.game,
                cap: a.cap,
                atoms: a.atoms,
            },
            &mut io,
        ),
    }
}

/// `frotz`'s entry point: [`run`] on the process's standard streams.
pub fn main<I, T>(args: I) -> u8
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let stdout = io::stdout();
    let stderr = io::stderr();
    run(args, &mut stdout.lock(), &mut stderr.lock())
}
