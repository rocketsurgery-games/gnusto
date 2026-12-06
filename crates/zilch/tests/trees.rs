//! `zilch --stdout` on every ZIL source tree: the hand-written ones in
//! `tests/trees/` and the `source/` directory of each game. A tree that
//! converts must print a Grue world (the text still has `[NEEDS-TRANSLATION]`
//! markers where a person or an LLM must finish the behaviors, so it is not
//! all readable Grue); one that does not load fails with status 1, a message
//! on stderr and nothing on stdout.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// (status, stdout, stderr) of `zilch PATH --stdout`.
fn zilch(path: &Path) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_zilch"))
        .arg(path)
        .arg("--stdout")
        .current_dir(root())
        .output()
        .unwrap();
    (
        out.status.code().expect("exit status"),
        String::from_utf8(out.stdout).expect("UTF-8 output"),
        String::from_utf8(out.stderr).expect("UTF-8 errors"),
    )
}

/// The trees that do not load, and why.
const FAILING: &[&str] = &[
    "crates/zilch/tests/trees/bad-form",
    "crates/zilch/tests/trees/bad-string",
    // An unterminated form in the source as shipped.
    "games/zork1/source",
];

fn trees() -> Vec<String> {
    let mut trees = Vec::new();
    for dir in ["crates/zilch/tests/trees", "games"] {
        for entry in fs::read_dir(root().join(dir)).unwrap() {
            let path = entry.unwrap().path();
            let tree = if dir == "games" {
                path.join("source")
            } else {
                path
            };
            if tree.is_dir() {
                trees.push(tree.strip_prefix(root()).unwrap().display().to_string());
            }
        }
    }
    trees.sort();
    trees
}

#[test]
fn every_tree_converts_to_a_world_or_fails_cleanly() {
    let trees = trees();
    assert!(trees.len() >= 12, "too few trees: {trees:?}");
    let (mut converted, mut failed) = (0, 0);
    for tree in &trees {
        let (status, stdout, stderr) = zilch(Path::new(tree));
        if FAILING.contains(&tree.as_str()) {
            assert_eq!(status, 1, "{tree}: {stderr}");
            assert_eq!(stdout, "", "{tree}");
            assert!(stderr.contains("Error loading game: "), "{tree}: {stderr}");
            failed += 1;
        } else {
            assert_eq!(status, 0, "{tree}: {stderr}");
            assert!(stdout.contains("(world"), "{tree}");
            converted += 1;
        }
    }
    assert_eq!(failed, FAILING.len());
    assert!(converted >= 9, "only {converted} trees converted");
}

#[test]
fn rooms_and_objects_come_out_as_grue_forms() {
    let (status, stdout, _) = zilch(Path::new("crates/zilch/tests/trees/mini"));
    assert_eq!(status, 0);
    assert!(stdout.contains("(world\n  :name \"Mini\"\n  :player @player)"));
    assert!(stdout.contains("(object @player\n  :location @start-room"));
    assert!(stdout.contains("(room @start-room"), "{stdout}");
}
