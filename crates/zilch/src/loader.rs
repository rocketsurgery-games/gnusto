//! Load ZIL source files (port of `src/zil/loader.py`): single files,
//! directories, and `INSERT-FILE` includes.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::ast::Node;
use crate::error::ZilError;
use crate::extractor::{GameData, extract_game_data};
use crate::parser::parse;
use crate::pyfmt::{norm_path, path_name};

/// Read a text file the way Python's `read_text(errors="replace")` does:
/// lossy UTF-8, with `\r\n` and `\r` read as `\n`.
fn read_source(path: &Path) -> Result<String, ZilError> {
    let bytes = fs::read(path).map_err(|e| ZilError::Io(format!("{}: {e}", path.display())))?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        text.into_owned()
    })
}

/// Parse a single ZIL file.
pub fn parse_file(path: &Path) -> Result<Vec<Node>, ZilError> {
    let path = norm_path(path);
    parse(&read_source(&path)?, &path.to_string_lossy())
}

/// Parse every `*.zil` file in a directory, sorted by name, and concatenate.
/// Ignores `INSERT-FILE`; see [`parse_with_includes`].
pub fn parse_directory(directory: &Path) -> Result<Vec<Node>, ZilError> {
    let directory = norm_path(directory);
    let entries = fs::read_dir(&directory)
        .map_err(|e| ZilError::Io(format!("{}: {e}", directory.display())))?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with(".zil"))
        })
        .collect();
    files.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
    let mut all = Vec::new();
    for file in files {
        all.extend(parse_file(&norm_path(&file))?);
    }
    Ok(all)
}

/// Include-following walk state (see [`parse_with_includes`]).
struct Walk {
    base_dir: PathBuf,
    processed: HashSet<PathBuf>,
    out: Vec<Node>,
}

fn resolve(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

impl Walk {
    /// An include by name, with or without `.zil`, in the main file's
    /// directory.
    fn find_file(&self, name: &str) -> Option<PathBuf> {
        [name.to_string(), format!("{name}.zil")]
            .iter()
            .map(|candidate| self.base_dir.join(candidate))
            .find(|p| p.exists())
            .map(|p| resolve(&p))
    }

    fn process(&mut self, file: &Path) -> Result<(), ZilError> {
        let file = resolve(file);
        if !self.processed.insert(file.clone()) {
            return Ok(());
        }
        for node in parse_file(&file)? {
            if node.operator() == Some("INSERT-FILE") {
                if let Some(Node::String { value, .. }) = node.args().first()
                    && let Some(include) = self.find_file(value)
                {
                    self.process(&include)?;
                }
                continue;
            }
            self.out.push(node);
        }
        Ok(())
    }
}

/// Parse a ZIL file, following `<INSERT-FILE "name">` at the point where it
/// appears. A file is read once (so cycles end), a missing include is
/// ignored, and the `INSERT-FILE` forms themselves are dropped.
pub fn parse_with_includes(main_file: &Path) -> Result<Vec<Node>, ZilError> {
    let base_dir = norm_path(main_file)
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let base_dir = if base_dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        base_dir
    };
    let mut walk = Walk {
        base_dir,
        processed: HashSet::new(),
        out: Vec::new(),
    };
    walk.process(main_file)?;
    Ok(walk.out)
}

/// Load a game from a main `.zil` file, or from a directory.
///
/// A directory with a main file (`<dir name>.zil`, `main.zil` or `game.zil`,
/// in that order) is read from that file, following `INSERT-FILE`; any other
/// directory is read as every `*.zil` file in it. A file is read with
/// includes if `use_includes` is set.
pub fn load_game(path: &Path, use_includes: bool) -> Result<GameData, ZilError> {
    let path = norm_path(path);
    let ast = if path.is_file() {
        if use_includes {
            parse_with_includes(&path)?
        } else {
            parse_file(&path)?
        }
    } else if path.is_dir() {
        let candidates = [
            path.join(format!("{}.zil", path_name(&path))),
            path.join("main.zil"),
            path.join("game.zil"),
        ];
        match candidates.iter().find(|c| c.exists()) {
            Some(main) if use_includes => parse_with_includes(main)?,
            _ => parse_directory(&path)?,
        }
    } else {
        return Err(ZilError::NotFound(path.to_string_lossy().into_owned()));
    };
    Ok(extract_game_data(&ast))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        path
    }

    fn ops(ast: &[Node]) -> Vec<&str> {
        ast.iter().filter_map(Node::operator).collect()
    }

    // --- TestParseFile ---

    #[test]
    fn parse_file_reads_one_file() {
        let tmp = TempDir::new().unwrap();
        let file = write(tmp.path(), "test.zil", "<ROOM KITCHEN (IN ROOMS)>");
        let ast = parse_file(&file).unwrap();
        assert_eq!(ast.len(), 1);
        assert_eq!(ast[0].operator(), Some("ROOM"));
    }

    #[test]
    fn parse_file_translates_newlines() {
        let tmp = TempDir::new().unwrap();
        let file = write(tmp.path(), "t.zil", "<A \"x\r\ny\rz\">");
        let ast = parse_file(&file).unwrap();
        assert!(matches!(&ast[0].args()[0], Node::String { value, .. } if value == "x\ny\nz"));
    }

    // --- TestParseDirectory ---

    #[test]
    fn parse_multiple_files() {
        let tmp = TempDir::new().unwrap();
        write(tmp.path(), "rooms.zil", "<ROOM KITCHEN>");
        write(tmp.path(), "objects.zil", "<OBJECT LAMP>");
        let ast = parse_directory(tmp.path()).unwrap();
        // Sorted by file name: objects.zil before rooms.zil.
        assert_eq!(ops(&ast), ["OBJECT", "ROOM"]);
    }

    #[test]
    fn only_zil_files() {
        let tmp = TempDir::new().unwrap();
        write(tmp.path(), "game.zil", "<ROOM START>");
        write(tmp.path(), "readme.txt", "Not ZIL");
        assert_eq!(parse_directory(tmp.path()).unwrap().len(), 1);
    }

    #[test]
    fn empty_directory() {
        let tmp = TempDir::new().unwrap();
        assert!(parse_directory(tmp.path()).unwrap().is_empty());
    }

    // --- TestParseWithIncludes ---

    #[test]
    fn include_file() {
        let tmp = TempDir::new().unwrap();
        let main = write(
            tmp.path(),
            "main.zil",
            "<INSERT-FILE \"rooms.zil\">\n<OBJECT LAMP>",
        );
        write(tmp.path(), "rooms.zil", "<ROOM KITCHEN>");
        let ast = parse_with_includes(&main).unwrap();
        // The include is spliced in where the directive was, and dropped.
        assert_eq!(ops(&ast), ["ROOM", "OBJECT"]);
    }

    #[test]
    fn include_without_extension() {
        let tmp = TempDir::new().unwrap();
        let main = write(tmp.path(), "main.zil", "<INSERT-FILE \"rooms\" T>");
        write(tmp.path(), "rooms.zil", "<ROOM KITCHEN>");
        assert_eq!(ops(&parse_with_includes(&main).unwrap()), ["ROOM"]);
    }

    #[test]
    fn nested_includes() {
        let tmp = TempDir::new().unwrap();
        let main = write(tmp.path(), "main.zil", "<INSERT-FILE \"middle.zil\">");
        write(
            tmp.path(),
            "middle.zil",
            "<ROOM START>\n<INSERT-FILE \"inner.zil\">",
        );
        write(tmp.path(), "inner.zil", "<OBJECT LAMP>");
        assert_eq!(
            ops(&parse_with_includes(&main).unwrap()),
            ["ROOM", "OBJECT"]
        );
    }

    #[test]
    fn circular_includes_handled() {
        let tmp = TempDir::new().unwrap();
        let a = write(tmp.path(), "a.zil", "<ROOM A>\n<INSERT-FILE \"b.zil\">");
        write(tmp.path(), "b.zil", "<ROOM B>\n<INSERT-FILE \"a.zil\">");
        let ast = parse_with_includes(&a).unwrap();
        assert_eq!(ops(&ast), ["ROOM", "ROOM"]);
    }

    #[test]
    fn missing_include_ignored() {
        let tmp = TempDir::new().unwrap();
        let main = write(
            tmp.path(),
            "main.zil",
            "<INSERT-FILE \"missing.zil\">\n<ROOM START>",
        );
        let ast = parse_with_includes(&main).unwrap();
        assert_eq!(ast.len(), 1);
        assert_eq!(ast[0].operator(), Some("ROOM"));
    }

    // --- TestLoadGame ---

    #[test]
    fn load_from_file() {
        let tmp = TempDir::new().unwrap();
        let file = write(
            tmp.path(),
            "game.zil",
            "<ROOM START (IN ROOMS) (DESC \"Start\")>
            <OBJECT LAMP (IN START)>
            <CONSTANT TITLE \"Test\">",
        );
        let data = load_game(&file, true).unwrap();
        assert!(data.rooms.contains_key("START"));
        assert!(data.objects.contains_key("LAMP"));
        assert!(data.constants.contains_key("TITLE"));
    }

    #[test]
    fn load_from_directory() {
        let tmp = TempDir::new().unwrap();
        write(tmp.path(), "rooms.zil", "<ROOM KITCHEN (IN ROOMS)>");
        write(tmp.path(), "objects.zil", "<OBJECT LAMP (IN KITCHEN)>");
        let data = load_game(tmp.path(), true).unwrap();
        assert!(data.rooms.contains_key("KITCHEN"));
        assert!(data.objects.contains_key("LAMP"));
    }

    #[test]
    fn load_with_main_file() {
        // `mygame/mygame.zil` is the main file and pulls in the rest.
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().join("mygame");
        fs::create_dir(&dir).unwrap();
        write(&dir, "mygame.zil", "<INSERT-FILE \"rooms.zil\">");
        write(&dir, "rooms.zil", "<ROOM START (IN ROOMS)>");
        write(&dir, "stray.zil", "<ROOM STRAY (IN ROOMS)>");
        let data = load_game(&dir, true).unwrap();
        assert!(data.rooms.contains_key("START"));
        // Not reachable from the main file, so not loaded.
        assert!(!data.rooms.contains_key("STRAY"));
    }

    #[test]
    fn load_directory_with_main_dot_zil() {
        let tmp = TempDir::new().unwrap();
        write(tmp.path(), "main.zil", "<ROOM A>");
        write(tmp.path(), "other.zil", "<ROOM B>");
        let data = load_game(tmp.path(), true).unwrap();
        assert!(data.rooms.contains_key("A"));
        assert!(!data.rooms.contains_key("B"));
    }

    #[test]
    fn load_nonexistent_is_not_found() {
        let tmp = TempDir::new().unwrap();
        let missing = tmp.path().join("nonexistent");
        let e = load_game(&missing, true).unwrap_err();
        assert_eq!(
            e,
            ZilError::NotFound(missing.to_string_lossy().into_owned())
        );
    }

    #[test]
    fn load_without_includes() {
        let tmp = TempDir::new().unwrap();
        let main = write(
            tmp.path(),
            "main.zil",
            "<INSERT-FILE \"included.zil\">\n<ROOM MAIN>",
        );
        write(tmp.path(), "included.zil", "<ROOM INCLUDED>");
        // With includes off, INSERT-FILE is not followed.
        let data = load_game(&main, false).unwrap();
        assert!(data.rooms.contains_key("MAIN"));
        assert!(!data.rooms.contains_key("INCLUDED"));
    }
}
