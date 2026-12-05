//! Locating and loading a game the way Python's `frotz` does.

use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use grue::{Game, GrueWorld};

/// Where a command writes: standard output and standard error.
pub struct Io<'a> {
    /// Standard output.
    pub out: &'a mut dyn Write,
    /// Standard error.
    pub err: &'a mut dyn Write,
}

impl Io<'_> {
    /// Writes `text` to standard output (a closed pipe is not an error).
    pub fn say(&mut self, text: &str) {
        let _ = self.out.write_all(text.as_bytes());
    }

    /// Writes `text` and a newline to standard output.
    pub fn sayln(&mut self, text: &str) {
        self.say(text);
        self.say("\n");
    }

    /// Writes `text` and a newline to standard error.
    pub fn complain(&mut self, text: &str) {
        let _ = self.err.write_all(text.as_bytes());
        let _ = self.err.write_all(b"\n");
    }
}

/// The path as Python's `str(Path(text))` writes it: no `.` components, no
/// repeated or trailing separators.
#[must_use]
pub fn path_label(text: &str) -> PathBuf {
    let path: PathBuf = Path::new(text)
        .components()
        .filter(|c| *c != Component::CurDir)
        .collect();
    if path.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        path
    }
}

/// Loads the world at `path` (a game directory or one `.grue` file), with
/// the built-ins merged in.
///
/// # Errors
/// The message to print: `Error: <path> not found`, or `Error loading game:
/// <reason>`.
pub fn load_world(path: &str) -> Result<GrueWorld, String> {
    let path = path_label(path);
    if !path.exists() {
        return Err(format!("Error: {} not found", path.display()));
    }
    let loaded = if path.is_dir() {
        grue::load_dir(&path).map_err(|e| e.to_string())
    } else {
        fs::read_to_string(&path)
            .map_err(|e| format!("{}: {e}", path.display()))
            .and_then(|text| {
                // Built-ins are merged as for a directory.
                grue::load_sources(&[(
                    &path.to_string_lossy(),
                    &text.replace("\r\n", "\n").replace('\r', "\n"),
                )])
                .map_err(|e| e.to_string())
            })
    };
    loaded.map_err(|e| format!("Error loading game: {e}"))
}

/// Loads `path` and compiles it into a playable [`Game`].
///
/// # Errors
/// As [`load_world`], and `Error loading game: <reason>` if the world has no
/// player.
pub fn load_game(path: &str) -> Result<Rc<Game>, String> {
    let world = load_world(path)?;
    Game::new(world)
        .map(Rc::new)
        .map_err(|e| format!("Error loading game: {e}"))
}

/// What names a game in a report: its `:name`, or the path it was given.
#[must_use]
pub fn game_label(world: &GrueWorld, path: &str) -> String {
    if world.name.is_empty() {
        path_label(path).display().to_string()
    } else {
        world.name.clone()
    }
}
