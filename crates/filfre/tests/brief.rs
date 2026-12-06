//! `filfre brief` on real games: the briefs come from the render manifest, so
//! no model or network is involved. (`generate` and `fill` are in `replay.rs`.)

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// (stdout, stderr, status) of `filfre ARGS` at the repository root.
fn filfre(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_filfre"))
        .args(args)
        .current_dir(root())
        // A run that tries to draw must fail rather than reach the network.
        .env_remove("GEMINI_API_KEY")
        .env_remove("GOOGLE_API_KEY")
        .output()
        .expect("the filfre binary runs");
    (
        String::from_utf8(out.stdout).expect("UTF-8 output"),
        String::from_utf8(out.stderr).expect("UTF-8 errors"),
        out.status.code().expect("exit status"),
    )
}

#[test]
fn brief_lists_each_key_with_its_style_and_prompt() {
    for game in ["games/lurkinghorror", "games/zork1"] {
        let (out, err, status) = filfre(&["brief", game]);
        assert_eq!((err.as_str(), status), ("", 0), "{game}");
        assert!(out.contains("\n  Style: "), "{game}: {out}");
        // A key line: `key  (@entity)`.
        assert!(
            out.lines()
                .any(|l| l.contains("  (@") && !l.starts_with(' ')),
            "{game}: {out}"
        );
    }
}

#[test]
fn a_game_without_render_specs_has_no_briefs() {
    let (out, err, status) = filfre(&["brief", "games/testgame"]);
    assert_eq!((out.as_str(), err.as_str(), status), ("", "", 0));
}

#[test]
fn key_limits_the_briefs_and_out_writes_one_file_each() {
    let (all, _, _) = filfre(&["brief", "games/lurkinghorror"]);
    let (one, _, status) = filfre(&["brief", "games/lurkinghorror", "--key", "access-panel"]);
    assert_eq!(status, 0);
    assert!(one.starts_with("access-panel  (@access-panel)\n"), "{one}");
    assert!(all.len() > one.len() && all.starts_with(&one));

    let dir = tempfile::tempdir().unwrap();
    let (_, _, status) = filfre(&[
        "brief",
        "games/lurkinghorror",
        "--out",
        dir.path().to_str().unwrap(),
    ]);
    assert_eq!(status, 0);
    let brief = fs::read_to_string(dir.path().join("access-panel.txt")).unwrap();
    assert!(brief.contains("Style: "), "{brief}");
    assert!(fs::read_dir(dir.path()).unwrap().count() > 10);
}

#[test]
fn a_missing_game_is_an_error() {
    let (out, err, status) = filfre(&["brief", "games/no-such-game"]);
    assert_eq!((out.as_str(), status), ("", 1));
    assert_eq!(err, "Error: games/no-such-game not found\n");
}
