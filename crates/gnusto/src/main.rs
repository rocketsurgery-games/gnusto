//! `gnusto GAME`: play a Grue game with an LLM-powered natural-language agent.
//!
//! A port of `src/gnusto/__main__.py`, with its flags. The terminal UI is
//! [`gnusto::tui`]; `--web` hands over to [`serve`], the seam for the web
//! server (gnusto-54d5).

use std::process::ExitCode;

use clap::Parser;
use gnusto::ModelSetup;
use gnusto::tui::{TuiOptions, run};

#[derive(Parser)]
#[command(
    name = "gnusto",
    about = "Play a Grue game with an LLM-powered natural language agent",
    after_help = "Examples:
  gnusto games/lurkinghorror/                # Play a game
  gnusto games/lurkinghorror/ --debug        # Show agent tool calls
  gnusto games/lurkinghorror/ --plain        # Text only mode
  gnusto games/lurkinghorror/ --web          # Web UI
  gnusto games/lurkinghorror/ --model local  # Local Qwen3-4B via MLX
  gnusto games/lurkinghorror/ -m local8b    # Local Qwen3-8B via MLX"
)]
struct Cli {
    /// Path to game directory containing .grue files
    game_path: String,

    /// LLM model to use. Aliases: 'sonnet', 'opus', 'haiku', 'local' (Qwen3-4B),
    /// 'local8b' (Qwen3-8B). Or a litellm model ID (e.g.,
    /// 'anthropic/claude-sonnet-4-5-20250929')
    #[arg(short, long)]
    model: Option<String>,

    /// Full-agent mode: let the LLM author narration from scratch. Not ported:
    /// the engine's authored text is always shown verbatim and the LLM only
    /// parses the player's commands into actions
    #[arg(long)]
    llm_narration: bool,

    /// Enable debug mode to show agent tool calls and Grue I/O
    #[arg(short, long)]
    debug: bool,

    /// Text-only mode: no images, no colors (for automation/accessibility)
    #[arg(long)]
    plain: bool,

    /// Launch web UI instead of terminal UI
    #[arg(short, long)]
    web: bool,

    /// Port for web server
    #[arg(short, long, default_value_t = 8000)]
    port: u16,

    /// Host for web server
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
}

/// What the web server needs, from the command line.
#[allow(dead_code)] // read by the web server, once it is built in
struct ServeOptions {
    game_path: String,
    host: String,
    port: u16,
    debug: bool,
    setup: ModelSetup,
}

/// The seam for `--web`: the web server (gnusto-54d5) replaces this body.
fn serve(_options: ServeOptions) -> Result<(), String> {
    Err("--web: the web server is not built into this binary yet (gnusto-54d5)".to_owned())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match start(cli) {
        Ok(()) => ExitCode::SUCCESS,
        // A closed pipe ends the session quietly.
        Err(message) if message.contains("Broken pipe") => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("gnusto: {message}");
            ExitCode::FAILURE
        }
    }
}

fn start(cli: Cli) -> Result<(), String> {
    if cli.llm_narration {
        return Err(
            "--llm-narration is not ported: the Rust port plays parse-only (the engine writes the text)"
                .to_owned(),
        );
    }
    let setup = ModelSetup::resolve(cli.model.as_deref(), &|name| std::env::var(name).ok())
        .map_err(|e| e.to_string())?;
    setup.check().map_err(|e| e.to_string())?;
    if cli.web {
        return serve(ServeOptions {
            game_path: cli.game_path,
            host: cli.host,
            port: cli.port,
            debug: cli.debug,
            setup,
        });
    }
    run(&TuiOptions {
        game_path: cli.game_path,
        debug: cli.debug,
        plain: cli.plain,
        setup,
        saves: grue::saves_root(),
    })
}
