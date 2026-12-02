//! Saving and loading a game (`docs/grue-semantics.md` section 9): a port of
//! `src/grue/save.py`, version 2.
//!
//! A save is one `(save ...)` form written with the readable printer and
//! read back with the ordinary reader, as quoted data; it has no syntax or
//! parser of its own:
//!
//! ```text
//! ; Grue save file
//! (save
//!   :version 2
//!   :game "Test Game"
//!   :objects (
//!     (@coin :location @vault :properties {:shiny true :tags (:a "b")})
//!     (@vault :location nil :properties {:lit true})
//!   )
//!   :queues (
//!     ("tick" 3)
//!   )
//!   :history ({:room @lobby :command "look" :actions ("look @lobby")
//!              :results ("Done.") :narrative "..."})
//!   :summaries ("...")
//! )
//! ```
//!
//! Saving and loading is the identity on every value Grue can hold. Only
//! data is saved: a function, an effect, or a symbol or keyword the reader
//! would not read back as itself is a [`SaveError`], raised before anything
//! is written. The text is a function of the state alone, so saving, loading
//! and saving again gives identical bytes. A file of any other `:version`
//! (there is no migration) or that is not a well-formed save is rejected
//! before the running game is touched.
//!
//! Queue events are saved as the plain strings the queue is keyed by
//! (`"tick"`, not `@tick`), as `save.py` writes them.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use grue_syntax::{Interner, Name, parse_all};
use rustc_hash::FxHashSet;

use crate::print::{quote_string, readable};
use crate::runtime::Runtime;
use crate::value::{Map, Value};

/// The format version. Bump it whenever the file layout changes.
pub const SAVE_VERSION: i64 = 2;

const HEADER: &str = "; Grue save file";

/// A value cannot be saved, or a save file cannot be read.
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// A value in the state cannot be saved, or the file is not a readable
    /// save of this format version.
    #[error("{0}")]
    Invalid(String),
    /// The file could not be read or written.
    #[error("{}: {source}", path.display())]
    Io {
        /// The path.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// There is no save in the slot.
    #[error("Save file not found: {}", .0.display())]
    NotFound(PathBuf),
}

fn invalid<T>(message: impl Into<String>) -> Result<T, SaveError> {
    Err(SaveError::Invalid(message.into()))
}

/// The parsed contents of a save file.
#[derive(Clone, Debug)]
pub struct SaveData {
    /// The format version (always [`SAVE_VERSION`]).
    pub version: i64,
    /// The game's name.
    pub game: String,
    /// Every saved entity, in file order.
    pub objects: Vec<SavedObject>,
    /// The event queue in firing order.
    pub queues: Vec<SavedQueue>,
    /// The agent's turn records, as maps with keyword keys.
    pub history: Vec<Map>,
    /// The agent's narrative summaries.
    pub summaries: Vec<String>,
}

/// One entity's saved state.
#[derive(Clone, Debug)]
pub struct SavedObject {
    /// The entity, `@name`.
    pub name: Name,
    /// Where it is, if anywhere.
    pub location: Option<Name>,
    /// Its properties.
    pub properties: Vec<(Name, Value)>,
}

/// One queued event.
#[derive(Clone, Debug)]
pub struct SavedQueue {
    /// The event: a string (`"tick"`) or an entity (`@tick`).
    pub event: String,
    /// Turns until it fires; `None` is indefinite.
    pub countdown: Option<i64>,
}

/// What loading a save gives back to the front end.
#[derive(Clone, Debug, Default)]
pub struct Loaded {
    /// The agent's turn records.
    pub history: Vec<Map>,
    /// The agent's narrative summaries.
    pub summaries: Vec<String>,
    /// Things the load tolerated: a save of another game, an unknown object
    /// or event.
    pub warnings: Vec<String>,
}

// --- writing -----------------------------------------------------------------

/// Whether the reader turns `text` back into exactly `value`'s atom.
fn reads_back(text: &str, value: &Value, names: &Interner) -> bool {
    let mut scratch = Interner::new();
    let Ok(forms) = parse_all(text, &mut scratch) else {
        return false;
    };
    let [form] = forms.as_slice() else {
        return false;
    };
    let back = Value::from_datum(form, &scratch);
    match (value, &back) {
        (Value::Keyword(a), Value::Keyword(b))
        | (Value::Symbol(a), Value::Symbol(b))
        | (Value::Entity(a), Value::Entity(b)) => names.resolve(*a) == scratch.resolve(*b),
        _ => false,
    }
}

/// Errors unless `value` is saved and read back unchanged.
fn check(value: &Value, where_: &str, names: &Interner) -> Result<(), SaveError> {
    match value {
        Value::Nil | Value::Bool(_) | Value::Int(_) | Value::Str(_) => Ok(()),
        Value::Keyword(_) | Value::Symbol(_) | Value::Entity(_) => {
            let text = readable(value, names);
            if reads_back(&text, value, names) {
                Ok(())
            } else {
                invalid(format!(
                    "{where_}: {} {text:?} does not read back as itself",
                    value.type_name()
                ))
            }
        }
        Value::List(items) => crate::value::guarded(|| {
            items
                .iter()
                .enumerate()
                .try_for_each(|(i, item)| check(item, &format!("{where_}[{i}]"), names))
        }),
        Value::Map(m) => crate::value::guarded(|| {
            for (k, v) in m.iter() {
                check(k, &format!("{where_} key"), names)?;
                check(v, &format!("{where_} {}", readable(k, names)), names)?;
            }
            Ok(())
        }),
        Value::Fn(_) | Value::Effect(_) | Value::EffectList(_) => invalid(format!(
            "{where_}: a {} value cannot be saved",
            value.type_name()
        )),
    }
}

/// The saved form of one value.
fn text(value: &Value, where_: &str, names: &Interner) -> Result<String, SaveError> {
    check(value, where_, names)?;
    Ok(readable(value, names))
}

/// One agent turn record as the map a save stores.
#[must_use]
pub fn turn_map(
    room: &str,
    command: &str,
    actions: &[String],
    results: &[String],
    narrative: &str,
    names: &mut Interner,
) -> Value {
    let strings = |items: &[String]| Value::list(items.iter().map(|s| Value::str(s)).collect());
    let mut key = |k: &str| Value::Keyword(names.intern(k));
    Value::Map(Map::from_pairs([
        (key("room"), Value::str(room)),
        (key("command"), Value::str(command)),
        (key("actions"), strings(actions)),
        (key("results"), strings(results)),
        (key("narrative"), Value::str(narrative)),
    ]))
}

/// The text of a save file for the runtime's current state.
///
/// # Errors
/// [`SaveError::Invalid`] if a value cannot be saved.
pub fn render_save(
    rt: &Runtime,
    history: &[Value],
    summaries: &[String],
) -> Result<String, SaveError> {
    let names = rt.names();
    let game_name = match rt.game().world().name.as_str() {
        "" => "unknown",
        name => name,
    };
    let mut lines = vec![
        HEADER.to_owned(),
        "(save".to_owned(),
        format!("  :version {SAVE_VERSION}"),
        format!("  :game {}", quote_string(game_name)),
        "  :objects (".to_owned(),
    ];
    let mut entities = rt.entities();
    entities.sort_by(|a, b| names.resolve(*a).cmp(names.resolve(*b)));
    for entity in entities {
        let name = names.resolve(entity);
        let where_ = format!("object {name}");
        let location = match rt.object_location(entity) {
            None => "nil".to_owned(),
            Some(l) => text(&Value::Entity(l), &format!("{where_} :location"), names)?,
        };
        let mut props = rt.raw_properties(entity);
        props.sort_by(|a, b| names.resolve(a.0).cmp(names.resolve(b.0)));
        let props = Value::Map(Map::from_pairs(
            props.into_iter().map(|(k, v)| (Value::Keyword(k), v)),
        ));
        lines.push(format!(
            "    ({name} :location {location} :properties {})",
            text(&props, &format!("{where_} :properties"), names)?
        ));
    }
    lines.push("  )".to_owned());

    lines.push("  :queues (".to_owned());
    for (event, countdown) in rt.queue() {
        let event = names.resolve(event);
        let event = event.strip_prefix('@').unwrap_or(event);
        let countdown = countdown.map_or_else(|| "nil".to_owned(), |n| n.to_string());
        lines.push(format!("    ({} {countdown})", quote_string(event)));
    }
    lines.push("  )".to_owned());

    if !history.is_empty() {
        lines.push("  :history (".to_owned());
        for (i, turn) in history.iter().enumerate() {
            lines.push(format!(
                "    {}",
                text(turn, &format!("history turn {}", i + 1), names)?
            ));
        }
        lines.push("  )".to_owned());
    }
    if !summaries.is_empty() {
        lines.push("  :summaries (".to_owned());
        for summary in summaries {
            lines.push(format!("    {}", quote_string(summary)));
        }
        lines.push("  )".to_owned());
    }
    lines.push(")".to_owned());
    Ok(lines.join("\n") + "\n")
}

// --- reading -----------------------------------------------------------------

/// `:key value ...` pairs as `(name, value)`, rejecting anything unexpected.
fn fields(
    items: &[Value],
    required: &[&str],
    optional: &[&str],
    what: &str,
    names: &Interner,
) -> Result<Vec<(String, Value)>, SaveError> {
    if items.len() % 2 != 0 {
        return invalid(format!("{what}: expected :key value pairs"));
    }
    let mut out: Vec<(String, Value)> = Vec::new();
    for pair in items.chunks_exact(2) {
        let Value::Keyword(key) = &pair[0] else {
            return invalid(format!(
                "{what}: expected a :keyword, got {}",
                readable(&pair[0], names)
            ));
        };
        let key = names.resolve(*key);
        if !required.contains(&key) && !optional.contains(&key) {
            return invalid(format!("{what}: unknown field :{key}"));
        }
        if out.iter().any(|(k, _)| k == key) {
            return invalid(format!("{what}: duplicate field :{key}"));
        }
        out.push((key.to_owned(), pair[1].clone()));
    }
    for name in required {
        if !out.iter().any(|(k, _)| k == name) {
            return invalid(format!("{what}: missing field :{name}"));
        }
    }
    Ok(out)
}

fn field<'a>(fields: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    fields.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

fn expect<'a>(
    value: &'a Value,
    kind: &str,
    what: &str,
    names: &Interner,
) -> Result<&'a Value, SaveError> {
    if value.type_name() == kind {
        Ok(value)
    } else {
        invalid(format!(
            "{what}: expected a {kind}, got {}",
            readable(value, names)
        ))
    }
}

fn expect_list<'a>(
    value: &'a Value,
    what: &str,
    names: &Interner,
) -> Result<&'a [Value], SaveError> {
    match expect(value, "list", what, names)? {
        Value::List(items) => Ok(items.as_slice()),
        _ => unreachable!("type_name `list` is a list"),
    }
}

fn expect_string(value: &Value, what: &str, names: &Interner) -> Result<String, SaveError> {
    match expect(value, "string", what, names)? {
        Value::Str(s) => Ok(s.to_string()),
        _ => unreachable!("type_name `string` is a string"),
    }
}

/// Reads the text of a save file. Names in the save are interned in `names`.
///
/// # Errors
/// [`SaveError::Invalid`] if the text is not a well-formed save of this
/// format version.
pub fn decode_save(text: &str, names: &mut Interner) -> Result<SaveData, SaveError> {
    let forms = parse_all(text, names)
        .map_err(|e| SaveError::Invalid(format!("Invalid save file: {e}")))?;
    let [form] = forms.as_slice() else {
        return invalid("Invalid save file: expected exactly one (save ...) form");
    };
    let names = &*names;
    let Value::List(items) = Value::from_datum(form, names) else {
        return invalid("Invalid save file: expected (save ...)");
    };
    let is_save = matches!(items.first(), Some(Value::Symbol(n)) if names.resolve(*n) == "save");
    if !is_save {
        return invalid("Invalid save file: expected (save ...)");
    }

    // The version comes first: a file of another version has other fields.
    let data = fields(
        &items[1..],
        &["version"],
        &["game", "objects", "queues", "history", "summaries"],
        "save",
        names,
    )?;
    let version = match field(&data, "version") {
        Some(Value::Int(v)) if *v == SAVE_VERSION => *v,
        Some(other) => {
            return invalid(format!(
                "Unsupported save version {} (this build reads {SAVE_VERSION})",
                readable(other, names)
            ));
        }
        None => unreachable!("`version` is required"),
    };
    for name in ["game", "objects", "queues"] {
        if field(&data, name).is_none() {
            return invalid(format!("save: missing field :{name}"));
        }
    }
    let game = expect_string(field(&data, "game").expect("checked"), "save :game", names)?;

    let mut objects: Vec<SavedObject> = Vec::new();
    let mut seen = FxHashSet::default();
    for entry in expect_list(
        field(&data, "objects").expect("checked"),
        "save :objects",
        names,
    )? {
        let entry_items = match entry {
            Value::List(l) if !l.is_empty() => l.as_slice(),
            other => {
                return invalid(format!(
                    "save :objects: expected (@name :location ... :properties ...), got {}",
                    readable(other, names)
                ));
            }
        };
        let Value::Entity(name) = expect(&entry_items[0], "entity", "save :objects entry", names)?
        else {
            unreachable!("type_name `entity` is an entity")
        };
        let what = format!("object {}", names.resolve(*name));
        let f = fields(
            &entry_items[1..],
            &["location", "properties"],
            &[],
            &what,
            names,
        )?;
        let location = match field(&f, "location").expect("required") {
            Value::Nil => None,
            other => match expect(other, "entity", &format!("{what} :location"), names)? {
                Value::Entity(l) => Some(*l),
                _ => unreachable!("type_name `entity` is an entity"),
            },
        };
        let Value::Map(props) = expect(
            field(&f, "properties").expect("required"),
            "map",
            &format!("{what} :properties"),
            names,
        )?
        else {
            unreachable!("type_name `map` is a map")
        };
        let mut properties = Vec::new();
        for (k, v) in props.iter() {
            let Value::Keyword(k) = expect(k, "keyword", &format!("{what} key"), names)? else {
                unreachable!("type_name `keyword` is a keyword")
            };
            properties.push((*k, v.clone()));
        }
        if !seen.insert(*name) {
            return invalid(format!(
                "save :objects: {} appears twice",
                names.resolve(*name)
            ));
        }
        objects.push(SavedObject {
            name: *name,
            location,
            properties,
        });
    }

    let mut queues: Vec<SavedQueue> = Vec::new();
    for entry in expect_list(
        field(&data, "queues").expect("checked"),
        "save :queues",
        names,
    )? {
        let [event, countdown] = (match entry {
            Value::List(l) => l.as_slice(),
            _ => &[],
        }) else {
            return invalid(format!(
                "save :queues: expected (event countdown), got {}",
                readable(entry, names)
            ));
        };
        let event = match event {
            Value::Str(s) => s.to_string(),
            Value::Entity(n) => names.resolve(*n).to_owned(),
            other => {
                return invalid(format!(
                    "save :queues: event must be a string or entity, got {}",
                    readable(other, names)
                ));
            }
        };
        let countdown = match countdown {
            Value::Nil => None,
            Value::Int(n) => Some(*n),
            other => {
                return invalid(format!(
                    "queue {event} countdown: expected a integer, got {}",
                    readable(other, names)
                ));
            }
        };
        if queues.iter().any(|q| q.event == event) {
            return invalid(format!(
                "save :queues: {} appears twice",
                quote_string(&event)
            ));
        }
        queues.push(SavedQueue { event, countdown });
    }

    let mut history = Vec::new();
    if let Some(h) = field(&data, "history") {
        for turn in expect_list(h, "save :history", names)? {
            let Value::Map(m) = expect(turn, "map", "save :history entry", names)? else {
                unreachable!("type_name `map` is a map")
            };
            for (k, _) in m.iter() {
                expect(k, "keyword", "history turn key", names)?;
            }
            history.push(m.clone());
        }
    }
    let mut summaries = Vec::new();
    if let Some(s) = field(&data, "summaries") {
        for summary in expect_list(s, "save :summaries", names)? {
            summaries.push(expect_string(summary, "save :summaries entry", names)?);
        }
    }
    Ok(SaveData {
        version,
        game,
        objects,
        queues,
        history,
        summaries,
    })
}

/// Loads save text into the runtime. The text is read completely before the
/// runtime is touched, so a bad save leaves the running game as it was.
///
/// # Errors
/// [`SaveError::Invalid`] for text that is not a save of this version, or if
/// the game's constants fail to evaluate on reset.
pub fn load_text(rt: &mut Runtime, text: &str) -> Result<Loaded, SaveError> {
    let data = decode_save(text, rt.interp().names_mut())?;
    let game_name = match rt.game().world().name.as_str() {
        "" => "unknown".to_owned(),
        name => name.to_owned(),
    };
    let mut warnings = Vec::new();
    if data.game != game_name {
        warnings.push(format!(
            "Save is for '{}', loading into '{game_name}'",
            data.game
        ));
    }
    rt.reset()
        .map_err(|e| SaveError::Invalid(format!("Cannot reset the game: {e}")))?;
    rt.apply_saved(&data, &mut warnings);
    Ok(Loaded {
        history: data.history,
        summaries: data.summaries,
        warnings,
    })
}

impl Runtime {
    /// Applies saved object states and the saved queue to the (reset) game.
    fn apply_saved(&mut self, data: &SaveData, warnings: &mut Vec<String>) {
        for object in &data.objects {
            let Some(index) = self.game.index.get(&object.name).copied() else {
                warnings.push(format!(
                    "Unknown object {}, skipping",
                    self.names().resolve(object.name)
                ));
                continue;
            };
            let mut state = self.world.state.borrow_mut();
            state.set_location(index, object.location);
            for (prop, value) in &object.properties {
                state.set_property(index, *prop, value.clone());
            }
        }
        // The queue, in saved (firing) order.
        self.world.state.borrow_mut().clear_queue();
        for entry in &data.queues {
            let entity = self.interp().intern(&format!("@{}", entry.event));
            // An event is known by its plain name; a saved `@name` entity
            // never matched a name, and is skipped.
            if entry.event.starts_with('@') || !self.game.events.contains_key(&entity) {
                warnings.push(format!("Unknown event {}, skipping", entry.event));
                continue;
            }
            self.world
                .state
                .borrow_mut()
                .queue_event(entity, entry.countdown);
        }
    }
}

// --- files -------------------------------------------------------------------

/// The default saves root, `~/.gnusto/saves`.
#[must_use]
pub fn saves_root() -> PathBuf {
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
    home.join(".gnusto").join("saves")
}

/// The save directory for a game under `root`, created if needed.
///
/// # Errors
/// [`SaveError::Io`] if it cannot be created.
pub fn save_dir(root: &Path, game_name: &str) -> Result<PathBuf, SaveError> {
    let dir = root.join(game_name);
    fs::create_dir_all(&dir).map_err(|source| SaveError::Io {
        path: dir.clone(),
        source,
    })?;
    Ok(dir)
}

/// The file for a slot: its name reduced to letters, digits, `-` and `_`
/// (`default` if none are left), plus `.save.grue`.
///
/// # Errors
/// [`SaveError::Io`] if the directory cannot be created.
pub fn save_path(root: &Path, game_name: &str, slot: &str) -> Result<PathBuf, SaveError> {
    let mut safe: String = slot
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if safe.is_empty() {
        safe = "default".to_owned();
    }
    Ok(save_dir(root, game_name)?.join(format!("{safe}.save.grue")))
}

fn game_name(rt: &Runtime) -> String {
    match rt.game().world().name.as_str() {
        "" => "unknown".to_owned(),
        name => name.to_owned(),
    }
}

/// Saves the game to a slot under `root`, returning the file written.
///
/// # Errors
/// [`SaveError::Invalid`] if a value cannot be saved (nothing is written),
/// [`SaveError::Io`] if the file cannot be written.
pub fn save_game(
    rt: &Runtime,
    root: &Path,
    slot: &str,
    history: &[Value],
    summaries: &[String],
) -> Result<PathBuf, SaveError> {
    let text = render_save(rt, history, summaries)?;
    let path = save_path(root, &game_name(rt), slot)?;
    fs::write(&path, text.as_bytes()).map_err(|source| SaveError::Io {
        path: path.clone(),
        source,
    })?;
    Ok(path)
}

/// Loads a slot under `root` into the runtime.
///
/// # Errors
/// [`SaveError::NotFound`] if the slot has no file, [`SaveError::Invalid`]
/// if it is not a readable save of this version.
pub fn load_game(rt: &mut Runtime, root: &Path, slot: &str) -> Result<Loaded, SaveError> {
    let path = save_path(root, &game_name(rt), slot)?;
    if !path.exists() {
        return Err(SaveError::NotFound(path));
    }
    let bytes = fs::read(&path).map_err(|source| SaveError::Io {
        path: path.clone(),
        source,
    })?;
    let text = String::from_utf8(bytes).map_err(|e| {
        SaveError::Invalid(format!(
            "Invalid save file {}: {e}",
            path.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        ))
    })?;
    load_text(rt, &text)
}

/// One save in a game's directory.
#[derive(Clone, Debug)]
pub struct SaveEntry {
    /// The slot name.
    pub slot: String,
    /// When the file was last written (a save holds only game state, so
    /// saving an unchanged state writes identical bytes).
    pub modified: SystemTime,
    /// The file.
    pub path: PathBuf,
}

/// The saves of a game under `root`, newest first.
///
/// # Errors
/// [`SaveError::Io`] if the directory cannot be created or read.
pub fn list_saves(root: &Path, game_name: &str) -> Result<Vec<SaveEntry>, SaveError> {
    let dir = save_dir(root, game_name)?;
    let io = |source| SaveError::Io {
        path: dir.clone(),
        source,
    };
    let mut saves = Vec::new();
    for entry in fs::read_dir(&dir).map_err(io)? {
        let path = entry.map_err(io)?.path();
        let Some(file) = path.file_name().and_then(|f| f.to_str()) else {
            continue;
        };
        let Some(slot) = file.strip_suffix(".save.grue") else {
            continue;
        };
        let modified = fs::metadata(&path).and_then(|m| m.modified()).map_err(io)?;
        saves.push(SaveEntry {
            slot: slot.to_owned(),
            modified,
            path: path.clone(),
        });
    }
    saves.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.slot.cmp(&b.slot))
    });
    Ok(saves)
}
