//! `map`, `lint`, `render` and `requires` against Python's `frotz` CLI, at the
//! command line: the `frotz` binary is run on every game (and on the small
//! worlds of the library tests) with the flag combinations the library
//! fixtures recorded, and its stdout and exit status must equal what Python's
//! `frotz.cli.main` printed and returned. `requires` also compares stderr.
//!
//! The expected results are the gitignored fixtures that
//! `scripts/analysis_fixtures.py` (lint, map, render: `crates/grue-analysis`)
//! and `scripts/frotz_analysis_fixtures.py` (requires: `crates/frotz-analysis`)
//! write by running Python's CLI; `scripts/check` regenerates them first.
//! Reusing them keeps one source of truth for what Python prints. The tests
//! print how many runs they compared (`cargo test -p frotz --test conformance
//! -- --nocapture`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> Value {
    assert!(
        path.is_file(),
        "no fixtures at {}: run `uv run python scripts/analysis_fixtures.py` and \
         `scripts/frotz_analysis_fixtures.py` (scripts/check does)",
        path.display()
    );
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn analysis(rel: &str) -> Value {
    read(&root().join("crates/grue-analysis/tests/fixtures").join(rel))
}

fn requires_fixture(rel: &str) -> Value {
    read(
        &root()
            .join("crates/frotz-analysis/tests/fixtures/requires")
            .join(rel),
    )
}

/// What one run of the binary printed.
struct Run {
    stdout: String,
    stderr: String,
    status: i64,
}

fn frotz(cwd: &Path, args: &[&str]) -> Run {
    let out = Command::new(env!("CARGO_BIN_EXE_frotz"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("the frotz binary runs");
    Run {
        stdout: String::from_utf8(out.stdout).expect("UTF-8 output"),
        stderr: String::from_utf8(out.stderr).expect("UTF-8 errors"),
        status: i64::from(out.status.code().expect("exit status")),
    }
}

/// Collects the runs whose output differs from Python's, and counts runs.
#[derive(Default)]
struct Tally {
    runs: usize,
    failures: Vec<String>,
}

impl Tally {
    fn check(&mut self, label: &str, got: &Run, stdout: &str, status: i64, stderr: Option<&str>) {
        self.runs += 1;
        let stderr_ok = stderr.is_none_or(|e| e == got.stderr);
        if got.stdout != stdout || got.status != status || !stderr_ok {
            let clip = |s: &str| s.chars().take(200).collect::<String>();
            self.failures.push(format!(
                "{label}: stdout {:?} (want {:?}), status {} (want {status}), \
                 stderr {:?} (want {stderr:?})",
                clip(&got.stdout),
                clip(stdout),
                got.status,
                got.stderr
            ));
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

const MAP_RUNS: [(&str, &[&str]); 5] = [
    ("plain", &[]),
    ("rooms", &["--rooms"]),
    ("dot", &["--dot"]),
    ("strict", &["--strict"]),
    ("strict_refs", &["--strict-refs"]),
];

const RENDER_RUNS: [(&str, &[&str]); 7] = [
    ("plain", &[]),
    ("briefs", &["--briefs"]),
    ("json", &["--json"]),
    ("strict", &["--strict"]),
    ("quiet", &["-q"]),
    ("verbose", &["-v"]),
    ("verbose_briefs_strict", &["-v", "--briefs", "--strict"]),
];

fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}

/// Runs `frotz <command> <target> <flags...>`, in the order Python's fixture
/// scripts ran it (`map --dot` takes an optional FILE, so the game goes first).
fn run_command(cwd: &Path, command: &str, flags: &[&str], target: &str) -> Run {
    let mut args = vec![command, target];
    args.extend_from_slice(flags);
    frotz(cwd, &args)
}

fn game_names(fixture: &Value) -> Vec<String> {
    let names: Vec<String> = fixture.as_object().unwrap().keys().cloned().collect();
    assert!(!names.is_empty());
    names
}

#[test]
fn lint_matches_python() {
    let mut tally = Tally::default();
    let games = analysis("lint/games.json");
    for name in game_names(&games) {
        let target = format!("games/{name}");
        for (run, flags) in [("normal", &[][..]), ("strict", &["--strict"][..])] {
            let want = &games[name.as_str()][run];
            let got = run_command(&root(), "lint", flags, &target);
            tally.check(
                &format!("lint {target} {flags:?}"),
                &got,
                text(&want["stdout"]),
                want["status"].as_i64().unwrap(),
                Some(""),
            );
        }
    }
    for case in analysis("lint/cases.json").as_array().unwrap() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("case.grue"), text(&case["source"])).unwrap();
        for (flags, stdout, status) in [
            (&[][..], "stdout", "status"),
            (&["--strict"][..], "strict_stdout", "strict_status"),
        ] {
            let got = run_command(dir.path(), "lint", flags, "case.grue");
            tally.check(
                &format!("lint case {} {flags:?}", text(&case["name"])),
                &got,
                text(&case[stdout]),
                case[status].as_i64().unwrap(),
                Some(""),
            );
        }
    }
    tally.finish("lint");
}

#[test]
fn map_matches_python() {
    let mut tally = Tally::default();
    let games = analysis("map/games.json");
    for name in game_names(&games) {
        let target = format!("games/{name}");
        for (run, flags) in MAP_RUNS {
            let want = &games[name.as_str()][run];
            let got = run_command(&root(), "map", flags, &target);
            tally.check(
                &format!("map {target} {flags:?}"),
                &got,
                text(&want["stdout"]),
                want["status"].as_i64().unwrap(),
                Some(""),
            );
        }
    }
    for case in analysis("map/cases.json").as_array().unwrap() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("case.grue"), text(&case["source"])).unwrap();
        for (run, flags) in MAP_RUNS {
            let want = &case["runs"][run];
            let got = run_command(dir.path(), "map", flags, "case.grue");
            tally.check(
                &format!("map case {} {flags:?}", text(&case["name"])),
                &got,
                text(&want["stdout"]),
                want["status"].as_i64().unwrap(),
                Some(""),
            );
        }
    }
    tally.finish("map");
}

#[test]
fn render_matches_python() {
    let mut tally = Tally::default();
    let games = analysis("render/games.json");
    for name in game_names(&games) {
        let target = format!("games/{name}");
        for (run, flags) in RENDER_RUNS {
            let want = &games[name.as_str()]["runs"][run];
            let got = run_command(&root(), "render", flags, &target);
            tally.check(
                &format!("render {target} {flags:?}"),
                &got,
                text(&want["stdout"]),
                want["status"].as_i64().unwrap(),
                Some(""),
            );
        }
    }
    for case in analysis("render/cases.json").as_array().unwrap() {
        let dir = tempfile::tempdir().unwrap();
        let tmp = dir.path().to_str().unwrap();
        fs::write(dir.path().join("case.grue"), text(&case["source"])).unwrap();
        let files = case["files"].as_array().unwrap();
        if !files.is_empty() {
            fs::create_dir(dir.path().join("assets")).unwrap();
            for file in files {
                fs::write(dir.path().join("assets").join(text(file)), "").unwrap();
            }
        }
        let target = dir.path().join("case.grue");
        for (run, flags) in RENDER_RUNS {
            let want = &case["runs"][run];
            let mut got = run_command(dir.path(), "render", flags, target.to_str().unwrap());
            got.stdout = got.stdout.replace(tmp, "<DIR>");
            tally.check(
                &format!("render case {} {flags:?}", text(&case["name"])),
                &got,
                text(&want["stdout"]),
                want["status"].as_i64().unwrap(),
                Some(""),
            );
        }
    }
    tally.finish("render");
}

/// The `frotz requires` runs of a fixture: arguments (game path last), stdout,
/// stderr and status.
fn check_requires_runs(tally: &mut Tally, label: &str, cwd: &Path, runs: &Value) {
    for run in runs.as_array().unwrap() {
        let args: Vec<&str> = std::iter::once("requires")
            .chain(run["args"].as_array().unwrap().iter().map(text))
            .collect();
        let got = frotz(cwd, &args);
        tally.check(
            &format!("{label} {args:?}"),
            &got,
            text(&run["stdout"]),
            run["status"].as_i64().unwrap(),
            Some(text(&run["stderr"])),
        );
    }
}

#[test]
fn requires_matches_python() {
    let mut tally = Tally::default();
    for case in requires_fixture("cases.json").as_array().unwrap() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("case.grue"), text(&case["source"])).unwrap();
        check_requires_runs(
            &mut tally,
            &format!("requires case {}", text(&case["name"])),
            dir.path(),
            &case["runs"],
        );
    }
    let mut games = 0;
    for entry in fs::read_dir(root().join("crates/frotz-analysis/tests/fixtures/requires")).unwrap()
    {
        let path = entry.unwrap().path();
        if path.file_name().is_some_and(|n| n == "cases.json") {
            continue;
        }
        games += 1;
        let fixture = read(&path);
        check_requires_runs(
            &mut tally,
            &format!("requires {}", path.file_stem().unwrap().to_string_lossy()),
            &root(),
            &fixture["runs"],
        );
    }
    assert!(games > 0);
    tally.finish("requires");
}

/// `map --dot FILE` writes the same graph to a file that `--dot` prints, and
/// says so (Python's `Path.write_text` has no final newline).
#[test]
fn map_dot_file() {
    let games = analysis("map/games.json");
    let dir = tempfile::tempdir().unwrap();
    for name in game_names(&games) {
        let file = dir.path().join(format!("{name}.dot"));
        let got = run_command(
            &root(),
            "map",
            &["--dot", file.to_str().unwrap()],
            &format!("games/{name}"),
        );
        let dot = text(&games[name.as_str()]["dot"]["stdout"]);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            dot.strip_suffix('\n').unwrap()
        );
        assert_eq!(got.status, 0);
        assert!(
            got.stdout
                .starts_with(&format!("Wrote DOT graph to {}", file.display())),
            "{}",
            got.stdout
        );
    }
}

/// Failures Python reports on stderr with status 1.
#[test]
fn errors_exit_one() {
    let dir = tempfile::tempdir().unwrap();
    for command in ["lint", "map", "render", "requires"] {
        let got = run_command(
            dir.path(),
            command,
            &["--victory"][..usize::from(command == "requires")],
            "missing",
        );
        assert_eq!((got.status, got.stdout.as_str()), (1, ""), "{command}");
        assert_eq!(got.stderr, "Error: missing not found\n", "{command}");
    }
    fs::write(dir.path().join("bad.grue"), "(room @a").unwrap();
    let got = run_command(dir.path(), "lint", &[], "bad.grue");
    assert_eq!(got.status, 1);
    assert!(
        got.stderr.starts_with("Error loading game: "),
        "{}",
        got.stderr
    );
}
