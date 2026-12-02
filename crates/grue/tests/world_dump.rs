//! Conformance: for every game directory under `games/` that holds `.grue`
//! files, the world `grue::load_dir` builds must dump to the same JSON as the
//! one Python's `load_grue` builds.
//!
//! The expected JSON lives in `tests/fixtures/` (gitignored), written by
//! `scripts/dump_world.py`; `scripts/check` regenerates it first.

use std::fs;
use std::path::Path;

use serde_json::Value;

/// The path of the first difference between `a` and `b`, for the failure message.
fn first_diff(a: &Value, b: &Value, path: &str) -> Option<String> {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                if let Some(d) = first_diff(p, q, &format!("{path}[{i}]")) {
                    return Some(d);
                }
            }
            (x.len() != y.len()).then(|| format!("{path}: lengths {} vs {}", x.len(), y.len()))
        }
        (Value::Object(x), Value::Object(y)) => {
            for (k, p) in x {
                match y.get(k) {
                    Some(q) => {
                        if let Some(d) = first_diff(p, q, &format!("{path}.{k}")) {
                            return Some(d);
                        }
                    }
                    None => return Some(format!("{path}.{k}: missing in Python dump")),
                }
            }
            y.keys()
                .find(|k| !x.contains_key(*k))
                .map(|k| format!("{path}.{k}: missing in Rust dump"))
        }
        _ => (a != b).then(|| format!("{path}: rust {a} vs python {b}")),
    }
}

#[test]
fn world_dump_matches_python() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixtures = root.join("crates/grue/tests/fixtures");
    assert!(
        fixtures.is_dir(),
        "no fixtures: run `uv run python scripts/dump_world.py` (scripts/check does it)"
    );

    let mut games = Vec::new();
    for entry in fs::read_dir(root.join("games")).unwrap() {
        let path = entry.unwrap().path();
        let has_grue = path.is_dir()
            && fs::read_dir(&path)
                .unwrap()
                .any(|e| e.unwrap().path().extension().is_some_and(|x| x == "grue"));
        if has_grue {
            games.push(path);
        }
    }
    games.sort();
    assert!(!games.is_empty(), "no game directories under games/");

    let mut failures = Vec::new();
    for dir in &games {
        let name = dir.file_name().unwrap().to_string_lossy();
        let expected: Value = serde_json::from_str(
            &fs::read_to_string(fixtures.join(format!("{name}.json")))
                .unwrap_or_else(|_| panic!("missing fixture for {name}: rerun the script")),
        )
        .unwrap();
        match grue::load_dir(dir) {
            Err(e) => failures.push(format!("{name}: load error: {e}")),
            Ok(world) => {
                if let Some(d) = first_diff(&world.to_json(), &expected, "") {
                    failures.push(format!("{name}: {d}"));
                }
            }
        }
    }
    println!("{} game directories compared", games.len());
    assert!(
        failures.is_empty(),
        "dump differs from Python:\n{failures:#?}"
    );

    // Nothing stale in the fixtures.
    let fixture_count = fs::read_dir(&fixtures).unwrap().count();
    assert_eq!(
        fixture_count,
        games.len(),
        "stale fixtures: rerun the script"
    );
}
