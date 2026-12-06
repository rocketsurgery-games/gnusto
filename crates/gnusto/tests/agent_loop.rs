//! The parse-only sense-act loop (`gnusto-ntr.31`): a port of
//! `tests/gnusto/test_parse_only_loop.py`.
//!
//! Parse-only used to be one-shot: it ran the model's whole batch blindly and
//! stopped after one iteration. It now runs a text-free loop that
//! short-circuits a batch on the first block, feeds results back, and goes on
//! toward the request under three bounds: `needs_player_input`, a
//! repeated-block guard, and `max_iterations`. These tests drive
//! `process_input` with a scripted model and a scripted engine, so the control
//! flow is deterministic. (`tests/sessions.rs` runs the loop against the real
//! runtime, diffed with Python.)

mod common;

use common::{Call, Scripted};
use gnusto::{
    Action, Command, ContentBlock, EndState, Engine, Executed, GameSession, GameState, Llm, Llms,
    Tool, agent_response_schema, summarize_action,
};
use grue::GrueError;
use serde_json::{Value, json};

/// A game that runs no rules: every command succeeds, or blocks if its verb is
/// listed, and says what it was told to.
#[derive(Default)]
struct Fake {
    executed: Vec<String>,
    blocked_verbs: Vec<String>,
    /// What every command prints (Python's stubbed `_blocks_from_results`).
    blocks: Vec<ContentBlock>,
    /// A fatal event: the first command kills the player.
    deadly: bool,
    end: Option<EndState>,
    looks: usize,
}

impl Engine for Fake {
    fn state(&mut self) -> Result<GameState, GrueError> {
        Ok(GameState {
            room: "@room".into(),
            ..GameState::default()
        })
    }

    fn end_state(&mut self) -> Option<EndState> {
        self.end
    }

    fn execute(&mut self, command: &Command) -> Result<Executed, GrueError> {
        let verb = match command {
            Command::Do { verb, .. } => verb.clone(),
            Command::Go(direction) => format!("go {direction}"),
            Command::Wait => "wait".to_owned(),
        };
        self.executed.push(verb.clone());
        if self.deadly {
            self.end = Some(EndState::Dead);
        }
        let blocked = self.blocked_verbs.contains(&verb);
        Ok(Executed {
            text: format!("{verb} {}", if blocked { "blocked" } else { "ok" }),
            blocks: self.blocks.clone(),
            blocked,
            details: String::new(),
        })
    }

    fn room_block(&mut self) -> Result<ContentBlock, GrueError> {
        self.looks += 1;
        Ok(ContentBlock::narrate("(the room)"))
    }
}

fn act(verb: &str) -> Value {
    json!({"tool": "do_action", "target": "@pc", "verb": verb})
}

fn resp(verbs: &[&str], needs_player_input: bool) -> String {
    json!({
        "actions": verbs.iter().map(|v| act(v)).collect::<Vec<_>>(),
        "needs_player_input": needs_player_input,
    })
    .to_string()
}

fn wait_resp(needs_player_input: bool) -> String {
    // A real wait TOOL (not a do_action verb'd "wait").
    json!({"actions": [{"tool": "wait", "verb": "wait"}], "needs_player_input": needs_player_input})
        .to_string()
}

/// A parse-only session with a scripted model and a scripted engine.
fn session(replies: &[String], blocked_verbs: &[&str]) -> (GameSession<Fake>, Scripted) {
    let script = Scripted::new();
    script.queue(replies.iter().map(|r| Call::say(r)));
    let engine = Fake {
        blocked_verbs: blocked_verbs.iter().map(|v| (*v).to_owned()).collect(),
        ..Fake::default()
    };
    let session = GameSession::new(engine, script.llms()).unwrap();
    (session, script)
}

fn run(session: &mut GameSession<Fake>, input: &str, max: usize) -> Vec<ContentBlock> {
    let mut shown = Vec::new();
    session
        .process_input(input, max, &mut |blocks| shown.extend_from_slice(blocks))
        .unwrap();
    shown
}

#[test]
fn death_midturn_ends_the_game() {
    // A fatal event leaves the player dead; the loop must stop and present the
    // game-over banner rather than letting a corpse keep acting
    // (`gnusto-0bf7.9`).
    let (mut s, script) = session(&[resp(&["wait"], false), resp(&["look"], false)], &[]);
    s.engine.deadly = true;
    let shown = run(&mut s, "wait", 10);

    assert_eq!(s.engine.executed, ["wait"]); // the fatal action ran, nothing after
    assert_eq!(script.seen().len(), 1); // the loop did not continue
    assert!(
        shown
            .iter()
            .any(|b| b.text().is_some_and(|t| t.contains("You have died")))
    );
}

#[test]
fn death_in_the_middle_of_a_batch_skips_the_rest() {
    let (mut s, script) = session(&[resp(&["a", "b", "c"], false)], &[]);
    s.engine.deadly = true;
    run(&mut s, "do three things", 10);
    assert_eq!(s.engine.executed, ["a"]);
    assert_eq!(script.seen().len(), 1);
}

#[test]
fn commands_are_refused_after_game_over() {
    // Once the game has ended (here: already won), further commands are
    // refused without a model call or any action (`gnusto-0bf7.9`).
    let (mut s, script) = session(&[resp(&["look"], false)], &[]);
    s.engine.end = Some(EndState::Won);
    let shown = run(&mut s, "look", 10);

    assert!(s.engine.executed.is_empty());
    assert!(script.seen().is_empty());
    assert!(
        shown
            .iter()
            .any(|b| b.text().is_some_and(|t| t.contains("You have won")))
    );
}

#[test]
fn short_circuit_stops_batch_at_first_block() {
    // One speculative batch: sit-at ok, login blocked, password should NOT run.
    let (mut s, _) = session(
        &[
            resp(&["sit-at", "login", "password"], false),
            resp(&[], true), // nothing left -> stop
        ],
        &["login"],
    );
    run(&mut s, "sit and log in", 10);
    assert_eq!(s.engine.executed, ["sit-at", "login"]); // password never ran
}

#[test]
fn needs_player_input_stops_after_executing() {
    let (mut s, script) = session(&[resp(&["look"], true)], &[]);
    run(&mut s, "look", 10);
    assert_eq!(s.engine.executed, ["look"]);
    assert_eq!(script.seen().len(), 1);
}

#[test]
fn continuation_runs_multiple_steps_to_completion() {
    // The engine feeds back after each step; the model drives power-on, login,
    // password.
    let (mut s, script) = session(
        &[
            resp(&["turn-on"], false),
            resp(&["login"], false),
            resp(&["password"], true),
        ],
        &[],
    );
    run(&mut s, "log in", 10);
    assert_eq!(s.engine.executed, ["turn-on", "login", "password"]);
    assert_eq!(script.seen().len(), 3);
}

#[test]
fn repeated_block_guard_stops_banging() {
    // The model keeps retrying the same blocked action; the guard stops it
    // after the repeat.
    let (mut s, script) = session(
        &[
            resp(&["login"], false),
            resp(&["login"], false),
            resp(&["login"], false),
        ],
        &["login"],
    );
    run(&mut s, "log in", 10);
    assert_eq!(s.engine.executed, ["login", "login"]); // first records, second repeats -> stop
    assert_eq!(script.seen().len(), 2);
}

#[test]
fn max_iterations_bounds_the_loop() {
    // A model that never yields would loop forever without the hard cap.
    let replies: Vec<String> = (0..10).map(|_| resp(&["wait"], false)).collect();
    let (mut s, script) = session(&replies, &[]);
    run(&mut s, "wait around", 3);
    assert_eq!(s.engine.executed, ["wait", "wait", "wait"]);
    assert_eq!(script.seen().len(), 3);
}

#[test]
fn idle_wait_is_single_turn_with_beat() {
    // A wait the engine says nothing about stops after ONE turn
    // (`gnusto-0bf7.2`) even though the model left needs_player_input=false,
    // and still emits a minimal beat so the turn is not blank
    // (`gnusto-0bf7.1`).
    let replies: Vec<String> = (0..5).map(|_| wait_resp(false)).collect();
    let (mut s, script) = session(&replies, &[]);
    let shown = run(&mut s, "wait", 10);
    assert_eq!(s.engine.executed.len(), 1); // did not auto-repeat
    assert_eq!(script.seen().len(), 1);
    assert!(shown.iter().any(|b| b.text() == Some("Time passes.")));
}

#[test]
fn bare_wait_stops_even_when_events_fire() {
    // A bare "wait" (no until/for qualifier) is a single turn even when the
    // turn produces incidental event narration; otherwise it overshoots timed
    // windows like the endgame throw (`gnusto-f0b8`).
    let replies: Vec<String> = (0..5).map(|_| wait_resp(false)).collect();
    let (mut s, script) = session(&replies, &[]);
    s.engine.blocks = vec![ContentBlock::narrate("Something dramatic happens.")];
    run(&mut s, "wait", 10);
    assert_eq!(s.engine.executed.len(), 1);
    assert_eq!(script.seen().len(), 1);
}

#[test]
fn wait_with_engine_text_keeps_going() {
    // Waiting FOR a condition keeps going: those turns DO produce engine text
    // (an elevator in transit), so the idle guard never trips and the loop
    // runs until the model yields (`gnusto-0bf7.2`).
    let (mut s, _) = session(&[wait_resp(false), wait_resp(false), wait_resp(true)], &[]);
    s.engine.blocks = vec![ContentBlock::narrate("The elevator descends.")];
    run(&mut s, "wait for the elevator", 10);
    assert_eq!(s.engine.executed.len(), 3);
}

// --- beyond the Python tests ---------------------------------------------------

#[test]
fn look_shows_the_room_and_ends_the_command() {
    let replies = [json!({"actions": [{"tool": "look"}], "needs_player_input": false}).to_string()];
    let (mut s, script) = session(&replies, &[]);
    let shown = run(&mut s, "look around", 10);
    assert_eq!(s.engine.looks, 1);
    assert!(s.engine.executed.is_empty()); // a look is not a game action
    assert_eq!(script.seen().len(), 1);
    assert_eq!(shown, [ContentBlock::narrate("(the room)")]);
    assert_eq!(s.turn_history[0].actions, ["look"]);
    assert_eq!(s.turn_history[0].results, ["You look around."]);
}

#[test]
fn examine_aimed_at_the_room_is_a_look() {
    let reply = |target: Value| {
        json!({"actions": [{"tool": "do_action", "target": target, "verb": "Examine"}],
               "needs_player_input": true})
        .to_string()
    };
    let (mut s, _) = session(
        &[
            reply(json!("@room")),
            reply(json!(null)),
            reply(json!("@pc")),
        ],
        &[],
    );
    run(&mut s, "look", 10);
    run(&mut s, "look", 10);
    run(&mut s, "examine pc", 10);
    assert_eq!(s.engine.looks, 2);
    assert_eq!(s.engine.executed, ["Examine"]);
}

#[test]
fn a_model_error_is_shown_and_records_no_turn() {
    let script = Scripted::new();
    script.queue([Call {
        expect: None,
        reply: Err("boom".into()),
    }]);
    let mut s = GameSession::new(Fake::default(), script.llms()).unwrap();
    let mut shown = Vec::new();
    let turn = s
        .process_input("look", 10, &mut |b| shown.extend_from_slice(b))
        .unwrap();
    assert!(turn.text.starts_with("[LLM error: "), "{}", turn.text);
    assert!(turn.text.contains("boom"));
    assert!(turn.text.ends_with(". Please try again.]"));
    assert!(matches!(
        &shown[..],
        [ContentBlock::System {
            level: gnusto::Level::Error,
            ..
        }]
    ));
    assert!(s.turn_history.is_empty());
}

#[test]
fn a_garbled_reply_is_an_empty_turn() {
    let (mut s, script) = session(&["I would like to go north.".into()], &[]);
    let shown = run(&mut s, "north", 10);
    assert!(shown.is_empty());
    assert_eq!(script.seen().len(), 1);
    assert_eq!(s.turn_history.len(), 1);
    assert!(s.turn_history[0].actions.is_empty());
}

#[test]
fn knowledge_queries_and_unknown_tools_answer_without_the_game() {
    let reply = json!({"actions": [
        {"tool": "map"}, {"tool": "search", "target": "key"}, {"tool": "dance"}
    ], "needs_player_input": true})
    .to_string();
    let (mut s, _) = session(&[reply], &[]);
    let turn = s.process_input("what do I know", 10, &mut |_| {}).unwrap();
    assert!(s.engine.executed.is_empty());
    assert_eq!(turn.results.len(), 3);
    assert_eq!(turn.results[2], "Unknown action: dance");
    assert_eq!(
        s.turn_history[0].actions,
        ["map", "search key", "dance(...)"]
    );
}

#[test]
fn the_conversation_grows_by_the_assistant_echo_and_the_engine_results() {
    let (mut s, script) = session(&[resp(&["turn-on"], false), resp(&[], true)], &[]);
    run(&mut s, "log in", 10);
    let seen = script.seen();
    assert_eq!(seen.len(), 2);
    let texts = |r: &lm::Request| -> Vec<String> {
        r.messages
            .iter()
            .map(|m| match &m.parts[0] {
                lm::Part::Text { text } => text.clone(),
                lm::Part::Image { .. } => unreachable!(),
            })
            .collect()
    };
    let second = texts(&seen[1]);
    assert_eq!(second.len(), 3);
    assert_eq!(
        second[1],
        r#"{"actions": [{"tool": "do_action", "target": "@pc", "verb": "turn-on", "args": [], "direction": null}], "needs_player_input": false}"#
    );
    assert!(second[2].starts_with("Engine results:\n- turn-on ok\n\n[Updated game state:]\n"));
    assert!(second[2].ends_with("Do not narrate."));
}

#[test]
fn old_turns_are_summarized_by_the_model_then_by_a_fallback() {
    // 25 actions are kept; the 26th triggers a summary of the oldest turns up
    // to 10 actions.
    let script = Scripted::new();
    for n in 0..27 {
        script.queue([Call::say(&resp(&["x"], true))]);
        if n == 25 {
            // The 26th turn is followed by the summary call.
            script.queue([Call::say("  You found a thing.  ")]);
        }
    }
    let mut s = GameSession::new(Fake::default(), script.llms()).unwrap();
    for n in 0..26 {
        run(&mut s, &format!("turn {n}"), 10);
        let expect = if n < 25 { 0 } else { 1 };
        assert_eq!(s.summaries.len(), expect, "after turn {n}");
    }
    assert_eq!(s.summaries, ["You found a thing."]);
    assert_eq!(s.turn_history.len(), 16);
    assert_eq!(s.turn_history[0].player_command, "turn 10");
    // The next prompt carries it as the story so far.
    run(&mut s, "turn 26", 10);
    let seen = script.seen();
    let last = &seen[seen.len() - 1];
    assert!(
        matches!(&last.messages[0].parts[0], lm::Part::Text { text } if text == "[Story so far:]\nYou found a thing.")
    );
}

#[test]
fn a_failed_summary_falls_back_to_the_commands() {
    let script = Scripted::new();
    for n in 0..26 {
        script.queue([Call::say(&resp(&["x"], true))]);
        if n == 25 {
            script.queue([Call {
                expect: None,
                reply: Err("down".into()),
            }]);
        }
    }
    let mut s = GameSession::new(Fake::default(), script.llms()).unwrap();
    for n in 0..26 {
        run(&mut s, &format!("c{n}"), 10);
    }
    assert_eq!(s.summaries.len(), 1);
    assert!(s.summaries[0].starts_with("(Summary unavailable: [@room] c0; [@room] c1; "));
    assert!(s.summaries[0].ends_with("; [@room] c9)"));
}

#[test]
fn actions_are_summarized_as_python_writes_them() {
    let a = Action::do_action("@box", "open", &[]);
    assert_eq!(summarize_action(&a), "open @box");
    assert_eq!(
        summarize_action(&Action::do_action("@door", "unlock", &["@key", "3"])),
        "unlock @door with @key, 3"
    );
    assert_eq!(summarize_action(&Action::go("north")), "go north");
    assert_eq!(summarize_action(&Action::wait()), "wait");
    assert_eq!(summarize_action(&Action::look()), "look(...)");
    let mut recall = Action::wait();
    recall.tool = Tool::Recall;
    assert_eq!(summarize_action(&recall), "recall");
    recall.target = Some("@key".into());
    assert_eq!(summarize_action(&recall), "recall @key");
}

// --- the model's side ----------------------------------------------------------

#[test]
fn every_schema_object_sets_additional_properties_and_no_enum_is_nullable() {
    // Anthropic's strict mode rejects both (`test_llm_schema.py`,
    // `gnusto-ntr.30`).
    fn walk(node: &Value, visit: &mut dyn FnMut(&serde_json::Map<String, Value>)) {
        match node {
            Value::Object(map) => {
                visit(map);
                map.values().for_each(|v| walk(v, visit));
            }
            Value::Array(items) => items.iter().for_each(|v| walk(v, visit)),
            _ => {}
        }
    }
    let mut objects = 0;
    let mut enums = 0;
    walk(&agent_response_schema(), &mut |node| {
        if node.get("type") == Some(&json!("object")) {
            objects += 1;
            assert!(node.contains_key("additionalProperties"), "{node:?}");
        }
        if let Some(values) = node.get("enum") {
            enums += 1;
            assert_eq!(node.get("type"), Some(&json!("string")), "{node:?}");
            assert!(!values.as_array().unwrap().contains(&Value::Null));
        }
    });
    assert_eq!((objects, enums), (3, 4));
}

#[test]
fn schema_properties_keep_the_order_the_model_fills_them_in() {
    // Gemini fills a schema in its listed order and drops the optional
    // properties it reaches late: sorted (`args, direction, target, tool,
    // verb`) it left out `target`, and "take the key" failed (`gnusto-7107`).
    let schema = agent_response_schema();
    let keys = |v: &Value| -> Vec<String> {
        v["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    };
    assert_eq!(keys(&schema), ["actions", "blocks", "needs_player_input"]);
    assert_eq!(
        keys(&schema["properties"]["actions"]["items"]),
        ["tool", "target", "verb", "args", "direction"]
    );
    assert_eq!(
        keys(&schema["properties"]["blocks"]["items"]),
        [
            "type", "text", "speaker", "manner", "entity", "deploy", "beat", "group"
        ]
    );
    // ... and the request body of the Gemini backend keeps it.
    let request = Llm::new(Box::new(Scripted::new()), Some(0.7), 2048, false)
        .request(&gnusto::Prompt::new("s"), true);
    let body = lm::Gemini::new("m", "k").body(&request);
    let sent = &body["generationConfig"]["responseJsonSchema"]["properties"]["actions"]["items"];
    assert_eq!(keys(sent), ["tool", "target", "verb", "args", "direction"]);
}

#[test]
fn the_tool_enum_is_the_tools() {
    // Every tool the loop supports is emittable, `look` included
    // (`gnusto-0bf7.7`).
    let schema = agent_response_schema();
    let listed = &schema["properties"]["actions"]["items"]["properties"]["tool"]["enum"];
    let names: Vec<&str> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(names, Tool::NAMES);
    for name in Tool::NAMES {
        assert_eq!(Tool::from_name(name).name(), name);
        assert!(!matches!(Tool::from_name(name), Tool::Other(_)));
    }
    assert!(names.contains(&"look"));
}

fn reply(text: &str) -> lm::Response {
    lm::Response {
        text: text.to_owned(),
        ..lm::Response::default()
    }
}

#[test]
fn replies_are_read_with_python_defaults() {
    let parse = |text: &str| gnusto::parse_response(&reply(text));
    // A code fence and a think block are ignored.
    let r = parse(
        "<think>hmm</think>\n```json\n{\"actions\": [{\"tool\": \"move\", \"direction\": \"north\"}], \"needs_player_input\": true}\n```",
    );
    assert_eq!(r.actions, [Action::go("north")]);
    assert!(r.needs_player_input);
    // Nothing given: a wait, no arguments, keep going.
    let r = parse(r#"{"actions": [{}]}"#);
    assert_eq!(r.actions, [Action::wait()]);
    assert!(!r.needs_player_input);
    // `blocks` are not read; an explicit null args is kept to be echoed.
    let r = parse(
        r#"{"actions": [{"tool": "do_action", "args": null}], "blocks": [{"type": "narrate", "text": "x"}]}"#,
    );
    assert_eq!(r.actions[0].args, None);
    assert!(r.echo().contains(r#""args": null"#));
    // Not JSON, or not an object: hand back to the player.
    for text in ["hello", "[1, 2]", ""] {
        let r = parse(text);
        assert!(r.actions.is_empty() && r.needs_player_input, "{text:?}");
    }
}

#[test]
fn the_echo_is_json_dumps_with_ascii_escapes() {
    let r = gnusto::AgentResponse {
        actions: vec![Action::do_action("@café", "say", &["\"hi\"\n", "😀"])],
        needs_player_input: true,
    };
    assert_eq!(
        r.echo(),
        r#"{"actions": [{"tool": "do_action", "target": "@caf\u00e9", "verb": "say", "args": ["\"hi\"\n", "\ud83d\ude00"], "direction": null}], "needs_player_input": true}"#
    );
    assert_eq!(
        gnusto::AgentResponse::default().echo(),
        r#"{"actions": [], "needs_player_input": false}"#
    );
}

#[test]
fn a_local_model_gets_no_think_and_json_object_mode() {
    let script = Scripted::new();
    let local = script.llm(true);
    let cloud = script.llm(false);
    let mut prompt = gnusto::Prompt::new("sys");
    prompt.user("hi");
    prompt.assistant("");
    let r = local.request(&prompt, true);
    assert_eq!(r.system.as_deref(), Some("/no_think\nsys"));
    assert_eq!(r.format, lm::Format::Json);
    let r = cloud.request(&prompt, true);
    assert_eq!(r.system.as_deref(), Some("sys"));
    assert!(
        matches!(&r.format, lm::Format::Schema { name, schema } if name == "agent_response" && *schema == agent_response_schema())
    );
    assert_eq!(local.request(&prompt, false).format, lm::Format::Text);
    // An empty turn is not sent empty.
    assert!(
        matches!(&r.messages[1].parts[0], lm::Part::Text { text } if text == gnusto::EMPTY_MESSAGE)
    );
    assert_eq!((r.temperature, r.max_tokens), (Some(0.7), Some(2048)));
}

#[test]
fn hint_asks_the_hint_role_with_the_state_and_recent_history() {
    let interpret = Scripted::new();
    let hint = Scripted::new();
    hint.queue([Call::say("Try the door.")]);
    let llms = Llms {
        interpret: interpret.llm(false),
        summarize: interpret.llm(false),
        hint: Llm::new(Box::new(hint.clone()), Some(0.8), 512, false),
    };
    let mut s = GameSession::new(Fake::default(), llms).unwrap();
    assert_eq!(s.hint().unwrap(), "Try the door.");
    let seen = hint.seen();
    assert_eq!(seen[0].system.as_deref(), Some(gnusto::HINT_PROMPT));
    assert_eq!(
        (seen[0].temperature, seen[0].max_tokens),
        (Some(0.8), Some(512))
    );
    let lm::Part::Text { text } = &seen[0].messages[0].parts[0] else {
        unreachable!()
    };
    assert!(
        text.ends_with("## Recent history\n(no history yet)"),
        "{text}"
    );
    assert!(interpret.seen().is_empty());
}
