//! Conformance: for every `games/**/*.grue`, printing what the Rust reader
//! reads must equal what Python's `to_string(parse_all(..))` printed.
//!
//! The expected output lives in `tests/fixtures/` (gitignored), written by
//! `scripts/sexpr_fixtures.py`; `scripts/check` regenerates it first.

use std::fs;
use std::path::{Path, PathBuf};

use grue_syntax::{Interner, parse_all, to_string};

fn collect_grue(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_grue(&path, out);
        } else if path.extension().is_some_and(|e| e == "grue") {
            out.push(path);
        }
    }
}

/// What the Python fixture script writes: one printed form per line, or
/// `ERROR: <message at line, col>` if the reader failed.
fn render(source: &str) -> String {
    let mut interner = Interner::new();
    match parse_all(source, &mut interner) {
        Ok(exprs) => exprs
            .iter()
            .map(|e| to_string(e, &interner) + "\n")
            .collect(),
        Err(e) => format!("ERROR: {}\n", e.with_position(source)),
    }
}

#[test]
fn games_round_trip() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixtures = root.join("crates/grue-syntax/tests/fixtures");
    assert!(
        fixtures.is_dir(),
        "no fixtures: run `uv run python scripts/sexpr_fixtures.py` (scripts/check does it)"
    );

    let mut files = Vec::new();
    collect_grue(&root.join("games"), &mut files);
    files.sort();
    assert!(!files.is_empty(), "no .grue files found under games/");

    let mut mismatches = Vec::new();
    let mut forms = 0;
    for path in &files {
        let rel = path.strip_prefix(&root).unwrap();
        let expected = fs::read_to_string(fixtures.join(rel))
            .unwrap_or_else(|_| panic!("missing fixture for {}", rel.display()));
        let source = fs::read_to_string(path).unwrap();
        let actual = render(&source);
        forms += actual.lines().count();
        if actual != expected {
            mismatches.push(rel.display().to_string());
        }
    }
    println!("{} files, {forms} lines of output", files.len());
    assert!(
        mismatches.is_empty(),
        "output differs from Python for: {mismatches:#?}"
    );

    // The fixtures hold nothing for files that no longer exist.
    let mut fixture_files = Vec::new();
    collect_grue(&fixtures.join("games"), &mut fixture_files);
    assert_eq!(
        fixture_files.len(),
        files.len(),
        "stale fixtures: rerun the script"
    );
}
