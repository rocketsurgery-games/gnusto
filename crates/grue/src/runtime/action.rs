//! Player actions: `do` with redirects and default behaviors, movement, and
//! the behaviors a room can attach to actions. A port of `_do_impl`,
//! `_do_single`, `_do_go` and their helpers in `runtime.py`.
//!
//! Atomicity: only the outermost [`Runtime::do_action`] is a transaction
//! boundary. Nested redirect calls share it, so a redirect chain that errors
//! part-way rolls back entirely. A nested failure that the action swallows
//! (a `:through` behavior that errors is returned, an `:on-enter` that errors
//! is ignored) is not rolled back unless the whole action ends in `error`.

use std::rc::Rc;

use grue_syntax::{Expr, ExprKind, Name};

use super::{Action, ActionResult, OutcomeKind, Runtime};
use crate::effects::as_effect_list;
use crate::error::ErrorKind;
use crate::eval::Bindings;
use crate::game::{Behavior, Scope};
use crate::state::normalize_direction;
use crate::value::Value;
use crate::world::ParamType;

/// The longest redirect chain `do` follows.
const MAX_REDIRECTS: usize = 10;

impl Runtime {
    /// Executes a player action atomically: `(do TARGET :verb ARG ...)`.
    ///
    /// `target` and string arguments that start with `@` are entities;
    /// everything else is text, as the REPL and the LLM hand it over. Only
    /// this outermost call is a transaction boundary: if the action ends in
    /// `error`, every state change it made is rolled back.
    pub fn do_action(&mut self, target: &str, verb: &str, args: Vec<Value>) -> ActionResult {
        let snapshot = self.snapshot();
        let target = Value::str(target);
        let mut redirects = Vec::new();
        let result = self.do_impl(target, verb, args, &mut redirects);
        if result.outcome == OutcomeKind::Error {
            self.restore(snapshot);
        }
        // `moves` counts player actions: one per successful `do` or `go`, however
        // many behaviors, redirects or events it ran (spec section 7).
        if result.outcome == OutcomeKind::Success {
            self.increment_moves();
        }
        result
    }

    /// An action argument as written in a `(do ...)` form (a literal or a bare
    /// symbol) as a value. Used by the test harness and the REPL: `nil` is
    /// nil, `@x` an entity, any other bare word text (a direction, a
    /// password).
    pub fn action_arg(&mut self, expr: &Expr) -> Value {
        match &expr.kind {
            ExprKind::Symbol(n) => {
                let text = self.interp.names().resolve(*n).to_owned();
                if text.eq_ignore_ascii_case("nil") {
                    Value::Nil
                } else if text.starts_with('@') {
                    Value::Entity(*n)
                } else if text.starts_with('?') {
                    Value::Nil
                } else {
                    Value::str(&text)
                }
            }
            ExprKind::Str(s) => Value::str(s),
            ExprKind::Int(i) => Value::Int(*i),
            ExprKind::Bool(b) => Value::Bool(*b),
            ExprKind::Keyword(n) => Value::Keyword(*n),
            ExprKind::List(_) | ExprKind::Map(_) => Value::from_datum(expr, self.interp.names()),
        }
    }

    /// The boundary rule: `@name` text becomes an entity, once.
    fn entityize(&mut self, v: Value) -> Value {
        match &v {
            Value::Str(s) if s.starts_with('@') => Value::Entity(self.interp.intern(s)),
            _ => v,
        }
    }

    fn do_impl(
        &mut self,
        target: Value,
        verb: &str,
        args: Vec<Value>,
        redirects: &mut Vec<Action>,
    ) -> ActionResult {
        let mut result = self.do_single(target, verb, args);
        if result.outcome == OutcomeKind::Redirect
            && let Some(action) = result.default_action.clone()
        {
            let names = self.interp.names();
            let text = action.text(names);
            if redirects.iter().any(|p| p.text(names) == text) {
                let mut r = ActionResult::error(
                    ErrorKind::RecursionLimit,
                    format!("Redirect loop detected: {text}"),
                );
                r.redirects.clone_from(redirects);
                return r;
            }
            if redirects.len() >= MAX_REDIRECTS {
                let mut r = ActionResult::error(
                    ErrorKind::RecursionLimit,
                    format!("Too many redirects (max {MAX_REDIRECTS})"),
                );
                r.redirects.clone_from(redirects);
                return r;
            }
            redirects.push(action.clone());
            let mut followed = match action {
                Action::Do { target, verb, args } => {
                    let verb = self.interp.names().resolve(verb).to_owned();
                    let args = args.into_iter().map(|a| self.redirect_arg(a)).collect();
                    self.do_impl(Value::Entity(target), &verb, args, redirects)
                }
                Action::Go { .. } => {
                    let mut r = ActionResult::error(
                        ErrorKind::BadEffect,
                        "Invalid redirect action: Action must start with 'do'",
                    );
                    r.redirects.clone_from(redirects);
                    return r;
                }
            };
            followed.redirects.clone_from(redirects);
            return followed;
        }
        result.redirects.clone_from(redirects);
        self.check_death_context(&result);
        self.check_victory_context(&result);
        result
    }

    /// An argument of a followed redirect: a symbol value is text, as it is
    /// when the LLM passes it.
    fn redirect_arg(&mut self, v: Value) -> Value {
        match &v {
            Value::Symbol(n) => {
                let text = self.interp.names().resolve(*n).to_owned();
                if text.eq_ignore_ascii_case("nil") || text.starts_with('?') {
                    Value::Nil
                } else if text.starts_with('@') {
                    Value::Entity(*n)
                } else {
                    Value::str(&text)
                }
            }
            _ => v,
        }
    }

    fn do_single(&mut self, target: Value, verb: &str, args: Vec<Value>) -> ActionResult {
        let actor = self.game.player;
        let target = self.entityize(target);
        let args: Vec<Value> = args.into_iter().map(|a| self.entityize(a)).collect();

        // Movement is special: the target is a pseudo-object.
        if verb == "go" {
            let Some(first) = args.first() else {
                return ActionResult::error(ErrorKind::Arity, "go requires a direction");
            };
            // Normalize synonyms up front so both the room's :before-action
            // and exit resolution see the canonical token.
            let direction = match first {
                Value::Str(s) => Value::str(&normalize_direction(s)),
                other => other.clone(),
            };
            let room_result = self.check_room_before_action("go", &direction, &[]);
            if let Some(r) = room_result
                && matches!(
                    r.outcome,
                    OutcomeKind::Blocked | OutcomeKind::Error | OutcomeKind::Redirect
                )
            {
                return r;
            }
            return self.do_go(&direction);
        }

        // A room's :before-action only short-circuits when it blocks, errors
        // or redirects; a success means "proceed".
        let room_result = self.check_room_before_action(verb, &target, &args);
        if let Some(r) = room_result
            && matches!(
                r.outcome,
                OutcomeKind::Blocked | OutcomeKind::Error | OutcomeKind::Redirect
            )
        {
            return r;
        }

        // The object must be accessible. Skipped for the player acting on
        // itself and for :through (barrier checks).
        let target_entity = match &target {
            Value::Entity(n) => Some(*n),
            _ => None,
        };
        if target_entity != Some(actor)
            && verb != "through"
            && !target_entity.is_some_and(|t| self.is_visible(t))
        {
            return ActionResult::blocked(
                "not-here",
                vec![
                    ("object".to_owned(), target),
                    (
                        "message".to_owned(),
                        Value::str("You can't see any such thing."),
                    ),
                ],
            );
        }

        let target_name = target_entity.filter(|t| {
            self.game
                .index
                .get(t)
                .is_some_and(|i| !self.game.entities[*i].is_room)
        });
        let Some(target_name) = target_name else {
            let text = crate::print::readable(&target, self.interp.names());
            return ActionResult::error(
                ErrorKind::UnknownEntity,
                format!("Unknown object: {text}"),
            );
        };
        let def = &self.game.entities[self.game.index[&target_name]];
        let Some(behavior) = def.behavior(verb).cloned() else {
            if let Some(default) = self.try_default_behavior(verb, target_name, &args) {
                return default;
            }
            return ActionResult::blocked(
                "no-behavior",
                vec![
                    ("verb".to_owned(), Value::str(verb)),
                    ("object".to_owned(), target),
                ],
            );
        };

        if args.len() < behavior.params.len() {
            return ActionResult::error(
                ErrorKind::Arity,
                format!(
                    "{verb} on {} requires {} args, got {}",
                    self.interp.names().resolve(target_name),
                    behavior.params.len(),
                    args.len()
                ),
            );
        }

        // Auto-bound: ?self, ?actor, ?value (the first positional argument);
        // then each parameter, coerced to its declared type.
        let n = &self.game.n;
        let mut bindings = Bindings::default();
        bindings.insert(n.self_, target);
        bindings.insert(n.actor, Value::Entity(actor));
        if let Some(first) = args.first() {
            bindings.insert(n.value, first.clone());
        }
        for (i, param) in behavior.params.iter().enumerate() {
            let value = self.coerce_param(args[i].clone(), behavior.types[i]);
            bindings.insert(*param, value);
        }
        let game = Rc::clone(&self.game);
        let scope = &game.entities[game.index[&target_name]].scope;
        let result = self.evaluate_behavior(&behavior, bindings, Some(scope));

        // A behavior that returns `default` with no action falls through to
        // the engine's default behavior.
        if result.outcome == OutcomeKind::Default
            && result.default_action.is_none()
            && let Some(default) = self.try_default_behavior(verb, target_name, &args)
        {
            return default;
        }
        result
    }

    /// Gives an action argument the type its parameter declares: a `:symbol`
    /// parameter receives a symbol, a `:string` parameter a string.
    fn coerce_param(&mut self, value: Value, ty: Option<ParamType>) -> Value {
        match (ty, &value) {
            (Some(ParamType::Symbol), Value::Str(s)) => Value::Symbol(self.interp.intern(s)),
            (Some(ParamType::String), Value::Symbol(n)) => {
                Value::str(self.interp.names().resolve(*n))
            }
            _ => value,
        }
    }

    /// The room's `:before-action` behavior, if the player's immediate
    /// location is a room that has one. `Some(result)` whatever its outcome:
    /// the caller decides what short-circuits.
    fn check_room_before_action(
        &mut self,
        verb: &str,
        target: &Value,
        args: &[Value],
    ) -> Option<ActionResult> {
        let room = self.player_location()?;
        let game = Rc::clone(&self.game);
        let def = game
            .index
            .get(&room)
            .map(|i| &game.entities[*i])
            .filter(|d| d.is_room)?;
        let behavior = def.behavior("before-action")?.clone();
        let n = &self.game.n;
        let mut bindings = Bindings::default();
        bindings.insert(n.actor, Value::Entity(self.game.player));
        let mut values = vec![Value::str(verb), target.clone()];
        values.extend(args.iter().cloned());
        for (param, value) in behavior.params.iter().zip(values) {
            bindings.insert(*param, value);
        }
        Some(self.evaluate_behavior(&behavior, bindings, Some(&def.scope)))
    }

    /// The room's `:on-enter` behavior, if it has one.
    pub(crate) fn check_room_on_enter(
        &mut self,
        room: Name,
        from_room: Option<Name>,
    ) -> Option<ActionResult> {
        let game = Rc::clone(&self.game);
        let def = game
            .index
            .get(&room)
            .map(|i| &game.entities[*i])
            .filter(|d| d.is_room)?;
        let behavior = def.behavior("on-enter")?.clone();
        let n = &self.game.n;
        let mut bindings = Bindings::default();
        bindings.insert(n.self_, Value::Entity(room));
        bindings.insert(n.actor, Value::Entity(self.game.player));
        if let Some(param) = behavior.params.first() {
            bindings.insert(*param, from_room.map_or(Value::Nil, Value::Entity));
        }
        Some(self.evaluate_behavior(&behavior, bindings, Some(&def.scope)))
    }

    /// The engine's default behavior for `verb` (the `default` forms of the
    /// world and of `builtins.grue`), if there is one.
    fn try_default_behavior(
        &mut self,
        verb: &str,
        object: Name,
        args: &[Value],
    ) -> Option<ActionResult> {
        let behavior = self.game.defaults.get(verb)?.clone();
        let n = &self.game.n;
        let mut bindings = Bindings::default();
        bindings.insert(n.self_, Value::Entity(object));
        bindings.insert(n.actor, Value::Entity(self.game.player));
        if let Some(first) = args.first() {
            bindings.insert(n.value, first.clone());
        }
        Some(self.evaluate_behavior(&behavior, bindings, None))
    }

    /// Movement. A portable vehicle moves with the player in it; furniture
    /// makes the player get out first.
    fn do_go(&mut self, direction: &Value) -> ActionResult {
        let actor = self.game.player;
        let vehicle = self.player_vehicle().map(|(v, _)| v);
        let mut in_vehicle = vehicle.is_some();
        let mut auto_exit_message = None;
        let from_room: Option<Name>;
        if let Some(vehicle) = vehicle {
            let furniture = self.game.n.furniture;
            if self.view(|v| v.flag(vehicle, furniture)) {
                // Auto-exit: the player steps out into the vehicle's room.
                let vehicle_room = self.object_location(vehicle);
                self.move_object(actor, vehicle_room);
                // Python formats whatever the description is: text as itself,
                // none as `None`, a computed one as its source.
                let desc = self
                    .game
                    .index
                    .get(&vehicle)
                    .and_then(|i| self.game.entities[*i].description.as_deref())
                    .map_or_else(
                        || "None".to_owned(),
                        |e| match &e.kind {
                            ExprKind::Str(s) => s.clone(),
                            _ => grue_syntax::to_string(e, self.interp.names()),
                        },
                    );
                auto_exit_message = Some(format!("First, you arise from the {desc}."));
                in_vehicle = false;
                from_room = vehicle_room;
            } else {
                from_room = self.object_location(vehicle);
                if from_room.is_none() {
                    return ActionResult::error(
                        ErrorKind::BadEffect,
                        format!(
                            "Vehicle {} has no location",
                            self.interp.names().resolve(vehicle)
                        ),
                    );
                }
            }
        } else {
            from_room = self.object_location(actor);
        }

        let exit = match direction {
            Value::Str(d) => self.view(|v| {
                v.exit_from(from_room, d)
                    .map(|e| (e.to, e.via, e.blocked.map(str::to_owned)))
            }),
            _ => None,
        };
        let direction_ctx = ("direction".to_owned(), direction.clone());
        let Some((mut dest, via, blocked)) = exit else {
            return ActionResult::blocked("no-exit", vec![direction_ctx]);
        };
        // A message-only blocked exit refuses with the authored message.
        if dest.is_none()
            && let Some(message) = blocked
        {
            return ActionResult::blocked(
                "no-exit",
                vec![direction_ctx, ("message".to_owned(), Value::str(&message))],
            );
        }

        let mut context: Vec<(String, Value)> = Vec::new();
        if let Some(via) = via {
            // The barrier's :through behavior decides, with the destination
            // and the room being left.
            let args = vec![
                dest.map_or(Value::Nil, Value::Entity),
                from_room.map_or(Value::Nil, Value::Entity),
            ];
            let result = self.do_single(Value::Entity(via), "through", args);
            match result.outcome {
                OutcomeKind::Redirect => {
                    // `redirect_to` reroutes the destination.
                    match result.context_value("redirect_to") {
                        Some(Value::Entity(room)) => {
                            dest = Some(*room);
                            context = result
                                .context
                                .iter()
                                .filter(|(k, _)| k != "redirect_to")
                                .cloned()
                                .collect();
                        }
                        _ => {
                            return ActionResult::error(
                                ErrorKind::BadEffect,
                                ":through behaviors should use (redirect :to @room), \
                                 not action redirects",
                            );
                        }
                    }
                }
                OutcomeKind::Success | OutcomeKind::Default => context = result.context.clone(),
                OutcomeKind::Blocked | OutcomeKind::Error => return result,
            }
        }
        if let Some(message) = auto_exit_message {
            context.insert(0, ("auto_exit".to_owned(), Value::str(&message)));
        }

        let names = self.interp.names();
        let via_text = via.map_or_else(String::new, |v| format!(" (via {})", names.resolve(v)));
        let dest_text = dest.map_or_else(|| "None".to_owned(), |d| names.resolve(d).to_owned());
        let mover = match (in_vehicle, vehicle) {
            (true, Some(vehicle)) => vehicle,
            _ => actor,
        };
        let mut effects = vec![format!(
            "{} moved to {dest_text}{via_text}",
            names.resolve(mover)
        )];
        self.move_object(mover, dest);

        let mut output = Vec::new();
        if let Some(dest) = dest
            && let Some(on_enter) = self.check_room_on_enter(dest, from_room)
        {
            // The room's effects, context and output are part of this
            // action's result; an on-enter that errors contributes nothing.
            effects.extend(on_enter.effects_applied);
            context.extend(on_enter.context);
            output.extend(on_enter.output);
        }
        ActionResult {
            effects_applied: effects,
            context,
            output,
            ..ActionResult::new(OutcomeKind::Success)
        }
    }

    /// Evaluates a behavior's body with `bindings` (and the entity `scope`'s
    /// values and functions) and applies the effect list it returns.
    pub(crate) fn evaluate_behavior(
        &mut self,
        behavior: &Rc<Behavior>,
        mut bindings: Bindings,
        scope: Option<&Scope>,
    ) -> ActionResult {
        if let Some(scope) = scope {
            // Action bindings win over scope values.
            let mut merged = Bindings::default();
            for (name, f) in &scope.functions {
                merged.insert(*name, f.clone());
            }
            for (name, v) in &scope.values {
                merged.insert(*name, v.clone());
            }
            merged.extend(bindings);
            bindings = merged;
        }
        let args: Vec<Value> = behavior
            .params
            .iter()
            .map(|p| bindings.get(p).cloned().unwrap_or(Value::Nil))
            .collect();
        let old = self.interp.replace_bindings(bindings);
        let result = self.interp.call(&behavior.func, args);
        let result = match result {
            Ok(v) => self.effect_list_result(&v),
            Err(e) => ActionResult::from_error(&e, "Error evaluating behavior"),
        };
        self.interp.replace_bindings(old);
        result
    }

    /// A behavior or event body's value as an `ActionResult`: it must be an
    /// effect list, or a single outcome (the list holding only it).
    pub(crate) fn effect_list_result(&mut self, v: &Value) -> ActionResult {
        match as_effect_list(v) {
            Some(list) => self.process_effect_list(&list),
            None => ActionResult::error(
                ErrorKind::BadEffect,
                format!("Behavior returned unexpected type: {}", v.type_name()),
            ),
        }
    }

    /// Records `:dead` on the player when the context carries `(death true)`.
    pub(crate) fn check_death_context(&mut self, result: &ActionResult) {
        let dead = self.game.n.dead;
        self.record_flag(result, "death", dead);
    }

    /// Records `:won` on the player when the context carries `(victory true)`.
    pub(crate) fn check_victory_context(&mut self, result: &ActionResult) {
        let won = self.game.n.won;
        self.record_flag(result, "victory", won);
    }

    fn record_flag(&mut self, result: &ActionResult, key: &str, prop: Name) {
        if result
            .context
            .iter()
            .any(|(k, v)| k == key && *v == Value::Bool(true))
        {
            self.set_engine_property(self.game.player, prop, Value::Bool(true));
        }
    }
}
