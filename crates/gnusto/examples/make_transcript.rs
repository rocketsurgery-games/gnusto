//! Generates a human-readable playthrough transcript: `scripts/make_transcript.py`
//! in Rust, with the same flags.
//!
//! ```text
//! cargo run -p gnusto --example make_transcript -- games/zork1 \
//!     -c .agents/skills/play-grue/zork1-first-treasure.txt -o transcript.md
//! ```
//!
//! Drives the parse-only agent over a command file (`-c`: one natural-language
//! intent per line, `#` comments and blank lines ignored; the built-in Zork I
//! first-treasure walkthrough by default) and writes each command (`> ...`)
//! followed by the game's own words. `--save SLOT` checkpoints after the last
//! command and `--load SLOT` resumes from a checkpoint (a continuation segment:
//! no title, intro or opening room) so a long game is played a region at a
//! time. `-o FILE` writes the transcript to a file instead of printing it.
//! `--model` (an alias or a model id) and the keys are as for the `play` example.

use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use gnusto::transcript::{Options, WALKTHROUGH, load_commands, run};
use gnusto::{GameSession, ModelSetup, RuntimeEngine};
use grue::{Game, Runtime};

fn run_tool() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut game_dir = PathBuf::from("games/zork1/");
    let mut commands: Option<PathBuf> = None;
    let mut model: Option<String> = None;
    let mut options = Options {
        commands: Vec::new(),
        load: None,
        save: None,
        out: None,
        saves_root: grue::saves_root(),
    };
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "-o" | "--out" => options.out = Some(PathBuf::from(value("--out")?)),
            "-c" | "--commands" => commands = Some(PathBuf::from(value("--commands")?)),
            "--load" => options.load = Some(value("--load")?),
            "--save" => options.save = Some(value("--save")?),
            "--model" | "-m" => model = Some(value("--model")?),
            flag if flag.starts_with('-') => return Err(format!("unknown flag `{flag}`")),
            _ => game_dir = PathBuf::from(arg),
        }
    }
    options.commands = match &commands {
        Some(path) => load_commands(path).map_err(|e| format!("{}: {e}", path.display()))?,
        None => WALKTHROUGH.iter().map(|c| (*c).to_owned()).collect(),
    };

    let setup = ModelSetup::resolve(model.as_deref(), &|name| std::env::var(name).ok())
        .map_err(|e| e.to_string())?;
    setup.check().map_err(|e| e.to_string())?;
    let world = grue::load_dir(&game_dir).map_err(|e| e.to_string())?;
    let game = Game::new(world).map_err(|e| e.to_string())?;
    let runtime = Runtime::new(Rc::new(game)).map_err(|e| e.to_string())?;
    let engine = RuntimeEngine::new(runtime, Some(game_dir));
    let mut session = GameSession::new(engine, setup.llms()).map_err(|e| e.to_string())?;

    print!(
        "{}",
        run(&mut session, &options).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn main() -> ExitCode {
    match run_tool() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("make_transcript: {message}");
            ExitCode::FAILURE
        }
    }
}
