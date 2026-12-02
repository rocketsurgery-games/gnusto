//! What the evaluator asks of the world.
//!
//! [`WorldState`] is the read-only view of a running game that expressions can
//! see: which entities exist and what their properties are. It is deliberately
//! the same shape as the part of `runtime.py` that `ExprEvaluator` calls
//! (`has_entity`, `has_object_property`, `get_object_property`, ...), so the
//! real runtime can implement it later. Changing the world is not part of it:
//! evaluation is pure, and applying effects belongs to the runtime.
//!
//! [`MemoryWorld`] is an in-memory implementation built straight from a loaded
//! [`GrueWorld`]. It holds the initial state and is what the conformance
//! fixtures run against. [`EmptyWorld`] is the bare evaluator's world: it
//! defines nothing.

use grue_syntax::{Interner, Name};
use indexmap::IndexMap;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::error::{ErrorKind, GrueError, Result};
use crate::value::Value;
use crate::world::{GrueObject, GrueRoom, GrueWorld, Properties};

/// The entities the engine itself defines, which no world declares.
/// `@movement` is the target of a movement redirect.
pub const ENGINE_ENTITIES: [&str; 1] = ["@movement"];

/// Properties that a capability flag implies, with their initial value:
/// `:openable true` implies `:open false`.
const IMPLIED_PROPERTIES: [(&str, &str); 3] = [
    ("openable", "open"),
    ("wearable", "worn"),
    ("lightable", "lit"),
];

/// The read-only view of a game that expressions can see.
pub trait WorldState {
    /// Whether the world defines the entity `name` (`@name`): a room, an
    /// object, an event, or one of the engine's own ([`ENGINE_ENTITIES`]).
    fn has_entity(&self, name: Name) -> bool;

    /// Whether `prop` is declared on `entity`, so that reading it is allowed.
    fn has_property(&self, entity: Name, prop: Name) -> bool;

    /// The value of `prop` on `entity`.
    ///
    /// # Errors
    /// [`ErrorKind::UndeclaredProperty`] if the entity is in the world but
    /// does not declare `prop`. An entity the world holds no state for (an
    /// event) reads as `nil`.
    fn property(&self, entity: Name, prop: Name) -> Result<Value>;
}

/// A world that defines nothing: no entities, no properties.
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
}

/// The state of one room or object.
#[derive(Debug)]
struct EntityState {
    /// Declared properties with their values, in declaration order.
    properties: IndexMap<Name, Value, rustc_hash::FxBuildHasher>,
    /// Everything a read may name: the properties plus `description` and
    /// `location`.
    declared: FxHashSet<Name>,
}

/// A [`WorldState`] built from a [`GrueWorld`], holding its initial state.
#[derive(Debug)]
pub struct MemoryWorld {
    entities: FxHashMap<Name, EntityState>,
    events: FxHashSet<Name>,
    engine: FxHashSet<Name>,
}

impl MemoryWorld {
    /// The initial state of `world`. Entity and property names are interned
    /// in `names`, which must be (a clone of) `world.names` so that names read
    /// from the game's source mean the same thing.
    pub fn new(world: &GrueWorld, names: &mut Interner) -> MemoryWorld {
        let mut out = MemoryWorld {
            entities: FxHashMap::default(),
            events: FxHashSet::default(),
            engine: ENGINE_ENTITIES.iter().map(|e| names.intern(e)).collect(),
        };
        for room in world.rooms.values() {
            out.add_room(room, names, world);
        }
        for object in world.objects.values() {
            out.add_object(object, names, world);
        }
        for event in world.events.keys() {
            out.events.insert(names.intern(&format!("@{event}")));
        }
        out
    }

    fn add_room(&mut self, room: &GrueRoom, names: &mut Interner, world: &GrueWorld) {
        self.add_entity(&room.name, &room.properties, &room.flags, names, world);
    }

    fn add_object(&mut self, object: &GrueObject, names: &mut Interner, world: &GrueWorld) {
        self.add_entity(
            &object.name,
            &object.properties,
            &object.flags,
            names,
            world,
        );
    }

    fn add_entity(
        &mut self,
        name: &str,
        properties: &Properties,
        flags: &[String],
        names: &mut Interner,
        world: &GrueWorld,
    ) {
        let mut props: IndexMap<Name, Value, rustc_hash::FxBuildHasher> = IndexMap::default();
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
        let key = names.intern(name);
        self.entities.insert(
            key,
            EntityState {
                properties: props,
                declared,
            },
        );
    }
}

impl WorldState for MemoryWorld {
    fn has_entity(&self, name: Name) -> bool {
        self.entities.contains_key(&name)
            || self.events.contains(&name)
            || self.engine.contains(&name)
    }

    fn has_property(&self, entity: Name, prop: Name) -> bool {
        self.entities
            .get(&entity)
            .is_some_and(|e| e.declared.contains(&prop))
    }

    fn property(&self, entity: Name, prop: Name) -> Result<Value> {
        let Some(state) = self.entities.get(&entity) else {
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
}
