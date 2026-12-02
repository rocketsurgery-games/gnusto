//! The `grue-test` command on small worlds in a temporary directory:
//! discovery, exit status, and the shape of a trace.

use std::fs;
use std::path::Path;

use grue_test::cli;

const WORLD: &str = r#"
(world :name "Mini" :player @me)
(room @hall :description "Hall" :exits ((north :to @attic)))
(room @attic :description "Attic")
(object @me :location @hall :properties (:score 0 :moves 0))
(object @key :location @hall :flags (takeable))
"#;

const TESTS: &str = r#"
(test "takes the key"
  (do @key :take)
  (assert (held? @key))
  (assert (outcome? success)))

(test-group "moving"
  :setup ((move @key @me))
  (test "north" (go :direction north) (assert (player-at? @attic)))
  (test "fails on purpose" (assert (player-at? @attic))))
"#;

fn run(args: &[&str]) -> u8 {
    cli::main(
        std::iter::once("grue-test")
            .chain(args.iter().copied())
            .map(Into::into),
    )
}

fn write(dir: &Path, name: &str, text: &str) {
    fs::write(dir.join(name), text).unwrap();
}

#[test]
fn discovery_pairs_tests_with_worlds() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "mini.grue", WORLD);
    write(dir.path(), "mini.test.grue", TESTS);
    // A test file with no world is skipped when searching a directory.
    write(dir.path(), "orphan.test.grue", TESTS);
    let found = cli::find_test_files(&[dir.path().to_path_buf()]);
    assert_eq!(found.len(), 1);
    assert!(found[0].0.ends_with("mini.grue"));
    assert!(found[0].1.ends_with("mini.test.grue"));
    // Naming the world file finds its test file.
    let found = cli::find_test_files(&[dir.path().join("mini.grue")]);
    assert_eq!(found.len(), 1);
    // A directory holding `<dirname>.grue` or `world.grue` is one world.
    let multi = dir.path().join("game");
    fs::create_dir(&multi).unwrap();
    write(&multi, "world.grue", WORLD);
    write(&multi, "rest.test.grue", TESTS);
    let found = cli::find_test_files(std::slice::from_ref(&multi));
    assert_eq!(found, [(multi.clone(), multi.join("rest.test.grue"))]);
}

#[test]
fn exit_status_follows_the_results() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "mini.grue", WORLD);
    write(dir.path(), "mini.test.grue", TESTS);
    // One test fails on purpose.
    assert_eq!(run(&[dir.path().to_str().unwrap(), "-q"]), 1);
    write(
        dir.path(),
        "mini.test.grue",
        "(test \"ok\" (do @key :take) (assert (held? @key)))",
    );
    assert_eq!(run(&[dir.path().to_str().unwrap(), "-q"]), 0);
    assert_eq!(run(&[dir.path().join("empty").to_str().unwrap(), "-q"]), 1);
}

#[test]
fn a_trace_has_one_line_per_step_and_canonical_json() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "mini.grue", WORLD);
    write(dir.path(), "mini.test.grue", TESTS);
    let out = dir.path().join("trace");
    run(&[
        dir.path().to_str().unwrap(),
        "-q",
        "--trace",
        out.to_str().unwrap(),
    ]);
    // The trace mirrors the test file's path relative to the cwd, without `..`.
    let traces: Vec<_> = walk(&out);
    assert_eq!(traces.len(), 1, "{traces:?}");
    let text = fs::read_to_string(&traces[0]).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(text.ends_with('\n'));
    // test 1: start, do, assert, assert, end; "moving / north": start, setup,
    // go, assert, end; "moving / fails on purpose": start, setup, assert, end.
    assert_eq!(lines.len(), 5 + 5 + 4);
    assert!(lines[0].starts_with(r#"{"at":null,"iter":null,"kind":"start","state_sha256":""#));
    assert!(lines[0].contains(r#""test":"takes the key""#));
    assert!(lines[5].contains(r#""test":"moving / north""#));
    // Keys are sorted, there is no whitespace outside strings, and `end`
    // carries the verdict and the failure text.
    let end = lines[13];
    assert!(end.starts_with(r#"{"at":null,"error":null,"failures":["Assert 1: Expected player at '@attic', got '@hall'"],"#));
    assert!(end.contains(r#""kind":"end","passed":false,"#));
}

fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}
