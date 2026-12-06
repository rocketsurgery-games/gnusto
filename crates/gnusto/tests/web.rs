//! Python-vs-Rust conformance of the web server: replays the cases of
//! `scripts/web_fixtures.py` against the axum app.
//!
//! Python's `FastAPI` app was driven (Starlette's `TestClient`, only the model
//! stubbed) through a list of HTTP requests and scripted WebSocket sessions on
//! every game; it recorded each response (status, content type, redirect
//! target, body) and every text frame the server sent, in order. Here the same
//! requests go to [`gnusto::web::router`] and the same messages over a real
//! socket, with a scripted model that answers each request with the recorded
//! reply *after requiring the request to equal Python's* (as `sessions.rs`
//! does for the agent loop). Every frame must equal Python's byte for byte:
//! the Svelte UI reads them unchanged.
//!
//! Normalised on both sides: the saves directory (`<saves>`), save timestamps
//! (`<ts>`), and the wording of engine errors (`docs/conformance.md`).
//!
//! The fixtures (`tests/web-fixtures/`, gitignored) are written by
//! `scripts/web_fixtures.py`, which `scripts/check` runs first. The remaining
//! tests are the Python `test_web.py` cases that need no Python.

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use common::{Call, Scripted};
use futures_util::{SinkExt, StreamExt};
use gnusto::web::{WebApp, router, session_factory};
use gnusto::{EMPTY_MESSAGE, Llm, Llms, agent_response_schema};
use http_body_util::BodyExt;
use lm::{Format, Part, Request as LmRequest};
use serde_json::{Value as Json, json};
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/web-fixtures")
}

/// What a replay compared.
#[derive(Default)]
struct Counts {
    sessions: u64,
    http: u64,
    frames: u64,
    prompts: u64,
    mismatches: Vec<String>,
}

impl Counts {
    fn check(&mut self, at: &str, what: &str, expected: &Json, actual: &Json) {
        if expected != actual {
            self.mismatches.push(format!(
                "{at}: {what} differs{}",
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
        c[at.saturating_sub(100)..(at + 100).min(c.len())]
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

// --- normalisation (mirrors `web_fixtures.normalise`) ---------------------------

/// Replaces `dddd-dd-ddTdd:dd:dd` with `<ts>`.
fn mask_timestamps(text: &str) -> String {
    let bytes = text.as_bytes();
    let shape = b"dddd-dd-ddTdd:dd:dd";
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let fits = i + shape.len() <= bytes.len()
            && shape.iter().zip(&bytes[i..]).all(|(s, b)| match s {
                b'd' => b.is_ascii_digit(),
                other => other == b,
            });
        if fits {
            out.push_str("<ts>");
            i += shape.len();
        } else {
            let c = text[i..].chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// Masks engine error wording in a raw JSON frame: from `[game error] ` to the
/// end of the JSON string or of its line (`\n`), keeping a trailing ` (error)`.
fn mask_error_text(frame: &str) -> String {
    const TAG: &str = "[game error] ";
    let mut out = String::new();
    let mut rest = frame;
    while let Some(j) = rest.find(TAG) {
        out.push_str(&rest[..j + TAG.len()]);
        let after = &rest[j + TAG.len()..];
        let bytes = after.as_bytes();
        let mut k = 0;
        while k < bytes.len() && bytes[k] != b'"' && !after[k..].starts_with("\\n") {
            k += if bytes[k] == b'\\' { 2 } else { 1 };
        }
        out.push_str("<message>");
        if after[..k].ends_with(" (error)") {
            out.push_str(" (error)");
        }
        rest = &after[k..];
    }
    out.push_str(rest);
    out
}

/// Saves written within a second have no order (Python sorts on the timestamp
/// text, whole seconds): puts them in slot order.
fn sort_saves(frame: String) -> String {
    let head = r#""type": "saves-list", "saves": ["#;
    if frame.starts_with(&format!("{{{head}")) {
        let start = head.len() + 2; // past `[{`
        let end = frame.rfind(']').unwrap() - 1; // before `}]`
        if start >= end {
            return frame; // no saves
        }
        let mut entries: Vec<&str> = frame[start..end].split("}, {").collect();
        entries.sort_unstable();
        return format!(
            "{}{}{}",
            &frame[..start],
            entries.join("}, {"),
            &frame[end..]
        );
    }
    let tag = "Available saves:\\n";
    if let Some(at) = frame.find(tag) {
        let start = at + tag.len();
        let end = start + frame[start..].find('"').unwrap();
        let mut lines: Vec<&str> = frame[start..end].split("\\n").collect();
        lines.sort_unstable();
        return format!("{}{}{}", &frame[..start], lines.join("\\n"), &frame[end..]);
    }
    frame
}

fn normalise(frame: &str, saves: &Path) -> String {
    let frame = frame.replace(saves.to_str().unwrap(), "<saves>");
    sort_saves(mask_error_text(&mask_timestamps(&frame)))
}

// --- the scripted model ----------------------------------------------------------

/// A request as Python's `litellm.completion` saw it, masked.
fn view(schema: Json) -> impl Fn(&LmRequest) -> Json + Send + Sync + 'static {
    move |request: &LmRequest| {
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
        common::mask_errors(&mut out);
        out
    }
}

/// The recorded calls of a step, as scripted exchanges.
fn calls(step: &Json) -> Vec<Call> {
    step["calls"]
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
fn apply_setup(rt: &mut grue::Runtime, form: &str) {
    let names = rt.interp().names_mut();
    let form = grue_syntax::parse(form, names).expect("form reads");
    rt.interp()
        .eval(&form, &None)
        .and_then(|built| rt.apply_setup(&built))
        .expect("setup applies");
}

// --- HTTP ------------------------------------------------------------------------

async fn http_entry(app: &axum::Router, path: &str) -> Json {
    let request = Request::builder().uri(path).body(Body::empty()).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .map(|v| v.to_str().unwrap().to_owned())
    };
    let mut entry = json!({
        "path": path,
        "status": response.status().as_u16(),
        "content_type": header("content-type"),
    });
    if let Some(location) = header("location") {
        let path_only = location
            .strip_prefix("http://")
            .or_else(|| location.strip_prefix("https://"))
            .map_or(location.as_str(), |rest| {
                rest.find('/').map_or("", |i| &rest[i..])
            });
        entry["location"] = json!(path_only);
    }
    let body = response.into_body().collect().await.unwrap().to_bytes();
    match std::str::from_utf8(&body) {
        Ok(text) if body.len() <= 4096 => entry["body"] = json!(text),
        _ => {
            // A large or binary body: its length and hash.
            entry["body_len"] = json!(body.len());
            entry["body_sha256"] = json!(sha256_hex(&body));
        }
    }
    entry
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// --- WebSocket sessions ----------------------------------------------------------

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn next_frame(socket: &mut Socket) -> Result<Message, String> {
    match tokio::time::timeout(Duration::from_secs(20), socket.next()).await {
        Err(_) => Err("timed out waiting for a frame".to_owned()),
        Ok(None) => Err("the socket ended".to_owned()),
        Ok(Some(Err(e))) => Err(e.to_string()),
        Ok(Some(Ok(message))) => Ok(message),
    }
}

fn web_app(case: &Json, saves: &Path, script: &Scripted, setup: Vec<String>) -> WebApp {
    let game_dir = repo_root().join(case["game"].as_str().unwrap());
    let dist = fixtures_dir().join(match case["webui"].as_str().unwrap() {
        "dist" => "dist",
        _ => "no-dist",
    });
    let script = script.clone();
    let base = session_factory(game_dir.clone(), move || Llms {
        interpret: script.llm(false),
        summarize: script.llm(false),
        hint: Llm::new(Box::new(script.clone()), Some(0.8), 512, false),
    });
    let pending = Arc::new(Mutex::new(setup));
    WebApp {
        game_dir,
        webui_dir: Some(dist),
        saves_root: saves.to_path_buf(),
        new_session: Arc::new(move || {
            let mut session = base()?;
            // The test hook: effects applied once, after the session starts.
            for form in pending.lock().unwrap().drain(..) {
                apply_setup(&mut session.engine.runtime, &form);
            }
            Ok(session)
        }),
    }
}

async fn replay_session(case: &Json, session: &Json, counts: &mut Counts) {
    let name = format!(
        "{} / {}",
        case["name"].as_str().unwrap(),
        session["name"].as_str().unwrap()
    );
    counts.sessions += 1;
    let saves = tempfile::tempdir().unwrap();
    let saves_root = saves.path().join(".gnusto").join("saves");
    let script = Scripted::viewing(view(agent_response_schema()));
    let setup = session["setup"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_str().unwrap().to_owned())
        .collect();
    let app = router(web_app(case, &saves_root, &script, setup));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws"))
        .await
        .expect("connects");

    for (i, step) in session["frames"].as_array().unwrap().iter().enumerate() {
        let at = format!("{name} / step {i}");
        let seen_before = script.seen().len();
        if !step["send"].is_null() {
            script.queue(calls(step));
            let text = serde_json::to_string(&step["send"]).unwrap();
            socket.send(Message::Text(text.into())).await.unwrap();
        }
        let expected = step["recv"].as_array().unwrap();
        let mut actual = Vec::new();
        for _ in expected {
            match next_frame(&mut socket).await {
                Ok(Message::Text(text)) => actual.push(normalise(&text, &saves_root)),
                other => {
                    counts
                        .mismatches
                        .push(format!("{at}: expected a text frame, got {other:?}"));
                    break;
                }
            }
        }
        counts.frames += actual.len() as u64;
        let expected_text: Vec<&str> = expected.iter().map(|f| f.as_str().unwrap()).collect();
        if expected_text != actual {
            let k = expected_text
                .iter()
                .zip(&actual)
                .take_while(|(a, b)| *a == b)
                .count();
            counts.mismatches.push(format!(
                "{at}: frame {k} differs ({} expected, {} received){}",
                expected_text.len(),
                actual.len(),
                first_difference(
                    expected_text.get(k).copied().unwrap_or("<none>"),
                    actual.get(k).map_or("<none>", String::as_str)
                )
            ));
        }
        if let Some(code) = step["closed"].as_u64() {
            match next_frame(&mut socket).await {
                Ok(Message::Close(Some(frame))) => {
                    counts.check(
                        &at,
                        "close code",
                        &json!(code),
                        &json!(u16::from(frame.code)),
                    );
                }
                other => counts
                    .mismatches
                    .push(format!("{at}: expected a close frame, got {other:?}")),
            }
        }
        // Every recorded call was made, and nothing else was asked.
        let made = script.seen().len() - seen_before;
        let recorded = step["calls"].as_array().map_or(0, Vec::len);
        counts.check(&at, "model calls", &json!(recorded), &json!(made));
        for problem in script.problems() {
            counts.mismatches.push(format!("{at}: {problem}"));
        }
        counts.prompts += recorded as u64;
        if !counts.mismatches.is_empty() {
            return; // do not let one difference cascade
        }
    }
    assert_eq!(script.pending(), 0, "{name}: scripted replies left over");
}

async fn replay_case(case: &Json, counts: &mut Counts) {
    let name = case["name"].as_str().unwrap().to_owned();
    let saves = tempfile::tempdir().unwrap();
    let script = Scripted::viewing(view(agent_response_schema()));
    let app = router(web_app(case, saves.path(), &script, Vec::new()));
    for expected in case["http"].as_array().unwrap() {
        let path = expected["path"].as_str().unwrap();
        let actual = http_entry(&app, path).await;
        counts.http += 1;
        counts.check(
            &format!("{name} / GET {path}"),
            "response",
            expected,
            &actual,
        );
    }
    for session in case["sessions"].as_array().unwrap() {
        replay_session(case, session, counts).await;
    }
    assert!(
        counts.mismatches.is_empty(),
        "{} differences from Python; the first:\n{}",
        counts.mismatches.len(),
        counts
            .mismatches
            .iter()
            .take(6)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_game_matches_python() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(fixtures_dir())
        .unwrap_or_else(|_| panic!("no fixtures: run scripts/web_fixtures.py"))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    assert!(
        !files.is_empty(),
        "no fixtures: run scripts/web_fixtures.py"
    );
    let mut total = Counts::default();
    for file in files {
        let doc: Json = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let cases: Vec<Json> = match doc.get("cases") {
            Some(cases) => cases.as_array().unwrap().clone(),
            None => vec![doc],
        };
        for case in &cases {
            let mut counts = Counts::default();
            replay_case(case, &mut counts).await;
            assert_eq!(
                json!({"sessions": counts.sessions, "http": counts.http, "frames": counts.frames}),
                case["counts"],
                "{}: counts differ from Python's",
                case["name"]
            );
            println!(
                "{}: {} sessions, {} HTTP responses, {} WS frames ({} model prompts) identical",
                case["name"].as_str().unwrap(),
                counts.sessions,
                counts.http,
                counts.frames,
                counts.prompts
            );
            total.sessions += counts.sessions;
            total.http += counts.http;
            total.frames += counts.frames;
            total.prompts += counts.prompts;
        }
    }
    println!(
        "total: {} sessions, {} HTTP responses, {} WS frames, {} model prompts identical",
        total.sessions, total.http, total.frames, total.prompts
    );
}

// --- cases that need no Python ---------------------------------------------------

/// A server on `games/testgame` with a model that is never asked, and a client.
async fn testgame_socket(saves: &Path, script: &Scripted) -> Socket {
    let case = json!({"game": "games/testgame", "webui": "no-dist", "name": "testgame"});
    let app = router(web_app(&case, saves, script, Vec::new()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let (socket, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws"))
        .await
        .expect("connects");
    socket
}

/// Sends a command and returns the JSON of every frame up to `turn_complete`.
async fn turn(socket: &mut Socket, text: &str) -> Vec<Json> {
    let message = json!({"type": "command", "text": text}).to_string();
    socket.send(Message::Text(message.into())).await.unwrap();
    let mut frames = Vec::new();
    loop {
        let Message::Text(frame) = next_frame(socket).await.unwrap() else {
            panic!("a text frame")
        };
        let frame: Json = serde_json::from_str(&frame).unwrap();
        let done = frame["type"] == "turn_complete";
        frames.push(frame);
        if done {
            return frames;
        }
    }
}

/// `/quit` says `quit` and then hangs up, as Starlette does when the handler
/// returns (code 1000).
#[tokio::test(flavor = "multi_thread")]
async fn quit_hangs_up_with_a_normal_close() {
    let saves = tempfile::tempdir().unwrap();
    let mut socket = testgame_socket(saves.path(), &Scripted::new()).await;
    for _ in 0..2 {
        next_frame(&mut socket).await.unwrap(); // the initial state
    }
    let message = json!({"type": "command", "text": "/quit"}).to_string();
    socket.send(Message::Text(message.into())).await.unwrap();
    let Message::Text(frame) = next_frame(&mut socket).await.unwrap() else {
        panic!("a text frame")
    };
    assert_eq!(frame.as_str(), r#"{"type": "quit"}"#);
    match next_frame(&mut socket).await.unwrap() {
        Message::Close(Some(frame)) => assert_eq!(u16::from(frame.code), 1000),
        other => panic!("expected a close, got {other:?}"),
    }
}

/// A save that is not a save of this format is reported, and the game goes on
/// as it was (`test_save_harness.py`).
#[tokio::test(flavor = "multi_thread")]
async fn loading_a_corrupt_save_keeps_the_game() {
    let saves = tempfile::tempdir().unwrap();
    let root = saves.path().join("saves");
    let mut socket = testgame_socket(&root, &Scripted::new()).await;
    for _ in 0..2 {
        next_frame(&mut socket).await.unwrap();
    }
    let saved = turn(&mut socket, "/save slot1").await;
    let text = saved[0]["blocks"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("Game saved to "), "{text}");
    let path = text.strip_prefix("Game saved to ").unwrap();
    std::fs::write(path, "(save :version 1 :game \"Test Game\")").unwrap();

    let loaded = turn(&mut socket, "/load slot1").await;
    let block = &loaded[0]["blocks"][0];
    assert_eq!(block["level"], "error", "{loaded:?}");
    assert!(
        block["text"].as_str().unwrap().contains("version"),
        "{block}"
    );
    let state = turn(&mut socket, "/state").await;
    assert!(
        state[0]["blocks"][0]["text"]
            .as_str()
            .unwrap()
            .contains("@cell")
    );
}

/// A save keeps the agent's turns, and a load brings them back (the room as
/// Python's saves write it, an entity).
#[tokio::test(flavor = "multi_thread")]
async fn save_and_load_keep_the_agents_turns() {
    let saves = tempfile::tempdir().unwrap();
    let script = Scripted::new();
    script.queue([Call::say(
        r#"{"actions": [{"tool": "look"}], "needs_player_input": true}"#,
    )]);
    let mut socket = testgame_socket(&saves.path().join("saves"), &script).await;
    for _ in 0..2 {
        next_frame(&mut socket).await.unwrap();
    }
    turn(&mut socket, "look around").await;
    let saved = turn(&mut socket, "/save keep").await;
    let text = saved[0]["blocks"][0]["text"].as_str().unwrap();
    let file = std::fs::read_to_string(text.strip_prefix("Game saved to ").unwrap()).unwrap();
    assert!(
        file.contains(":room @cell :command \"look around\""),
        "{file}"
    );

    // A fresh game has no turns; loading brings the saved one back.
    turn(&mut socket, "/reset").await;
    let empty = turn(&mut socket, "/history").await;
    assert_eq!(empty[0]["blocks"][0]["text"], "No turns yet.");
    let loaded = turn(&mut socket, "/load keep").await;
    assert!(
        loaded[0]["blocks"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("Game loaded (1 turns")
    );
    let history = turn(&mut socket, "/history").await;
    assert_eq!(
        history[0]["blocks"][0]["text"],
        "1. [@cell] look around\n   Actions: look"
    );
}
