//! Plays a game with a model as the parser, on stdin and stdout.
//!
//! ```text
//! cargo run -p gnusto --example play -- games/testgame
//! cargo run -p gnusto --example play -- games/testgame --model haiku
//! echo "take the key" | cargo run -p gnusto --example play -- games/testgame
//! ```
//!
//! Each line is a command in plain English; `/hint` asks for a suggestion and
//! `/quit` leaves. The model is `--model` (an alias or a model id, see
//! `gnusto::MODEL_ALIASES`), else `GRUE_LLM_MODEL`, else Sonnet 4.5. Keys come
//! from the environment (`ANTHROPIC_API_KEY` or `ANTHROPIC_OAUTH_TOKEN`,
//! `GEMINI_API_KEY`, `OPENAI_API_KEY`); `LM_MODE=record` keeps every exchange
//! under `captures/lm`.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use gnusto::{ContentBlock, Engine, GameSession, ModelSetup, RuntimeEngine};
use grue::{Game, Runtime};

/// The player-facing text of a block.
fn show(block: &ContentBlock) -> Option<String> {
    match block {
        ContentBlock::Speak { speaker, text, .. } => Some(format!("{speaker}: \"{text}\"")),
        ContentBlock::RoomEnter(room) => Some(format!("== {} ==\n{}", room.name, room.description)),
        other => other.text().filter(|t| !t.is_empty()).map(str::to_owned),
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut game_dir: Option<PathBuf> = None;
    let mut model: Option<String> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--model" | "-m" => model = Some(args.next().ok_or("--model needs a value")?),
            _ if game_dir.is_none() => game_dir = Some(PathBuf::from(arg)),
            other => return Err(format!("unexpected argument `{other}`")),
        }
    }
    let game_dir = game_dir.ok_or("usage: play GAME_DIR [--model MODEL]")?;

    let setup = ModelSetup::resolve(model.as_deref(), &|name| std::env::var(name).ok())
        .map_err(|e| e.to_string())?;
    setup.check().map_err(|e| e.to_string())?;
    let world = grue::load_dir(&game_dir).map_err(|e| e.to_string())?;
    let game = Game::new(world).map_err(|e| e.to_string())?;
    let runtime = Runtime::new(Rc::new(game)).map_err(|e| e.to_string())?;
    let engine = RuntimeEngine::new(runtime, Some(game_dir));
    let mut session = GameSession::new(engine, setup.llms()).map_err(|e| e.to_string())?;

    let state = session.engine.state().map_err(|e| e.to_string())?;
    println!("== {} ==\n{}\n", state.room_name, state.room_description);

    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    print!("> ");
    out.flush().ok();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let line = line.trim();
        match line {
            "" => {}
            "/quit" | "/q" => break,
            "/hint" => match session.hint() {
                Ok(hint) => println!("{hint}\n"),
                Err(e) => println!("Error getting hints: {e}\n"),
            },
            command => {
                session
                    .process_input(command, 10, &mut |blocks| {
                        for text in blocks.iter().filter_map(show) {
                            println!("\n{text}");
                        }
                    })
                    .map_err(|e| e.to_string())?;
                println!();
            }
        }
        print!("> ");
        out.flush().ok();
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("play: {message}");
            ExitCode::FAILURE
        }
    }
}
