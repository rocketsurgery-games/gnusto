//! Conformance: the Rust `grue-repl` on the scripted sessions Python's REPL recorded.
//!
//! `scripts/repl_fixtures.py` writes `tests/fixtures/` (gitignored): per session the stdin
//! lines (`NAME.in`), Python's scrubbed stdout (`NAME.out`) and `index.json` (the game, the
//! exit status, and the save files to create under `$HOME` first). This test runs the binary
//! the same way and requires identical stdout and exit status. It applies the script's `scrub`
//! to its own output: the temporary `$HOME` and save timestamps are the only things replaced.

use std::fs::{self, File, FileTimes};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, UNIX_EPOCH};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `scripts/repl_fixtures.py`'s `scrub`: `home` becomes `$HOME`, every
/// `YYYY-MM-DDTHH:MM:SS` becomes `<TIME>`.
fn scrub(text: &str, home: &str) -> String {
    let text = text.replace(home, "$HOME");
    let bytes = text.as_bytes();
    let shape = b"dddd-dd-ddTdd:dd:dd";
    let is_time = |at: usize| {
        at + shape.len() <= bytes.len()
            && shape.iter().enumerate().all(|(i, s)| match s {
                b'd' => bytes[at + i].is_ascii_digit(),
                c => bytes[at + i] == *c,
            })
    };
    let mut out = String::new();
    let mut at = 0;
    while at < bytes.len() {
        if is_time(at) {
            out.push_str("<TIME>");
            at += shape.len();
        } else {
            let ch = text[at..].chars().next().unwrap();
            out.push(ch);
            at += ch.len_utf8();
        }
    }
    out
}

#[test]
fn sessions_match_python() {
    let index: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(fixtures().join("index.json"))
            .expect("run scripts/repl_fixtures.py first (scripts/check does)"),
    )
    .unwrap();
    let mut failures = Vec::new();
    let (mut sessions, mut lines) = (0, 0);
    for entry in index.as_array().unwrap() {
        let name = entry["name"].as_str().unwrap();
        let home = tempfile::tempdir().unwrap();
        let home_path = home.path().canonicalize().unwrap();
        for seed in entry["seeds"].as_array().unwrap() {
            let dir = home_path
                .join(".gnusto/saves")
                .join(entry["game_name"].as_str().unwrap());
            fs::create_dir_all(&dir).unwrap();
            let path = dir.join(format!("{}.save.grue", seed["slot"].as_str().unwrap()));
            fs::write(&path, seed["text"].as_str().unwrap()).unwrap();
            let mtime = UNIX_EPOCH + Duration::from_secs(seed["mtime"].as_u64().unwrap());
            File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_times(FileTimes::new().set_modified(mtime))
                .unwrap();
        }
        let done = Command::new(env!("CARGO_BIN_EXE_grue-repl"))
            .arg(entry["game"].as_str().unwrap())
            .stdin(File::open(fixtures().join(format!("{name}.in"))).unwrap())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .current_dir(root())
            .env("HOME", &home_path)
            .env("TZ", "UTC")
            .output()
            .unwrap();
        let got = scrub(
            &String::from_utf8_lossy(&done.stdout),
            home_path.to_str().unwrap(),
        );
        let want = fs::read_to_string(fixtures().join(format!("{name}.out"))).unwrap();
        let status = i64::from(done.status.code() != Some(0));
        if got != want || status != entry["status"].as_i64().unwrap() {
            let (g, w): (Vec<_>, Vec<_>) = (got.lines().collect(), want.lines().collect());
            let first = (0..g.len().max(w.len()))
                .find(|i| g.get(*i) != w.get(*i))
                .unwrap_or(0);
            failures.push(format!(
                "{name}: status {status} (want {}); first difference at output line {}:\n  rust:   {:?}\n  python: {:?}",
                entry["status"],
                first + 1,
                g.get(first),
                w.get(first)
            ));
        }
        sessions += 1;
        lines += want.lines().count();
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    eprintln!("repl conformance: {sessions} sessions, {lines} lines, identical");
}
