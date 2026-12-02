//! The `zilch` command's options beyond `--stdout` and `-d` (which the
//! conformance test covers against Python): `-o`, `--name`,
//! `--starting-room`, the default output directory, and load errors.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn zilch(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zilch"))
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap()
}

fn game(tmp: &Path) -> std::path::PathBuf {
    let dir = tmp.join("my-cool_game");
    fs::create_dir(&dir).unwrap();
    fs::write(
        dir.join("a.zil"),
        "<ROOM START-ROOM (IN ROOMS)> <ROOM END-ROOM (IN ROOMS)>",
    )
    .unwrap();
    dir
}

#[test]
fn output_file_name_and_starting_room() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = game(tmp.path());
    let out = zilch(
        tmp.path(),
        &[
            dir.to_str().unwrap(),
            "-o",
            "out.grue",
            "--name",
            "Custom Name",
            "--starting-room",
            "END-ROOM",
        ],
    );
    assert!(out.status.success());
    let text = fs::read_to_string(tmp.path().join("out.grue")).unwrap();
    assert!(text.starts_with("; Custom Name\n"));
    assert!(text.contains("(object @player\n  :location @end-room\n"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("\nWrote out.grue\n"));
}

#[test]
fn name_is_inferred_from_the_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = game(tmp.path());
    let out = zilch(tmp.path(), &[dir.to_str().unwrap(), "--stdout"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("; My Cool Game\n"), "{text}");
}

#[test]
fn default_output_is_games_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = game(tmp.path());
    let out = zilch(tmp.path(), &[dir.to_str().unwrap()]);
    assert!(out.status.success());
    assert!(tmp.path().join("games/my-cool_game/world.grue").is_file());
    assert!(tmp.path().join("games/my-cool_game/rooms.grue").is_file());
}

#[test]
fn missing_path_fails_with_python_s_message() {
    let tmp = tempfile::tempdir().unwrap();
    let out = zilch(tmp.path(), &["nope", "--stdout"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "Loading nope...\nError loading game: Path not found: nope\n"
    );
    assert!(out.stdout.is_empty());
}
