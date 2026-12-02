//! What the evaluator asks of the world.
//!
//! [`WorldState`] is the read-only view of a running game that expressions can
//! see. It has the same shape as the part of `runtime.py` that `ExprEvaluator`
//! calls (`get_object_location`, `has_object_property`, `is_visible`,
//! `get_exit`, ...). Changing the world is not part of it: evaluation is pure,
//! and applying effects belongs to the runtime ([`Runtime`](crate::Runtime)),
//! which is the one real implementation. [`EmptyWorld`] is the bare
//! evaluator's world: it defines nothing.

use std::rc::Rc;

use grue_syntax::{Expr, Name};

use crate::error::Result;
use crate::eval::Interp;
use crate::value::Value;

/// The entities the engine itself defines, which no world declares.
/// `@movement` is the target of a movement redirect.
pub const ENGINE_ENTITIES: [&str; 1] = ["@movement"];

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
pub(crate) fn normalize_direction(direction: &str) -> String {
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
    /// `:nodesc` are left out), in world-definition order. In the dark there
    /// are none. `interp` is the evaluator that is asking: darkness is
    /// decided by evaluating `(lit? ...)`.
    ///
    /// # Errors
    /// Whatever evaluating the room's lighting raises.
    fn visible_objects(&self, interp: &mut Interp) -> Result<Vec<Name>>;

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
    fn room_description(&self, interp: &mut Interp, room: Option<Name>) -> Result<String>;

    /// A variable the world itself provides, if `name` is one (`score` and
    /// `moves`, which read the player's properties).
    fn global(&self, name: Name) -> Option<Result<Value>>;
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

    fn visible_objects(&self, _interp: &mut Interp) -> Result<Vec<Name>> {
        Ok(Vec::new())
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

    fn room_description(&self, _interp: &mut Interp, _room: Option<Name>) -> Result<String> {
        Ok(String::new())
    }

    fn global(&self, _name: Name) -> Option<Result<Value>> {
        None
    }
}
