//! The canonical state dump and canonical JSON of `docs/conformance.md`.
//!
//! The trace format (`docs/conformance.md`) is the reference: [`dump_state`] is its
//! state dump, [`encode_value`] its value encoding, and
//! [`canonical_json`] its `canonical_json` (keys sorted by code point, no
//! whitespace, every non-ASCII character escaped `\uXXXX`). The conformance
//! traces and the cross-implementation save tests both compare through it.

use std::fmt::Write;

use grue_syntax::{Interner, to_string};

use crate::runtime::Runtime;
use crate::value::{Function, Value};

/// A JSON value. Objects are kept as written and sorted when printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Json {
    /// `null`
    Null,
    /// `true` / `false`
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A string.
    Str(String),
    /// An array.
    Arr(Vec<Json>),
    /// An object.
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// A one-key object: how the format tags a non-JSON-native value.
    #[must_use]
    pub fn tagged(tag: &str, value: Json) -> Json {
        Json::Obj(vec![(tag.to_owned(), value)])
    }

    /// A string.
    #[must_use]
    pub fn str(s: &str) -> Json {
        Json::Str(s.to_owned())
    }
}

/// Compact, key-sorted, ASCII-only JSON: the one serialization of the format.
#[must_use]
pub fn canonical_json(json: &Json) -> String {
    let mut out = String::new();
    write_json(&mut out, json);
    out
}

/// Appends the canonical JSON of `json` to `out`.
pub fn write_json(out: &mut String, json: &Json) {
    match json {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Int(i) => {
            write!(out, "{i}").expect("writing to a String cannot fail");
        }
        Json::Str(s) => write_string(out, s),
        Json::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json(out, item);
            }
            out.push(']');
        }
        Json::Obj(entries) => {
            let mut sorted: Vec<&(String, Json)> = entries.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            out.push('{');
            for (i, (key, value)) in sorted.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(out, key);
                out.push(':');
                write_json(out, value);
            }
            out.push('}');
        }
    }
}

/// A JSON string as Python's `json.dumps(..., ensure_ascii=True)` writes it:
/// anything outside space..`~` is escaped, with surrogate pairs above U+FFFF.
fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(ch),
            c => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    write!(out, "\\u{unit:04x}").expect("writing to a String cannot fail");
                }
            }
        }
    }
    out.push('"');
}

/// A runtime value as JSON, keeping Grue types distinct: nil, booleans,
/// integers, strings and lists are JSON-native; the rest are one-key objects
/// (`{"ent": "@key"}`, `{"kw": "open"}`, `{"sym": "foo"}`,
/// `{"map": [[k, v], ...]}` in insertion order, `{"fn": {...}}`).
#[must_use]
pub fn encode_value(v: &Value, names: &Interner) -> Json {
    match v {
        Value::Nil => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::Int(*i),
        Value::Str(s) => Json::str(s),
        Value::Entity(n) => Json::tagged("ent", Json::str(names.resolve(*n))),
        Value::Keyword(n) => Json::tagged("kw", Json::str(names.resolve(*n))),
        Value::Symbol(n) => Json::tagged("sym", Json::str(names.resolve(*n))),
        Value::List(items) => crate::value::guarded(|| {
            Json::Arr(items.iter().map(|x| encode_value(x, names)).collect())
        }),
        Value::Map(m) => crate::value::guarded(|| {
            Json::tagged(
                "map",
                Json::Arr(
                    m.iter()
                        .map(|(k, x)| {
                            Json::Arr(vec![encode_value(k, names), encode_value(x, names)])
                        })
                        .collect(),
                ),
            )
        }),
        Value::Fn(f) => match &**f {
            Function::Closure(c) => Json::tagged(
                "fn",
                Json::Obj(vec![
                    (
                        "params".to_owned(),
                        Json::Arr(
                            c.params
                                .iter()
                                .map(|p| Json::str(names.resolve(*p)))
                                .collect(),
                        ),
                    ),
                    ("body".to_owned(), Json::Str(to_string(&c.body, names))),
                ]),
            ),
            Function::Builtin(_) => Json::tagged("opaque", Json::str("Builtin")),
        },
        Value::Effect(_) => Json::tagged("opaque", Json::str("Effect")),
        Value::EffectList(_) => Json::tagged("opaque", Json::str("EffectList")),
    }
}

/// A queue's event as the dump (and Python's queue) names it: `tick`, not
/// `@tick`.
fn queue_name(entity: &str) -> &str {
    entity.strip_prefix('@').unwrap_or(entity)
}

/// The canonical dump of the whole mutable state: the player, the score and
/// moves, every room and object (location and *all* properties), the room
/// names, and the event queue in firing order.
#[must_use]
pub fn dump_state(rt: &Runtime) -> Json {
    let names = rt.names();
    let player = rt.player();
    let prop = |text: &str| {
        names
            .get(text)
            .and_then(|n| rt.raw_property(player, n))
            .map_or(Json::Int(0), |v| encode_value(&v, names))
    };
    let mut objects = Vec::new();
    let mut rooms = Vec::new();
    for entity in rt.entities() {
        let name = names.resolve(entity).to_owned();
        let properties = rt
            .raw_properties(entity)
            .into_iter()
            .map(|(k, v)| (names.resolve(k).to_owned(), encode_value(&v, names)))
            .collect();
        objects.push((
            name.clone(),
            Json::Obj(vec![
                (
                    "location".to_owned(),
                    rt.object_location(entity)
                        .map_or(Json::Null, |l| Json::str(names.resolve(l))),
                ),
                ("properties".to_owned(), Json::Obj(properties)),
            ]),
        ));
        if rt.is_room(entity) {
            rooms.push(name);
        }
    }
    rooms.sort();
    Json::Obj(vec![
        ("player".to_owned(), Json::str(names.resolve(player))),
        ("score".to_owned(), prop("score")),
        ("moves".to_owned(), prop("moves")),
        ("objects".to_owned(), Json::Obj(objects)),
        (
            "rooms".to_owned(),
            Json::Arr(rooms.iter().map(|r| Json::str(r)).collect()),
        ),
        (
            "queue".to_owned(),
            Json::Arr(
                rt.queue()
                    .into_iter()
                    .map(|(event, countdown)| {
                        Json::Arr(vec![
                            Json::str(queue_name(names.resolve(event))),
                            countdown.map_or(Json::Null, Json::Int),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}
