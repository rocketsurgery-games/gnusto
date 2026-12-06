//! Python-vs-Rust conformance of the agent loop: replays the sessions of
//! `scripts/agent_fixtures.py` through the Rust [`GameSession`] on the real
//! runtime.
//!
//! Python played multi-turn sessions of every game with only the model stubbed,
//! and recorded each model call (the request, and the scripted reply), each
//! `on_blocks` call, what `process_input` returned, and the session's memory.
//! Here a scripted model answers every request with the recorded reply, *after
//! requiring the request to equal Python's* (system prompt, every message,
//! sampling, response format), so the two loops agree on which calls are made,
//! in what order, with what words in them, and on what the player is shown.
//!
//! Engine error wording is masked on both sides (`docs/conformance.md`), and a
//! message with no text is compared as `(no output)`, which is what the Rust
//! side sends instead of an empty string (see `gnusto::EMPTY_MESSAGE`).
//!
//! The fixtures (`tests/session-fixtures/<game>.json`, gitignored) are written
//! by `scripts/agent_fixtures.py`, which `scripts/check` runs first.

mod common;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use common::{Call, Scripted, knowledge_outputs, mask_errors};
use gnusto::{
    ContentBlock, EMPTY_MESSAGE, GameSession, Llm, Llms, RuntimeEngine, agent_response_schema,
};
use grue::{Game, Runtime};
use lm::{Format, Part, Request};
use serde_json::{Value as Json, json};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// What a replay compared.
#[derive(Default)]
struct Counts {
    sessions: u64,
    commands: u64,
    prompts: u64,
    outputs: u64,
    mismatches: Vec<String>,
}

impl Counts {
    fn check(&mut self, at: &str, field: &str, expected: &Json, actual: &Json) {
        self.outputs += 1;
        if expected != actual {
            self.mismatches.push(format!(
                "{at}: {field} differs{}",
                first_difference(&expected.to_string(), &actual.to_string())
            ));
        }
    }
}

/// Where two renderings first differ, with a little context either side.
fn first_difference(python: &str, rust: &str) -> String {
    let (p, r): (Vec<char>, Vec<char>) = (python.chars().collect(), rust.chars().collect());
    let at = p.iter().zip(&r).take_while(|(a, b)| a == b).count();
    let window = |c: &[char]| {
        c[at.saturating_sub(120)..(at + 120).min(c.len())]
            .iter()
            .collect::<String>()
    };
    format!(
        "\n  at char {at} of {} (python) / {} (rust)\n  python: ...{}...\n  rust:   ...{}...",
        p.len(),
        r.len(),
        window(&p),
        window(&r)
    )
}

/// A request as Python's `litellm.completion` saw it, masked.
fn view(schema: Json) -> impl Fn(&Request) -> Json + Send + Sync + 'static {
    move |request: &Request| {
        let mut messages = vec![json!({"role": "system", "content": request.system})];
        for m in &request.messages {
            let [Part::Text { text }] = &m.parts[..] else {
                panic!("a message of one text part")
            };
            messages.push(json!({"role": m.role, "content": text}));
        }
        let format = match &request.format {
            Format::Text => "text".to_owned(),
            Format::Json => "json_object".to_owned(),
            Format::Schema { name, schema: s } if *s == schema => format!("schema:{name}"),
            Format::Schema { name, .. } => format!("schema:{name} (not the Python schema)"),
            other => panic!("unexpected format {other:?}"),
        };
        let mut out = json!({
            "messages": messages,
            "temperature": request.temperature.unwrap().to_string(),
            "max_tokens": request.max_tokens.unwrap(),
            "format": format,
        });
        mask_errors(&mut out);
        out
    }
}

/// The recorded calls, as scripted exchanges: Python's request is what the
/// Rust request must equal.
fn calls(event: &Json) -> Vec<Call> {
    event["calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| {
            let mut expect = call["request"].clone();
            for m in expect["messages"].as_array_mut().unwrap() {
                if m["content"] == "" {
                    m["content"] = json!(EMPTY_MESSAGE);
                }
            }
            let reply = &call["reply"];
            Call {
                expect: Some(expect),
                reply: match reply.get("text") {
                    Some(text) => Ok(text.as_str().unwrap().to_owned()),
                    None => Err(reply["error"].as_str().unwrap().to_owned()),
                },
            }
        })
        .collect()
}

/// Applies a setup effect, as the harness fixtures do.
fn apply_setup(rt: &mut Runtime, form: &str) {
    let names = rt.interp().names_mut();
    let form = grue_syntax::parse(form, names).expect("form reads");
    rt.interp()
        .eval(&form, &None)
        .and_then(|built| rt.apply_setup(&built))
        .expect("setup applies");
}

fn replay(fixture: &Path) -> Counts {
    let doc: Json = serde_json::from_str(&std::fs::read_to_string(fixture).unwrap()).unwrap();
    let game_path = repo_root().join(doc["game"].as_str().unwrap());
    let world = grue::load_dir(&game_path).expect("game loads");
    let game = Rc::new(Game::new(world).expect("game compiles"));
    let mut counts = Counts::default();
    assert_eq!(
        agent_response_schema(),
        doc["schema"],
        "the response schema is Python's"
    );

    // The same text, key order included: the model fills a schema in the order
    // it lists its properties (`gnusto-7107`).
    assert_eq!(
        serde_json::to_string(&agent_response_schema()).unwrap(),
        doc["schema_text"].as_str().unwrap(),
        "the response schema's key order is Python's"
    );

    for session in doc["sessions"].as_array().unwrap() {
        counts.sessions += 1;
        let name = format!("{} / {}", doc["game"], session["name"]);
        let local = session["local"].as_bool().unwrap();
        let script = Scripted::viewing(view(agent_response_schema()));
        let llms = Llms {
            interpret: script.llm(local),
            summarize: script.llm(local),
            hint: Llm::new(Box::new(script.clone()), Some(0.8), 512, false),
        };
        let rt = Runtime::new(Rc::clone(&game)).unwrap();
        let engine = RuntimeEngine::new(rt, Some(game_path.clone()));
        let mut sess = GameSession::new(engine, llms).expect("session starts");

        for (i, event) in session["events"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} / event {i}");
            if let Some(forms) = event.get("setup") {
                // After the session started: the initial turn was observed
                // before the setup, as in Python.
                for form in forms.as_array().unwrap() {
                    apply_setup(&mut sess.engine.runtime, form.as_str().unwrap());
                }
                continue;
            }
            script.queue(calls(event));
            let seen_before = script.seen().len();

            if let Some(expected) = event.get("hint") {
                let text = sess.hint().expect("hint");
                counts.check(&at, "hint", expected, &json!([text]));
            } else {
                counts.commands += 1;
                let mut shown: Vec<Json> = Vec::new();
                let turn = sess
                    .process_input(
                        event["command"].as_str().unwrap(),
                        event["max_iterations"].as_u64().unwrap() as usize,
                        &mut |blocks: &[ContentBlock]| {
                            shown.push(serde_json::to_value(blocks).unwrap());
                        },
                    )
                    .expect("command runs");
                let state = gnusto::Engine::state(&mut sess.engine).unwrap();
                let last = sess.turn_history.last().map(|t| {
                    json!({
                        "room": t.room,
                        "player_command": t.player_command,
                        "actions": t.actions,
                        "results": t.results,
                        "narrative": t.narrative,
                    })
                });
                let full = event["knowledge"]["recall_all"].is_object();
                let mut actual = json!({
                    "blocks": shown,
                    "text": turn.text,
                    "results": turn.results,
                    "last_turn": last,
                    "history_len": sess.turn_history.len(),
                    "summaries": sess.summaries,
                    "context": state.to_context_string(),
                    "knowledge": knowledge_outputs(&sess.knowledge, &state, full),
                });
                mask_errors(&mut actual);
                for field in [
                    "blocks",
                    "text",
                    "results",
                    "last_turn",
                    "history_len",
                    "summaries",
                    "context",
                ] {
                    counts.check(&at, field, &event[field], &actual[field]);
                }
                for (key, want) in event["knowledge"].as_object().unwrap() {
                    counts.check(
                        &at,
                        &format!("knowledge.{key}"),
                        want,
                        &actual["knowledge"][key],
                    );
                }
            }

            // Every recorded call was made, and nothing else was asked.
            let made = script.seen().len() - seen_before;
            let recorded = event["calls"].as_array().unwrap().len();
            counts.check(&at, "model calls", &json!(recorded), &json!(made));
            for problem in script.problems() {
                counts.mismatches.push(format!("{at}: {problem}"));
            }
            if script.problems().is_empty() {
                counts.prompts += recorded as u64;
            }
            // A mismatch above has been reported; do not let it cascade.
            if !script.problems().is_empty() || made != recorded {
                break;
            }
        }
        assert!(
            counts.mismatches.is_empty(),
            "{} of {} outputs differ; the first:\n{}",
            counts.mismatches.len(),
            counts.outputs,
            counts
                .mismatches
                .iter()
                .take(6)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    counts
}

#[test]
fn every_game_matches_python() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/session-fixtures");
    let mut fixtures: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|_| panic!("no fixtures: run scripts/agent_fixtures.py"))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    fixtures.sort();
    assert!(
        !fixtures.is_empty(),
        "no fixtures: run scripts/agent_fixtures.py"
    );
    for fixture in fixtures {
        let counts = replay(&fixture);
        let doc: Json = serde_json::from_str(&std::fs::read_to_string(&fixture).unwrap()).unwrap();
        assert_eq!(
            json!({"sessions": counts.sessions, "commands": counts.commands, "prompts": counts.prompts}),
            doc["counts"],
            "counts differ from Python's"
        );
        println!(
            "{}: {} sessions, {} commands, {} prompts and {} outputs identical",
            fixture.file_stem().unwrap().to_string_lossy(),
            counts.sessions,
            counts.commands,
            counts.prompts,
            counts.outputs
        );
    }
}
