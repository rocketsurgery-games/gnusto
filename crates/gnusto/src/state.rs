//! The game state the agent sees: what is here, what you carry, where you can
//! go, and the text it is flattened to for the LLM's context.
//!
//! A port of `src/gnusto/state.py`. [`game_state`] reads a [`Runtime`];
//! [`GameState::to_context_string`] is the exact string the Python agent puts
//! in the model's context. Every type is [`Serialize`], and the JSON is the
//! shape of the Python dataclasses (minus `ObjectInfo.properties`, which
//! Python never filled).
//!
//! Two deliberate differences from Python, both in cases where Python is
//! unstable or broken rather than different:
//!
//! * The inventory is in definition order. Python builds it from a `set`, so
//!   its order changes from one process to the next.
//! * An object with no `:description` has the description `""`. Python gives
//!   `None`, which the context string prints as `None` and which crashes
//!   [`KnowledgeGraph::search`](crate::KnowledgeGraph::search).
//!
//! Descriptions are the literal `:description` strings; a computed
//! `(fn () ...)` description reads as empty, as in [`Runtime::object_description`].

use std::rc::Rc;

use grue::{GrueError, Name, Param, ParamType, Runtime, Value};
use grue_syntax::{Expr, ExprKind};
use serde::Serialize;

/// An object the player can see or carry, with what it holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ObjectInfo {
    /// The entity, `@lantern`.
    pub id: String,
    /// Its short name: `a brass lantern`.
    pub description: String,
    /// Its description for room listings (its `:describe` behavior's
    /// `:description`, else its `:ldesc`).
    pub ldesc: String,
    /// The verbs it answers, sorted, with their parameters: `give <@?item>`.
    pub behaviors: Vec<String>,
    /// What it holds that the player can see (never the player).
    pub contents: Vec<ObjectInfo>,
    /// `:nodesc` scenery: interactable, but left out of prose room listings.
    pub nodesc: bool,
}

impl ObjectInfo {
    /// An object with an id and a name, and nothing else.
    #[must_use]
    pub fn new(id: &str, description: &str) -> ObjectInfo {
        ObjectInfo {
            id: id.to_owned(),
            description: description.to_owned(),
            ..ObjectInfo::default()
        }
    }
}

/// A room next to the player's, for display.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RoomInfo {
    /// The room, `@kitchen`.
    pub id: String,
    /// Its name.
    pub description: String,
}

/// A way out of the player's room.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ExitInfo {
    /// The direction word.
    pub direction: String,
    /// The room it leads to, `@smith-st`.
    pub destination_id: String,
    /// That room's name, `Smith Street`.
    pub destination_name: String,
    /// The door or barrier in the way: `elevator doors`.
    pub via: Option<String>,
}

impl ExitInfo {
    /// An exit with no door.
    #[must_use]
    pub fn new(direction: &str, destination_id: &str, destination_name: &str) -> ExitInfo {
        ExitInfo {
            direction: direction.to_owned(),
            destination_id: destination_id.to_owned(),
            destination_name: destination_name.to_owned(),
            via: None,
        }
    }
}

/// What the agent knows about the world right now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct GameState {
    /// The player's room, `@terminal-room`.
    pub room: String,
    /// Its name, `Terminal Room`.
    pub room_name: String,
    /// What looking at it shows.
    pub room_description: String,
    /// The visible things at room level, each with its visible contents.
    pub visible_objects: Vec<ObjectInfo>,
    /// What the player carries, each with its visible contents.
    pub inventory: Vec<ObjectInfo>,
    /// The room's exits that lead somewhere (not message-only refusals).
    pub exits: Vec<ExitInfo>,
    /// Entities with `:known true` that are neither visible nor carried.
    pub known_entities: Vec<ObjectInfo>,
    /// The distinct rooms the exits lead to.
    pub nearby_rooms: Vec<RoomInfo>,
    /// The vehicle the player is in, and `in` or `on`.
    pub vehicle: Option<(String, String)>,
}

impl GameState {
    /// The state as the text the LLM reads. Byte-identical to Python's
    /// `GameState.to_context_string`.
    #[must_use]
    pub fn to_context_string(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        lines.push(format!("## Current Location: {}", self.room));
        if let Some((vehicle, preposition)) = &self.vehicle {
            lines.push(format!("(You are {preposition} the {vehicle})"));
        }
        lines.push(String::new());
        lines.push(self.room_description.clone());
        lines.push(String::new());

        if self.exits.is_empty() {
            lines.push("**Exits:** none".to_owned());
        } else {
            let parts: Vec<String> = self
                .exits
                .iter()
                .map(|e| match e.via.as_deref().filter(|v| !v.is_empty()) {
                    Some(via) => {
                        format!("{} -> {} (via {via})", e.direction, e.destination_name)
                    }
                    None => format!("{} -> {}", e.direction, e.destination_name),
                })
                .collect();
            lines.push(format!("**Exits:** {}", parts.join(", ")));
        }
        lines.push(String::new());

        if self.visible_objects.is_empty() {
            lines.push("**Visible objects:** none".to_owned());
        } else {
            lines.push("**Visible objects:**".to_owned());
            render_objects(&self.visible_objects, &mut lines, 0);
        }
        lines.push(String::new());

        if self.inventory.is_empty() {
            lines.push("**Inventory:** empty".to_owned());
        } else {
            lines.push("**Inventory:**".to_owned());
            render_objects(&self.inventory, &mut lines, 0);
        }

        if !self.known_entities.is_empty() {
            lines.push(String::new());
            lines.push("**Known references:**".to_owned());
            for obj in &self.known_entities {
                lines.push(format!("- {}: {}", obj.id, obj.description));
            }
        }
        lines.join("\n")
    }
}

fn render_objects(objects: &[ObjectInfo], lines: &mut Vec<String>, indent: usize) {
    let prefix = "  ".repeat(indent);
    for obj in objects {
        let behaviors = if obj.behaviors.is_empty() {
            "none".to_owned()
        } else {
            obj.behaviors.join(", ")
        };
        lines.push(format!(
            "{prefix}- {}: {} [actions: {behaviors}]",
            obj.id, obj.description
        ));
        render_objects(&obj.contents, lines, indent + 1);
    }
}

/// A behavior with its parameters, for the agent's context.
///
/// Parameters typed `:entity`, or untyped (which defaults to entity for
/// behaviors), are written `<@?name>` so the model knows to pass an entity id;
/// other types are written `<?name>`. Names are as the game wrote them, with
/// the `?`.
pub fn format_behavior(verb: &str, params: &[Param]) -> String {
    if params.is_empty() {
        return verb.to_owned();
    }
    let parts: Vec<String> = params
        .iter()
        .map(|p| match p.ty {
            None | Some(ParamType::Entity) => format!("<@{}>", p.name),
            Some(_) => format!("<{}>", p.name),
        })
        .collect();
    format!("{verb} {}", parts.join(" "))
}

/// The text of a literal `:description` / `:ldesc`; `None` if absent or
/// computed.
pub(crate) fn literal(expr: Option<&Expr>) -> Option<String> {
    match expr.map(|e| &e.kind) {
        Some(ExprKind::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

/// Reads the game state from a running game.
///
/// # Errors
/// Whatever evaluating a computed description or the room's lighting raises.
pub fn game_state(rt: &mut Runtime) -> Result<GameState, GrueError> {
    let game = Rc::clone(rt.game());
    let world = game.world();
    let room = rt.player_room();
    let room_id = room.map(|r| name_text(rt, r)).unwrap_or_default();
    let room_def = world.rooms.get(&room_id);
    let room_name = match room_def {
        Some(def) => literal(def.description.as_ref()).unwrap_or_default(),
        None => room_id.clone(),
    };
    let room_description = rt.room_description(None)?;
    let vehicle = rt
        .player_vehicle()
        .map(|(v, preposition)| (name_text(rt, v), preposition.to_owned()));

    // Everything visible, including `:nodesc` scenery: it is interactable even
    // when prose does not list it.
    let visible = rt.visible_objects(false)?;
    let inventory_names = rt.inventory();
    let room_level = rt.room_level_objects(false)?;

    let mut visible_objects = Vec::new();
    for name in room_level {
        visible_objects.push(object_info(rt, name)?);
    }
    let mut inventory = Vec::new();
    for name in &inventory_names {
        inventory.push(object_info(rt, *name)?);
    }

    let mut exits = Vec::new();
    let mut nearby_rooms: Vec<RoomInfo> = Vec::new();
    if let Some(def) = room_def {
        for exit in &def.exits {
            // A message-only exit is a refusal, not a way out.
            let grue::ExitTarget::To(to) = &exit.target else {
                continue;
            };
            let dest_def = world.rooms.get(to);
            let destination_name = match dest_def {
                Some(d) => literal(d.description.as_ref()).unwrap_or_default(),
                None => to.clone(),
            };
            let via = exit
                .via
                .as_ref()
                .and_then(|v| world.objects.get(v))
                .and_then(|o| literal(o.description.as_ref()));
            exits.push(ExitInfo {
                direction: exit.direction.clone(),
                destination_id: to.clone(),
                destination_name,
                via,
            });
            if let Some(d) = dest_def
                && !nearby_rooms.iter().any(|r| &r.id == to)
            {
                nearby_rooms.push(RoomInfo {
                    id: to.clone(),
                    description: literal(d.description.as_ref()).unwrap_or_default(),
                });
            }
        }
    }

    let mut known_entities = Vec::new();
    if let Some(known) = rt.names().get("known") {
        for name in rt.entities() {
            if rt.is_room(name) || visible.contains(&name) || inventory_names.contains(&name) {
                continue;
            }
            if matches!(rt.raw_property(name, known), Some(Value::Bool(true))) {
                let description = rt.object_description(name);
                if !description.is_empty() {
                    known_entities.push(ObjectInfo::new(&name_text(rt, name), &description));
                }
            }
        }
    }

    Ok(GameState {
        room: room_id,
        room_name,
        room_description,
        visible_objects,
        inventory,
        exits,
        known_entities,
        nearby_rooms,
        vehicle,
    })
}

fn name_text(rt: &Runtime, name: Name) -> String {
    rt.names().resolve(name).to_owned()
}

/// Sets the formatted behavior of `verb`, keeping the first position.
fn put(by_verb: &mut Vec<(String, String)>, verb: &str, text: String) {
    match by_verb.iter_mut().find(|(v, _)| v == verb) {
        Some(entry) => entry.1 = text,
        None => by_verb.push((verb.to_owned(), text)),
    }
}

/// An object with its behaviors and its visible contents, recursively.
fn object_info(rt: &mut Runtime, name: Name) -> Result<ObjectInfo, GrueError> {
    let game = Rc::clone(rt.game());
    let id = name_text(rt, name);
    let description = rt.object_description(name);
    let ldesc = rt.object_fdesc(name)?;

    // Verb -> its formatted form. A later behavior for a verb replaces an
    // earlier one; every default verb the object does not define is added.
    let mut by_verb: Vec<(String, String)> = Vec::new();
    if let Some(def) = game.world().objects.get(&id) {
        for b in &def.behaviors {
            if !b.verb.starts_with("on-") && b.verb != "describe" && b.verb != "through" {
                put(&mut by_verb, &b.verb, format_behavior(&b.verb, &b.params));
            }
        }
    }
    for verb in game.world().defaults.keys() {
        if !by_verb.iter().any(|(v, _)| v == verb) {
            put(&mut by_verb, verb, verb.clone());
        }
    }
    let mut behaviors: Vec<String> = by_verb.into_iter().map(|(_, text)| text).collect();
    behaviors.sort();

    // The player rides vehicles and stands in rooms; never a container's
    // contents.
    let player = rt.player();
    let mut contents = Vec::new();
    for child in rt.contents(name) {
        if child != player && rt.is_visible(child) {
            contents.push(object_info(rt, child)?);
        }
    }

    let nodesc = rt
        .names()
        .get("nodesc")
        .and_then(|p| rt.raw_property(name, p))
        .is_some_and(|v| v.is_flag_set());

    Ok(ObjectInfo {
        id,
        description,
        ldesc,
        behaviors,
        contents,
        nodesc,
    })
}
