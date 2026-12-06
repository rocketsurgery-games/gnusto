//! Opening a game from the command line: a game directory, or one `.grue`
//! file, and a [`Session`] over it.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use grue::{Game, Runtime};

use crate::agent::{GameSession, RuntimeEngine};
use crate::commands::Session;
use crate::models::ModelSetup;

/// A loaded game and where it came from.
#[derive(Clone)]
pub struct OpenGame {
    /// The compiled game, to start sessions on.
    pub game: Rc<Game>,
    /// The game's directory (a file's parent): its images are under it.
    pub dir: PathBuf,
}

impl OpenGame {
    /// Loads the game at `path`, a directory of `.grue` files or one file.
    ///
    /// # Errors
    /// The message of the read, parse or compile failure.
    pub fn open(path: &Path) -> Result<OpenGame, String> {
        let world = if path.is_dir() {
            grue::load_dir(path).map_err(|e| e.to_string())?
        } else {
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            grue::load_sources(&[(
                &path.to_string_lossy(),
                &text.replace("\r\n", "\n").replace('\r', "\n"),
            )])
            .map_err(|e| e.to_string())?
        };
        let game = Game::new(world).map_err(|e| e.to_string())?;
        let absolute = path.canonicalize().unwrap_or_else(|_| path.to_owned());
        let dir = if absolute.is_file() {
            absolute
                .parent()
                .map_or(absolute.clone(), Path::to_path_buf)
        } else {
            absolute
        };
        Ok(OpenGame {
            game: Rc::new(game),
            dir,
        })
    }

    /// A new session at the start of the game, its models from `setup`.
    ///
    /// # Errors
    /// The game's own error while setting up.
    pub fn session(&self, setup: &ModelSetup, debug: bool) -> Result<Session, String> {
        let runtime = Runtime::new(Rc::clone(&self.game)).map_err(|e| e.to_string())?;
        let engine = RuntimeEngine::new(runtime, Some(self.dir.clone()));
        let mut session = GameSession::new(engine, setup.llms()).map_err(|e| e.to_string())?;
        session.debug = debug;
        Ok(session)
    }
}
