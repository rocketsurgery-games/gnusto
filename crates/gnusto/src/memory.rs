//! The agent's memory in a save file.
//!
//! A save holds the game and, beside it, the agent's turn records and
//! summaries (`:history` and `:summaries`), so a loaded game goes on with the
//! story the model has been told. A port of the parts of `save_game` /
//! `load_game` callers in `gnusto` (`commands.py`, `web.py`) that map
//! `TurnRecord`s to and from the save's data.

use std::path::{Path, PathBuf};

use grue::{Loaded, Map, Runtime, SaveError, Value};
use grue_syntax::Interner;

use crate::agent::{GameSession, RuntimeEngine, TurnRecord};

/// Saves the game and the session's memory to `slot` under `root`; returns
/// the file written.
///
/// # Errors
/// A value cannot be saved (nothing is written) or the file cannot be written.
pub fn save_session(
    session: &mut GameSession<RuntimeEngine>,
    root: &Path,
    slot: &str,
) -> Result<PathBuf, SaveError> {
    let rt = &mut session.engine.runtime;
    let history: Vec<Value> = session
        .turn_history
        .iter()
        .map(|turn| turn_map(turn, rt.interp().names_mut()))
        .collect();
    grue::save_game(rt, root, slot, &history, &session.summaries)
}

/// One turn record as the map a save stores. Python's save prints the room
/// (the string `@terminal-room`) as an entity, not as a string, and a Rust
/// save of the same session must be the same bytes; [`grue::turn_map`] writes
/// it as a string, so this builds the map itself.
fn turn_map(turn: &TurnRecord, names: &mut Interner) -> Value {
    let strings = |items: &[String]| Value::list(items.iter().map(|s| Value::str(s)).collect());
    let room = if turn.room.starts_with('@') {
        Value::Entity(names.intern(&turn.room))
    } else {
        Value::str(&turn.room)
    };
    let mut key = |k: &str| Value::Keyword(names.intern(k));
    Value::Map(Map::from_pairs([
        (key("room"), room),
        (key("command"), Value::str(&turn.player_command)),
        (key("actions"), strings(&turn.actions)),
        (key("results"), strings(&turn.results)),
        (key("narrative"), Value::str(&turn.narrative)),
    ]))
}

/// Loads `slot` under `root` into the game and replaces the session's memory
/// with the save's.
///
/// # Errors
/// There is no such save, or it is not a readable save of this version (the
/// game is left as it was).
pub fn load_session(
    session: &mut GameSession<RuntimeEngine>,
    root: &Path,
    slot: &str,
) -> Result<Loaded, SaveError> {
    let loaded = grue::load_game(&mut session.engine.runtime, root, slot)?;
    let rt = &session.engine.runtime;
    session.turn_history = loaded
        .history
        .iter()
        .map(|map| turn_from_map(rt, map))
        .collect();
    session.summaries.clone_from(&loaded.summaries);
    Ok(loaded)
}

/// A turn record from a save's map; a missing field is empty.
fn turn_from_map(rt: &Runtime, map: &Map) -> TurnRecord {
    let get = |key: &str| {
        rt.names()
            .get(key)
            .and_then(|name| map.get(&Value::Keyword(name)))
    };
    let text = |key: &str| match get(key) {
        Some(Value::Str(s)) => s.to_string(),
        // The room, in a save that Python wrote (or this module did).
        Some(Value::Entity(name)) => rt.names().resolve(*name).to_owned(),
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
