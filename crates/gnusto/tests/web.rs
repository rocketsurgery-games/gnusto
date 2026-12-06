//! The web server on `games/testgame`: WebSocket sessions over a real socket
//! with a scripted model, and the HTTP routes.

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use common::{Call, Scripted};
use futures_util::{SinkExt, StreamExt};
use gnusto::web::{WebApp, router, session_factory};
use gnusto::{Llm, Llms};
use http_body_util::BodyExt;
use serde_json::{Value as Json, json};
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;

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

/// The app on `games/testgame`, saving under `saves`, with `script` as the model.
fn web_app(saves: &Path, script: &Scripted) -> WebApp {
    let game_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/testgame");
    let script = script.clone();
    let new_session = session_factory(game_dir.clone(), move || Llms {
        interpret: script.llm(false),
        summarize: script.llm(false),
        hint: Llm::new(Box::new(script.clone()), Some(0.8), 512, false),
    });
    WebApp {
        game_dir,
        webui_dir: None,
        saves_root: saves.to_path_buf(),
        new_session: Arc::new(move || new_session()),
    }
}

/// A server on `games/testgame` with a model that is never asked, and a client.
async fn testgame_socket(saves: &Path, script: &Scripted) -> Socket {
    let app = router(web_app(saves, script));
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

/// `/quit` says `quit` and then hangs up, with a normal close (code 1000).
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
/// as it was.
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

/// A save keeps the agent's turns, and a load brings them back.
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

/// `GET /` without a built web UI says so, rather than serving a page.
#[tokio::test(flavor = "multi_thread")]
async fn the_index_without_a_built_ui_explains_itself() {
    let saves = tempfile::tempdir().unwrap();
    let app = router(web_app(saves.path(), &Scripted::new()));
    let request = Request::builder().uri("/").body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert!(response.status().is_success() || response.status().is_redirection());
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert!(!body.is_empty());
}
