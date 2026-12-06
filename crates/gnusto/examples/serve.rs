//! Serves a game to the Svelte web UI, with a model as the parser.
//!
//! ```text
//! (cd crates/gnusto/webui && npm ci && npm run build)
//! cargo run -p gnusto --example serve -- games/lurkinghorror --model gemini/gemini-2.5-flash
//! ```
//!
//! Open the printed address in a browser. `--port` (8000), `--host`
//! (127.0.0.1), `--webui DIR` (the built UI; `crates/gnusto/webui/dist` of this
//! checkout by default). Models and keys are as for the `play` example. The
//! `gnusto` binary's `--web` flag calls the same [`gnusto::web::serve`].

use std::path::PathBuf;
use std::process::ExitCode;

use gnusto::web::{ServeOptions, default_webui_dir, serve};

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut game_dir: Option<PathBuf> = None;
    let mut options = ServeOptions {
        webui_dir: Some(default_webui_dir()),
        ..ServeOptions::default()
    };
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "--model" | "-m" => options.model = Some(value("--model")?),
            "--host" => options.host = value("--host")?,
            "--port" | "-p" => {
                options.port = value("--port")?
                    .parse()
                    .map_err(|_| "--port needs a number".to_owned())?;
            }
            "--webui" => options.webui_dir = Some(PathBuf::from(value("--webui")?)),
            _ if game_dir.is_none() => game_dir = Some(PathBuf::from(arg)),
            other => return Err(format!("unexpected argument `{other}`")),
        }
    }
    let game_dir = game_dir.ok_or("usage: serve GAME_DIR [--model M] [--host H] [--port P]")?;
    serve(&game_dir, options)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("serve: {message}");
            ExitCode::FAILURE
        }
    }
}
