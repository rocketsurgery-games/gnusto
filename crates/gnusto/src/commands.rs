//! Slash commands, shared by the terminal and the web UI.
//!
//! A port of `src/gnusto/commands.py`: [`handle_command`] runs one command
//! against a [`GameSession`] and returns the blocks to show and, for the
//! commands only the front end can carry out, an [`CommandAction`].
//!
//! One difference from Python: `/save` and `/load` also write and read the
//! knowledge graph (`<slot>.knowledge.json`, beside the game save), as the web
//! UI's save does. Python's terminal `/load` kept the graph of the game it
//! replaced.

use std::path::Path;
use std::time::SystemTime;

use chrono::{DateTime, Local};
use grue::{Map, SaveError, Value, readable};
use grue_syntax::{ExprKind, parse, to_string};

use crate::agent::{Engine, GameSession, RuntimeEngine, TurnRecord};
use crate::blocks::{ContentBlock, Level};
use crate::knowledge::KnowledgeGraph;

/// What only the front end can do for a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandAction {
    /// Leave the game.
    Quit,
    /// Clear the screen.
    Clear,
    /// Start the game again, with a new session.
    Reset,
}

/// What a command gave.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandResult {
    /// Blocks to show, in order.
    pub blocks: Vec<ContentBlock>,
    /// Something for the front end to do after showing them.
    pub action: Option<CommandAction>,
}

impl CommandResult {
    fn say(text: impl Into<String>) -> CommandResult {
        CommandResult::say_at(text, Level::Info)
    }

    fn say_at(text: impl Into<String>, level: Level) -> CommandResult {
        CommandResult {
            blocks: vec![ContentBlock::system(text, level)],
            action: None,
        }
    }

    fn error(text: impl Into<String>) -> CommandResult {
        CommandResult::say_at(text, Level::Error)
    }
}

/// The help text of `/help`.
pub const HELP_TEXT: &str = "Available commands:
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

/// A game session as the commands see it: the real game.
pub type Session = GameSession<RuntimeEngine>;

/// Runs the slash command `command` (with its leading `/`). Saves go under
/// `saves` (see [`grue::saves_root`]).
pub fn handle_command(command: &str, session: &mut Session, saves: &Path) -> CommandResult {
    let rest = command.strip_prefix('/').unwrap_or(command).trim_start();
    let (cmd, arg) = match rest.split_once(char::is_whitespace) {
        Some((cmd, arg)) => (cmd, arg.trim_start()),
        None => (rest, ""),
    };
    let cmd = cmd.to_lowercase();

    match cmd.as_str() {
        "help" | "h" | "?" => CommandResult::say(HELP_TEXT),
        "save" => save(session, saves, slot(arg)),
        "load" => load(session, saves, slot(arg)),
        "saves" => saves_list(session, saves),
        "look" | "l" => match session.engine.room_block() {
            Ok(block) => CommandResult {
                blocks: vec![block],
                action: None,
            },
            Err(e) => CommandResult::error(format!("Error: {e}")),
        },
        "debug" | "d" => match arg.to_lowercase().as_str() {
            "on" => debug(session, true),
            "off" => debug(session, false),
            "" => debug(session, !session.debug),
            _ => CommandResult::say("Usage: /debug [on|off]"),
        },
        "state" | "s" => match debug_context(session) {
            Ok(text) => CommandResult::say(text),
            Err(e) => CommandResult::error(format!("Error: {e}")),
        },
        "history" => history(session),
        "hint" => match session.hint() {
            Ok(text) => CommandResult::say(text),
            Err(e) => CommandResult::error(format!("Error getting hints: {e}")),
        },
        "kg" => knowledge(session, arg),
        "eval" => eval(session, arg),
        "clear" => CommandResult {
            blocks: Vec::new(),
            action: Some(CommandAction::Clear),
        },
        "reset" => CommandResult {
            blocks: vec![ContentBlock::system("Game reset.", Level::Info)],
            action: Some(CommandAction::Reset),
        },
        "quit" | "q" => CommandResult {
            blocks: Vec::new(),
            action: Some(CommandAction::Quit),
        },
        _ => CommandResult::say(format!("Unknown command: /{cmd}")),
    }
}

fn slot(arg: &str) -> &str {
    if arg.is_empty() { "default" } else { arg }
}

fn game_name(session: &Session) -> String {
    match session.engine.runtime.game().world().name.as_str() {
        "" => "unknown".to_owned(),
        name => name.to_owned(),
    }
}

fn save(session: &mut Session, saves: &Path, slot: &str) -> CommandResult {
    let rt = &mut session.engine.runtime;
    let history: Vec<Value> = session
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
    let name = game_name(session);
    let saved = grue::save_game(
        &session.engine.runtime,
        saves,
        slot,
        &history,
        &session.summaries,
    )
    .map_err(|e| e.to_string())
    .and_then(|path| {
        session
            .knowledge
            .save(saves, &name, slot)
            .map(|_| path)
            .map_err(|e| e.to_string())
    });
    match saved {
        Ok(path) => CommandResult::say(format!("Game saved to {}", path.display())),
        Err(e) => CommandResult::error(format!("Error saving: {e}")),
    }
}

/// A string field of a saved turn; `""` if it has none.
fn saved_text(turn: &Map, key: &Value) -> String {
    match turn.get(key) {
        Some(Value::Str(s)) => s.to_string(),
        _ => String::new(),
    }
}

/// A list-of-strings field of a saved turn.
fn saved_texts(turn: &Map, key: &Value) -> Vec<String> {
    match turn.get(key) {
        Some(Value::List(items)) => items
            .iter()
            .filter_map(|v| match v {
                Value::Str(s) => Some(s.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn load(session: &mut Session, saves: &Path, slot: &str) -> CommandResult {
    let loaded = match grue::load_game(&mut session.engine.runtime, saves, slot) {
        Ok(loaded) => loaded,
        Err(SaveError::NotFound(_)) => {
            return CommandResult::error(format!("No save found for slot '{slot}'"));
        }
        Err(e) => return CommandResult::error(format!("Error loading: {e}")),
    };
    let mut blocks: Vec<ContentBlock> = loaded
        .warnings
        .iter()
        .map(|w| ContentBlock::system(format!("Warning: {w}"), Level::Warning))
        .collect();

    let names = session.engine.runtime.interp().names_mut();
    let mut key = |k: &str| Value::Keyword(names.intern(k));
    let (room, command, actions, results, narrative) = (
        key("room"),
        key("command"),
        key("actions"),
        key("results"),
        key("narrative"),
    );
    session.turn_history = loaded
        .history
        .iter()
        .map(|turn| TurnRecord {
            room: saved_text(turn, &room),
            player_command: saved_text(turn, &command),
            actions: saved_texts(turn, &actions),
            results: saved_texts(turn, &results),
            narrative: saved_text(turn, &narrative),
        })
        .collect();
    session.summaries = loaded.summaries;
    match KnowledgeGraph::load(saves, &game_name(session), slot) {
        Ok(graph) => session.knowledge = graph,
        Err(e) => return CommandResult::error(format!("Error loading: {e}")),
    }
    blocks.push(ContentBlock::system(
        format!(
            "Game loaded ({} turns, {} summaries)",
            session.turn_history.len(),
            session.summaries.len()
        ),
        Level::Info,
    ));
    match session.engine.room_block() {
        Ok(room) => blocks.push(room),
        Err(e) => blocks.push(ContentBlock::system(
            format!("Error loading: {e}"),
            Level::Error,
        )),
    }
    CommandResult {
        blocks,
        action: None,
    }
}

/// A save's modification time as Python's `isoformat(timespec="seconds")` in
/// local time.
fn timestamp(time: SystemTime) -> String {
    DateTime::<Local>::from(time)
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string()
}

fn saves_list(session: &Session, saves: &Path) -> CommandResult {
    match grue::list_saves(saves, &game_name(session)) {
        Ok(list) if list.is_empty() => CommandResult::say("No saves found."),
        Ok(list) => {
            let mut lines = vec!["Available saves:".to_owned()];
            lines.extend(
                list.iter()
                    .map(|s| format!("  {}: {}", s.slot, timestamp(s.modified))),
            );
            CommandResult::say(lines.join("\n"))
        }
        Err(e) => CommandResult::error(format!("Error: {e}")),
    }
}

fn debug(session: &mut Session, on: bool) -> CommandResult {
    session.debug = on;
    CommandResult::say(format!("Debug mode: {}", if on { "on" } else { "off" }))
}

fn history(session: &Session) -> CommandResult {
    if session.turn_history.is_empty() {
        return CommandResult::say("No turns yet.");
    }
    let mut lines = Vec::new();
    for (i, turn) in session.turn_history.iter().enumerate() {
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
    CommandResult::say(lines.join("\n"))
}

fn knowledge(session: &Session, arg: &str) -> CommandResult {
    let graph = &session.knowledge;
    if arg.is_empty() {
        // The map, the entities, and the recent history.
        let sections = [
            graph.map_summary(),
            graph.entities_summary(),
            graph.history(None, None, 10),
        ];
        CommandResult::say(sections.join("\n\n"))
    } else if arg.to_lowercase() == "map" {
        CommandResult::say(graph.map_summary())
    } else if arg.starts_with('@') {
        CommandResult::say(graph.recall(arg))
    } else {
        CommandResult::say(graph.search(arg))
    }
}

/// The effect constructors `/eval` applies to the game, rather than just
/// evaluating: `(move @key @player)` puts the key in the player's hands, as in
/// `grue-repl`.
const EFFECTS: [&str; 9] = [
    "move", "take", "set", "set-in", "inc", "dec", "queue", "dequeue", "expose",
];

/// `/eval`: a Grue expression, evaluated in the running game, and shown in its
/// readable form. An effect constructor (see [`EFFECTS`]) is applied. What the
/// expression `(print ...)`s comes first.
fn eval(session: &mut Session, arg: &str) -> CommandResult {
    if arg.is_empty() {
        return CommandResult::say("Usage: /eval <grue-expression>");
    }
    let rt = &mut session.engine.runtime;
    let expr = match parse(arg, rt.interp().names_mut()) {
        Ok(expr) => expr,
        Err(e) => return CommandResult::error(format!("Error: {}", e.with_position(arg))),
    };
    // As in Python, only a form with a head is evaluated.
    let ExprKind::List(items) = &expr.kind else {
        return CommandResult::error("Error: Expected S-expression list");
    };
    let Some(head) = items.first() else {
        return CommandResult::error("Error: Expected S-expression list");
    };
    let effect = match &head.kind {
        ExprKind::Symbol(name) => {
            EFFECTS.contains(&rt.names().resolve(*name).to_lowercase().as_str())
        }
        _ => false,
    };
    let result = rt.interp().eval(&expr, &None).and_then(|value| {
        if effect {
            rt.apply_setup(&value)?;
            Ok(None)
        } else {
            Ok(Some(value))
        }
    });
    let mut lines = rt.interp().take_output();
    match result {
        Ok(Some(value)) => {
            lines.push(format!("=> {}", readable(&value, rt.names())));
            CommandResult::say(lines.join("\n"))
        }
        Ok(None) => {
            lines.push(format!("[OK: {}]", to_string(&expr, rt.names())));
            CommandResult::say(lines.join("\n"))
        }
        Err(e) => {
            lines.push(format!("Error: {}", e.message));
            CommandResult::say_at(lines.join("\n"), Level::Error)
        }
    }
}

/// What the model would be shown: the story so far, the recent turns, and
/// the current state (`format_debug_context`; `/state`).
///
/// # Errors
/// The game could not describe itself.
pub fn debug_context(session: &mut Session) -> Result<String, grue::GrueError> {
    let mut lines: Vec<String> = vec!["## Story So Far".to_owned()];
    if session.summaries.is_empty() {
        lines.push("(no summaries yet)".to_owned());
    } else {
        lines.push(format!("({} summary blocks)", session.summaries.len()));
        for (i, summary) in session.summaries.iter().enumerate() {
            lines.push(format!("  [{}] {summary}", i + 1));
        }
    }
    lines.push(String::new());

    lines.push("## Recent Turns".to_owned());
    if session.turn_history.is_empty() {
        lines.push("(no turns yet)".to_owned());
    } else {
        let actions: usize = session
            .turn_history
            .iter()
            .map(|t| t.actions.len().max(1))
            .sum();
        lines.push(format!(
            "({} turns, {actions} actions)",
            session.turn_history.len()
        ));
        lines.push(String::new());
        for turn in &session.turn_history {
            lines.push(format!("[FULL] {}", turn.to_summary()));
        }
    }
    lines.push(String::new());

    lines.push("## Current Game State".to_owned());
    lines.push(session.engine.state()?.to_context_string());
    Ok(lines.join("\n"))
}
