//! The `zilch` command: convert a ZIL game to Grue.
//!
//! ```text
//! zilch path/to/zil-game/ -d output/   # multi-file output
//! zilch path/to/zil-game/ --stdout     # print to stdout
//! ```
//!
//! Same options, output and exit codes as Python's `zilch`
//! (`grue.converter:cli_main`); progress and statistics go to stderr.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use zilch::pyfmt::{norm_path, path_name, title};
use zilch::{ConversionResult, convert_zil_to_grue, load_game};

/// Convert ZIL to GRUE format
#[derive(Parser, Debug)]
#[command(name = "zilch", version)]
struct Cli {
    /// Path to ZIL game directory
    game_path: PathBuf,
    /// Output file path (single file)
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Output directory (multi-file)
    #[arg(short, long)]
    dir: Option<PathBuf>,
    /// Print to stdout
    #[arg(long)]
    stdout: bool,
    /// Game name override
    #[arg(long)]
    name: Option<String>,
    /// Starting room override
    #[arg(long)]
    starting_room: Option<String>,
}

/// Write every file of the result under `out_dir` and report them.
fn write_files(result: &ConversionResult, out_dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(out_dir)?;
    let mut written = Vec::new();
    for (filename, content) in &result.files {
        let path = out_dir.join(filename);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, content)?;
        written.push(path);
    }
    eprintln!("\nWrote {} files to {}/", written.len(), out_dir.display());
    for path in written {
        eprintln!("  {}", path.display());
    }
    Ok(())
}

fn run(cli: &Cli) -> Result<(), String> {
    eprintln!("Loading {}...", cli.game_path.display());
    let data = load_game(&cli.game_path, true).map_err(|e| format!("Error loading game: {e}"))?;
    eprintln!(
        "Loaded: {} rooms, {} objects, {} routines",
        data.rooms.len(),
        data.objects.len(),
        data.routines.len()
    );

    let game_name = match &cli.name {
        Some(name) if !name.is_empty() => name.clone(),
        _ => title(&path_name(&cli.game_path).replace(['-', '_'], " ")),
    };
    let result = convert_zil_to_grue(&data, &game_name, "", cli.starting_room.as_deref());

    if !result.warnings.is_empty() {
        eprintln!("\nWarnings ({}):", result.warnings.len());
        for w in result.warnings.iter().take(20) {
            eprintln!("  - {w}");
        }
        if result.warnings.len() > 20 {
            eprintln!("  ... and {} more", result.warnings.len() - 20);
        }
    }
    eprintln!("\nStats:");
    for (key, val) in result.stats.entries() {
        eprintln!("  {key}: {val}");
    }

    let io_err = |e: std::io::Error| e.to_string();
    if cli.stdout {
        let mut out = std::io::stdout().lock();
        writeln!(out, "{}", result.grue_source).map_err(io_err)?;
    } else if let Some(dir) = &cli.dir {
        write_files(&result, dir).map_err(io_err)?;
    } else if let Some(output) = &cli.output {
        fs::write(output, &result.grue_source).map_err(io_err)?;
        eprintln!("\nWrote {}", output.display());
    } else {
        // Default: multi-file output to games/<game>/.
        let game_id = path_name(&norm_path(&cli.game_path));
        write_files(&result, &Path::new("games").join(game_id)).map_err(io_err)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
