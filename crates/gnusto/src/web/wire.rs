//! The WebSocket wire format: what the Svelte UI reads (`webui/src/lib/types.ts`).
//!
//! Python's `json.dumps` is the reference, byte for byte: `", "` and `": "`
//! separators, every non-ASCII character escaped as `\uXXXX` (surrogate pairs
//! above the BMP), keys in the order the server built them. [`to_json`] writes
//! that format for any [`Serialize`] value, so a [`ContentBlock`] or a message
//! below is exactly what `web.py` sent.

use std::io;

use serde::Serialize;
use serde_json::ser::Formatter;

use crate::blocks::{ContentBlock, EntityInfo, ExitDetail};
use crate::scene::SceneContext;

/// `json.dumps`'s layout: `{"a": 1, "b": [1, 2]}`, ASCII only.
struct PythonFormatter;

impl Formatter for PythonFormatter {
    fn begin_array_value<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        if first {
            Ok(())
        } else {
            writer.write_all(b", ")
        }
    }

    fn begin_object_key<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        if first {
            Ok(())
        } else {
            writer.write_all(b", ")
        }
    }

    fn begin_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b": ")
    }

    fn write_string_fragment<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        fragment: &str,
    ) -> io::Result<()> {
        // serde_json escapes quotes, backslashes and control characters itself
        // and hands the runs in between to this method.
        let mut plain = String::new();
        for c in fragment.chars() {
            if c.is_ascii() {
                plain.push(c);
            } else {
                writer.write_all(plain.as_bytes())?;
                plain.clear();
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    write!(writer, "\\u{unit:04x}")?;
                }
            }
        }
        writer.write_all(plain.as_bytes())
    }
}

/// `value` as `json.dumps` would write it.
///
/// # Panics
/// Never for the types in this module: they are plain data.
#[must_use]
pub fn to_json(value: &impl Serialize) -> String {
    let mut out = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut out, PythonFormatter);
    value
        .serialize(&mut ser)
        .expect("wire messages are plain data");
    String::from_utf8(out).expect("JSON is UTF-8")
}

/// A saved game in a `saves-list`.
#[derive(Serialize)]
pub struct SaveInfo {
    /// The slot name.
    pub slot: String,
    /// When it was saved, local time, `YYYY-MM-DDTHH:MM:SS`.
    pub timestamp: String,
}

/// A JSON value with its keys in source order (`serde_json::Value` sorts them).
#[derive(Clone, Debug, PartialEq)]
pub enum OrderedJson {
    /// `null`.
    Null,
    /// `true` / `false`.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A string.
    Str(String),
    /// A list.
    List(Vec<OrderedJson>),
    /// An object.
    Map(Vec<(String, OrderedJson)>),
}

impl Serialize for OrderedJson {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::{SerializeMap, SerializeSeq};
        match self {
            OrderedJson::Null => s.serialize_unit(),
            OrderedJson::Bool(b) => s.serialize_bool(*b),
            OrderedJson::Int(n) => s.serialize_i64(*n),
            OrderedJson::Str(text) => s.serialize_str(text),
            OrderedJson::List(items) => {
                let mut seq = s.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            OrderedJson::Map(pairs) => {
                let mut map = s.serialize_map(Some(pairs.len()))?;
                for (k, v) in pairs {
                    map.serialize_entry(k, v)?;
                }
                map.end()
            }
        }
    }
}

/// Everything the server sends. The tag is the message's `type`.
#[derive(Serialize)]
#[serde(tag = "type")]
pub enum Out<'a> {
    /// The game's colours and font, once per (re)start, when it declares any.
    #[serde(rename = "theme")]
    Theme {
        /// `:visual-style :swatches`.
        #[serde(skip_serializing_if = "Option::is_none")]
        swatches: Option<OrderedJson>,
        /// `:visual-style :ui-font`.
        #[serde(rename = "uiFont", skip_serializing_if = "Option::is_none")]
        ui_font: Option<OrderedJson>,
    },
    /// Which scene entities have art.
    #[serde(rename = "scene_context")]
    SceneContext {
        /// The entities, by id.
        entities: &'a SceneContext,
    },
    /// Blocks to append to the story.
    #[serde(rename = "blocks")]
    Blocks {
        /// The blocks.
        blocks: &'a [ContentBlock],
    },
    /// The turn is over; the player may type.
    #[serde(rename = "turn_complete")]
    TurnComplete,
    /// Wipe the story.
    #[serde(rename = "clear")]
    Clear,
    /// The game is over; the server hangs up.
    #[serde(rename = "quit")]
    Quit,
    /// The sidebar after a turn that did not change rooms.
    #[serde(rename = "state_update")]
    StateUpdate {
        /// Exits.
        exits: &'a [ExitDetail],
        /// Things here.
        objects: &'a [EntityInfo],
        /// What the player carries.
        inventory: &'a [EntityInfo],
    },
    /// The answer to `get-state`.
    #[serde(rename = "state-context")]
    StateContext {
        /// What the model would be shown.
        content: &'a str,
    },
    /// The answer to `get-kg`.
    #[serde(rename = "kg-context")]
    KgContext {
        /// The knowledge graph's answer.
        content: &'a str,
    },
    /// The answer to `list-saves`.
    #[serde(rename = "saves-list")]
    SavesList {
        /// Newest first.
        saves: &'a [SaveInfo],
    },
    /// The answer to `save`.
    #[serde(rename = "save-result")]
    SaveResult {
        /// Whether it worked.
        success: bool,
        /// What to tell the player.
        message: &'a str,
    },
    /// The answer to `load`.
    #[serde(rename = "load-result")]
    LoadResult {
        /// Whether it worked.
        success: bool,
        /// What to tell the player.
        message: &'a str,
    },
}
