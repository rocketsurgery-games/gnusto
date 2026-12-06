//! The `gnusto` binary against Python's `python -m gnusto GAME --plain` on
//! scripted sessions of slash commands.
//!
//! `scripts/tui_fixtures.py` writes `tests/tui-fixtures/transcripts/`
//! (gitignored): per session the stdin (`NAME.in`), Python's scrubbed stdout
//! (`NAME.out`) and `index.json` (game, terminal width, flags). No model is
//! called: a key is only set because the binary checks for one at startup.
//! The test runs the binary the same way and requires identical stdout. Only
//! the temporary `$HOME` and save timestamps are replaced, by the script's
//! `scrub`.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use common::scrub;
use serde_json::Value;

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tui-fixtures/transcripts")
}

#[test]
fn transcripts_match_python() {
    let index_path = dir().join("index.json");
    let index: Value =
        serde_json::from_str(&std::fs::read_to_string(&index_path).unwrap_or_else(|e| {
            panic!(
                "{}: {e}; run `uv run python scripts/tui_fixtures.py`",
                index_path.display()
            )
        }))
        .unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut failures = Vec::new();
    let sessions = index["transcripts"].as_array().unwrap();
    for session in sessions {
        let name = session["name"].as_str().unwrap();
        // A short HOME, as in the script: a save's path stays on one line.
        let home = tempfile::Builder::new()
            .prefix("gt-")
            .tempdir_in("/tmp")
            .unwrap();
        let stdin = std::fs::read_to_string(dir().join(format!("{name}.in"))).unwrap();
        let expected = std::fs::read_to_string(dir().join(format!("{name}.out"))).unwrap();
        let flags: Vec<&str> = session["flags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f.as_str().unwrap())
            .collect();
        let mut child = Command::new(env!("CARGO_BIN_EXE_gnusto"))
            .arg(session["game"].as_str().unwrap())
            .arg("--plain")
            .args(flags)
            .current_dir(&root)
            .env("HOME", home.path())
            .env("COLUMNS", session["columns"].as_u64().unwrap().to_string())
            .env("TZ", "UTC")
            .env("ANTHROPIC_API_KEY", "fixture-key")
            .env_remove("NO_COLOR")
            .env_remove("GRUE_LLM_MODEL")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
        let done = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&done.stderr);
        let out = scrub(
            &String::from_utf8(done.stdout).unwrap(),
            &home.path().to_string_lossy(),
        );
        if !done.status.success() || !stderr.is_empty() || out != expected {
            let first = out
                .lines()
                .zip(expected.lines())
                .position(|(a, b)| a != b)
                .unwrap_or_else(|| out.lines().count().min(expected.lines().count()));
            failures.push(format!(
                "{name}: status {:?}, stderr {stderr:?}; first difference at line {}:\n  python {:?}\n  rust   {:?}",
                done.status.code(),
                first + 1,
                expected.lines().nth(first),
                out.lines().nth(first)
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} transcripts differ:\n{}",
        failures.len(),
        sessions.len(),
        failures.join("\n")
    );
    println!("{} transcripts identical to Python", sessions.len());
}
