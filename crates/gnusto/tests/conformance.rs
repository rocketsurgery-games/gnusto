//! Python-vs-Rust conformance: replays the scenarios of
//! `scripts/harness_fixtures.py` through this crate and requires every output
//! (the game state and its context string, the room block, the scene, the
//! blocks and their text, the LLM's result text, and the knowledge-graph query
//! answers) to equal what the Python harness produced.
//!
//! The fixtures (`tests/fixtures/<game>.json`, gitignored) are written by
//! `scripts/harness_fixtures.py`, which `scripts/check` runs first.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gnusto::{
    GameState, KnowledgeGraph, Step, blocks_from_results, blocks_to_text, build_room_block,
    build_scene_context, focus_entity_for, game_state, result_text,
};
use grue::{Game, Runtime, Value};
use serde_json::{Map, Value as Json, json};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// An action argument as the agent hands it over: an integer if it reads as
/// one, else text (an `@` id is turned into an entity by `do_action`).
fn arg_value(arg: &str) -> Value {
    let digits = arg.trim_start_matches('-');
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        if let Ok(n) = arg.parse::<i64>() {
            return Value::Int(n);
        }
    }
    Value::str(arg)
}

/// Masks the engine's error wording, as `harness_fixtures.mask_errors` does:
/// the runtime's error messages are free text and conformance compares error
/// kinds (`docs/conformance.md`). `[game error] <message>` keeps a trailing
/// ` (error)`.
fn mask_errors(value: &mut Json) {
    const TAG: &str = "[game error] ";
    match value {
        Json::String(s) if s.contains(TAG) => {
            let mut out = String::new();
            let mut rest = s.as_str();
            while let Some(i) = rest.find(TAG) {
                out.push_str(&rest[..i]);
                out.push_str(TAG);
                out.push_str("<message>");
                let after = &rest[i + TAG.len()..];
                let line_end = after.find('\n').unwrap_or(after.len());
                if after[..line_end].ends_with(" (error)") {
                    out.push_str(" (error)");
                }
                rest = &after[line_end..];
            }
            out.push_str(rest);
            *s = out;
        }
        Json::Array(items) => items.iter_mut().for_each(mask_errors),
        Json::Object(map) => map.values_mut().for_each(mask_errors),
        _ => {}
    }
}

/// What a played step is compared on, with a count of what was compared.
struct Report {
    mismatches: Vec<String>,
    outputs: u64,
}

impl Report {
    fn check(&mut self, at: &str, field: &str, expected: &Json, actual: &Json) {
        self.outputs += 1;
        if expected != actual {
            self.mismatches.push(format!(
                "{at}: {field} differs\n  python: {}\n  rust:   {}",
                clip(expected),
                clip(actual)
            ));
        }
    }
}

fn clip(v: &Json) -> String {
    let text = v.to_string();
    if text.chars().count() > 600 {
        format!("{}...", text.chars().take(600).collect::<String>())
    } else {
        text
    }
}

struct Player<'a> {
    rt: Runtime,
    kg: KnowledgeGraph,
    game_dir: &'a Path,
}

impl Player<'_> {
    fn state(&mut self) -> GameState {
        game_state(&mut self.rt).expect("game_state")
    }

    /// The knowledge-graph queries `harness_fixtures.kg_outputs` asks.
    fn knowledge(&self, state: &GameState, full: bool) -> Json {
        let kg = &self.kg;
        let first_word = state.room_name.split_whitespace().next().unwrap_or("x");
        let mut out = Map::new();
        out.insert("map".into(), json!(kg.map_summary()));
        out.insert("entities".into(), json!(kg.entities_summary()));
        out.insert("history".into(), json!(kg.history(None, None, 20)));
        out.insert("recall_room".into(), json!(kg.recall(&state.room)));
        out.insert(
            "history_room".into(),
            json!(kg.history(None, Some(&state.room), 20)),
        );
        out.insert("search_room".into(), json!(kg.search(first_word)));
        out.insert("search_the".into(), json!(kg.search("the")));
        let shown: Vec<&str> = state
            .visible_objects
            .iter()
            .take(2)
            .chain(state.inventory.iter().take(1))
            .map(|o| o.id.as_str())
            .collect();
        let recalled: Map<String, Json> = shown
            .iter()
            .map(|id| ((*id).to_owned(), json!(kg.recall(id))))
            .collect();
        out.insert("recall_entities".into(), Json::Object(recalled));
        if full {
            let nodes: Vec<&String> = kg.nodes.keys().collect();
            let rooms: Vec<&String> = kg
                .nodes
                .iter()
                .filter(|(_, n)| n.kind == gnusto::NodeKind::Room)
                .map(|(id, _)| id)
                .collect();
            out.insert(
                "recall_all".into(),
                Json::Object(
                    nodes
                        .iter()
                        .map(|n| ((*n).clone(), json!(kg.recall(n))))
                        .collect(),
                ),
            );
            out.insert(
                "history_all".into(),
                Json::Object(
                    nodes
                        .iter()
                        .map(|n| ((*n).clone(), json!(kg.history(Some(n), None, 20))))
                        .collect(),
                ),
            );
            out.insert(
                "history_rooms".into(),
                Json::Object(
                    rooms
                        .iter()
                        .map(|n| ((*n).clone(), json!(kg.history(None, Some(n), 20))))
                        .collect(),
                ),
            );
            let words = ["key", "door", "you", "turn", "@", "xyzzy-no-match"];
            out.insert(
                "search_all".into(),
                Json::Object(
                    words
                        .iter()
                        .map(|w| ((*w).to_owned(), json!(kg.search(w))))
                        .collect(),
                ),
            );
            out.insert("recall_unknown".into(), json!(kg.recall("@nothing-here")));
        }
        Json::Object(out)
    }

    /// Observes the state after a step, as `harness_fixtures.observe` does.
    fn observe(
        &mut self,
        command: Option<&str>,
        action: Option<(&str, &str)>,
        blocks: &[gnusto::ContentBlock],
        full: bool,
    ) -> Map<String, Json> {
        let state = self.state();
        let room = build_room_block(&state, &mut self.rt, Some(self.game_dir));
        let scene = build_scene_context(&state, &mut self.rt, Some(self.game_dir));
        let (actions, results): (Vec<String>, Vec<String>) = match action {
            Some((summary, result)) => (vec![summary.to_owned()], vec![result.to_owned()]),
            None => (Vec::new(), Vec::new()),
        };
        self.kg
            .observe_turn(&state, command, &actions, &results, blocks);
        let mut out = Map::new();
        out.insert("state".into(), serde_json::to_value(&state).unwrap());
        out.insert("context".into(), json!(state.to_context_string()));
        out.insert(
            "room_block".into(),
            serde_json::to_value(gnusto::ContentBlock::RoomEnter(room)).unwrap(),
        );
        out.insert("scene".into(), serde_json::to_value(&scene).unwrap());
        out.insert("knowledge".into(), self.knowledge(&state, full));
        out
    }

    /// Plays one step. Returns the actual outputs, if the step has any.
    fn play(&mut self, step: &Json, full: bool) -> Option<Map<String, Json>> {
        let text = |key: &str| step[key].as_str().unwrap_or_default().to_owned();
        match step["op"].as_str().unwrap() {
            "effect" => {
                let names = self.rt.interp().names_mut();
                let form = grue_syntax::parse(&text("form"), names).expect("form reads");
                let applied = self
                    .rt
                    .interp()
                    .eval(&form, &None)
                    .and_then(|built| self.rt.apply_setup(&built));
                assert_eq!(
                    applied.is_err(),
                    step["error"].as_bool().unwrap(),
                    "setup {}: {applied:?}",
                    text("form")
                );
                None
            }
            "observe" => Some(self.observe(None, None, &[], full)),
            "look" => {
                let state = self.state();
                let room = build_room_block(&state, &mut self.rt, Some(self.game_dir));
                let blocks = vec![gnusto::ContentBlock::RoomEnter(room)];
                let mut out = self.observe(
                    Some(&text("command")),
                    Some((&text("summary"), "You look around.")),
                    &blocks,
                    full,
                );
                out.insert("blocks".into(), serde_json::to_value(&blocks).unwrap());
                Some(out)
            }
            op => {
                let mut focus_for: Option<(String, String)> = None;
                let (primary, is_go) = match op {
                    "do" => {
                        let args = step["args"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|a| arg_value(a.as_str().unwrap()))
                            .collect();
                        focus_for = Some((text("verb"), text("target")));
                        (
                            Some(self.rt.do_action(&text("target"), &text("verb"), args)),
                            false,
                        )
                    }
                    "go" => (
                        Some(self.rt.do_action(
                            "_movement",
                            "go",
                            vec![Value::str(&text("direction"))],
                        )),
                        true,
                    ),
                    "wait" => (None, false),
                    other => panic!("unknown op {other}"),
                };
                let events = self.rt.process_events();
                let mut steps: Vec<Step> = Vec::new();
                if let Some(result) = &primary {
                    steps.push(if is_go {
                        Step::from_go(result)
                    } else {
                        Step::from_do(result)
                    });
                }
                steps.extend(events.iter().map(Step::event));

                let state = self.state();
                let focus = focus_for.and_then(|(verb, target)| {
                    focus_entity_for(
                        &verb,
                        Some(&target),
                        &state,
                        &mut self.rt,
                        Some(self.game_dir),
                    )
                });
                let blocks = blocks_from_results(&steps, self.rt.names(), focus.as_deref());
                let result = result_text(&steps, self.rt.names());
                let mut out = self.observe(
                    Some(&text("command")),
                    Some((&text("summary"), &result)),
                    &blocks,
                    full,
                );
                out.insert("blocks".into(), serde_json::to_value(&blocks).unwrap());
                out.insert("text".into(), json!(blocks_to_text(&blocks)));
                out.insert("result_text".into(), json!(result));
                Some(out)
            }
        }
    }
}

/// Replays `<game>.json`; returns (scenarios, steps, outputs).
fn replay(fixture: &Path) -> (u64, u64, u64) {
    let doc: Json = serde_json::from_str(&std::fs::read_to_string(fixture).unwrap()).unwrap();
    let game_path = repo_root().join(doc["game"].as_str().unwrap());
    let world = grue::load_dir(&game_path).expect("game loads");
    let game = Rc::new(Game::new(world).expect("game compiles"));
    let mut report = Report {
        mismatches: Vec::new(),
        outputs: 0,
    };
    let (mut scenarios, mut steps) = (0, 0);
    for scenario in doc["scenarios"].as_array().unwrap() {
        scenarios += 1;
        let name = scenario["name"].as_str().unwrap();
        let mut player = Player {
            rt: Runtime::new(Rc::clone(&game)).unwrap(),
            kg: KnowledgeGraph::new(),
            game_dir: &game_path,
        };
        for (i, step) in scenario["steps"].as_array().unwrap().iter().enumerate() {
            steps += 1;
            let full = step["expect"]["knowledge"]["recall_all"].is_object();
            let actual = player.play(step, full).map(|map| {
                let mut json = Json::Object(map);
                mask_errors(&mut json);
                match json {
                    Json::Object(map) => map,
                    _ => unreachable!(),
                }
            });
            let at = format!("{} / {name} / step {i} ({})", doc["game"], step["op"]);
            match (step.get("expect"), actual) {
                (Some(expected), Some(actual)) => {
                    let expected = expected.as_object().unwrap();
                    assert_eq!(
                        expected.keys().collect::<Vec<_>>(),
                        {
                            let mut k: Vec<_> = actual.keys().collect();
                            k.sort();
                            k
                        },
                        "{at}: the compared fields"
                    );
                    for (field, want) in expected {
                        if field == "knowledge" {
                            for (key, want) in want.as_object().unwrap() {
                                report.check(
                                    &at,
                                    &format!("knowledge.{key}"),
                                    want,
                                    &actual[field][key],
                                );
                            }
                        } else {
                            report.check(&at, field, want, &actual[field]);
                        }
                    }
                }
                (None, None) => {}
                (expected, actual) => panic!(
                    "{at}: fixture has expectation {} but the replay produced {}",
                    expected.is_some(),
                    actual.is_some()
                ),
            }
        }
    }
    assert!(
        report.mismatches.is_empty(),
        "{} of {} outputs differ; the first:\n{}",
        report.mismatches.len(),
        report.outputs,
        report
            .mismatches
            .iter()
            .take(8)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert_eq!(
        report.outputs,
        doc["outputs"].as_u64().unwrap(),
        "output count differs from Python's"
    );
    (scenarios, steps, report.outputs)
}

#[test]
fn every_game_matches_python() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut fixtures: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|_| panic!("no fixtures: run scripts/harness_fixtures.py"))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    fixtures.sort();
    assert!(
        !fixtures.is_empty(),
        "no fixtures: run scripts/harness_fixtures.py"
    );
    for fixture in fixtures {
        let (scenarios, steps, outputs) = replay(&fixture);
        let name = fixture.file_stem().unwrap().to_string_lossy();
        println!("{name}: {scenarios} scenarios, {steps} steps, {outputs} outputs identical");
    }
}
