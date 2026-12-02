//! A compiled game: everything about a world that never changes while it is
//! played, indexed for the runtime.
//!
//! [`Game`] is built once from a [`GrueWorld`] and shared (`Rc`) by every
//! [`Runtime`](crate::Runtime) over it. It holds the entities in
//! definition order (rooms first, then objects, as `runtime.py`'s
//! `GameState.objects` does), their declared properties and initial values,
//! behaviors and entity scopes lowered once, and the events. The mutable half
//! of a game is [`GameState`](crate::GameState).

use std::rc::Rc;

use grue_syntax::{Expr, ExprKind, Interner, Name};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::eval::closure;
use crate::state::{ENGINE_ENTITIES, normalize_direction};
use crate::value::Value;
use crate::world::{ExitTarget, GrueBehavior, GrueWorld, ParamType, Properties, ScopedForm};

/// The location of objects that are visible from everywhere.
pub const GLOBAL: &str = "@global";

/// Properties that a capability flag implies, with their initial value:
/// `:openable true` implies `:open false`.
const IMPLIED_PROPERTIES: [(&str, &str); 3] = [
    ("openable", "open"),
    ("wearable", "worn"),
    ("lightable", "lit"),
];

/// Why a world cannot be played.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct GameError(pub String);

/// A behavior, lowered once: parameter names and types, and the body as a
/// ready-to-call function value.
#[derive(Debug)]
pub struct Behavior {
    /// The verb, without the colon.
    pub verb: String,
    /// The parameter names, exactly as written.
    pub params: Vec<Name>,
    /// Each parameter's declared type, if any.
    pub types: Vec<Option<ParamType>>,
    /// The body.
    pub body: Rc<Expr>,
    /// `(fn params body)` closing over nothing.
    pub func: Value,
}

/// The `def`s and `defn`s written inside a room, object or event, visible to
/// its behaviors (spec section 2).
#[derive(Debug, Default)]
pub struct Scope {
    /// `(def name value)`: the value is lowered as quoted data.
    pub values: Vec<(Name, Value)>,
    /// `(defn name (params) body)`.
    pub functions: Vec<(Name, Value)>,
}

/// An exit of a room, with its direction normalized once.
#[derive(Debug)]
pub struct ExitDef {
    /// The direction as authored.
    pub direction: String,
    /// The canonical direction token.
    pub normalized: String,
    /// The destination room, `None` for a message-only blocked exit.
    pub to: Option<Name>,
    /// The refusal message of a blocked exit.
    pub blocked: Option<String>,
    /// The door or boundary object it goes through.
    pub via: Option<Name>,
}

/// A room or object.
#[derive(Debug)]
pub struct EntityDef {
    /// The entity, `@name`.
    pub name: Name,
    /// Whether it is a room.
    pub is_room: bool,
    /// Every property a read or write may name: the declared properties and
    /// flags, the implied state properties, `description` and `location`.
    pub declared: FxHashSet<Name>,
    /// The initial location.
    pub location: Option<Name>,
    /// The initial properties.
    pub properties: Vec<(Name, Value)>,
    /// `:description`, raw.
    pub description: Option<Rc<Expr>>,
    /// `:ldesc`, raw.
    pub ldesc: Option<Rc<Expr>>,
    /// A room's exits, in order.
    pub exits: Vec<ExitDef>,
    /// A room's `:visible` list.
    pub visible: FxHashSet<Name>,
    /// Behaviors in definition order (the first with a verb wins).
    pub behaviors: Vec<Rc<Behavior>>,
    /// The entity scope.
    pub scope: Scope,
}

impl EntityDef {
    /// The behavior for `verb`, if any.
    #[must_use]
    pub fn behavior(&self, verb: &str) -> Option<&Rc<Behavior>> {
        self.behaviors.iter().find(|b| b.verb == verb)
    }
}

/// An event.
#[derive(Debug)]
pub struct EventDef {
    /// The event's name without `@`: how queues and results name it.
    pub name: String,
    /// The event as an entity, `@name`.
    pub entity: Name,
    /// `:location`: fires only while the player is in this room.
    pub location: Option<String>,
    /// The `:on-turn` body.
    pub body: Rc<Expr>,
    /// The entity scope.
    pub scope: Scope,
}

/// Names the runtime needs, interned once.
#[derive(Debug)]
pub struct Names {
    pub(crate) global: Name,
    pub(crate) invisible: Name,
    pub(crate) nodesc: Name,
    pub(crate) surface: Name,
    pub(crate) transparent: Name,
    pub(crate) open: Name,
    pub(crate) furniture: Name,
    pub(crate) vehicle: Name,
    pub(crate) moves: Name,
    pub(crate) score: Name,
    pub(crate) dead: Name,
    pub(crate) won: Name,
    pub(crate) known: Name,
    pub(crate) self_: Name,
    pub(crate) actor: Name,
    pub(crate) value: Name,
}

/// A world ready to be played. See the [module docs](self).
#[derive(Debug)]
pub struct Game {
    world: GrueWorld,
    pub(crate) entities: Vec<EntityDef>,
    pub(crate) index: FxHashMap<Name, usize>,
    pub(crate) events: FxHashMap<Name, EventDef>,
    pub(crate) defaults: FxHashMap<String, Rc<Behavior>>,
    pub(crate) engine_entities: FxHashSet<Name>,
    pub(crate) start_events: Vec<Name>,
    pub(crate) player: Name,
    pub(crate) n: Names,
}

impl Game {
    /// Compiles `world`.
    ///
    /// # Errors
    /// [`GameError`] if the world has no player, or the player is not an
    /// object of the world.
    pub fn new(mut world: GrueWorld) -> Result<Game, GameError> {
        if world.player.is_empty() {
            return Err(GameError(
                "World must define a player via (world ... :player @name)".into(),
            ));
        }
        if !world.objects.contains_key(&world.player) {
            return Err(GameError(format!(
                "Player '{}' not found in world objects",
                world.player
            )));
        }
        let mut names = std::mem::take(&mut world.names);
        let n = Names {
            global: names.intern(GLOBAL),
            invisible: names.intern("invisible"),
            nodesc: names.intern("nodesc"),
            surface: names.intern("surface"),
            transparent: names.intern("transparent"),
            open: names.intern("open"),
            furniture: names.intern("furniture"),
            vehicle: names.intern("vehicle"),
            moves: names.intern("moves"),
            score: names.intern("score"),
            dead: names.intern("dead"),
            won: names.intern("won"),
            known: names.intern("known"),
            self_: names.intern("?self"),
            actor: names.intern("?actor"),
            value: names.intern("?value"),
        };
        let mut entities = Vec::new();
        let mut index = FxHashMap::default();
        for room in world.rooms.values() {
            let mut def = Self::entity(
                &mut names,
                &room.name,
                true,
                None,
                (&room.properties, &room.flags),
                (&room.description, &room.ldesc),
                &room.behaviors,
                &room.scope,
            );
            def.exits = room
                .exits
                .iter()
                .map(|e| ExitDef {
                    direction: e.direction.clone(),
                    normalized: normalize_direction(&e.direction),
                    to: match &e.target {
                        ExitTarget::To(to) => Some(names.intern(to)),
                        ExitTarget::Blocked(_) => None,
                    },
                    blocked: match &e.target {
                        ExitTarget::To(_) => None,
                        ExitTarget::Blocked(message) => Some(message.clone()),
                    },
                    via: e.via.as_deref().map(|v| names.intern(v)),
                })
                .collect();
            def.visible = room.visible.iter().map(|v| names.intern(v)).collect();
            index.insert(def.name, entities.len());
            entities.push(def);
        }
        for object in world.objects.values() {
            let def = Self::entity(
                &mut names,
                &object.name,
                false,
                object.location.as_deref(),
                (&object.properties, &object.flags),
                (&object.description, &object.ldesc),
                &object.behaviors,
                &object.scope,
            );
            index.insert(def.name, entities.len());
            entities.push(def);
        }
        let mut events = FxHashMap::default();
        for event in world.events.values() {
            let entity = names.intern(&format!("@{}", event.name.trim_start_matches('@')));
            events.insert(
                entity,
                EventDef {
                    name: event.name.trim_start_matches('@').to_owned(),
                    entity,
                    location: event.location.clone(),
                    body: Rc::new(event.body.clone()),
                    scope: Self::scope(&mut names, &event.scope),
                },
            );
        }
        let defaults = world
            .defaults
            .iter()
            .map(|(verb, b)| (verb.clone(), Rc::new(Self::behavior(&mut names, b))))
            .collect();
        let start_events = world
            .start_events
            .iter()
            .map(|e| names.intern(&format!("@{}", e.trim_start_matches('@'))))
            .collect();
        let player = names.intern(&world.player);
        let engine_entities = ENGINE_ENTITIES.iter().map(|e| names.intern(e)).collect();
        world.names = names;
        Ok(Game {
            world,
            entities,
            index,
            events,
            defaults,
            engine_entities,
            start_events,
            player,
            n,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn entity(
        names: &mut Interner,
        name: &str,
        is_room: bool,
        location: Option<&str>,
        (properties, flags): (&Properties, &[String]),
        (description, ldesc): (&Option<Expr>, &Option<Expr>),
        behaviors: &[GrueBehavior],
        scope: &[ScopedForm],
    ) -> EntityDef {
        let mut declared: FxHashSet<Name> = FxHashSet::default();
        declared.insert(names.intern("description"));
        declared.insert(names.intern("location"));
        let mut props: Vec<(Name, Value)> = Vec::new();
        let set = |props: &mut Vec<(Name, Value)>, key: Name, value: Value| match props
            .iter_mut()
            .find(|(k, _)| *k == key)
        {
            Some(slot) => slot.1 = value,
            None => props.push((key, value)),
        };
        for (key, expr) in properties {
            let key = names.intern(key);
            declared.insert(key);
            set(&mut props, key, Value::from_datum(expr, names));
        }
        // Flags are boolean properties.
        for flag in flags {
            let key = names.intern(flag);
            declared.insert(key);
            set(&mut props, key, Value::Bool(true));
        }
        // A capability flag implies a state property, initially false.
        for (flag, implied) in IMPLIED_PROPERTIES {
            let flag = names.intern(flag);
            if props
                .iter()
                .any(|(k, v)| *k == flag && Value::is_flag_set(v))
            {
                let implied = names.intern(implied);
                declared.insert(implied);
                if !props.iter().any(|(k, _)| *k == implied) {
                    props.push((implied, Value::Bool(false)));
                }
            }
        }
        EntityDef {
            name: names.intern(name),
            is_room,
            declared,
            location: location.map(|l| names.intern(l)),
            properties: props,
            description: description.clone().map(Rc::new),
            ldesc: ldesc.clone().map(Rc::new),
            exits: Vec::new(),
            visible: FxHashSet::default(),
            behaviors: behaviors
                .iter()
                .map(|b| Rc::new(Self::behavior(names, b)))
                .collect(),
            scope: Self::scope(names, scope),
        }
    }

    fn behavior(names: &mut Interner, b: &GrueBehavior) -> Behavior {
        let params: Vec<Name> = b.params.iter().map(|p| names.intern(&p.name)).collect();
        let body = Rc::new(b.body.clone());
        Behavior {
            verb: b.verb.clone(),
            types: b.params.iter().map(|p| p.ty).collect(),
            func: closure(params.clone(), Rc::clone(&body), None),
            params,
            body,
        }
    }

    fn scope(names: &mut Interner, forms: &[ScopedForm]) -> Scope {
        let quote = names.intern("quote");
        let mut scope = Scope::default();
        for form in forms {
            match form {
                ScopedForm::Def { name, value, .. } => {
                    // `(def x (quote DATA))` is DATA; any other expression is
                    // data as written.
                    let datum = match &value.kind {
                        ExprKind::List(items)
                            if items.len() == 2
                                && matches!(&items[0].kind, ExprKind::Symbol(n) if *n == quote) =>
                        {
                            &items[1]
                        }
                        _ => value,
                    };
                    scope
                        .values
                        .push((names.intern(name), Value::from_datum(datum, names)));
                }
                ScopedForm::Defn(f) => {
                    let params = f.params.iter().map(|p| names.intern(&p.name)).collect();
                    scope.functions.push((
                        names.intern(&f.name),
                        closure(params, Rc::new(f.body.clone()), None),
                    ));
                }
            }
        }
        scope
    }

    /// The loaded world this game was compiled from.
    #[must_use]
    pub fn world(&self) -> &GrueWorld {
        &self.world
    }

    /// The interner every name of this game belongs to.
    #[must_use]
    pub fn names(&self) -> &Interner {
        &self.world.names
    }

    /// The player entity.
    #[must_use]
    pub fn player(&self) -> Name {
        self.player
    }

    /// The entities, rooms first, in definition order.
    #[must_use]
    pub fn entities(&self) -> &[EntityDef] {
        &self.entities
    }

    /// The position of `entity` in [`entities`](Self::entities).
    #[must_use]
    pub fn index_of(&self, entity: Name) -> Option<usize> {
        self.index.get(&entity).copied()
    }

    /// The event queued or fired as `entity` (`@name`), if the world defines
    /// it.
    #[must_use]
    pub fn event(&self, entity: Name) -> Option<&EventDef> {
        self.events.get(&entity)
    }
}
