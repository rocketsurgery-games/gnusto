//! For every `games/**/*.grue`: the reader accepts the file, and printing what
//! it read and reading that again prints the same text (the printer's output
//! is a fixed point of read-then-print).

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

/// One printed form per line, or the reader's error message.
fn render(source: &str) -> Result<String, String> {
    let mut interner = Interner::new();
    match parse_all(source, &mut interner) {
        Ok(exprs) => Ok(exprs
            .iter()
            .map(|e| to_string(e, &interner) + "\n")
            .collect()),
        Err(e) => Err(e.with_position(source).clone()),
    }
}

#[test]
fn games_round_trip() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    collect_grue(&root.join("games"), &mut files);
    files.sort();
    assert!(!files.is_empty(), "no .grue files found under games/");

    let mut failures = Vec::new();
    let mut forms = 0;
    for path in &files {
        let rel = path.strip_prefix(&root).unwrap().display().to_string();
        let source = fs::read_to_string(path).unwrap();
        let printed = match render(&source) {
            Ok(printed) => printed,
            Err(e) => {
                failures.push(format!("{rel}: does not read: {e}"));
                continue;
            }
        };
        forms += printed.lines().count();
        match render(&printed) {
            Ok(again) if again == printed => {}
            Ok(_) => failures.push(format!("{rel}: printing is not a fixed point")),
            Err(e) => failures.push(format!("{rel}: printed text does not read: {e}")),
        }
    }
    println!("{} files, {forms} lines of output", files.len());
    assert!(failures.is_empty(), "{failures:#?}");
}
