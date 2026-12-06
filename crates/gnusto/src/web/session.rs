//! One WebSocket connection's game: a [`GameSession`] on its own thread.
//!
//! The agent loop is blocking (it waits on the model) and the runtime is not
//! `Send`, so each connection gets one blocking task that owns the session,
//! reads the client's messages from a channel and writes the replies to
//! another, in the order `web.py` sent them. A turn is:
//! blocks as the agent produces them, `scene_context`, then a `room_enter`
//! block (the room changed) or a `state_update` (it did not), then
//! `turn_complete`.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use grue::{GrueError, Map, SaveError, Value};
use serde_json::Value as Json;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use super::SessionFactory;
use super::wire::{OrderedJson, Out, SaveInfo, to_json};
use crate::agent::{GameSession, RuntimeEngine, TurnRecord};
use crate::blocks::{ContentBlock, Level};
use crate::knowledge::KnowledgeGraph;
use crate::scene::{build_room_block, build_scene_context};

/// How many model calls one command may take (`process_input`'s default).
const MAX_ITERATIONS: usize = 10;

const HELP_TEXT: &str = "Available commands:
  /help, /h, /?     Show this help
  /hint             Get suggestions for what to try next
  /look, /l         Show current room
  /save [slot]      Save game (default slot: \"default\")
  /load [slot]      Load game
  /saves            List saved games
  /debug [on|off]   Toggle debug mode, or show context
  /state, /s        Show current game state
  /history          Show turn history
  /kg [entity|map]  Query knowledge graph
  /eval <expr>      Evaluate a Grue expression
  /clear            Clear screen
  /reset            Restart game
  /quit, /q         Quit game";

/// The client has gone: nobody is reading the replies.
struct Gone;

/// What to do after a message.
enum Flow {
    Continue,
    Quit,
}

struct Connection {
    session: GameSession<RuntimeEngine>,
    new_session: SessionFactory,
    game_dir: PathBuf,
    saves_root: PathBuf,
    out: UnboundedSender<String>,
    /// `/debug`: the flag is kept for the player, but the agent does not yet
    /// report its actions, so there is nothing to stream.
    debug: bool,
}

/// Runs a connection until the client leaves or quits. Meant for
/// `spawn_blocking`.
///
/// # Errors
/// The game could not be started.
pub(super) fn run(
    new_session: SessionFactory,
    game_dir: PathBuf,
    saves_root: PathBuf,
    mut messages: UnboundedReceiver<String>,
    out: UnboundedSender<String>,
) -> Result<(), String> {
    let session = new_session()?;
    let mut conn = Connection {
        session,
        new_session,
        game_dir,
        saves_root,
        out,
        debug: false,
    };
    if conn.initial_state().is_err() {
        return Ok(());
    }
    while let Some(text) = messages.blocking_recv() {
        match conn.handle(&text) {
            Ok(Flow::Continue) => {}
            Ok(Flow::Quit) | Err(Gone) => break,
        }
    }
    Ok(())
}

fn game_name(session: &GameSession<RuntimeEngine>) -> String {
    match session.engine.runtime.game().world().name.as_str() {
        "" => "unknown".to_owned(),
        name => name.to_owned(),
    }
}

/// Python's `str.strip()`-then-test on a JSON field: a missing or non-string
/// field reads as `default`.
fn field<'a>(message: &'a Json, key: &str, default: &'a str) -> &'a str {
    message.get(key).and_then(Json::as_str).unwrap_or(default)
}

impl Connection {
    fn send(&self, message: &Out<'_>) -> Result<(), Gone> {
        self.out.send(to_json(message)).map_err(|_| Gone)
    }

    fn blocks(&self, blocks: &[ContentBlock]) -> Result<(), Gone> {
        self.send(&Out::Blocks { blocks })
    }

    /// The theme (if the game has one), the intro, the room, and the hint at
    /// how to play.
    fn initial_state(&mut self) -> Result<(), Gone> {
        let world = self.session.engine.runtime.game().world();
        let style = &world.visual_style;
        let swatches =
            style.swatches.as_ref().filter(|s| !s.is_empty()).map(|s| {
                OrderedJson::Map(s.iter().map(|(k, v)| (k.clone(), expr_json(v))).collect())
            });
        let ui_font = style
            .properties
            .get("ui-font")
            .map(expr_json)
            .filter(truthy);
        let intro = world.intro.clone();
        if swatches.is_some() || ui_font.is_some() {
            self.send(&Out::Theme { swatches, ui_font })?;
        }

        let mut blocks = Vec::new();
        if !intro.is_empty() {
            blocks.push(ContentBlock::narrate(intro));
        }
        let Ok(state) = self.session.engine_state() else {
            return Ok(());
        };
        let room = build_room_block(
            &state,
            &mut self.session.engine.runtime,
            Some(&self.game_dir),
        );
        blocks.push(ContentBlock::RoomEnter(room));
        blocks.push(ContentBlock::system(
            "Type commands in natural language.",
            Level::Info,
        ));

        let scene = build_scene_context(
            &state,
            &mut self.session.engine.runtime,
            Some(&self.game_dir),
        );
        if !scene.is_empty() {
            self.send(&Out::SceneContext { entities: &scene })?;
        }
        self.blocks(&blocks)?;
        self.send(&Out::TurnComplete)
    }

    fn handle(&mut self, text: &str) -> Result<Flow, Gone> {
        // Anything that is not a JSON object is not a message (Python would
        // have crashed the connection).
        let Ok(message @ Json::Object(_)) = serde_json::from_str::<Json>(text) else {
            return Err(Gone);
        };
        match message.get("type").and_then(Json::as_str) {
            Some("command") => {
                let command = field(&message, "text", "").trim().to_owned();
                if command.is_empty() {
                    Ok(Flow::Continue)
                } else if command.starts_with('/') {
                    self.slash(&command)
                } else {
                    self.game_command(&command)?;
                    Ok(Flow::Continue)
                }
            }
            Some("get-state") => {
                let content = self.debug_context();
                self.send(&Out::StateContext { content: &content })?;
                Ok(Flow::Continue)
            }
            Some("get-kg") => {
                let content = kg_answer(&self.session.knowledge, field(&message, "arg", "").trim());
                self.send(&Out::KgContext { content: &content })?;
                Ok(Flow::Continue)
            }
            Some("list-saves") => {
                let saves = self.saves();
                self.send(&Out::SavesList { saves: &saves })?;
                Ok(Flow::Continue)
            }
            Some("save") => {
                self.save(field(&message, "slot", "default"))?;
                Ok(Flow::Continue)
            }
            Some("load") => {
                self.load(field(&message, "slot", "default"))?;
                Ok(Flow::Continue)
            }
            _ => Ok(Flow::Continue),
        }
    }

    // --- a turn ---------------------------------------------------------------

    fn game_command(&mut self, command: &str) -> Result<(), Gone> {
        let last_room = self.session.engine_state().ok().map(|s| s.room);

        let out = self.out.clone();
        let turn = self
            .session
            .process_input(command, MAX_ITERATIONS, &mut |blocks| {
                // A closed socket is noticed by the next send below.
                let _ = out.send(to_json(&Out::Blocks { blocks }));
            });
        if let Err(e) = turn {
            self.blocks(&[ContentBlock::system(
                format!("Game error: {e}"),
                Level::Error,
            )])?;
        }

        let Ok(state) = self.session.engine_state() else {
            return self.send(&Out::TurnComplete);
        };
        let scene = build_scene_context(
            &state,
            &mut self.session.engine.runtime,
            Some(&self.game_dir),
        );
        if !scene.is_empty() {
            self.send(&Out::SceneContext { entities: &scene })?;
        }
        let room = build_room_block(
            &state,
            &mut self.session.engine.runtime,
            Some(&self.game_dir),
        );
        if last_room.as_deref() == Some(state.room.as_str()) {
            self.send(&Out::StateUpdate {
                exits: &room.exits,
                objects: &room.objects,
                inventory: &room.inventory,
            })?;
        } else {
            // A frozen ESTABLISHING panel in the stream; the sidebar follows
            // on the next same-room turn.
            self.blocks(&[ContentBlock::RoomEnter(room)])?;
        }
        self.send(&Out::TurnComplete)
    }

    // --- slash commands -------------------------------------------------------

    fn slash(&mut self, command: &str) -> Result<Flow, Gone> {
        let rest = command[1..].trim_start();
        let (cmd, arg) = match rest.split_once(char::is_whitespace) {
            Some((cmd, arg)) => (cmd, arg.trim_start()),
            None => (rest, ""),
        };
        let cmd = cmd.to_lowercase();

        let mut blocks = Vec::new();
        match cmd.as_str() {
            "quit" | "q" => {
                self.send(&Out::Quit)?;
                return Ok(Flow::Quit);
            }
            "clear" => self.send(&Out::Clear)?,
            "reset" => {
                match (self.new_session)() {
                    Ok(session) => self.session = session,
                    Err(e) => {
                        self.blocks(&[ContentBlock::system(format!("Error: {e}"), Level::Error)])?;
                        return self.send(&Out::TurnComplete).map(|()| Flow::Continue);
                    }
                }
                self.send(&Out::Clear)?;
                self.initial_state()?;
                return Ok(Flow::Continue);
            }
            "help" | "h" | "?" => blocks.push(ContentBlock::system(HELP_TEXT, Level::Info)),
            "save" => blocks.push(self.slash_save(slot_arg(arg))),
            "load" => blocks.extend(self.slash_load(slot_arg(arg))),
            "saves" => {
                let saves = self.saves();
                blocks.push(if saves.is_empty() {
                    ContentBlock::system("No saves found.", Level::Info)
                } else {
                    let mut lines = vec!["Available saves:".to_owned()];
                    lines.extend(
                        saves
                            .iter()
                            .map(|s| format!("  {}: {}", s.slot, s.timestamp)),
                    );
                    ContentBlock::system(lines.join("\n"), Level::Info)
                });
            }
            "look" | "l" => {
                if let Ok(room) = self.session.engine_room() {
                    blocks.push(room);
                }
            }
            "debug" | "d" => blocks.push(self.slash_debug(arg)),
            "state" | "s" => {
                let context = self.debug_context();
                blocks.push(ContentBlock::system(context, Level::Info));
            }
            "history" => blocks.push(self.slash_history()),
            "hint" => blocks.push(match self.session.hint() {
                Ok(text) => ContentBlock::system(text, Level::Info),
                Err(e) => ContentBlock::system(format!("Error getting hints: {e}"), Level::Error),
            }),
            "kg" => blocks.push(ContentBlock::system(
                kg_answer(&self.session.knowledge, arg),
                Level::Info,
            )),
            "eval" => blocks.push(ContentBlock::system(
                if arg.is_empty() {
                    "Usage: /eval <grue-expression>".to_owned()
                } else {
                    "Error: /eval is not available in the Rust server (use grue-repl)".to_owned()
                },
                if arg.is_empty() {
                    Level::Info
                } else {
                    Level::Error
                },
            )),
            other => blocks.push(ContentBlock::system(
                format!("Unknown command: /{other}"),
                Level::Info,
            )),
        }
        if !blocks.is_empty() {
            self.blocks(&blocks)?;
        }
        self.send(&Out::TurnComplete)?;
        Ok(Flow::Continue)
    }

    fn slash_save(&mut self, slot: &str) -> ContentBlock {
        match self.write_save(slot) {
            Ok(path) => {
                ContentBlock::system(format!("Game saved to {}", path.display()), Level::Info)
            }
            Err(e) => ContentBlock::system(format!("Error saving: {e}"), Level::Error),
        }
    }

    fn slash_load(&mut self, slot: &str) -> Vec<ContentBlock> {
        let loaded = match self.read_save(slot) {
            Ok(loaded) => loaded,
            Err(SaveError::NotFound(_)) => {
                return vec![ContentBlock::system(
                    format!("No save found for slot '{slot}'"),
                    Level::Error,
                )];
            }
            Err(e) => {
                return vec![ContentBlock::system(
                    format!("Error loading: {e}"),
                    Level::Error,
                )];
            }
        };
        let mut blocks: Vec<ContentBlock> = loaded
            .warnings
            .iter()
            .map(|w| ContentBlock::system(format!("Warning: {w}"), Level::Warning))
            .collect();
        blocks.push(ContentBlock::system(
            format!(
                "Game loaded ({} turns, {} summaries)",
                self.session.turn_history.len(),
                self.session.summaries.len()
            ),
            Level::Info,
        ));
        if let Ok(room) = self.session.engine_room() {
            blocks.push(room);
        }
        blocks
    }

    fn slash_debug(&mut self, arg: &str) -> ContentBlock {
        let text = match arg.to_lowercase().as_str() {
            "on" => {
                self.debug = true;
                "Debug mode: on".to_owned()
            }
            "off" => {
                self.debug = false;
                "Debug mode: off".to_owned()
            }
            "" => {
                self.debug = !self.debug;
                format!("Debug mode: {}", if self.debug { "on" } else { "off" })
            }
            _ => "Usage: /debug [on|off]".to_owned(),
        };
        ContentBlock::system(text, Level::Info)
    }

    fn slash_history(&self) -> ContentBlock {
        let turns = &self.session.turn_history;
        if turns.is_empty() {
            return ContentBlock::system("No turns yet.", Level::Info);
        }
        let mut lines = Vec::new();
        for (i, turn) in turns.iter().enumerate() {
            lines.push(format!(
                "{}. [{}] {}",
                i + 1,
                turn.room,
                turn.player_command
            ));
            if !turn.actions.is_empty() {
                lines.push(format!("   Actions: {}", turn.actions.join(", ")));
            }
        }
        ContentBlock::system(lines.join("\n"), Level::Info)
    }

    // --- saves ----------------------------------------------------------------

    fn saves(&self) -> Vec<SaveInfo> {
        grue::list_saves(&self.saves_root, &game_name(&self.session))
            .unwrap_or_default()
            .into_iter()
            .map(|entry| SaveInfo {
                slot: entry.slot,
                timestamp: timestamp(entry.modified),
            })
            .collect()
    }

    /// Writes the game, the agent's memory, and returns the file.
    fn write_save(&mut self, slot: &str) -> Result<PathBuf, SaveError> {
        let rt = &mut self.session.engine.runtime;
        let history: Vec<Value> = self
            .session
            .turn_history
            .iter()
            .map(|t| {
                grue::turn_map(
                    &t.room,
                    &t.player_command,
                    &t.actions,
                    &t.results,
                    &t.narrative,
                    rt.interp().names_mut(),
                )
            })
            .collect();
        grue::save_game(
            rt,
            &self.saves_root,
            slot,
            &history,
            &self.session.summaries,
        )
    }

    /// Loads a slot into the runtime and replaces the agent's memory.
    fn read_save(&mut self, slot: &str) -> Result<grue::Loaded, SaveError> {
        let loaded = grue::load_game(&mut self.session.engine.runtime, &self.saves_root, slot)?;
        let rt = &self.session.engine.runtime;
        self.session.turn_history = loaded
            .history
            .iter()
            .map(|map| turn_from_map(rt, map))
            .collect();
        self.session.summaries.clone_from(&loaded.summaries);
        Ok(loaded)
    }

    fn save(&mut self, slot: &str) -> Result<(), Gone> {
        let result = self
            .write_save(slot)
            .map_err(|e| e.to_string())
            .and_then(|_| {
                self.session
                    .knowledge
                    .save(&self.saves_root, &game_name(&self.session), slot)
                    .map_err(|e| e.to_string())
            });
        match result {
            Ok(_) => self.send(&Out::SaveResult {
                success: true,
                message: &format!("Saved to slot '{slot}'"),
            }),
            Err(message) => self.send(&Out::SaveResult {
                success: false,
                message: &message,
            }),
        }
    }

    fn load(&mut self, slot: &str) -> Result<(), Gone> {
        let result = self.read_save(slot).map_err(|e| match e {
            SaveError::NotFound(_) => format!("No save found for slot '{slot}'"),
            other => other.to_string(),
        });
        let result = result.and_then(|_| {
            KnowledgeGraph::load(&self.saves_root, &game_name(&self.session), slot)
                .map(|kg| self.session.knowledge = kg)
                .map_err(|e| e.to_string())
        });
        match result {
            Ok(()) => {
                let message = format!(
                    "Loaded slot '{slot}' ({} turns)",
                    self.session.turn_history.len()
                );
                self.send(&Out::LoadResult {
                    success: true,
                    message: &message,
                })?;
                // Reset the client and send fresh state.
                self.send(&Out::Clear)?;
                self.initial_state()
            }
            Err(message) => self.send(&Out::LoadResult {
                success: false,
                message: &message,
            }),
        }
    }

    /// Everything the model would be shown: the story so far, the recent
    /// turns, and the current state (`GameSession.format_debug_context`).
    fn debug_context(&mut self) -> String {
        let mut lines = vec!["## Story So Far".to_owned()];
        let summaries = &self.session.summaries;
        if summaries.is_empty() {
            lines.push("(no summaries yet)".to_owned());
        } else {
            lines.push(format!("({} summary blocks)", summaries.len()));
            lines.extend(
                summaries
                    .iter()
                    .enumerate()
                    .map(|(i, s)| format!("  [{}] {s}", i + 1)),
            );
        }
        lines.push(String::new());

        lines.push("## Recent Turns".to_owned());
        let turns = &self.session.turn_history;
        if turns.is_empty() {
            lines.push("(no turns yet)".to_owned());
        } else {
            let actions: usize = turns.iter().map(|t| t.actions.len().max(1)).sum();
            lines.push(format!("({} turns, {actions} actions)", turns.len()));
            lines.push(String::new());
            lines.extend(turns.iter().map(|t| format!("[FULL] {}", t.to_summary())));
        }
        lines.push(String::new());

        lines.push("## Current Game State".to_owned());
        match self.session.engine_state() {
            Ok(state) => lines.push(state.to_context_string()),
            Err(e) => lines.push(format!("(state unavailable: {e})")),
        }
        lines.join("\n")
    }
}

/// `arg or "default"`.
fn slot_arg(arg: &str) -> &str {
    if arg.is_empty() { "default" } else { arg }
}

/// What `get-kg` and `/kg` answer: with no argument the map, entities and
/// recent history; `map`; an `@entity`; anything else is a search.
fn kg_answer(kg: &KnowledgeGraph, arg: &str) -> String {
    if arg.is_empty() {
        [
            kg.map_summary(),
            kg.entities_summary(),
            kg.history(None, None, 10),
        ]
        .join("\n\n")
    } else if arg.eq_ignore_ascii_case("map") {
        kg.map_summary()
    } else if arg.starts_with('@') {
        kg.recall(arg)
    } else {
        kg.search(arg)
    }
}

/// A turn record from a save's map.
fn turn_from_map(rt: &grue::Runtime, map: &Map) -> TurnRecord {
    let get = |key: &str| {
        rt.names()
            .get(key)
            .and_then(|name| map.get(&Value::Keyword(name)))
    };
    let text = |key: &str| match get(key) {
        Some(Value::Str(s)) => s.to_string(),
        _ => String::new(),
    };
    let list = |key: &str| match get(key) {
        Some(Value::List(items)) => items
            .iter()
            .filter_map(|v| match v {
                Value::Str(s) => Some(s.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    TurnRecord {
        room: text("room"),
        player_command: text("command"),
        actions: list("actions"),
        results: list("results"),
        narrative: text("narrative"),
    }
}

/// A file's modification time as Python's
/// `datetime.fromtimestamp(...).isoformat(timespec="seconds")`.
fn timestamp(time: SystemTime) -> String {
    chrono::DateTime::<chrono::Local>::from(time)
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string()
}

/// A world-file literal as JSON (a theme's swatches and font).
fn expr_json(expr: &grue_syntax::Expr) -> OrderedJson {
    use grue_syntax::ExprKind;
    match &expr.kind {
        ExprKind::Str(s) => OrderedJson::Str(s.clone()),
        ExprKind::Int(n) => OrderedJson::Int(*n),
        ExprKind::Bool(b) => OrderedJson::Bool(*b),
        ExprKind::List(items) => OrderedJson::List(items.iter().map(expr_json).collect()),
        ExprKind::Map(pairs) => OrderedJson::Map(
            pairs
                .iter()
                .map(|(k, v)| match expr_json(k) {
                    OrderedJson::Str(k) => (k, expr_json(v)),
                    _ => (String::new(), expr_json(v)),
                })
                .collect(),
        ),
        // A keyword or symbol is a name: the client reads it as text.
        ExprKind::Keyword(_) | ExprKind::Symbol(_) => OrderedJson::Null,
    }
}

/// Python truthiness of a theme value.
fn truthy(json: &OrderedJson) -> bool {
    match json {
        OrderedJson::Null | OrderedJson::Bool(false) | OrderedJson::Int(0) => false,
        OrderedJson::Str(s) => !s.is_empty(),
        OrderedJson::List(items) => !items.is_empty(),
        OrderedJson::Map(pairs) => !pairs.is_empty(),
        OrderedJson::Bool(true) | OrderedJson::Int(_) => true,
    }
}

impl GameSession<RuntimeEngine> {
    fn engine_state(&mut self) -> Result<crate::GameState, GrueError> {
        crate::Engine::state(&mut self.engine)
    }

    fn engine_room(&mut self) -> Result<ContentBlock, GrueError> {
        crate::Engine::room_block(&mut self.engine)
    }
}

/// The directory a game was loaded from, for its art and theme.
pub(super) fn resolve_game_dir(path: &Path) -> PathBuf {
    let dir = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if dir.is_file() {
        dir.parent().map_or(dir.clone(), Path::to_path_buf)
    } else {
        dir
    }
}
