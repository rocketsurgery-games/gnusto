//! The terminal front end: a styled print loop, not a full-screen app.
//!
//! A port of `src/gnusto/tui.py`. Each block the agent emits is printed as it
//! arrives (see [`render`] for what each type looks like), the player types at
//! a `> ` prompt, and lines starting with `/` are [slash
//! commands](crate::commands). On a terminal that speaks the kitty or iTerm2
//! protocol, room and image blocks show their pictures
//! ([`terminal_images`](crate::terminal_images)).
//!
//! Styles and images are for a terminal: `--plain`, `NO_COLOR` and a pipe turn
//! them off. (Python forced Rich's colors even into a pipe, and left `NO_COLOR`
//! to Rich.)

pub mod render;

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use crossterm::queue;
use crossterm::terminal::{Clear, ClearType};
use rustyline::DefaultEditor;
use rustyline::error::ReadlineError;

use crate::blocks::{ContentBlock, Level};
use crate::commands::{CommandAction, Session, handle_command};
use crate::models::ModelSetup;
use crate::open::OpenGame;
use crate::terminal_images::{self, Placement, Protocol, TermEnv};
use render::{Printed, RenderEnv, Style, layout, render_block, write_lines};

/// Actions the model may take for one command (Python's default).
const MAX_ITERATIONS: usize = 10;

/// The prompt.
pub const PROMPT: &str = "> ";

/// Where the TUI prints: a writer, and what the terminal behind it can do.
pub struct Console {
    out: Box<dyn Write>,
    /// Fixed width in columns; `None` asks the terminal each time.
    width: Option<usize>,
    /// Styles as escape sequences.
    color: bool,
    /// A real terminal: clearing the screen means something.
    tty: bool,
    protocol: Protocol,
    game_dir: PathBuf,
    last_room: Option<String>,
}

impl Console {
    /// A console on `out` with a fixed `width`, no styles and no images:
    /// what a test captures.
    #[must_use]
    pub fn plain(out: Box<dyn Write>, width: usize, game_dir: PathBuf) -> Console {
        Console {
            out,
            width: Some(width),
            color: false,
            tty: false,
            protocol: Protocol::None,
            game_dir,
            last_room: None,
        }
    }

    /// The console on stdout: styles and images if it is a terminal and
    /// `plain` is not set.
    #[must_use]
    pub fn stdout(plain: bool, game_dir: PathBuf) -> Console {
        let tty = io::stdout().is_terminal();
        let color = tty && !plain && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
        let protocol = if tty && !plain {
            TermEnv::from_env().detect_protocol()
        } else {
            Protocol::None
        };
        Console {
            out: Box::new(io::stdout()),
            width: None,
            color,
            tty,
            protocol,
            game_dir,
            last_room: None,
        }
    }

    /// The width in columns: the terminal's, else `COLUMNS`, else 80.
    fn width(&self) -> usize {
        if let Some(width) = self.width {
            return width;
        }
        if self.tty {
            return usize::from(terminal_images::terminal_size().0);
        }
        std::env::var("COLUMNS")
            .ok()
            .and_then(|c| c.trim().parse().ok())
            .filter(|w| *w > 0)
            .unwrap_or(80)
    }

    /// Prints items, then flushes: output shows as it arrives.
    ///
    /// # Errors
    /// A write failure.
    pub fn print(&mut self, items: &[Printed]) -> io::Result<()> {
        let width = self.width();
        for item in items {
            if let Printed::Image { path, columns } = item {
                terminal_images::display_image(
                    self.protocol,
                    path,
                    Placement::width(*columns),
                    &mut self.out,
                )?;
            } else {
                write_lines(&mut self.out, &layout(item, width), self.color)?;
            }
        }
        self.out.flush()
    }

    /// Prints a block as the style table says, and notes the room it shows.
    ///
    /// # Errors
    /// A write failure.
    pub fn block(&mut self, block: &ContentBlock) -> io::Result<()> {
        if let ContentBlock::RoomEnter(room) = block {
            self.last_room = Some(room.room_id.clone());
        }
        let env = RenderEnv {
            game_dir: self.game_dir.clone(),
            images: self.protocol.is_supported(),
            width: self.width(),
        };
        self.print(&render_block(block, &env))
    }

    /// Prints a harness message.
    ///
    /// # Errors
    /// A write failure.
    pub fn system(&mut self, text: &str) -> io::Result<()> {
        self.block(&ContentBlock::system(text, Level::Info))
    }

    /// Prints a blank line.
    ///
    /// # Errors
    /// A write failure.
    pub fn blank(&mut self) -> io::Result<()> {
        self.print(&[Printed::Blank])
    }

    /// Clears the screen, on a terminal.
    ///
    /// # Errors
    /// A write failure.
    pub fn clear(&mut self) -> io::Result<()> {
        if self.tty {
            queue!(
                self.out,
                Clear(ClearType::All),
                crossterm::cursor::MoveTo(0, 0)
            )?;
        }
        self.out.flush()
    }

    /// Writes text as it is (the prompt).
    ///
    /// # Errors
    /// A write failure.
    pub fn raw(&mut self, text: &str) -> io::Result<()> {
        self.out.write_all(text.as_bytes())?;
        self.out.flush()
    }

    /// The room of the last room block shown.
    #[must_use]
    pub fn last_room(&self) -> Option<&str> {
        self.last_room.as_deref()
    }
}

/// Where lines come from: `rustyline` on a terminal, else stdin with the
/// prompt written to stdout (as Python's `input("> ")` does), so that a
/// scripted session reads the same.
enum Reader {
    Editor(Box<DefaultEditor>),
    Plain(io::StdinLock<'static>),
}

impl Reader {
    fn new() -> Result<Reader, String> {
        if io::stdin().is_terminal() {
            DefaultEditor::new()
                .map(|e| Reader::Editor(Box::new(e)))
                .map_err(|e| e.to_string())
        } else {
            Ok(Reader::Plain(io::stdin().lock()))
        }
    }

    /// The next line; `None` at the end of input or on Ctrl-C.
    fn read(&mut self, console: &mut Console) -> io::Result<Option<String>> {
        match self {
            Reader::Editor(editor) => match editor.readline(PROMPT) {
                Ok(line) => {
                    if !line.trim().is_empty() {
                        let _ = editor.add_history_entry(line.as_str());
                    }
                    Ok(Some(line))
                }
                Err(ReadlineError::Eof | ReadlineError::Interrupted) => Ok(None),
                Err(e) => Err(io::Error::other(e)),
            },
            Reader::Plain(stdin) => {
                console.raw(PROMPT)?;
                let mut line = String::new();
                if stdin.read_line(&mut line)? == 0 {
                    return Ok(None);
                }
                Ok(Some(line.trim_end_matches(['\n', '\r']).to_owned()))
            }
        }
    }
}

/// What `gnusto GAME` was asked to do.
pub struct TuiOptions {
    /// The game's directory or `.grue` file, as typed.
    pub game_path: String,
    /// Show the agent's actions and the engine's answers.
    pub debug: bool,
    /// No styles, no images.
    pub plain: bool,
    /// The models.
    pub setup: ModelSetup,
    /// Where `/save` and `/load` keep games.
    pub saves: PathBuf,
}

/// Plays the game in the terminal.
///
/// # Errors
/// The game could not be loaded, or the terminal failed.
pub fn run(options: &TuiOptions) -> Result<(), String> {
    let io_error = |e: io::Error| e.to_string();
    // The game is loaded before anything is printed to say so, so that the
    // console knows where its images are; the message still comes first.
    let opened = OpenGame::open(Path::new(&options.game_path));
    let game_dir = opened
        .as_ref()
        .map_or_else(|_| PathBuf::from("."), |g| g.dir.clone());
    let mut console = Console::stdout(options.plain, game_dir);
    console
        .system(&format!("Loading game: {}", options.game_path))
        .map_err(io_error)?;
    if options.debug {
        console.system("Debug mode enabled").map_err(io_error)?;
    }
    let game = opened?;
    let mut reader = Reader::new()?;
    play(options, &game, &mut console, &mut reader).map_err(io_error)
}

fn play(
    options: &TuiOptions,
    game: &OpenGame,
    console: &mut Console,
    reader: &mut Reader,
) -> io::Result<()> {
    let fail = |e: String| io::Error::other(e);
    let mut session = game.session(&options.setup, options.debug).map_err(fail)?;

    console.blank()?;
    console.print(&[Printed::Rule {
        title: Some("Game Start".to_owned()),
        style: Style::parse("bright_green"),
    }])?;
    let intro = game.game.world().intro.clone();
    if !intro.is_empty() {
        console.block(&ContentBlock::narrate(intro))?;
    }
    show_room(&mut session, console)?;
    console.system("Type commands in natural language. /help for commands.")?;
    console.blank()?;

    loop {
        let Some(line) = reader.read(console)? else {
            console.blank()?;
            console.system("Goodbye!")?;
            return Ok(());
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        if line.starts_with('/') {
            let result = handle_command(line, &mut session, &options.saves);
            for block in &result.blocks {
                console.block(block)?;
            }
            match result.action {
                Some(CommandAction::Quit) => {
                    console.system("Goodbye!")?;
                    return Ok(());
                }
                Some(CommandAction::Clear) => console.clear()?,
                Some(CommandAction::Reset) => {
                    session = game.session(&options.setup, options.debug).map_err(fail)?;
                    show_room(&mut session, console)?;
                }
                None => {}
            }
            continue;
        }

        if matches!(line.to_lowercase().as_str(), "quit" | "exit" | "q") {
            console.system("Goodbye!")?;
            return Ok(());
        }

        take_turn(&mut session, console, line)?;
    }
}

/// Shows the room the player is in.
fn show_room(session: &mut Session, console: &mut Console) -> io::Result<()> {
    use crate::agent::Engine;
    match session.engine.room_block() {
        Ok(room) => console.block(&room),
        Err(e) => console.block(&ContentBlock::system(format!("Error: {e}"), Level::Error)),
    }
}

/// One player command: the model plays it, its blocks print as they arrive,
/// and a new room is shown if the player ended up somewhere else.
fn take_turn(session: &mut Session, console: &mut Console, line: &str) -> io::Result<()> {
    use crate::agent::Engine;
    console.blank()?;
    let previous_room = console.last_room().map(str::to_owned);

    let mut failure: Option<io::Error> = None;
    let outcome = session.process_input(line, MAX_ITERATIONS, &mut |blocks| {
        for block in blocks {
            if failure.is_none()
                && let Err(e) = console.block(block)
            {
                failure = Some(e);
            }
        }
    });
    if let Some(e) = failure {
        return Err(e);
    }
    if let Err(e) = outcome {
        return console.block(&ContentBlock::system(format!("Error: {e}"), Level::Error));
    }

    // An ending has already been shown: the room the player died in is not
    // shown again.
    if session.engine.end_state().is_none()
        && let Ok(state) = session.engine.state()
        && previous_room.as_deref() != Some(state.room.as_str())
    {
        show_room(session, console)?;
    }
    Ok(())
}
