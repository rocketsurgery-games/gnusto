//! The Grue runtime: a game being played.
//!
//! A port of `src/grue/runtime.py` (`GrueRuntime`, `GameState`,
//! `ActionResult`) implementing `docs/grue-semantics.md` sections 6 and 7:
//!
//! * [`Runtime::do_action`]: a player action with redirects (loop-capped) and
//!   the engine's default behaviors, **atomic** (any error rolls the whole
//!   action back).
//! * [`Runtime::process_events`]: one turn of the event queue, in queue
//!   order, with the ZIL `CLOCKER` countdown contract, each event atomic.
//! * Applying effect lists: every [`Mutation`](crate::Mutation) is applied
//!   by one `match` with no `_` arm (`apply.rs`).
//! * The queries a harness needs: where the player is, what is visible, the
//!   inventory, descriptions, ...
//!
//! The runtime is also the evaluator's [`WorldState`](crate::WorldState): one
//! real world, no separate in-memory copy. Its state is a
//! [`GameState`](crate::GameState) on persistent collections, so
//! [`snapshot`](Runtime::snapshot) and [`restore`](Runtime::restore) (and
//! the rollback built on them) are O(1).

// `with_view(|v| v.player_room())` cannot be `with_view(View::player_room)`: the
// method's `View<'a>` lifetime is not the closure's higher-ranked one.
#![allow(clippy::redundant_closure_for_method_calls)]

mod action;
mod apply;
mod events;
mod view;
mod world;

use std::cell::RefCell;
use std::rc::Rc;

use grue_syntax::{Interner, Name};

use crate::error::{ErrorKind, GrueError, Result};
use crate::eval::Interp;
use crate::game::Game;
use crate::gamestate::GameState;
use crate::value::Value;

pub(crate) use world::SharedWorld;

use view::View;

/// How an action or event ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutcomeKind {
    /// It happened.
    Success,
    /// It did not.
    Blocked,
    /// The behavior declined; no default applied.
    Default,
    /// It was redirected (to a `(do ...)` that was not followed, or a
    /// movement reroute).
    Redirect,
    /// Evaluating or applying it raised; the state was rolled back.
    Error,
}

impl OutcomeKind {
    /// `success`, `blocked`, `default`, `redirect` or `error`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Blocked => "blocked",
            Self::Default => "default",
            Self::Redirect => "redirect",
            Self::Error => "error",
        }
    }
}

/// An action to take instead, as an effect list's `(redirect ...)` names it.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// `(do TARGET :verb ARG ...)`
    Do {
        /// The entity acted on.
        target: Name,
        /// The verb.
        verb: Name,
        /// The remaining arguments.
        args: Vec<Value>,
    },
    /// `(go :to ROOM)`: a movement reroute (only a `:through` behavior may
    /// use it).
    Go {
        /// The room.
        room: Name,
    },
}

impl Action {
    /// The action as Grue text. Python prints through `to_string`, which
    /// cannot print a map, function or effect: such an action prints as
    /// `<SList>`.
    #[must_use]
    pub fn text(&self, names: &Interner) -> String {
        match self {
            Self::Go { room } => format!("(go :to {})", names.resolve(*room)),
            Self::Do { target, verb, args } => {
                let mut out = format!("(do {} :{}", names.resolve(*target), names.resolve(*verb));
                for arg in args {
                    out.push(' ');
                    let Some(text) = apply::form_text(arg, names) else {
                        return "<SList>".to_owned();
                    };
                    out.push_str(&text);
                }
                out.push(')');
                out
            }
        }
    }
}

/// One player-facing output effect: `(type, entity, text)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputLine {
    /// `narrate`, `say`, `focus`, `reveal`, `emphasize`, `splash` or `sfx`.
    pub kind: &'static str,
    /// The entity it is about, if any.
    pub entity: Option<String>,
    /// The text.
    pub text: String,
}

/// The result of an action or an event.
#[derive(Clone, Debug)]
pub struct ActionResult {
    /// How it ended.
    pub outcome: OutcomeKind,
    /// Why a block happened (`not-here`, `no-exit`, ...; `unknown` for an
    /// authored `(blocked ...)`).
    pub reason: Option<String>,
    /// Ordered `(key, value)` pairs: the outcome's message and `:context`.
    pub context: Vec<(String, Value)>,
    /// The redirect, for a redirect outcome.
    pub default_action: Option<Action>,
    /// Descriptions of the effects applied, in order.
    pub effects_applied: Vec<String>,
    /// For an error: the runtime's message (free text).
    pub error: Option<String>,
    /// For an error: its kind.
    pub error_kind: Option<ErrorKind>,
    /// The redirect chain followed.
    pub redirects: Vec<Action>,
    /// Player-facing output, in order.
    pub output: Vec<OutputLine>,
    /// Set when the result came from a fired event.
    pub event_name: Option<String>,
}

impl ActionResult {
    /// A result with the given outcome and nothing else.
    #[must_use]
    pub fn new(outcome: OutcomeKind) -> ActionResult {
        ActionResult {
            outcome,
            reason: None,
            context: Vec::new(),
            default_action: None,
            effects_applied: Vec::new(),
            error: None,
            error_kind: None,
            redirects: Vec::new(),
            output: Vec::new(),
            event_name: None,
        }
    }

    /// An `error` outcome of `kind`.
    #[must_use]
    pub fn error(kind: ErrorKind, message: impl Into<String>) -> ActionResult {
        ActionResult {
            error: Some(message.into()),
            error_kind: Some(kind),
            ..ActionResult::new(OutcomeKind::Error)
        }
    }

    /// An `error` outcome for `e`, its text prefixed by `prefix`.
    #[must_use]
    pub fn from_error(e: &GrueError, prefix: &str) -> ActionResult {
        ActionResult::error(e.kind, format!("{prefix}: {}", e.message))
    }

    /// A `blocked` outcome with a reason and context.
    #[must_use]
    pub fn blocked(reason: &str, context: Vec<(String, Value)>) -> ActionResult {
        ActionResult {
            reason: Some(reason.to_owned()),
            context,
            ..ActionResult::new(OutcomeKind::Blocked)
        }
    }

    /// The value of the first context entry named `key`.
    #[must_use]
    pub fn context_value(&self, key: &str) -> Option<&Value> {
        self.context.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
}

/// A game being played. See the [module docs](self).
pub struct Runtime {
    pub(crate) game: Rc<Game>,
    pub(crate) world: Rc<SharedWorld>,
    pub(crate) interp: Interp,
}

impl Runtime {
    /// A new game in its initial state.
    ///
    /// # Errors
    /// The error of the first top-level constant that fails to evaluate.
    pub fn new(game: Rc<Game>) -> Result<Runtime> {
        let names = game.names().clone();
        Runtime::with_names(game, names)
    }

    /// A new game whose evaluator uses `names` as its interner: a clone of
    /// the game's interner that has since been extended, so that source read
    /// with it (a test file) can be evaluated here.
    ///
    /// # Errors
    /// The error of the first top-level constant that fails to evaluate.
    pub fn with_names(game: Rc<Game>, names: Interner) -> Result<Runtime> {
        let world = Rc::new(SharedWorld {
            game: Rc::clone(&game),
            state: RefCell::new(GameState::initial(&game)),
        });
        let interp = Interp::load(game.world(), Rc::clone(&world) as _, names)?;
        Ok(Runtime {
            game,
            world,
            interp,
        })
    }

    /// The compiled game.
    #[must_use]
    pub fn game(&self) -> &Rc<Game> {
        &self.game
    }

    /// The evaluator, for evaluating forms against this game (the test DSL,
    /// the REPL). Its bindings are the runtime's: unset outside an action.
    pub fn interp(&mut self) -> &mut Interp {
        &mut self.interp
    }

    /// The interner every name in this runtime's values belongs to.
    #[must_use]
    pub fn names(&self) -> &Interner {
        self.interp.names()
    }

    /// Back to the initial state (constants are evaluated again).
    ///
    /// # Errors
    /// The error of the first top-level constant that fails to evaluate.
    pub fn reset(&mut self) -> Result<()> {
        *self.world.state.borrow_mut() = GameState::initial(&self.game);
        self.interp = Interp::load(
            self.game.world(),
            Rc::clone(&self.world) as _,
            self.interp.names().clone(),
        )?;
        Ok(())
    }

    /// The current state. O(1): the state is persistent.
    #[must_use]
    pub fn snapshot(&self) -> GameState {
        self.world.state.borrow().clone()
    }

    /// Replaces the state with `state` (a rollback, or a loaded save).
    pub fn restore(&mut self, state: GameState) {
        *self.world.state.borrow_mut() = state;
    }

    pub(crate) fn view<R>(&self, f: impl FnOnce(&View<'_>) -> R) -> R {
        self.world.with_view(f)
    }

    // --- queries -----------------------------------------------------------

    /// The player entity.
    #[must_use]
    pub fn player(&self) -> Name {
        self.game.player
    }

    /// The player's immediate location (a room, or a vehicle or container).
    #[must_use]
    pub fn player_location(&self) -> Option<Name> {
        self.view(|v| v.player_location())
    }

    /// The room the player is in, walking up through any vehicle.
    #[must_use]
    pub fn player_room(&self) -> Option<Name> {
        self.view(|v| v.player_room())
    }

    /// The vehicle the player is in, and `"on"` or `"in"`.
    #[must_use]
    pub fn player_vehicle(&self) -> Option<(Name, &'static str)> {
        self.view(|v| v.player_vehicle())
    }

    /// An entity's location (`None` for rooms, and for entities the world
    /// holds no state for).
    #[must_use]
    pub fn object_location(&self, entity: Name) -> Option<Name> {
        self.view(|v| v.location(entity))
    }

    /// The room containing `entity`, found through containers.
    #[must_use]
    pub fn meta_location(&self, entity: Name) -> Option<Name> {
        self.view(|v| v.meta_location(entity))
    }

    /// Whether the world holds state for `entity`: a room or an object.
    #[must_use]
    pub fn has_object(&self, entity: Name) -> bool {
        self.game.index.contains_key(&entity)
    }

    /// Whether the world defines `entity` (rooms, objects, events, engine
    /// entities).
    #[must_use]
    pub fn has_entity(&self, entity: Name) -> bool {
        self.view(|v| v.has_entity(entity))
    }

    /// Whether `entity` is a room.
    #[must_use]
    pub fn is_room(&self, entity: Name) -> bool {
        self.view(|v| v.is_room(entity))
    }

    /// Whether the player can see `entity`.
    #[must_use]
    pub fn is_visible(&self, entity: Name) -> bool {
        self.view(|v| v.is_visible(entity))
    }

    /// What the player carries, in definition order (not `:invisible`
    /// things).
    #[must_use]
    pub fn inventory(&self) -> Vec<Name> {
        self.view(|v| v.inventory())
    }

    /// The entities located in `container`, in definition order.
    #[must_use]
    pub fn contents(&self, container: Name) -> Vec<Name> {
        self.view(|v| v.contents(container))
    }

    /// The traversable exits of the player's room, in order.
    #[must_use]
    pub fn exits(&self) -> Vec<(String, Name)> {
        self.view(|v| v.exits())
    }

    /// The property `prop` of `entity` as the state holds it, with no
    /// declared-property check (`None` if unset or the entity is unknown).
    #[must_use]
    pub fn raw_property(&self, entity: Name, prop: Name) -> Option<Value> {
        self.view(|v| {
            let i = *v.game.index.get(&entity)?;
            v.st.entities[i].properties.get(&prop).cloned()
        })
    }

    /// Every property of `entity` as the state holds it, in no particular
    /// order.
    #[must_use]
    pub fn raw_properties(&self, entity: Name) -> Vec<(Name, Value)> {
        self.view(|v| {
            v.game
                .index
                .get(&entity)
                .map(|i| {
                    v.st.entities[*i]
                        .properties
                        .iter()
                        .map(|(k, x)| (*k, x.clone()))
                        .collect()
                })
                .unwrap_or_default()
        })
    }

    /// Every entity (rooms first, then objects, in definition order).
    #[must_use]
    pub fn entities(&self) -> Vec<Name> {
        self.game.entities.iter().map(|d| d.name).collect()
    }

    /// The player's property `prop`, if set.
    #[must_use]
    pub fn player_property(&self, prop: Name) -> Option<Value> {
        self.raw_property(self.game.player, prop)
    }

    /// Whether `event` (`@name`) is queued.
    #[must_use]
    pub fn is_queued(&self, event: Name) -> bool {
        self.world.state.borrow().queue_position(event).is_some()
    }

    /// The countdown of the queued `event` (`Some(None)` is indefinite);
    /// `None` if it is not queued.
    #[must_use]
    pub fn queue_countdown(&self, event: Name) -> Option<Option<i64>> {
        self.world.state.borrow().countdown(event)
    }

    /// The event queue in firing order: `(@event, countdown)`.
    #[must_use]
    pub fn queue(&self) -> Vec<(Name, Option<i64>)> {
        self.world
            .state
            .borrow()
            .queue()
            .map(|q| (q.event, q.countdown))
            .collect()
    }

    /// Whether `room` (default: the player's room) is lit: evaluates the
    /// Grue predicate `(lit? ROOM)`. Fails open: an error means lit.
    pub fn is_room_lit(&mut self, room: Option<Name>) -> bool {
        self.world.is_room_lit(&mut self.interp, room)
    }

    /// The description of `room` (default: the player's room): the dark
    /// message if it is unlit, else its `:describe` behavior's
    /// `:description`, else its `:ldesc`, else its `:description`.
    ///
    /// # Errors
    /// Whatever evaluating a computed `:ldesc` raises.
    pub fn room_description(&mut self, room: Option<Name>) -> Result<String> {
        let world = Rc::clone(&self.world);
        world.describe_room(&mut self.interp, room)
    }

    /// An object's short description.
    #[must_use]
    pub fn object_description(&self, object: Name) -> String {
        self.game
            .world()
            .objects
            .get(self.names().resolve(object))
            .and_then(|o| match o.description.as_ref().map(|e| &e.kind) {
                Some(grue_syntax::ExprKind::Str(s)) => Some(s.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// The description of an object for room listings: its `:describe`
    /// behavior's `:description`, else its `:ldesc`.
    ///
    /// # Errors
    /// Whatever evaluating a computed `:ldesc` raises.
    pub fn object_fdesc(&mut self, object: Name) -> Result<String> {
        let world = Rc::clone(&self.world);
        world.describe_object(&mut self.interp, object)
    }

    /// The objects the player can see. Darkness hides the room listing
    /// (`for_description`), not raw accessibility.
    ///
    /// # Errors
    /// Whatever evaluating the room's lighting raises.
    pub fn visible_objects(&mut self, for_description: bool) -> Result<Vec<Name>> {
        self.world
            .visible_for(&mut self.interp, for_description, false)
    }

    /// Objects visible at room level: directly in the room, in the player's
    /// vehicle, or in the room's `:visible` list; not held, not nested.
    ///
    /// # Errors
    /// Whatever evaluating the room's lighting raises.
    pub fn room_level_objects(&mut self, for_description: bool) -> Result<Vec<Name>> {
        let visible = self.visible_objects(for_description)?;
        Ok(self.view(|v| {
            let room = v.player_room();
            let player_loc = v.player_location();
            let room_visible = room
                .and_then(|r| v.game.index.get(&r))
                .map(|i| &v.game.entities[*i].visible);
            let inventory = v.inventory();
            visible
                .into_iter()
                .filter(|e| !inventory.contains(e))
                .filter(|e| {
                    let loc = v.location(*e);
                    loc.is_some() && (loc == room || loc == player_loc)
                        || room_visible.is_some_and(|r| r.contains(e))
                })
                .collect()
        }))
    }

    /// The world's victory condition holds.
    pub fn check_victory(&mut self) -> bool {
        let Some(victory) = self.game.world().victory.as_ref() else {
            return false;
        };
        self.interp
            .eval(&victory.when, &None)
            .is_ok_and(|v| v.is_truthy())
    }

    /// The name of the first defeat condition that holds.
    pub fn check_defeat(&mut self) -> Option<String> {
        let game = Rc::clone(&self.game);
        for (name, defeat) in &game.world().defeat {
            if self
                .interp
                .eval(&defeat.when, &None)
                .is_ok_and(|v| v.is_truthy())
            {
                return Some(name.clone());
            }
        }
        None
    }
}
