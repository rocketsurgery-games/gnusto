//! The web server: the Svelte UI's HTTP routes and `/ws` protocol.
//!
//! A port of `src/gnusto/web.py`. The UI (`src/gnusto/webui`) is not ported
//! and is served unchanged, so the wire format is Python's byte for byte:
//!
//! * `GET /` is the built UI's `index.html`; `/game/theme.css` is the game's
//!   `theme.css` (an empty `200` when it has none, so the UI's `<link>` never
//!   fails); `/assets/*` is the game's `assets/` directory; everything else
//!   is the built UI's files (`dist/`, with `_app/`).
//! * `WS /ws` speaks the protocol of [`wire`]. Each connection plays its own
//!   game, on its own blocking thread ([`session`]).
//!
//! [`serve`] is the entry point for a front end (see `examples/serve.rs`);
//! [`router`] is the same application without a socket, for tests.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use futures_util::{SinkExt, StreamExt};
use grue::{Game, Runtime};
use tokio::sync::mpsc::unbounded_channel;
use tower_http::services::ServeDir;

use crate::agent::{GameSession, RuntimeEngine};
use crate::llm::Llms;
use crate::models::ModelSetup;

mod session;
pub mod wire;

/// Starts a game for a connection. It runs on the connection's own thread
/// (a [`Runtime`] is not `Send`), so the factory is `Send` but what it makes
/// need not be.
pub type SessionFactory = Arc<dyn Fn() -> Result<GameSession<RuntimeEngine>, String> + Send + Sync>;

/// The parts of the application.
#[derive(Clone)]
pub struct WebApp {
    /// The game's directory: its `theme.css` and `assets/`.
    pub game_dir: PathBuf,
    /// The built UI (`src/gnusto/webui/dist`), if there is one.
    pub webui_dir: Option<PathBuf>,
    /// Where `save` and `list-saves` look (`~/.gnusto/saves` by default).
    pub saves_root: PathBuf,
    /// Makes a fresh game and model for each connection and `/reset`.
    pub new_session: SessionFactory,
}

/// A factory that loads the game in `game_dir` and plays it with `llms()`.
pub fn session_factory(
    game_dir: PathBuf,
    llms: impl Fn() -> Llms + Send + Sync + 'static,
) -> SessionFactory {
    Arc::new(move || {
        let world = grue::load_dir(&game_dir).map_err(|e| e.to_string())?;
        let game = Game::new(world).map_err(|e| e.to_string())?;
        let runtime = Runtime::new(Rc::new(game)).map_err(|e| e.to_string())?;
        let engine = RuntimeEngine::new(runtime, Some(game_dir.clone()));
        GameSession::new(engine, llms()).map_err(|e| e.to_string())
    })
}

/// The Python server's JSON error bodies (`FastAPI`'s): compact, no spaces.
fn json_response(status: StatusCode, body: &'static str) -> Response {
    (
        status,
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        )],
        body,
    )
        .into_response()
}

fn not_found() -> Response {
    json_response(StatusCode::NOT_FOUND, r#"{"detail":"Not Found"}"#)
}

/// Starlette adds `; charset=utf-8` to every `text/*` type it serves.
fn text_response(media_type: &'static str, body: Vec<u8>) -> Response {
    (
        [(header::CONTENT_TYPE, HeaderValue::from_static(media_type))],
        body,
    )
        .into_response()
}

async fn index(State(app): State<Arc<WebApp>>) -> Response {
    let page = match &app.webui_dir {
        Some(dir) => tokio::fs::read(dir.join("index.html")).await.ok(),
        None => None,
    };
    match page {
        Some(body) => text_response("text/html; charset=utf-8", body),
        None => json_response(
            StatusCode::OK,
            r#"{"error":"Web UI not built. Run: cd src/gnusto/webui && npm run build"}"#,
        ),
    }
}

/// Per-game theme chrome: the game's `theme.css`, or an empty stylesheet.
/// Always `200`, so the frontend's `<link>` never 404s.
async fn game_theme(State(app): State<Arc<WebApp>>) -> Response {
    let css = tokio::fs::read(app.game_dir.join("theme.css"))
        .await
        .unwrap_or_default();
    text_response("text/css; charset=utf-8", css)
}

async fn ws(State(app): State<Arc<WebApp>>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(move |socket| connection(app, socket))
}

/// One client: a reader that forwards its messages to the game thread, and a
/// writer that sends what the game thread produces.
async fn connection(app: Arc<WebApp>, socket: WebSocket) {
    let (mut sink, mut stream) = socket.split();
    let (to_game, from_client) = unbounded_channel::<String>();
    let (to_client, mut from_game) = unbounded_channel::<String>();

    let game = tokio::task::spawn_blocking({
        let app = Arc::clone(&app);
        move || {
            session::run(
                Arc::clone(&app.new_session),
                session::resolve_game_dir(&app.game_dir),
                app.saves_root.clone(),
                from_client,
                to_client,
            )
        }
    });

    let write = async {
        while let Some(text) = from_game.recv().await {
            if sink.send(Message::Text(text.into())).await.is_err() {
                return;
            }
        }
        // The game thread is done: hang up as Starlette does.
        let close = CloseFrame {
            code: 1000,
            reason: "".into(),
        };
        let _ = sink.send(Message::Close(Some(close))).await;
    };
    let read = async {
        while let Some(Ok(message)) = stream.next().await {
            match message {
                Message::Text(text) => {
                    if to_game.send(text.to_string()).is_err() {
                        return;
                    }
                }
                Message::Close(_) => return,
                _ => {}
            }
        }
    };
    tokio::select! {
        () = read => {}
        () = write => {}
    }
    // The client left (or the game ended): let the game thread finish.
    drop(to_game);
    if let Ok(Err(e)) = game.await {
        eprintln!("gnusto: could not start a game: {e}");
    }
}

/// Makes Python's `StaticFiles` answers out of `ServeDir`'s: text types carry
/// a charset, and a missing file is `FastAPI`'s JSON `404`.
async fn like_starlette(request: axum::extract::Request, next: Next) -> Response {
    let path = request.uri().path().to_owned();
    let mut response = next.run(request).await;
    // A file of no known type is text, as in Starlette.
    let untyped = response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v == "application/octet-stream")
        && mime_guess::from_path(&path).first().is_none();
    if untyped {
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/plain; charset=utf-8"),
        );
    }
    if response.status() == StatusCode::NOT_FOUND
        && response.headers().get(header::CONTENT_TYPE).is_none()
    {
        return not_found();
    }
    if let Some(value) = response.headers().get(header::CONTENT_TYPE)
        && let Ok(text) = value.to_str()
        && text.starts_with("text/")
        && !text.contains("charset=")
    {
        let with_charset = format!("{text}; charset=utf-8");
        if let Ok(value) = HeaderValue::from_str(&with_charset) {
            response.headers_mut().insert(header::CONTENT_TYPE, value);
        }
    }
    response
}

/// The application: routes, the game's assets, and the built UI.
pub fn router(app: WebApp) -> Router {
    let assets = app.game_dir.join("assets");
    let webui = app.webui_dir.clone().filter(|dir| dir.exists());
    let mut router = Router::new()
        .route("/", get(index))
        .route("/game/theme.css", get(game_theme))
        .route("/ws", get(ws))
        .with_state(Arc::new(app));

    // Game art, at /assets/ (only if the game has any, as in Python).
    if assets.exists() {
        router = router.nest_service("/assets", ServeDir::new(assets));
    }
    // The built UI is last: html=True serves a directory's index.html.
    router = match webui {
        Some(dir) => {
            router.fallback_service(ServeDir::new(dir).append_index_html_on_directories(true))
        }
        None => router.fallback(|| async { not_found() }),
    };
    router.layer(middleware::from_fn(like_starlette))
}

/// What a front end chooses when it serves a game.
pub struct ServeOptions {
    /// The address to listen on (`127.0.0.1`).
    pub host: String,
    /// The port (`8000`).
    pub port: u16,
    /// `--model`: an alias or a model id (see [`ModelSetup::resolve`]).
    pub model: Option<String>,
    /// The built UI.
    pub webui_dir: Option<PathBuf>,
    /// Where saves live.
    pub saves_root: PathBuf,
}

impl Default for ServeOptions {
    fn default() -> ServeOptions {
        ServeOptions {
            host: "127.0.0.1".to_owned(),
            port: 8000,
            model: None,
            webui_dir: None,
            saves_root: grue::saves_root(),
        }
    }
}

/// The UI as `npm run build` leaves it, relative to a checkout of this repo.
#[must_use]
pub fn default_webui_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/gnusto/webui/dist")
}

/// Serves `game_dir` over HTTP and WebSocket until interrupted.
///
/// # Errors
/// The model or the game is not usable, or the socket cannot be bound.
pub fn serve(game_dir: &Path, options: ServeOptions) -> Result<(), String> {
    let setup = ModelSetup::resolve(options.model.as_deref(), &|name| std::env::var(name).ok())
        .map_err(|e| e.to_string())?;
    setup.check().map_err(|e| e.to_string())?;
    // Fail now, not on the first connection.
    let factory = session_factory(game_dir.to_path_buf(), {
        let setup = Arc::new(setup);
        move || setup.llms()
    });
    factory()?;

    let app = WebApp {
        game_dir: session::resolve_game_dir(game_dir),
        webui_dir: options.webui_dir,
        saves_root: options.saves_root,
        new_session: factory,
    };
    let addr = format!("{}:{}", options.host, options.port);
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(&addr)
            .await
            .map_err(|e| format!("{addr}: {e}"))?;
        let local: SocketAddr = listener.local_addr().map_err(|e| e.to_string())?;
        println!("Starting Gnusto web server...");
        println!("Game: {}", game_dir.display());
        println!("Open http://{local} in your browser");
        println!();
        axum::serve(listener, router(app))
            .await
            .map_err(|e| e.to_string())
    })
}
