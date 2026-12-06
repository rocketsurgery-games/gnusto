//! Argument parsing and the three subcommands: `brief`, `fill`, `generate`.
//!
//! `brief` and `fill --dry-run` print exactly what Python's `filfre` prints.
//! Generation goes through an [`lm::Backend`] that [`run`] is given (a lazy
//! constructor, so a run that draws nothing never needs an API key); [`main`]
//! supplies Gemini from the environment.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;
use std::time::Instant;

use clap::{CommandFactory, Parser, Subcommand};
use grue::GrueWorld;
use grue_analysis::{
    ManifestEntry, assemble_brief, assets_dir, build_render_manifest, find_asset, render_aspect,
};

use crate::draw::{Drawing, draw, gemini_from_env};
use crate::imaging::{bytes_for_output, load_reference_images, write_jpeg};
use crate::load::{Io, load_world, path_label};

/// Generate illustrations for Grue games with Gemini image models.
#[derive(Parser, Debug)]
#[command(name = "filfre", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Generate an image from a text prompt
    #[command(alias = "gen")]
    Generate(GenerateArgs),
    /// Emit per-key generation briefs from a game's render manifest
    Brief(BriefArgs),
    /// Generate a game's keyed assets from its render manifest
    Fill(FillArgs),
}

#[derive(clap::Args, Debug)]
struct GenerateArgs {
    /// Text prompt describing the image to generate
    #[arg(short, long)]
    prompt: String,
    /// Output filename
    #[arg(short, long, default_value = "output.png")]
    output: String,
    /// Output aspect ratio
    #[arg(long, default_value = "1:1")]
    aspect_ratio: String,
    /// Random seed for reproducibility
    #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
    seed: i64,
    /// Reference image for composition (can be used multiple times)
    #[arg(short, long = "reference", value_name = "IMAGE")]
    references: Vec<String>,
    /// Number of images to generate (for timing analysis; the last is saved)
    #[arg(short = 'n', long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    count: u32,
}

#[derive(clap::Args, Debug)]
struct BriefArgs {
    /// Path to game directory or .grue file
    game: String,
    /// Write one <key>.txt brief per asset into this directory
    #[arg(long)]
    out: Option<String>,
    /// Limit to specific asset key(s) (repeatable)
    #[arg(long, value_name = "KEY")]
    key: Vec<String>,
}

#[derive(clap::Args, Debug)]
struct FillArgs {
    /// Path to game directory or .grue file
    game: String,
    /// Limit to specific asset key(s) (repeatable)
    #[arg(long, value_name = "KEY")]
    key: Vec<String>,
    /// Regenerate keys even if an asset already exists on disk
    #[arg(long)]
    force: bool,
    /// Override the world :visual-style aspect ratio
    #[arg(long)]
    aspect_ratio: Option<String>,
    /// Random seed
    #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
    seed: i64,
    /// List what would be generated, with prompts, without calling the model
    #[arg(long)]
    dry_run: bool,
}

/// Makes the model backend when a command first needs to draw.
pub type MakeBackend<'a> = &'a dyn Fn() -> Result<Box<dyn lm::Backend>, String>;

/// The backend, built on first use.
struct Backend<'a> {
    make: MakeBackend<'a>,
    made: Option<Box<dyn lm::Backend>>,
}

impl Backend<'_> {
    fn get(&mut self) -> Result<&dyn lm::Backend, String> {
        if self.made.is_none() {
            self.made = Some((self.make)()?);
        }
        Ok(self.made.as_deref().expect("just made"))
    }
}

/// Runs `filfre` with `args` (the first is the program name) and returns the
/// exit status. `make_backend` is called, at most once, when something has to
/// be drawn.
pub fn run(
    args: impl IntoIterator<Item = OsString>,
    io: &mut Io<'_>,
    make_backend: MakeBackend<'_>,
) -> u8 {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            let text = e.render().to_string();
            if e.use_stderr() {
                let _ = io::Write::write_all(io.err, text.as_bytes());
            } else {
                io.say(&text);
            }
            return u8::try_from(e.exit_code()).unwrap_or(2);
        }
    };
    let mut backend = Backend {
        make: make_backend,
        made: None,
    };
    let result = match cli.command {
        None => {
            // Python prints the help to standard output and exits 1.
            io.say(&Cli::command().render_help().to_string());
            return 1;
        }
        Some(Command::Generate(a)) => generate(&a, io, &mut backend),
        Some(Command::Brief(a)) => brief(&a, io),
        Some(Command::Fill(a)) => fill(&a, io, &mut backend),
    };
    match result {
        Ok(()) => 0,
        Err(message) => {
            io.complain(&message);
            1
        }
    }
}

/// The real entry point: standard streams, Gemini from the environment.
#[must_use]
pub fn main(args: impl IntoIterator<Item = OsString>) -> u8 {
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    let mut io = Io {
        out: &mut stdout,
        err: &mut stderr,
    };
    run(args, &mut io, &gemini_from_env)
}

// --- shared -------------------------------------------------------------------

/// The manifest of the game at `game`, narrowed to `keys` when any are given
/// (a `Warning:` on standard error for each key the game does not have).
fn load_manifest(
    game: &str,
    keys: &[String],
    io: &mut Io<'_>,
) -> Result<(GrueWorld, Vec<ManifestEntry>), String> {
    let world = load_world(game)?;
    let mut manifest = build_render_manifest(&world);
    if !keys.is_empty() {
        let wanted: BTreeSet<&str> = keys.iter().map(String::as_str).collect();
        manifest.retain(|e| wanted.contains(e.key.as_str()));
        let found: BTreeSet<&str> = manifest.iter().map(|e| e.key.as_str()).collect();
        for missing in wanted.difference(&found) {
            io.complain(&format!("Warning: no render key '{missing}'"));
        }
    }
    Ok((world, manifest))
}

/// The full prompt for a manifest entry: the kind-aware style, then its brief.
fn prompt_for(world: &GrueWorld, entry: &ManifestEntry) -> String {
    assemble_brief(
        &world.visual_style,
        &world.names,
        entry.brief.as_deref(),
        Some(entry.kind.as_str()),
    )
}

fn seconds(since: Instant) -> f64 {
    since.elapsed().as_secs_f64()
}

// --- brief --------------------------------------------------------------------

fn brief(args: &BriefArgs, io: &mut Io<'_>) -> Result<(), String> {
    let (world, manifest) = load_manifest(&args.game, &args.key, io)?;
    if let Some(out) = &args.out {
        let dir = path_label(out);
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Error: cannot create {}: {e}", dir.display()))?;
        for entry in &manifest {
            let file = dir.join(format!("{}.txt", entry.key));
            fs::write(&file, prompt_for(&world, entry) + "\n")
                .map_err(|e| format!("Error: cannot write {}: {e}", file.display()))?;
        }
        io.sayln(&format!(
            "Wrote {} brief(s) to {}/",
            manifest.len(),
            dir.display()
        ));
        return Ok(());
    }
    for entry in &manifest {
        let variant = entry
            .variant
            .as_deref()
            .filter(|v| !v.is_empty())
            .map(|v| format!(" [{v}]"))
            .unwrap_or_default();
        io.sayln(&format!("{}  ({}{variant})", entry.key, entry.entity));
        io.sayln(&format!("  {}\n", prompt_for(&world, entry)));
    }
    Ok(())
}

// --- fill ---------------------------------------------------------------------

fn fill(args: &FillArgs, io: &mut Io<'_>, backend: &mut Backend<'_>) -> Result<(), String> {
    let (world, manifest) = load_manifest(&args.game, &args.key, io)?;
    let assets = assets_dir(&path_label(&args.game));
    // An explicit --aspect-ratio forces every key; otherwise each entity's kind
    // decides (rooms may breathe wide, objects stay square).
    let forced = args.aspect_ratio.as_deref().filter(|a| !a.is_empty());
    let aspect_for = |entry: &ManifestEntry| {
        forced.map_or_else(
            || render_aspect(&world.visual_style, &world.names, Some(entry.kind.as_str())),
            str::to_owned,
        )
    };

    let mut todo = Vec::new();
    let mut skipped = 0;
    for entry in &manifest {
        let existing = find_asset(&assets, &entry.key);
        if existing.is_some() && !args.force {
            skipped += 1;
        } else {
            todo.push((entry, existing));
        }
    }

    let name = if world.name.is_empty() {
        args.game.as_str()
    } else {
        world.name.as_str()
    };
    io.sayln(&format!("Game: {name}"));
    io.sayln(&format!("Assets: {}", assets.display()));
    io.sayln(&format!(
        "Aspect ratio: per kind ({})",
        forced.unwrap_or("from :visual-style")
    ));
    io.sayln(&format!(
        "To generate: {}  (skipping {skipped} already on disk)\n",
        todo.len()
    ));

    if args.dry_run {
        for (entry, _) in &todo {
            io.sayln(&format!("{}.jpg  [{}]", entry.key, aspect_for(entry)));
            io.sayln(&format!("  {}\n", prompt_for(&world, entry)));
        }
        return Ok(());
    }
    if todo.is_empty() {
        return Ok(());
    }

    fs::create_dir_all(&assets)
        .map_err(|e| format!("Error: cannot create {}: {e}", assets.display()))?;
    for (i, (entry, existing)) in todo.iter().enumerate() {
        let prompt = prompt_for(&world, entry);
        let aspect = aspect_for(entry);
        io.sayln(&format!(
            "[{}/{}] {} ({aspect}) ...",
            i + 1,
            todo.len(),
            entry.key
        ));
        let start = Instant::now();
        let image = draw(
            backend.get().map_err(|e| format!("Error: {e}"))?,
            &Drawing {
                prompt: &prompt,
                references: &[],
                aspect_ratio: &aspect,
                seed: args.seed,
            },
        )
        .map_err(|e| format!("Error: {e}"))?;
        let bytes = image.bytes().map_err(|e| format!("Error: {e}"))?;
        // Remove any pre-existing file under a different extension to avoid
        // ambiguous duplicate keys on disk.
        if let Some(old) = existing
            && !has_extension(old, "jpg")
        {
            fs::remove_file(old)
                .map_err(|e| format!("Error: cannot remove {}: {e}", old.display()))?;
        }
        let out_path = assets.join(format!("{}.jpg", entry.key));
        write_jpeg(&out_path, &bytes).map_err(|e| format!("Error: {e}"))?;
        io.sayln(&format!(
            "      saved {} ({:.1}s)",
            out_path.display(),
            seconds(start)
        ));
    }
    io.sayln(&format!("\nGenerated {} image(s).", todo.len()));
    Ok(())
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

// --- generate -----------------------------------------------------------------

fn generate(args: &GenerateArgs, io: &mut Io<'_>, backend: &mut Backend<'_>) -> Result<(), String> {
    let references = if args.references.is_empty() {
        Vec::new()
    } else {
        io.sayln(&format!(
            "Loading {} reference image(s)...",
            args.references.len()
        ));
        load_reference_images(&args.references, None).map_err(|e| format!("Error: {e}"))?
    };

    let rule = "=".repeat(60);
    let output = path_label(&args.output);
    io.sayln(&rule);
    io.sayln(&format!("Output: {}", args.output));
    io.sayln(&format!("Aspect ratio: {}", args.aspect_ratio));
    io.sayln(&format!("Seed: {}", args.seed));
    if !references.is_empty() {
        io.sayln(&format!("References: {} image(s)", references.len()));
    }
    io.sayln(&rule);
    let shown: String = args.prompt.chars().take(200).collect();
    let more = if args.prompt.chars().count() > 200 {
        "..."
    } else {
        ""
    };
    io.sayln(&format!("\nPrompt:\n{shown}{more}\n"));
    io.sayln(&rule);

    let total_start = Instant::now();
    io.sayln(&format!(
        "\n--- Generating {} image(s) via NanoBanana ---",
        args.count
    ));
    let mut times = Vec::new();
    let mut last = None;
    for i in 0..i64::from(args.count) {
        let seed = args.seed + i;
        let start = Instant::now();
        let image = draw(
            backend.get().map_err(|e| format!("Error: {e}"))?,
            &Drawing {
                prompt: &args.prompt,
                references: &references,
                aspect_ratio: &args.aspect_ratio,
                seed,
            },
        )
        .map_err(|e| format!("Error: {e}"))?;
        last = Some(image);
        let elapsed = seconds(start);
        times.push(elapsed);
        io.sayln(&format!("  [image {}] {elapsed:.2}s (seed={seed})", i + 1));
    }
    if args.count > 1 {
        let average = times.iter().sum::<f64>() / f64::from(args.count);
        io.sayln(&format!("  [average] {average:.2}s"));
    }

    let bytes = last
        .expect("count is at least 1")
        .bytes()
        .map_err(|e| format!("Error: {e}"))?;
    let bytes = bytes_for_output(&output, &bytes).map_err(|e| format!("Error: {e}"))?;
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Error: cannot create {}: {e}", parent.display()))?;
    }
    fs::write(&output, bytes)
        .map_err(|e| format!("Error: cannot write {}: {e}", output.display()))?;
    io.sayln(&format!("\nSaved to {}", output.display()));
    io.sayln(&format!("Total wall time: {:.2}s", seconds(total_start)));
    Ok(())
}
