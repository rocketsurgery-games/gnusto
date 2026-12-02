//! What the evaluator asks of the world.
//!
//! [`WorldState`] is the read-only view of a running game that expressions can
//! see. It has the same shape as the part of `runtime.py` that `ExprEvaluator`
//! calls (`get_object_location`, `has_object_property`, `is_visible`,
//! `get_exit`, ...), so the real runtime can implement it later. Changing the
//! world is not part of it: evaluation is pure, and applying effects belongs
//! to the runtime.
//!
//! [`MemoryWorld`] is an in-memory implementation built straight from a loaded
//! [`GrueWorld`]. It holds the initial state and is what the conformance
//! fixtures run against. [`EmptyWorld`] is the bare evaluator's world: it
//! defines nothing.

use std::rc::Rc;

use grue_syntax::{Expr, ExprKind, Interner, Name};
use indexmap::IndexMap;
use rustc_hash::{FxBuildHasher, FxHashSet};

use crate::error::{ErrorKind, GrueError, Result};
use crate::value::Value;
use crate::world::{ExitTarget, GrueWorld, Properties};

/// The entities the engine itself defines, which no world declares.
/// `@movement` is the target of a movement redirect.
pub const ENGINE_ENTITIES: [&str; 1] = ["@movement"];

/// The location of objects that are visible from everywhere.
const GLOBAL: &str = "@global";

/// Properties that a capability flag implies, with their initial value:
/// `:openable true` implies `:open false`.
const IMPLIED_PROPERTIES: [(&str, &str); 3] = [
    ("openable", "open"),
    ("wearable", "worn"),
    ("lightable", "lit"),
];

/// Movement directions and their synonyms: exits are authored with the
/// canonical token (right), players may use any synonym (left).
const DIRECTION_SYNONYMS: [(&str, &str); 26] = [
    ("north", "north"),
    ("n", "north"),
    ("south", "south"),
    ("s", "south"),
    ("east", "east"),
    ("e", "east"),
    ("west", "west"),
    ("w", "west"),
    ("ne", "ne"),
    ("northeast", "ne"),
    ("nw", "nw"),
    ("northwest", "nw"),
    ("se", "se"),
    ("southeast", "se"),
    ("sw", "sw"),
    ("southwest", "sw"),
    ("up", "up"),
    ("u", "up"),
    ("down", "down"),
    ("d", "down"),
    ("in", "in"),
    ("inside", "in"),
    ("enter", "in"),
    ("out", "out"),
    ("outside", "out"),
    ("exit", "out"),
];

/// The canonical token for a movement direction; an unknown word passes
/// through unchanged (so a bogus direction simply matches no exit).
fn normalize_direction(direction: &str) -> String {
    let key = direction.trim().to_lowercase();
    DIRECTION_SYNONYMS
        .iter()
        .find(|(synonym, _)| *synonym == key)
        .map_or_else(|| direction.to_owned(), |(_, token)| (*token).to_owned())
}

/// An exit found by [`WorldState::exit`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exit {
    /// Where it leads; `None` for a message-only blocked exit.
    pub destination: Option<Name>,
    /// The door or boundary object it goes through, if any.
    pub via: Option<Name>,
}

/// The read-only view of a game that expressions can see.
///
/// Entities are named by the interned `@name` of the expression that
/// mentioned them. The evaluator checks its arguments (an entity argument is
/// an entity or `nil`) and has already checked that the entity exists before
/// calling; a query about an entity the world holds no state for (an event,
/// an engine entity) answers as for an entity with no properties, no location
/// and no contents.
pub trait WorldState {
    /// Whether the world defines the entity `name`: a room, an object, an
    /// event, or one of the engine's own ([`ENGINE_ENTITIES`]).
    fn has_entity(&self, name: Name) -> bool;

    /// Whether `prop` is declared on `entity`, so that reading it is allowed.
    fn has_property(&self, entity: Name, prop: Name) -> bool;

    /// The value of `prop` on `entity`.
    ///
    /// # Errors
    /// [`ErrorKind::UndeclaredProperty`] if the entity holds state but does
    /// not declare `prop`. An entity the world holds no state for reads as
    /// `nil`.
    fn property(&self, entity: Name, prop: Name) -> Result<Value>;

    /// The player entity, if the world has one.
    fn player(&self) -> Option<Name>;

    /// The entity's immediate location (a room, a container, or the player),
    /// `None` if it has none.
    fn location(&self, entity: Name) -> Option<Name>;

    /// Whether the player can see `entity`: it is in the player's room (or in
    /// an open container or on a surface there), held, or listed in the
    /// room's `:visible`.
    fn is_visible(&self, entity: Name) -> bool;

    /// Whether `entity` is a room.
    fn is_room(&self, entity: Name) -> bool;

    /// The entities whose location is `container`, in world-definition order.
    fn contents(&self, container: Name) -> Vec<Name>;

    /// The objects the player can see, for describing the room (those with
    /// `:nodesc` are left out), in world-definition order.
    fn visible_objects(&self) -> Vec<Name>;

    /// The traversable exits of the player's room: direction, destination.
    /// Message-only blocked exits are not included.
    fn exits(&self) -> Vec<(String, Name)>;

    /// The exit of `actor`'s room in `direction` (a synonym such as
    /// `northeast` matches `ne`), if there is one.
    fn exit(&self, actor: Name, direction: &str) -> Option<Exit>;

    /// Whether the event `event` (an entity name) is currently queued.
    fn is_queued(&self, event: Name) -> bool;

    /// The entity's raw `:description`: a string literal or a `(fn ...)`.
    fn description(&self, entity: Name) -> Option<Rc<Expr>>;

    /// The entity's raw `:ldesc`.
    fn ldesc(&self, entity: Name) -> Option<Rc<Expr>>;

    /// The description of `room`, or of the player's room for `None`.
    ///
    /// # Errors
    /// Whatever evaluating a computed description raises.
    fn room_description(&self, room: Option<Name>) -> Result<String>;
}

/// A world that defines nothing: no entities, no player, no properties.
#[derive(Clone, Copy, Debug, Default)]
pub struct EmptyWorld;

impl WorldState for EmptyWorld {
    fn has_entity(&self, _name: Name) -> bool {
        false
    }

    fn has_property(&self, _entity: Name, _prop: Name) -> bool {
        false
    }

    fn property(&self, _entity: Name, _prop: Name) -> Result<Value> {
        Ok(Value::Nil)
    }

    fn player(&self) -> Option<Name> {
        None
    }

    fn location(&self, _entity: Name) -> Option<Name> {
        None
    }

    fn is_visible(&self, _entity: Name) -> bool {
        false
    }

    fn is_room(&self, _entity: Name) -> bool {
        false
    }

    fn contents(&self, _container: Name) -> Vec<Name> {
        Vec::new()
    }

    fn visible_objects(&self) -> Vec<Name> {
        Vec::new()
    }

    fn exits(&self) -> Vec<(String, Name)> {
        Vec::new()
    }

    fn exit(&self, _actor: Name, _direction: &str) -> Option<Exit> {
        None
    }

    fn is_queued(&self, _event: Name) -> bool {
        false
    }

    fn description(&self, _entity: Name) -> Option<Rc<Expr>> {
        None
    }

    fn ldesc(&self, _entity: Name) -> Option<Rc<Expr>> {
        None
    }

    fn room_description(&self, _room: Option<Name>) -> Result<String> {
        Ok(String::new())
    }
}

/// One exit of a room, with its direction normalized once.
#[derive(Debug)]
struct ExitData {
    direction: String,
    normalized: String,
    to: Option<Name>,
    via: Option<Name>,
}

/// What only rooms have.
#[derive(Debug)]
struct RoomData {
    exits: Vec<ExitData>,
    visible: FxHashSet<Name>,
}

/// The state of one room or object.
#[derive(Debug)]
struct EntityState {
    location: Option<Name>,
    /// Declared properties with their values, in declaration order.
    properties: IndexMap<Name, Value, FxBuildHasher>,
    /// Everything a read may name: the properties plus `description` and
    /// `location`.
    declared: FxHashSet<Name>,
    description: Option<Rc<Expr>>,
    ldesc: Option<Rc<Expr>>,
    room: Option<RoomData>,
}

impl EntityState {
    /// Whether the property holds a truthy value (an absent one is not).
    fn flag(&self, prop: Name) -> bool {
        self.properties.get(&prop).is_some_and(Value::is_truthy)
    }
}

/// Names the queries need, interned once.
#[derive(Debug)]
struct Names {
    global: Name,
    invisible: Name,
    nodesc: Name,
    surface: Name,
    transparent: Name,
    open: Name,
}

/// A [`WorldState`] built from a [`GrueWorld`], holding its initial state.
///
/// It has no evaluator, so two things that need one are simplified:
/// [`room_description`](WorldState::room_description) returns the room's
/// string `:ldesc` or `:description` (a computed one gives the empty string),
/// and [`visible_objects`](WorldState::visible_objects) ignores darkness.
/// The runtime, which can evaluate `(lit? ...)` and `:describe` behaviors,
/// does both properly.
#[derive(Debug)]
pub struct MemoryWorld {
    /// Rooms first, then objects, each in definition order.
    entities: IndexMap<Name, EntityState, FxBuildHasher>,
    events: FxHashSet<Name>,
    engine: FxHashSet<Name>,
    queued: FxHashSet<Name>,
    player: Option<Name>,
    names: Names,
}

impl MemoryWorld {
    /// The initial state of `world`. Entity and property names are interned
    /// in `names`, which must be (a clone of) `world.names` so that names read
    /// from the game's source mean the same thing.
    pub fn new(world: &GrueWorld, names: &mut Interner) -> MemoryWorld {
        let mut out = MemoryWorld {
            entities: IndexMap::default(),
            events: FxHashSet::default(),
            engine: ENGINE_ENTITIES.iter().map(|e| names.intern(e)).collect(),
            queued: FxHashSet::default(),
            player: (!world.player.is_empty()).then(|| names.intern(&world.player)),
            names: Names {
                global: names.intern(GLOBAL),
                invisible: names.intern("invisible"),
                nodesc: names.intern("nodesc"),
                surface: names.intern("surface"),
                transparent: names.intern("transparent"),
                open: names.intern("open"),
            },
        };
        for room in world.rooms.values() {
            let data = RoomData {
                exits: room
                    .exits
                    .iter()
                    .map(|e| ExitData {
                        direction: e.direction.clone(),
                        normalized: normalize_direction(&e.direction),
                        to: match &e.target {
                            ExitTarget::To(to) => Some(names.intern(to)),
                            ExitTarget::Blocked(_) => None,
                        },
                        via: e.via.as_deref().map(|v| names.intern(v)),
                    })
                    .collect(),
                visible: room.visible.iter().map(|v| names.intern(v)).collect(),
            };
            let entity = Self::entity_state(
                None,
                &room.properties,
                &room.flags,
                (&room.description, &room.ldesc),
                names,
                world,
            );
            out.entities.insert(
                names.intern(&room.name),
                EntityState {
                    room: Some(data),
                    ..entity
                },
            );
        }
        for object in world.objects.values() {
            let location = object.location.as_deref().map(|l| names.intern(l));
            let entity = Self::entity_state(
                location,
                &object.properties,
                &object.flags,
                (&object.description, &object.ldesc),
                names,
                world,
            );
            out.entities.insert(names.intern(&object.name), entity);
        }
        for event in world.events.keys() {
            out.events.insert(names.intern(&format!("@{event}")));
        }
        for event in &world.start_events {
            out.queued
                .insert(names.intern(&format!("@{}", event.trim_start_matches('@'))));
        }
        out
    }

    fn entity_state(
        location: Option<Name>,
        properties: &Properties,
        flags: &[String],
        (description, ldesc): (&Option<Expr>, &Option<Expr>),
        names: &mut Interner,
        world: &GrueWorld,
    ) -> EntityState {
        let mut props: IndexMap<Name, Value, FxBuildHasher> = IndexMap::default();
        let mut declared: FxHashSet<Name> = FxHashSet::default();
        declared.insert(names.intern("description"));
        declared.insert(names.intern("location"));
        for (key, expr) in properties {
            let key = names.intern(key);
            declared.insert(key);
            props.insert(key, Value::from_datum(expr, &world.names));
        }
        // Flags are boolean properties.
        for flag in flags {
            let key = names.intern(flag);
            declared.insert(key);
            props.insert(key, Value::Bool(true));
        }
        // A capability flag implies a state property, initially false.
        for (flag, implied) in IMPLIED_PROPERTIES {
            let flag = names.intern(flag);
            if props.get(&flag).is_some_and(Value::is_truthy) {
                let implied = names.intern(implied);
                declared.insert(implied);
                props.entry(implied).or_insert(Value::Bool(false));
            }
        }
        EntityState {
            location,
            properties: props,
            declared,
            description: description.clone().map(Rc::new),
            ldesc: ldesc.clone().map(Rc::new),
            room: None,
        }
    }

    fn state(&self, entity: Name) -> Option<&EntityState> {
        self.entities.get(&entity)
    }

    fn room_state(&self, room: Name) -> Option<&RoomData> {
        self.state(room).and_then(|e| e.room.as_ref())
    }

    /// The room containing `entity`, found by walking up through containers
    /// (ZIL's `META-LOC`); the `@global` pseudo-location answers itself.
    fn meta_location(&self, entity: Name) -> Option<Name> {
        let mut current = entity;
        let mut seen = FxHashSet::default();
        while seen.insert(current) {
            if self.is_room(current) {
                return Some(current);
            }
            let location = self.state(current)?.location?;
            if location == self.names.global {
                return Some(location);
            }
            current = location;
        }
        None
    }

    /// The room the player is in, walking up through any vehicle or container.
    fn player_room(&self) -> Option<Name> {
        let location = self.location(self.player?)?;
        if self.is_room(location) {
            Some(location)
        } else {
            self.meta_location(location)
        }
    }

    fn string_expr(expr: &Option<Rc<Expr>>) -> Option<String> {
        match expr.as_deref().map(|e| &e.kind) {
            Some(ExprKind::Str(s)) => Some(s.clone()),
            _ => None,
        }
    }
}

impl WorldState for MemoryWorld {
    fn has_entity(&self, name: Name) -> bool {
        self.entities.contains_key(&name)
            || self.events.contains(&name)
            || self.engine.contains(&name)
    }

    fn has_property(&self, entity: Name, prop: Name) -> bool {
        self.state(entity)
            .is_some_and(|e| e.declared.contains(&prop))
    }

    fn property(&self, entity: Name, prop: Name) -> Result<Value> {
        let Some(state) = self.state(entity) else {
            return Ok(Value::Nil);
        };
        if !state.declared.contains(&prop) {
            return Err(GrueError::new(
                ErrorKind::UndeclaredProperty,
                "Undeclared property read",
            ));
        }
        Ok(state.properties.get(&prop).cloned().unwrap_or(Value::Nil))
    }

    fn player(&self) -> Option<Name> {
        self.player
    }

    fn location(&self, entity: Name) -> Option<Name> {
        self.state(entity)?.location
    }

    fn is_visible(&self, entity: Name) -> bool {
        let Some(state) = self.state(entity) else {
            return false;
        };
        let player_room = self.player_room();
        let player_loc = self.player.and_then(|p| self.location(p));
        // A room's `:visible` list overrides `:invisible`: it names known
        // scenery.
        if let Some(room) = player_room.and_then(|r| self.room_state(r))
            && room.visible.contains(&entity)
        {
            return true;
        }
        if state.flag(self.names.invisible) {
            return false;
        }
        let Some(location) = state.location else {
            return false;
        };
        if location == self.names.global || Some(location) == self.player {
            return true;
        }
        // The player is inside this object (sitting in a chair).
        if player_loc == Some(entity) {
            return true;
        }
        if self.meta_location(entity) != player_room {
            return false;
        }
        if Some(location) == player_room || Some(location) == player_loc {
            return true;
        }
        // In a container or on a surface: visible if the container is, and it
        // is a surface, transparent, or open.
        let Some(container) = self.state(location) else {
            return false;
        };
        let n = &self.names;
        let shows =
            container.flag(n.surface) || container.flag(n.transparent) || container.flag(n.open);
        shows && self.is_visible(location)
    }

    fn is_room(&self, entity: Name) -> bool {
        self.room_state(entity).is_some()
    }

    fn contents(&self, container: Name) -> Vec<Name> {
        self.entities
            .iter()
            .filter(|(_, e)| e.location == Some(container))
            .map(|(name, _)| *name)
            .collect()
    }

    fn visible_objects(&self) -> Vec<Name> {
        self.entities
            .iter()
            .filter(|(name, e)| {
                Some(**name) != self.player && self.is_visible(**name) && !e.flag(self.names.nodesc)
            })
            .map(|(name, _)| *name)
            .collect()
    }

    fn exits(&self) -> Vec<(String, Name)> {
        let Some(room) = self.player_room().and_then(|r| self.room_state(r)) else {
            return Vec::new();
        };
        room.exits
            .iter()
            .filter_map(|e| e.to.map(|to| (e.direction.clone(), to)))
            .collect()
    }

    fn exit(&self, actor: Name, direction: &str) -> Option<Exit> {
        let room = self.room_state(self.location(actor)?)?;
        let wanted = normalize_direction(direction);
        room.exits
            .iter()
            .find(|e| e.normalized == wanted)
            .map(|e| Exit {
                destination: e.to,
                via: e.via,
            })
    }

    fn is_queued(&self, event: Name) -> bool {
        self.queued.contains(&event)
    }

    fn description(&self, entity: Name) -> Option<Rc<Expr>> {
        self.state(entity)?.description.clone()
    }

    fn ldesc(&self, entity: Name) -> Option<Rc<Expr>> {
        self.state(entity)?.ldesc.clone()
    }

    fn room_description(&self, room: Option<Name>) -> Result<String> {
        let Some(room) = room.or_else(|| self.player_room()) else {
            return Ok(String::new());
        };
        let Some(state) = self.state(room).filter(|e| e.room.is_some()) else {
            return Ok(String::new());
        };
        Ok(Self::string_expr(&state.ldesc)
            .or_else(|| Self::string_expr(&state.description))
            .unwrap_or_default())
    }
}
