//! Conformance: the Rust `zilch` binary against Python's `zilch`.
//!
//! `tests/fixtures/<case>/` (gitignored) holds what Python's CLI did for each
//! ZIL source tree: `stdout.grue` (`--stdout`), `stderr.txt`, `status`, and for
//! trees `out/` + `out.stderr.txt` (`-d`). `scripts/zilch_fixtures.py` writes
//! them (`scripts/check` runs it first). The cases are every
//! `games/*/source/` tree that exists, every `.zil` file in them, and the
//! hand-written trees in `tests/trees/`.
//!
//! Output must be byte-identical, apart from the one documented syntax
//! deviation ([`DEVIATIONS`]); stderr and the exit status must match too.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Python's output where Rust deliberately emits the current Grue syntax
/// instead. A barrier's behavior used to be `:through (cond (true (success)))`
/// and no longer loads: behaviors are `(fn () ...)`. Each pair is
/// `(Python's text, Rust's text)`.
const DEVIATIONS: [(&str, &str); 1] = [(
    "    :through (cond (true (success)))))",
    "    :through (fn () (success))))",
)];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Python's text, rewritten to the syntax Rust is expected to emit.
fn expected_text(python: &str) -> String {
    DEVIATIONS
        .iter()
        .fold(python.to_string(), |text, (old, new)| {
            text.replace(old, new)
        })
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Run the Rust binary from the repo root with the same arguments the
/// fixture script gave Python.
fn zilch(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_zilch"))
        .args(args)
        .current_dir(root())
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// The path a case runs on, relative to the repo root.
fn case_path(name: &str) -> String {
    if let Some(tree) = name.strip_prefix("tree-") {
        format!("crates/zilch/tests/trees/{tree}")
    } else if let Some((game, file)) = name.split_once('@') {
        format!("games/{game}/source/{file}")
    } else {
        format!("games/{name}/source")
    }
}

#[test]
fn matches_python_zilch() {
    let fixtures = root().join("crates/zilch/tests/fixtures");
    assert!(
        fixtures.is_dir(),
        "no fixtures: run `uv run python scripts/zilch_fixtures.py` (scripts/check does it)"
    );
    let mut cases: Vec<String> = fs::read_dir(&fixtures)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    cases.sort();
    assert!(cases.len() >= 15, "too few cases: {cases:?}");

    let mut mismatches = Vec::new();
    let (mut trees, mut files, mut bytes, mut games, mut errors) = (0, 0, 0, 0, 0);
    for name in &cases {
        let dir = fixtures.join(name);
        let path = case_path(name);
        let read = |file: &str| fs::read_to_string(dir.join(file)).unwrap();

        // --stdout
        let (status, stdout, stderr) = zilch(&[&path, "--stdout"]);
        let expected_status: i32 = read("status").trim().parse().unwrap();
        let mut check = |what: &str, ok: bool| {
            if !ok {
                mismatches.push(format!("{name}: {what}"));
            }
        };
        check("exit status", status == expected_status);
        check("stdout", stdout == expected_text(&read("stdout.grue")));
        check("stderr", stderr == read("stderr.txt"));
        files += 1;
        bytes += stdout.len();
        errors += usize::from(expected_status != 0);

        // -d, for trees (a whole game directory or a tests/trees directory).
        if dir.join("out.stderr.txt").exists() {
            trees += 1;
            games += usize::from(!name.starts_with("tree-"));
            let tmp = tempfile::tempdir().unwrap();
            let out_dir = tmp.path().join("out");
            let out_str = out_dir.to_str().unwrap();
            let (status, _, stderr) = zilch(&[&path, "-d", out_str]);
            check("-d exit status", status == expected_status);
            check(
                "-d stderr",
                stderr.replace(out_str, "<OUT>") == read("out.stderr.txt"),
            );

            let mut expected_files = Vec::new();
            if dir.join("out").is_dir() {
                collect_files(&dir.join("out"), &mut expected_files);
            }
            let mut actual_files = Vec::new();
            if out_dir.is_dir() {
                collect_files(&out_dir, &mut actual_files);
            }
            let rel = |files: &[PathBuf], base: &Path| -> Vec<String> {
                let mut v: Vec<String> = files
                    .iter()
                    .map(|f| f.strip_prefix(base).unwrap().display().to_string())
                    .collect();
                v.sort();
                v
            };
            let expected_names = rel(&expected_files, &dir.join("out"));
            check(
                "-d file set",
                rel(&actual_files, &out_dir) == expected_names,
            );
            for file in &expected_names {
                let expected = fs::read_to_string(dir.join("out").join(file)).unwrap();
                let actual = fs::read_to_string(out_dir.join(file)).unwrap_or_default();
                check(&format!("-d {file}"), actual == expected_text(&expected));
                files += 1;
                bytes += actual.len();
            }
        }
    }

    println!(
        "zilch conformance: {} cases ({games} game source trees, {} hand-written trees, \
         {} single files; {errors} are expected load errors); {files} outputs compared, \
         {bytes} bytes; {trees} trees also converted with -d",
        cases.len(),
        trees - games,
        cases.len() - trees,
    );
    assert!(
        mismatches.is_empty(),
        "{} mismatches against Python zilch:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

/// The fixtures must exercise what the test claims to: real game trees and
/// the Python behaviors this port documents.
#[test]
fn fixtures_cover_what_they_claim() {
    let fixtures = root().join("crates/zilch/tests/fixtures");
    let has = |case: &str| fixtures.join(case).is_dir();
    for case in [
        "amfv",
        "lurkinghorror",
        "tree-mini",
        "tree-exits",
        "tree-objects",
    ] {
        assert!(has(case), "missing case {case}");
    }
    // The barrier deviation is exercised by real output.
    let lh = fs::read_to_string(fixtures.join("lurkinghorror/stdout.grue")).unwrap();
    assert!(lh.contains(DEVIATIONS[0].0), "no barrier in lurkinghorror");
}
