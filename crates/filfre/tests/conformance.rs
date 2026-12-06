//! `brief` and `fill` against Python's `filfre`, at the command line: the
//! `filfre` binary is run with the arguments Python's `filfre.cli.main` was
//! given (on every game, on the render-case worlds with assets on disk, and
//! the CLI-level cases of `tests/filfre/test_cli.py`) and its stdout, stderr
//! and exit status must equal what Python printed and returned. `brief --out`
//! must also write the same files.
//!
//! The expected results are the gitignored fixture that
//! `scripts/filfre_fixtures.py` writes; `scripts/check` regenerates it first.
//! The test prints how many runs it compared (`cargo test -p filfre --test
//! conformance -- --nocapture`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/conformance.json");
    assert!(
        path.is_file(),
        "no fixtures at {}: run `uv run python scripts/filfre_fixtures.py` (scripts/check does)",
        path.display()
    );
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}

/// What one run of the binary printed.
struct Run {
    stdout: String,
    stderr: String,
    status: i64,
}

fn filfre(cwd: &Path, args: &[&str]) -> Run {
    let out = Command::new(env!("CARGO_BIN_EXE_filfre"))
        .args(args)
        .current_dir(cwd)
        // A run that tries to draw must fail rather than reach the network.
        .env_remove("GEMINI_API_KEY")
        .env_remove("GOOGLE_API_KEY")
        .output()
        .expect("the filfre binary runs");
    Run {
        stdout: String::from_utf8(out.stdout).expect("UTF-8 output"),
        stderr: String::from_utf8(out.stderr).expect("UTF-8 errors"),
        status: i64::from(out.status.code().expect("exit status")),
    }
}

#[derive(Default)]
struct Tally {
    runs: usize,
    failures: Vec<String>,
}

impl Tally {
    /// Runs the recorded `want` (`args`, `stdout`, `stderr`, `status`, maybe
    /// `files`) in `cwd` and compares. An absolute `--out` directory in the
    /// recording is replaced by one in `scratch`, written `<DIR>` in the text.
    fn check(&mut self, label: &str, cwd: &Path, want: &Value) {
        self.runs += 1;
        let scratch = tempfile::tempdir().unwrap();
        let tmp = scratch.path().to_str().unwrap();
        let mut args: Vec<String> = want["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| text(a).to_owned())
            .collect();
        let out_dir = scratch.path().join("briefs");
        if let Some(i) = args.iter().position(|a| a == "--out")
            && args[i + 1].starts_with('/')
        {
            args[i + 1] = out_dir.to_str().unwrap().to_owned();
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut got = filfre(cwd, &args);
        got.stdout = got.stdout.replace(tmp, "<DIR>");
        got.stderr = got.stderr.replace(tmp, "<DIR>");
        let mut problems = Vec::new();
        if got.stdout != text(&want["stdout"]) {
            problems.push(format!(
                "stdout {:?} (want {:?})",
                clip(&got.stdout),
                clip(text(&want["stdout"]))
            ));
        }
        if got.stderr != text(&want["stderr"]) {
            problems.push(format!(
                "stderr {:?} (want {:?})",
                got.stderr,
                text(&want["stderr"])
            ));
        }
        if got.status != want["status"].as_i64().unwrap() {
            problems.push(format!("status {} (want {})", got.status, want["status"]));
        }
        if let Some(files) = want.get("files") {
            // A relative `--out` is under `cwd`; an absolute one is `out_dir`.
            let dir = match args.iter().position(|a| *a == "--out") {
                Some(i) if Path::new(args[i + 1]).is_absolute() => PathBuf::from(args[i + 1]),
                Some(i) => cwd.join(args[i + 1]),
                None => out_dir,
            };
            let mut written: Vec<String> = fs::read_dir(&dir)
                .map(|d| {
                    d.map(|e| e.unwrap().file_name().into_string().unwrap())
                        .collect()
                })
                .unwrap_or_default();
            written.sort();
            let wanted: Vec<&String> = files.as_object().unwrap().keys().collect();
            if written.iter().ne(wanted.iter().copied()) {
                problems.push(format!("files {written:?} (want {wanted:?})"));
            }
            for (name, content) in files.as_object().unwrap() {
                if fs::read_to_string(dir.join(name)).ok().as_deref() != Some(text(content)) {
                    problems.push(format!("file {name} differs"));
                }
            }
        }
        if !problems.is_empty() {
            self.failures
                .push(format!("{label} {args:?}: {}", problems.join("; ")));
        }
    }

    fn finish(self, what: &str) {
        println!("{what}: {} runs compared with Python", self.runs);
        assert!(
            self.failures.is_empty(),
            "{what} differs from Python in {} of {} runs:\n{}",
            self.failures.len(),
            self.runs,
            self.failures.join("\n")
        );
        assert!(self.runs > 0);
    }
}

fn clip(s: &str) -> String {
    s.chars().take(200).collect()
}

#[test]
fn games_match_python() {
    let mut tally = Tally::default();
    let games = fixture()["games"].clone();
    for (name, runs) in games.as_object().unwrap() {
        for (run, want) in runs.as_object().unwrap() {
            tally.check(&format!("games/{name} {run}"), &root(), want);
        }
    }
    tally.finish("filfre games");
}

#[test]
fn cases_match_python() {
    let mut tally = Tally::default();
    for case in fixture()["cases"].as_array().unwrap() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("case.grue"), text(&case["source"])).unwrap();
        let files = case["files"].as_array().unwrap();
        if !files.is_empty() {
            fs::create_dir(dir.path().join("assets")).unwrap();
            for file in files {
                fs::write(dir.path().join("assets").join(text(file)), "").unwrap();
            }
        }
        for (run, want) in case["runs"].as_object().unwrap() {
            tally.check(
                &format!("case {} {run}", text(&case["name"])),
                dir.path(),
                want,
            );
        }
    }
    tally.finish("filfre cases");
}

/// Usage errors and load failures. argparse and clap word their usage text
/// differently, so those runs are compared on status and stream only.
#[test]
fn cli_cases_match_python() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("bad.grue"), "(room @a").unwrap();
    let mut tally = Tally::default();
    for (name, want) in fixture()["cli"].as_object().unwrap() {
        match name.as_str() {
            "no_command" | "generate_needs_prompt" | "brief_needs_game" | "unknown_command" => {
                tally.runs += 1;
                let args: Vec<&str> = want["args"].as_array().unwrap().iter().map(text).collect();
                let got = filfre(dir.path(), &args);
                let on_stdout = name == "no_command";
                let ok = got.status == want["status"].as_i64().unwrap()
                    && got.stdout.is_empty() != on_stdout
                    && got.stderr.is_empty() == on_stdout;
                if !ok {
                    tally.failures.push(format!(
                        "{name}: {:?} {:?} {}",
                        got.stdout, got.stderr, got.status
                    ));
                }
            }
            // The parser's own message differs; the prefix and status do not.
            "brief_bad_game" | "fill_bad_game" => {
                tally.runs += 1;
                let args: Vec<&str> = want["args"].as_array().unwrap().iter().map(text).collect();
                let got = filfre(dir.path(), &args);
                if got.status != 1
                    || !got.stdout.is_empty()
                    || !got.stderr.starts_with("Error loading game: ")
                {
                    tally.failures.push(format!(
                        "{name}: {:?} {:?} {}",
                        got.stdout, got.stderr, got.status
                    ));
                }
            }
            _ => tally.check(&format!("cli {name}"), dir.path(), want),
        }
    }
    tally.finish("filfre cli");
}
