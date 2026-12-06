//! A human-readable playthrough transcript: the `make_transcript` tool.
//!
//! A port of `scripts/make_transcript.py`. It drives the parse-only agent over
//! a list of natural-language commands and writes what a player would have
//! seen: the title, intro and opening room, then each command (`> ...`)
//! followed by the game's own words, and the destination room when it changes.
//! No debug output and no invented prose. [`make_transcript`] is the loop;
//! `examples/make_transcript.rs` is the command line (`-c`, `--save`, `--load`,
//! `-o`).
//!
//! Which actions the model picks varies from run to run; the engine's output
//! does not. Long playthroughs are made a region at a time: `--save` ends a
//! segment with a checkpoint and `--load` starts the next one from it (without
//! the title, intro and opening room, so the segments join up).

use std::path::{Path, PathBuf};

use crate::agent::{EndState, Engine, GameSession, RuntimeEngine};
use crate::blocks::{ContentBlock, Level};
use crate::memory::save_session;
use crate::state::game_state;

/// The built-in walkthrough: "recover your first treasure" in Zork I.
pub const WALKTHROUGH: [&str; 22] = [
    "open the mailbox",
    "read the leaflet",
    "go north",
    "go east",
    "open the window",
    "climb through the window into the kitchen",
    "go west to the living room",
    "take the lamp and the sword",
    "turn on the lamp",
    "move the rug",
    "open the trap door",
    "go down",
    "go south",
    "go east",
    "take the painting",
    "drop the sword",
    "go north",
    "go up the chimney",
    "go west",
    "open the trophy case",
    "put the painting in the trophy case",
    "look",
];

/// Reads natural-language commands from a file, one per line. Blank lines and
/// `#` comment lines are ignored, so the file can carry section headers.
///
/// # Errors
/// The file cannot be read.
pub fn load_commands(path: &Path) -> std::io::Result<Vec<String>> {
    Ok(std::fs::read_to_string(path)?
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect())
}

/// One block as plain text (`render_block_to_text`): a system message carries
/// its level, a room lists exits, things and belongings, anything else is its
/// text.
#[must_use]
pub fn render_block_to_text(block: &ContentBlock) -> String {
    match block {
        ContentBlock::System { text, level } => {
            let prefix = match level {
                Level::Info => "",
                Level::Warning => "Warning: ",
                Level::Error => "Error: ",
            };
            format!("{prefix}{text}")
        }
        ContentBlock::RoomEnter(room) => {
            let names = |things: &[crate::EntityInfo]| {
                things
                    .iter()
                    .map(|t| t.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let mut lines = vec![
                format!("\n=== {} ===\n", room.name),
                room.description.clone(),
            ];
            if !room.exits.is_empty() {
                let exits: Vec<&str> = room.exits.iter().map(|e| e.destination.as_str()).collect();
                lines.push(format!("\nExits: {}", exits.join(", ")));
            }
            if !room.objects.is_empty() {
                lines.push(format!("You see: {}", names(&room.objects)));
            }
            if !room.inventory.is_empty() {
                lines.push(format!("Carrying: {}", names(&room.inventory)));
            }
            lines.join("\n")
        }
        ContentBlock::Debug { label, content } => format!("  [{label}] {content}"),
        other => other.text().unwrap_or_default().to_owned(),
    }
}

/// Blocks as plain text, one per line.
#[must_use]
pub fn render_blocks_to_text(blocks: &[ContentBlock]) -> String {
    blocks
        .iter()
        .map(render_block_to_text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// What a transcript run made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transcript {
    /// The Markdown.
    pub text: String,
    /// How the game ended, if it did during the commands.
    pub ended: Option<EndState>,
}

impl EndState {
    /// `dead` or `won`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            EndState::Dead => "dead",
            EndState::Won => "won",
        }
    }
}

/// Plays `commands` through `session` and writes the transcript.
///
/// `continuation` is a segment that resumes a loaded game: it has no title,
/// intro or opening room. The commands stop at a death or a win.
///
/// # Errors
/// The game could not describe itself.
pub fn make_transcript(
    session: &mut GameSession<RuntimeEngine>,
    commands: &[String],
    continuation: bool,
) -> Result<Transcript, grue::GrueError> {
    let mut lines: Vec<String> = Vec::new();
    // Blank output adds nothing.
    let emit = |lines: &mut Vec<String>, text: &str| {
        if !text.trim().is_empty() {
            lines.push(text.trim_end().to_owned());
        }
    };

    let mut state = game_state(&mut session.engine.runtime)?;
    if !continuation {
        let world = session.engine.runtime.game().world();
        let title = if world.name.is_empty() {
            "Adventure"
        } else {
            world.name.as_str()
        };
        lines.push(format!("# {title} — transcript\n"));
        let intro = world.intro.clone();
        emit(&mut lines, &intro);
        let room = session.engine.room_block()?;
        emit(&mut lines, &render_blocks_to_text(&[room]));
    }

    let mut previous_room = state.room.clone();
    for command in commands {
        let mut collected: Vec<ContentBlock> = Vec::new();
        session.process_input(command, 10, &mut |blocks| {
            collected.extend_from_slice(blocks);
        })?;
        lines.push(format!("\n> {command}\n"));
        emit(&mut lines, &render_blocks_to_text(&collected));

        // Mirror the front ends: show the destination room when it changes and
        // the game has not ended (so we do not render past a death or a win).
        state = game_state(&mut session.engine.runtime)?;
        let ended = session.engine.end_state();
        if ended.is_none() && state.room != previous_room {
            let room = session.engine.room_block()?;
            emit(&mut lines, &render_blocks_to_text(&[room]));
        }
        previous_room = state.room.clone();
        if ended.is_some() {
            break;
        }
    }
    Ok(Transcript {
        text: lines.join("\n") + "\n",
        ended: session.engine.end_state(),
    })
}

/// What `make_transcript.py`'s flags ask for.
#[derive(Clone, Debug)]
pub struct Options {
    /// The commands to play (`-c`, or [`WALKTHROUGH`]).
    pub commands: Vec<String>,
    /// `--load SLOT`: resume from this save, as a continuation segment. Only
    /// the game is loaded; the model starts the segment with no memory.
    pub load: Option<String>,
    /// `--save SLOT`: save after the last command (a checkpoint for the next
    /// segment), with the agent's memory.
    pub save: Option<String>,
    /// `-o FILE`: write the transcript here instead of printing it.
    pub out: Option<PathBuf>,
    /// Where saves live (`~/.gnusto/saves`, see [`grue::saves_root`]).
    pub saves_root: PathBuf,
}

/// Why a transcript could not be made.
#[derive(Debug, thiserror::Error)]
pub enum TranscriptError {
    /// The game could not describe itself.
    #[error(transparent)]
    Game(#[from] grue::GrueError),
    /// A save could not be loaded or written.
    #[error(transparent)]
    Save(#[from] grue::SaveError),
    /// The transcript file could not be written.
    #[error("{}: {source}", path.display())]
    Write {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
}

/// The whole tool: loads (`--load`), plays, saves (`--save`) and writes
/// (`-o`). Returns what the command prints: the transcript itself, or with
/// `-o` a line saying where it went and how the game ended.
///
/// # Errors
/// See [`TranscriptError`].
pub fn run(
    session: &mut GameSession<RuntimeEngine>,
    options: &Options,
) -> Result<String, TranscriptError> {
    // Resume from a checkpoint (reliable segment-by-segment play).
    if let Some(slot) = &options.load {
        grue::load_game(&mut session.engine.runtime, &options.saves_root, slot)?;
    }
    let transcript = make_transcript(session, &options.commands, options.load.is_some())?;
    if let Some(slot) = &options.save {
        save_session(session, &options.saves_root, slot)?;
    }
    match &options.out {
        Some(path) => {
            std::fs::write(path, &transcript.text).map_err(|source| TranscriptError::Write {
                path: path.clone(),
                source,
            })?;
            let end = transcript
                .ended
                .map_or_else(String::new, |e| format!(" [END: {}]", e.name()));
            Ok(format!("Wrote transcript to {}{end}\n", path.display()))
        }
        None => Ok(format!("{}\n", transcript.text)),
    }
}
