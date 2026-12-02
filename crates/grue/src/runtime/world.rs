//! The state a runtime shares with its evaluator, and its [`WorldState`]
//! implementation.

use std::cell::RefCell;
use std::rc::Rc;

use grue_syntax::{Expr, Name};

use super::view::View;
use crate::builtins::eval_description;
use crate::effects::Outcome;
use crate::error::{ErrorKind, GrueError, Result};
use crate::eval::{Bindings, Interp};
use crate::game::{Behavior, Game, Scope};
use crate::gamestate::GameState;
use crate::state::{Exit, WorldState};
use crate::value::Value;

/// A game and its current state: what the evaluator reads and the runtime
/// writes. The state is behind a `RefCell` and borrowed only for the length of
/// one query or one mutation, never across an evaluation.
pub(crate) struct SharedWorld {
    pub game: Rc<Game>,
    pub state: RefCell<GameState>,
}

impl SharedWorld {
    pub fn with_view<R>(&self, f: impl FnOnce(&View<'_>) -> R) -> R {
        let st = self.state.borrow();
        f(&View::new(&self.game, &st))
    }

    /// Is `room` (default: the player's room) lit? Evaluates `(lit? ROOM)`;
    /// fails open.
    pub fn is_room_lit(&self, interp: &mut Interp, room: Option<Name>) -> bool {
        let Some(room) = room.or_else(|| self.with_view(|v| v.player_room())) else {
            return true;
        };
        let Some(lit) = interp.function("lit?") else {
            return true;
        };
        match interp.call(&lit, vec![Value::Entity(room)]) {
            Ok(v) => v.is_truthy(),
            Err(_) => true,
        }
    }

    /// The visible objects; darkness hides the listing (`for_description`).
    pub fn visible_for(
        &self,
        interp: &mut Interp,
        for_description: bool,
        _unused: bool,
    ) -> Result<Vec<Name>> {
        if for_description && !self.is_room_lit(interp, None) {
            return Ok(Vec::new());
        }
        Ok(self.with_view(|v| v.visible_objects(for_description)))
    }

    /// The `:description` a `:describe` behavior of `entity` gives, if it has
    /// one and it evaluates. Evaluation is pure: the behavior's effects are
    /// not applied (a query must not change the world).
    fn describe_behavior(
        &self,
        interp: &mut Interp,
        entity: Name,
        behavior: Option<&Rc<Behavior>>,
        scope: &Scope,
    ) -> Option<String> {
        let behavior = behavior?;
        let mut bindings = Bindings::default();
        for (name, value) in &scope.values {
            bindings.insert(*name, value.clone());
        }
        for (name, f) in &scope.functions {
            bindings.insert(*name, f.clone());
        }
        bindings.insert(self.game.n.self_, Value::Entity(entity));
        let args: Vec<Value> = behavior
            .params
            .iter()
            .map(|p| bindings.get(p).cloned().unwrap_or(Value::Nil))
            .collect();
        let old = interp.replace_bindings(bindings);
        let result = interp.call(&behavior.func, args);
        interp.replace_bindings(old);
        let list = crate::effects::as_effect_list(&result.ok()?)?;
        let (Outcome::Success { context, .. }
        | Outcome::Blocked { context, .. }
        | Outcome::Victory { context, .. }
        | Outcome::Default { context }) = list.outcome()
        else {
            return None;
        };
        let key = interp.names().get("description")?;
        let value = context.get(&Value::Keyword(key))?;
        Some(crate::print::display(value, interp.names()))
    }

    /// A room's description (see [`Runtime::room_description`](super::Runtime)).
    pub fn describe_room(&self, interp: &mut Interp, room: Option<Name>) -> Result<String> {
        let player_room = self.with_view(|v| v.player_room());
        let Some(room) = room.or(player_room) else {
            return Ok(String::new());
        };
        let Some(def) = self
            .game
            .index
            .get(&room)
            .map(|i| &self.game.entities[*i])
            .filter(|d| d.is_room)
        else {
            return Ok(String::new());
        };
        if Some(room) == player_room && !self.is_room_lit(interp, Some(room)) {
            return Ok(self.game.world().dark_message.clone());
        }
        if let Some(text) =
            self.describe_behavior(interp, room, def.behavior("describe"), &def.scope)
        {
            return Ok(text);
        }
        if let Some(ldesc) = &def.ldesc {
            return display_of(interp, room, ldesc);
        }
        Ok(match def.description.as_deref().map(|e| &e.kind) {
            Some(grue_syntax::ExprKind::Str(s)) => s.clone(),
            _ => String::new(),
        })
    }

    /// An object's description for room listings.
    pub fn describe_object(&self, interp: &mut Interp, object: Name) -> Result<String> {
        let Some(def) = self
            .game
            .index
            .get(&object)
            .map(|i| &self.game.entities[*i])
            .filter(|d| !d.is_room)
        else {
            return Ok(String::new());
        };
        if let Some(text) =
            self.describe_behavior(interp, object, def.behavior("describe"), &def.scope)
        {
            return Ok(text);
        }
        match &def.ldesc {
            Some(ldesc) => display_of(interp, object, ldesc),
            None => Ok(String::new()),
        }
    }
}

fn display_of(interp: &mut Interp, entity: Name, expr: &Expr) -> Result<String> {
    let v = eval_description(interp, entity, expr)?;
    Ok(crate::print::display(&v, interp.names()))
}

impl WorldState for SharedWorld {
    fn has_entity(&self, name: Name) -> bool {
        self.with_view(|v| v.has_entity(name))
    }

    fn has_property(&self, entity: Name, prop: Name) -> bool {
        self.game
            .index
            .get(&entity)
            .is_some_and(|i| self.game.entities[*i].declared.contains(&prop))
    }

    fn property(&self, entity: Name, prop: Name) -> Result<Value> {
        let Some(i) = self.game.index.get(&entity) else {
            return Ok(Value::Nil);
        };
        if !self.game.entities[*i].declared.contains(&prop) {
            return Err(GrueError::new(
                ErrorKind::UndeclaredProperty,
                "Undeclared property read",
            ));
        }
        Ok(self.state.borrow().entities[*i]
            .properties
            .get(&prop)
            .cloned()
            .unwrap_or(Value::Nil))
    }

    fn player(&self) -> Option<Name> {
        Some(self.game.player)
    }

    fn location(&self, entity: Name) -> Option<Name> {
        self.with_view(|v| v.location(entity))
    }

    fn is_visible(&self, entity: Name) -> bool {
        self.with_view(|v| v.is_visible(entity))
    }

    fn is_room(&self, entity: Name) -> bool {
        self.with_view(|v| v.is_room(entity))
    }

    fn contents(&self, container: Name) -> Vec<Name> {
        self.with_view(|v| v.contents(container))
    }

    fn visible_objects(&self, interp: &mut Interp) -> Result<Vec<Name>> {
        self.visible_for(interp, true, false)
    }

    fn exits(&self) -> Vec<(String, Name)> {
        self.with_view(|v| v.exits())
    }

    fn exit(&self, actor: Name, direction: &str) -> Option<Exit> {
        self.with_view(|v| v.exit(actor, direction))
    }

    fn is_queued(&self, event: Name) -> bool {
        self.state.borrow().queue_position(event).is_some()
    }

    fn description(&self, entity: Name) -> Option<Rc<Expr>> {
        let i = self.game.index.get(&entity)?;
        self.game.entities[*i].description.clone()
    }

    fn ldesc(&self, entity: Name) -> Option<Rc<Expr>> {
        let i = self.game.index.get(&entity)?;
        self.game.entities[*i].ldesc.clone()
    }

    fn room_description(&self, interp: &mut Interp, room: Option<Name>) -> Result<String> {
        self.describe_room(interp, room)
    }

    fn global(&self, name: Name) -> Option<Result<Value>> {
        let n = &self.game.n;
        if name != n.score && name != n.moves {
            return None;
        }
        // `score` and `moves` read the player's properties; unset reads 0.
        Some(self.property(self.game.player, name).map(|v| match v {
            Value::Nil | Value::Bool(false) => Value::Int(0),
            other => other,
        }))
    }
}
