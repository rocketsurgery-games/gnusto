//! The `grue-repl` binary on scripted sessions: lines on stdin, the printed
//! transcript on stdout, in a temporary `$HOME` so saves stay out of the
//! user's.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Runs `grue-repl GAME` with `input` on stdin; returns (stdout, success).
fn session(game: &str, input: &str) -> (String, bool) {
    let home = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_grue-repl"))
        .arg(game)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .current_dir(root())
        .env("HOME", home.path())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let done = child.wait_with_output().unwrap();
    (
        String::from_utf8_lossy(&done.stdout).into_owned(),
        done.status.success(),
    )
}

#[test]
fn look_prints_the_room_and_eof_says_goodbye() {
    let (out, ok) = session("games/testgame", "(look)\n");
    assert!(ok);
    assert!(out.contains("Grue REPL"), "{out}");
    assert!(out.contains("=== @cell ==="), "{out}");
    assert!(out.contains("Visible: @key, @cell-door"), "{out}");
    assert!(out.contains("Exits: north -> @outside"), "{out}");
    assert!(out.ends_with("grue> \nGoodbye!\n"), "{out:?}");
}

#[test]
fn actions_effects_and_expressions() {
    let (out, ok) = session(
        "games/testgame",
        "(do @key :take)\n(inventory)\n(move @key @cell)\n(inventory)\n(+ 1 2)\n\
         (do @cell-door :unlock @key)\n(go north)\n(quit)\n",
    );
    assert!(ok);
    assert!(
        out.contains("[OK: message=You pick up the key.]\n  Effect: move @key to @player"),
        "{out}"
    );
    assert!(out.contains("grue> Inventory: @key\n"), "{out}");
    assert!(out.contains("[OK: (move @key @cell)]"), "{out}");
    assert!(out.contains("grue> Inventory: (empty)\n"), "{out}");
    assert!(out.contains("grue> => 3\n"), "{out}");
    assert!(
        out.contains(
            "[BLOCKED: unknown]\n  message: \"You don't have anything to unlock it with.\""
        ),
        "{out}"
    );
    assert!(
        out.contains("[BLOCKED: unknown]\n  message: \"The door is locked.\""),
        "{out}"
    );
}

#[test]
fn errors_are_printed_and_the_session_goes_on() {
    let (out, ok) = session("games/testgame", "(nonsense 1)\n(+ 1 2)\n");
    assert!(ok);
    assert!(out.contains("[Error: Unbound function: nonsense]"), "{out}");
    assert!(out.contains("=> 3"), "{out}");
}

#[test]
fn save_reset_and_load() {
    let (out, ok) = session(
        "games/testgame",
        "(do @key :take)\n(save s1)\n(saves)\n(reset)\n(inventory)\n(load s1)\n(inventory)\n",
    );
    assert!(ok);
    assert!(
        out.contains("/.gnusto/saves/Test Game/s1.save.grue]"),
        "{out}"
    );
    assert!(out.contains("[Saves]\n  s1: "), "{out}");
    assert!(out.contains("[Reset]\ngrue> Inventory: (empty)\n"), "{out}");
    assert!(out.contains("[Loaded]"), "{out}");
    assert!(
        out.ends_with("grue> Inventory: @key\ngrue> \nGoodbye!\n"),
        "{out:?}"
    );
}

#[test]
fn the_endings_world_reports_outcomes() {
    let (out, ok) = session("crates/grue-repl/tests/worlds/endings", "(look)\n(help)\n");
    assert!(ok);
    assert!(out.contains("=== "), "{out}");
    assert!(out.contains("(save [slot])"), "{out}");
}

#[test]
fn a_missing_game_fails() {
    let (_, ok) = session("games/no-such-game", "");
    assert!(!ok);
}
