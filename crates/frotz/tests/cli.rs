//! `reach`, `analyze`, `kernel` and `differential` through the command line
//! entry point: output shape, exit statuses and the DOT files.

use std::fs;

use frotz::cli::run;

/// Runs `frotz args...`; returns (stdout, stderr, status).
fn frotz(args: &[&str]) -> (String, String, u8) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let argv = std::iter::once("frotz").chain(args.iter().copied());
    let status = run(argv, &mut out, &mut err);
    (
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
        status,
    )
}

fn game(name: &str) -> String {
    format!("{}/../../games/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// The output without its `Time:` lines, which vary.
fn untimed(text: &str) -> String {
    text.lines()
        .filter(|l| !l.trim_start().starts_with("Time:"))
        .map(|l| format!("{l}\n"))
        .collect()
}

#[test]
fn reach_yes_prints_the_path() {
    let mini = game("mini");
    let (out, err, status) = frotz(&["reach", "--to", "@gem@player", &mini]);
    assert_eq!((err.as_str(), status), ("", 0));
    assert_eq!(
        untimed(&out),
        "Game: Mini\nTarget: @gem@player\n\nReachable: YES\nSteps: 4\nStates explored: 6\n\
         \nPath:\n   1. take key\n   2. open door\n   3. go hall east\n   4. take gem\n"
    );
    // The same goal in every spec syntax gives the same shortest path.
    for spec in [
        "(= (:location @gem) @player)",
        "(and (= (:location @gem) @player) (= (:location @key) @player))",
    ] {
        let (out2, _, status) = frotz(&["reach", "--to", spec, &mini, "-q"]);
        assert_eq!(status, 0, "{spec}");
        assert!(
            out2.starts_with("Reachable: YES\nSteps: "),
            "{spec}: {out2}"
        );
    }
    let (quiet, _, _) = frotz(&["reach", "--to", "@gem@player", &mini, "-q"]);
    assert!(
        !quiet.contains("Path:") && !quiet.contains("Game:"),
        "{quiet}"
    );
}

#[test]
fn reach_no_means_the_whole_space_was_searched() {
    let (out, _, status) = frotz(&[
        "reach",
        "--to",
        "(= (:location @gem) nil)",
        &game("mini"),
        "-v",
    ]);
    assert_eq!(status, 1, "{out}");
    assert!(
        untimed(&out).ends_with("Reachable: NO\nStates explored: 11\nTransitions: 24\n"),
        "{out}"
    );
    // A property the object does not declare is an error, not a NO.
    let (_, err, status) = frotz(&["reach", "--to", "@door:ajar=true", &game("mini")]);
    assert_eq!(
        (status, err.as_str()),
        (1, "Error: @door declares no property :ajar\n")
    );
}

#[test]
fn reach_unknown_is_not_no() {
    let (out, _, status) = frotz(&[
        "reach",
        "--to",
        "@lamp@player",
        &game("zork1"),
        "--max-states",
        "10",
    ]);
    assert_eq!(status, 3, "{out}");
    assert!(
        out.contains("Reachable: unknown (hit state cap 10)"),
        "{out}"
    );
    assert!(!out.contains("Reachable: NO"), "{out}");
}

#[test]
fn reach_errors() {
    let mini = game("mini");
    let (_, err, status) = frotz(&["reach", "--to", "(bogus", &mini]);
    assert_eq!(status, 1);
    assert!(
        err.starts_with("Error parsing --to constraint: Cannot parse constraint:"),
        "{err}"
    );
    let (_, err, status) = frotz(&["reach", "--to", "@gem@nowhere", &mini]);
    assert_eq!(
        (status, err.as_str()),
        (1, "Error: the game has no entity @nowhere\n")
    );
    let (_, err, status) = frotz(&["reach", "--to", "@gem@player", "/no/such/game"]);
    assert_eq!(
        (status, err.as_str()),
        (1, "Error: /no/such/game not found\n")
    );
}

#[test]
fn reach_writes_the_state_graph() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("reach.dot");
    let file = file.to_str().unwrap();
    let (out, _, status) = frotz(&["reach", "--to", "@gem@player", &game("mini"), "--dot", file]);
    assert_eq!(status, 0);
    assert!(
        out.ends_with(&format!("\nState graph written to: {file}\n")),
        "{out}"
    );
    let dot = fs::read_to_string(file).unwrap();
    assert!(dot.starts_with("digraph states {\n"), "{dot}");
    assert!(dot.contains("fillcolor=green"), "a goal node is marked");
    assert!(
        dot.contains("penwidth=2 color=blue"),
        "the path is highlighted"
    );
    assert!(dot.contains("<b>START</b>"));
    assert_eq!(
        dot.matches(" [label=<").count(),
        6,
        "one node per state searched"
    );
}

#[test]
fn analyze_reports_winnable_games() {
    let mini = game("mini");
    let (out, err, status) = frotz(&["analyze", &mini]);
    assert_eq!((err.as_str(), status), ("", 0));
    let out = untimed(&out);
    assert!(
        out.starts_with("Frotz - Analyzing: Mini\n\nExploring state space"),
        "{out}"
    );
    assert!(
        out.contains("WINNABLE - Victory reachable in 4 steps\n  States: 11\n  Transitions: 24\n"),
        "{out}"
    );
    let (out, _, status) = frotz(&["analyze", &mini, "--walkthrough"]);
    assert_eq!(status, 0);
    assert_eq!(
        out,
        "# Walkthrough (4 steps)\n\n 1. take key\n 2. open door\n 3. go hall east\n 4. take gem\n"
    );
    let (out, _, status) = frotz(&["analyze", &mini, "--fast"]);
    assert_eq!(status, 0);
    assert!(out.contains("(stopped at the first victory)"), "{out}");
}

#[test]
fn analyze_says_unknown_when_the_cap_is_hit() {
    let zork = game("zork1");
    let (out, _, status) = frotz(&["analyze", &zork, "--max-states", "200"]);
    assert_eq!(status, 3, "{out}");
    assert!(
        out.contains("UNKNOWN - no victory in the first 200 states (hit state cap 200)"),
        "{out}"
    );
    assert!(!out.contains("NO VICTORY"), "{out}");
    let (out, err, status) = frotz(&["analyze", &zork, "--max-states", "200", "--walkthrough"]);
    assert_eq!((out.as_str(), status), ("", 3));
    assert!(err.contains("hit state cap 200"), "{err}");
}

#[test]
fn analyze_without_victory_or_with_none_reachable() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("w.grue");
    fs::write(
        &path,
        "(world :name \"W\" :player @p)\n(room @r :description \"R\" :properties (:lit true))\n\
         (object @p :location @r)\n",
    )
    .unwrap();
    let (out, _, status) = frotz(&["analyze", path.to_str().unwrap()]);
    assert_eq!(status, 0);
    assert!(
        out.contains("No victory condition defined - skipping exploration"),
        "{out}"
    );

    fs::write(
        &path,
        "(world :name \"W\" :player @p)\n(victory :when (held? @rock))\n\
         (room @r :description \"R\" :properties (:lit true))\n(object @p :location @r)\n\
         (object @rock :location @r)\n",
    )
    .unwrap();
    let (out, _, status) = frotz(&["analyze", path.to_str().unwrap()]);
    assert_eq!(status, 1, "{out}");
    assert!(
        untimed(&out)
            .contains("NO VICTORY PATH FOUND\n  States explored: 1 (the whole state space)"),
        "{out}"
    );
    let (_, err, status) = frotz(&["analyze", path.to_str().unwrap(), "--walkthrough"]);
    assert_eq!((status, err.as_str()), (1, "No victory path found.\n"));
}

#[test]
fn analyze_writes_the_state_graph() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("states.dot");
    let (out, _, status) = frotz(&["analyze", &game("mini"), "--dot", file.to_str().unwrap()]);
    assert_eq!(status, 0, "{out}");
    let dot = fs::read_to_string(&file).unwrap();
    assert!(dot.contains("<b>VICTORY</b>"), "{dot}");
    assert_eq!(dot.matches(" [label=<").count(), 11);
}

#[test]
fn kernel_shows_hit_limit_prominently() {
    let (out, _, status) = frotz(&["kernel", &game("mini")]);
    assert_eq!(status, 0);
    assert!(
        out.starts_with("hit_limit=false: the search ran to a fixpoint (11 states)"),
        "{out}"
    );
    assert!(
        out.contains("=== Mini ===\n    states=11   victory=REACHABLE"),
        "{out}"
    );

    let (out, _, status) = frotz(&["kernel", &game("zork1"), "--cap", "100"]);
    assert_eq!(status, 0);
    assert!(
        out.starts_with("!!! hit_limit=true: the search stopped at its cap of 100 states"),
        "{out}"
    );
    assert!(out.contains("states=100 (hit_limit)"), "{out}");
    assert!(
        out.contains("YES ... (+"),
        "40 atoms per answer by default: {out}"
    );
    let (full, _, _) = frotz(&["kernel", &game("zork1"), "--cap", "100", "--full"]);
    assert!(!full.contains("... (+"), "--full lists every atom");
    assert!(full.len() > out.len());
}

#[test]
fn differential_compares_reach_with_the_kernel() {
    let (out, _, status) = frotz(&["differential", &game("mini")]);
    assert_eq!(status, 0);
    assert!(
        out.contains("=== Mini: reach vs kernel (cap 1000 states, 22 of 22 static atoms) ===\n22/22 atoms agree  (0 unsound, 0 imprecise)\n"),
        "{out}"
    );
    let (out, _, status) = frotz(&[
        "differential",
        &game("zork1"),
        "--cap",
        "200",
        "--atoms",
        "40",
    ]);
    assert_eq!(status, 0, "{out}");
    assert!(
        out.contains("40/40 atoms agree  (0 unsound, 0 imprecise)"),
        "{out}"
    );
}
