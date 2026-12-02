//! The loader: a port of `src/grue/parser.py`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use grue_syntax::{Expr, ExprKind, Span, parse_all};

use crate::forms;
use crate::source::Diagnostic;
use crate::world::GrueWorld;

/// `src/grue/builtins.grue`: convenience predicates and default behaviors.
///
/// Decision: embedded from its Python-side location with `include_str!`, not
/// copied, so there is one file to edit while both implementations exist. At
/// cutover the file moves into this crate.
const BUILTINS: &str = include_str!("../../../src/grue/builtins.grue");
const BUILTINS_NAME: &str = "<builtins.grue>";

/// The files `load_dir` loads first, in this order, before any other
/// `*.grue` file in the directory.
const MAIN_FILES: [&str; 4] = ["world.grue", "rooms.grue", "objects.grue", "barriers.grue"];

/// Why a world could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// A file or directory could not be read.
    #[error("{}: {source}", path.display())]
    Io {
        /// The path that failed.
        path: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
    /// The text is not well-formed Grue syntax (unbalanced parentheses, a bad
    /// string, ...).
    #[error("{0}")]
    Syntax(Diagnostic),
    /// The syntax is fine but a top-level form is not a valid `room`,
    /// `object`, `defn`, ...
    #[error("{0}")]
    Form(Diagnostic),
}

impl LoadError {
    /// Where the problem is, if it has a place in the source.
    #[must_use]
    pub fn diagnostic(&self) -> Option<&Diagnostic> {
        match self {
            Self::Io { .. } => None,
            Self::Syntax(d) | Self::Form(d) => Some(d),
        }
    }
}

/// Loads the game in directory `dir`, as `load_grue` does for a directory.
///
/// Files are concatenated in this order: `world.grue`, `rooms.grue`,
/// `objects.grue`, `barriers.grue` (those that exist), then every other
/// `*.grue` file in `dir` sorted by file name. `*.test.grue` files and
/// subdirectories are skipped. Built-in functions and default behaviors are
/// merged in without overriding the game's own.
///
/// # Errors
/// [`LoadError`] if a file cannot be read or is not valid Grue.
pub fn load_dir(dir: impl AsRef<Path>) -> Result<GrueWorld, LoadError> {
    let dir = dir.as_ref();
    let io_err = |path: &Path, source| LoadError::Io {
        path: path.to_owned(),
        source,
    };
    let mut names: Vec<String> = Vec::new();
    for main in MAIN_FILES {
        if dir.join(main).is_file() {
            names.push(main.to_owned());
        }
    }
    let mut others = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| io_err(dir, e))? {
        let entry = entry.map_err(|e| io_err(dir, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_grue = Path::new(&name).extension().is_some_and(|e| e == "grue");
        if is_grue
            && !name.ends_with(".test.grue")
            && !MAIN_FILES.contains(&name.as_str())
            && entry.path().is_file()
        {
            others.push(name);
        }
    }
    others.sort();
    names.extend(others);

    let mut files = Vec::new();
    for name in &names {
        let path = dir.join(name);
        let text = fs::read_to_string(&path).map_err(|e| io_err(&path, e))?;
        // Python's `read_text` translates `\r\n` and `\r` to `\n`.
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        files.push((path.to_string_lossy().into_owned(), text));
    }
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(n, t)| (n.as_str(), t.as_str()))
        .collect();
    load_sources(&files)
}

/// Loads a game from `(file name, text)` pairs, concatenated in the order
/// given, and merges in the built-ins as [`load_dir`] does.
///
/// # Errors
/// [`LoadError`] if the text is not valid Grue.
pub fn load_sources(files: &[(&str, &str)]) -> Result<GrueWorld, LoadError> {
    let mut world = parse_sources(files)?;
    merge_builtins(&mut world)?;
    Ok(world)
}

/// Like [`load_sources`] but without the built-ins (Python's `parse_grue`).
///
/// # Errors
/// [`LoadError`] if the text is not valid Grue.
pub fn parse_sources(files: &[(&str, &str)]) -> Result<GrueWorld, LoadError> {
    let mut world = GrueWorld::default();
    parse_into(&mut world, files)?;
    Ok(world)
}

/// Reads `files` as one source text (joined by `\n`) and interprets every
/// top-level form into `world`.
fn parse_into(world: &mut GrueWorld, files: &[(&str, &str)]) -> Result<(), LoadError> {
    let mut base = None;
    let mut combined = String::new();
    for (i, (name, text)) in files.iter().enumerate() {
        let start = world.sources.add(name, text);
        base.get_or_insert(start);
        if i > 0 {
            combined.push('\n');
        }
        combined.push_str(text);
    }
    let base = base.unwrap_or(0);

    let mut forms = parse_all(&combined, &mut world.names).map_err(|e| {
        LoadError::Syntax(
            world
                .sources
                .diagnostic(Span::new(e.span.start + base, e.span.end + base), e.message),
        )
    })?;
    for form in &mut forms {
        shift(form, base);
    }
    for form in &forms {
        forms::dispatch(world, form)
            .map_err(|e| LoadError::Form(world.sources.diagnostic(e.span, e.message)))?;
    }
    Ok(())
}

/// Moves every span in `expr` by `delta` bytes, from offsets within a
/// combined text to offsets in the world's global space.
fn shift(expr: &mut Expr, delta: usize) {
    if delta == 0 {
        return;
    }
    expr.span = Span::new(expr.span.start + delta, expr.span.end + delta);
    match &mut expr.kind {
        ExprKind::List(items) => items.iter_mut().for_each(|e| shift(e, delta)),
        ExprKind::Map(pairs) => pairs.iter_mut().for_each(|(k, v)| {
            shift(k, delta);
            shift(v, delta);
        }),
        _ => {}
    }
}

/// Adds the built-in default behaviors and functions the game does not
/// define itself. Only these two tables are taken from `builtins.grue`.
fn merge_builtins(world: &mut GrueWorld) -> Result<(), LoadError> {
    // The built-ins are read into a scratch world that shares the interner
    // and file table, so their names and spans belong to `world`.
    let mut builtins = GrueWorld {
        names: std::mem::take(&mut world.names),
        sources: std::mem::take(&mut world.sources),
        ..GrueWorld::default()
    };
    let result = parse_into(&mut builtins, &[(BUILTINS_NAME, BUILTINS)]);
    world.names = std::mem::take(&mut builtins.names);
    world.sources = std::mem::take(&mut builtins.sources);
    result?;
    for (verb, behavior) in builtins.defaults {
        world.defaults.entry(verb).or_insert(behavior);
    }
    for (name, function) in builtins.functions {
        world.functions.entry(name).or_insert(function);
    }
    Ok(())
}
