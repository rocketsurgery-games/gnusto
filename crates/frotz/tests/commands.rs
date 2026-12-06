//! `lint`, `map`, `render` and `requires` at the command line: the `frotz`
//! binary is run on every game that has Grue source, and must succeed with
//! output; plus the `--dot FILE` form and the error statuses. What the commands
//! compute is tested in `grue-analysis` and `frotz-analysis`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// What one run of the binary printed.
struct Run {
    stdout: String,
    stderr: String,
    status: i32,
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
        status: out.status.code().expect("exit status"),
    }
}

/// Runs `frotz <command> <target> <flags...>` (`map --dot` takes an optional
/// FILE, so the game goes first).
fn run_command(cwd: &Path, command: &str, flags: &[&str], target: &str) -> Run {
    let mut args = vec![command, target];
    args.extend_from_slice(flags);
    frotz(cwd, &args)
}

/// The directories under `games/` that hold `.grue` files.
fn games() -> Vec<String> {
    let mut names = Vec::new();
    for entry in fs::read_dir(root().join("games")).unwrap() {
        let path = entry.unwrap().path();
        let has_grue = path.is_dir()
            && fs::read_dir(&path)
                .unwrap()
                .any(|e| e.unwrap().path().extension().is_some_and(|x| x == "grue"));
        if has_grue {
            names.push(path.file_name().unwrap().to_str().unwrap().to_owned());
        }
    }
    names.sort();
    assert!(!names.is_empty(), "no games with .grue source");
    names
}

#[test]
fn analysis_commands_succeed_on_every_game() {
    let runs: [(&str, &[&str]); 8] = [
        ("lint", &[]),
        ("map", &[]),
        ("map", &["--rooms"]),
        ("map", &["--dot"]),
        ("render", &[]),
        ("render", &["--briefs"]),
        ("render", &["--json"]),
        ("requires", &["--victory"]),
    ];
    for name in games() {
        for (command, flags) in runs {
            let got = run_command(&root(), command, flags, &format!("games/{name}"));
            let label = format!("{command} {flags:?} on {name}");
            assert_eq!(got.status, 0, "{label}: {}", got.stderr);
            assert!(!got.stdout.is_empty(), "{label}: no output");
        }
    }
}

/// `map --dot FILE` writes the graph that a bare `--dot` prints, and says so.
#[test]
fn map_dot_file() {
    let dir = tempfile::tempdir().unwrap();
    for name in games() {
        let target = format!("games/{name}");
        let printed = run_command(&root(), "map", &["--dot"], &target);
        let file = dir.path().join(format!("{name}.dot"));
        let got = run_command(&root(), "map", &["--dot", file.to_str().unwrap()], &target);
        assert_eq!(
            fs::read_to_string(&file).unwrap().trim_end(),
            printed.stdout.trim_end(),
            "{name}"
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

/// Failures are reported on stderr with status 1.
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
