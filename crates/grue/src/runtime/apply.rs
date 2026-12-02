//! Applying an effect list (`docs/grue-semantics.md` section 6): the
//! `EffectInterpreter` half of `expr.py` and `_process_effect_list` of
//! `runtime.py`.
//!
//! [`Runtime::apply_mutation`] matches [`Mutation`] with no `_` arm, so a new
//! effect head is a compile error here (and in `frotz`'s effect analysis).
//! Mutations apply in list order and are **not** undone on error: the action
//! or event that contains them rolls back as a whole (`action.rs`).

use grue_syntax::{Interner, Name};

use super::{Action, ActionResult, OutcomeKind, OutputLine, Runtime};
use crate::effects::{Effect, EffectList, Mutation, Outcome, Output};
use crate::error::{ErrorKind, GrueError, Result};
use crate::print::{display, readable};
use crate::value::{Map, Value};

/// `v` as source text, as Python's `to_string` prints it: strings escape
/// only `\`, `"` and newline. `None` for a value `to_string` cannot print (a
/// map, function or effect).
pub(super) fn form_text(v: &Value, names: &Interner) -> Option<String> {
    Some(match v {
        Value::Nil => "nil".to_owned(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Str(s) => {
            let mut out = String::from("\"");
            for ch in s.chars() {
                match ch {
                    '\\' => out.push_str("\\\\"),
                    '"' => out.push_str("\\\""),
                    '\n' => out.push_str("\\n"),
                    c => out.push(c),
                }
            }
            out.push('"');
            out
        }
        Value::Keyword(n) => format!(":{}", names.resolve(*n)),
        Value::Symbol(n) | Value::Entity(n) => names.resolve(*n).to_owned(),
        Value::List(items) => {
            let parts: Option<Vec<String>> = items.iter().map(|x| form_text(x, names)).collect();
            format!("({})", parts?.join(" "))
        }
        Value::Map(_) | Value::Fn(_) | Value::Effect(_) | Value::EffectList(_) => return None,
    })
}

/// What Python's `str(k)` gives for a `set-in` path element, as the
/// effect description prints it.
fn path_key_text(k: &Value, names: &Interner) -> String {
    match k {
        Value::Keyword(n) | Value::Symbol(n) | Value::Entity(n) => names.resolve(*n).to_owned(),
        Value::Str(s) => s.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::Nil => "None".to_owned(),
        other => readable(other, names),
    }
}

/// An ordered `(key, value)` list used as Python uses a `dict`: setting an
/// existing key replaces its value and keeps its position.
pub(super) fn ctx_set(context: &mut Vec<(String, Value)>, key: &str, value: Value) {
    match context.iter_mut().find(|(k, _)| k == key) {
        Some(slot) => slot.1 = value,
        None => context.push((key.to_owned(), value)),
    }
}

/// What interpreting an effect list produced.
struct Interpreted {
    outcome: OutcomeKind,
    reason: Option<String>,
    context: Vec<(String, Value)>,
    redirect: Option<Action>,
}

impl Runtime {
    fn text(&self, name: Name) -> String {
        self.interp.names().resolve(name).to_owned()
    }

    /// The declared properties of `entity` as Python prints the sorted list:
    /// `['description', 'location', ...]`.
    fn declared_list(&self, entity: Name) -> String {
        let Some(i) = self.game.index.get(&entity) else {
            return "[]".to_owned();
        };
        let mut declared: Vec<&str> = self.game.entities[*i]
            .declared
            .iter()
            .map(|p| self.interp.names().resolve(*p))
            .collect();
        declared.sort_unstable();
        let quoted: Vec<String> = declared.iter().map(|d| format!("'{d}'")).collect();
        format!("[{}]", quoted.join(", "))
    }

    /// Reads a property with the declared-property check. An entity the
    /// world holds no state for reads `nil`.
    pub(crate) fn read_property(&self, entity: Name, prop: Name) -> Result<Value> {
        use crate::state::WorldState;
        self.world.property(entity, prop).map_err(|_| {
            GrueError::new(
                ErrorKind::UndeclaredProperty,
                format!(
                    "Undeclared property read: (:{} {}). Declared properties: {}",
                    self.text(prop),
                    self.text(entity),
                    self.declared_list(entity)
                ),
            )
        })
    }

    /// Writes a property with the declared-property check. An entity the
    /// world holds no state for is silently left alone.
    pub(crate) fn write_property(&mut self, entity: Name, prop: Name, value: Value) -> Result<()> {
        let Some(index) = self.game.index.get(&entity).copied() else {
            return Ok(());
        };
        if !self.game.entities[index].declared.contains(&prop) {
            return Err(GrueError::new(
                ErrorKind::UndeclaredProperty,
                format!(
                    "Undeclared property write: (:{} {}). Declared properties: {}",
                    self.text(prop),
                    self.text(entity),
                    self.declared_list(entity)
                ),
            ));
        }
        self.world
            .state
            .borrow_mut()
            .set_property(index, prop, value);
        Ok(())
    }

    /// Sets a property the engine owns (`moves`, `dead`, `won`), with no
    /// declared-property check.
    pub(crate) fn set_engine_property(&mut self, entity: Name, prop: Name, value: Value) {
        if let Some(index) = self.game.index.get(&entity).copied() {
            self.world
                .state
                .borrow_mut()
                .set_property(index, prop, value);
        }
    }

    pub(crate) fn move_object(&mut self, obj: Name, dest: Option<Name>) {
        if let Some(index) = self.game.index.get(&obj).copied() {
            self.world.state.borrow_mut().set_location(index, dest);
        }
    }

    /// Applies one mutation and returns its description for
    /// `effects_applied`.
    ///
    /// # Errors
    /// `undeclared-property`, `type-error` (`inc`/`dec` on a non-integer) or
    /// `overflow`.
    pub fn apply_mutation(&mut self, m: &Mutation) -> Result<String> {
        match m {
            Mutation::Move { obj, dest } => {
                self.move_object(*obj, *dest);
                Ok(format!(
                    "move {} to {}",
                    self.text(*obj),
                    dest.map_or_else(|| "None".to_owned(), |d| self.text(d))
                ))
            }
            Mutation::Take { obj } => {
                self.move_object(*obj, Some(self.game.player));
                Ok(format!("take {}", self.text(*obj)))
            }
            Mutation::Set { obj, prop, value } => {
                self.write_property(*obj, *prop, value.clone())?;
                Ok(format!(
                    "set {} {} = {}",
                    self.text(*obj),
                    self.text(*prop),
                    readable(value, self.interp.names())
                ))
            }
            Mutation::SetIn { obj, path, value } => {
                let Value::Keyword(prop) = &path[0] else {
                    unreachable!("a set-in path starts with a keyword (checked at construction)");
                };
                if path.len() == 1 {
                    self.write_property(*obj, *prop, value.clone())?;
                } else {
                    let current = self.read_property(*obj, *prop)?;
                    let updated = crate::builtins::assoc_path(&current, &path[1..], value)?;
                    self.write_property(*obj, *prop, updated)?;
                }
                let names = self.interp.names();
                let path_text: Vec<String> = path.iter().map(|k| path_key_text(k, names)).collect();
                Ok(format!(
                    "set-in {} {} = {}",
                    self.text(*obj),
                    path_text.join("."),
                    readable(value, names)
                ))
            }
            Mutation::Inc { obj, prop, amount } => self.step(*obj, *prop, *amount, true),
            Mutation::Dec { obj, prop, amount } => self.step(*obj, *prop, *amount, false),
            Mutation::Queue { event, countdown } => {
                self.world
                    .state
                    .borrow_mut()
                    .queue_event(*event, *countdown);
                let name = self.text(*event);
                Ok(match countdown {
                    Some(n) if *n != 0 => {
                        format!("queue {} (countdown={n})", name.trim_start_matches('@'))
                    }
                    _ => format!("queue {}", name.trim_start_matches('@')),
                })
            }
            Mutation::Dequeue { event } => {
                self.world.state.borrow_mut().dequeue_event(*event);
                Ok(format!(
                    "dequeue {}",
                    self.text(*event).trim_start_matches('@')
                ))
            }
            Mutation::Expose { obj } => {
                let known = self.game.n.known;
                self.write_property(*obj, known, Value::Bool(true))?;
                Ok(format!("expose {}", self.text(*obj)))
            }
        }
    }

    /// `inc` and `dec`: the property must hold an integer.
    fn step(&mut self, obj: Name, prop: Name, amount: Option<i64>, up: bool) -> Result<String> {
        let op = if up { "inc" } else { "dec" };
        let amount = amount.unwrap_or(1);
        let Value::Int(current) = self.read_property(obj, prop)? else {
            let held = self.read_property(obj, prop)?.type_name();
            return Err(GrueError::type_error(format!(
                "'{op}' expects an integer property, but {} {} holds {held}",
                self.text(obj),
                self.text(prop)
            )));
        };
        let next = if up {
            current.checked_add(amount)
        } else {
            current.checked_sub(amount)
        }
        .ok_or_else(|| {
            GrueError::new(ErrorKind::Overflow, format!("integer overflow in '{op}'"))
        })?;
        self.write_property(obj, prop, Value::Int(next))?;
        Ok(format!(
            "{op} {} {} by {amount}",
            self.text(obj),
            self.text(prop)
        ))
    }

    /// One output effect as `(type, entity, text)`.
    fn collect_output(&self, out: &Output) -> OutputLine {
        let names = self.interp.names();
        let line = |kind, entity: Option<Name>, text: &str| OutputLine {
            kind,
            entity: entity.map(|e| display(&Value::Entity(e), names)),
            text: text.to_owned(),
        };
        match out {
            Output::Narrate { text } => line("narrate", None, text),
            Output::Emphasize { text } => line("emphasize", None, text),
            Output::Sfx { text } => line("sfx", None, text),
            Output::Say { speaker, text } => line("say", Some(*speaker), text),
            Output::Focus { entity, text } => line("focus", Some(*entity), text),
            Output::Reveal { entity, text } => line("reveal", Some(*entity), text),
            Output::Splash { entity, text } => line("splash", *entity, text),
        }
    }

    /// How an effect list ends, as an outcome kind, reason, context and
    /// redirect.
    fn interpret_outcome(&self, o: &Outcome) -> Interpreted {
        let names = self.interp.names();
        let with_map = |context: &mut Vec<(String, Value)>, map: &Map| {
            for (k, v) in map.iter() {
                if let Value::Keyword(n) = k {
                    ctx_set(context, names.resolve(*n), v.clone());
                }
            }
        };
        let done = |outcome, reason, context| Interpreted {
            outcome,
            reason,
            context,
            redirect: None,
        };
        match o {
            Outcome::Success { message, context } | Outcome::Victory { message, context } => {
                let mut ctx = Vec::new();
                if matches!(o, Outcome::Victory { .. }) {
                    ctx_set(&mut ctx, "victory", Value::Bool(true));
                }
                if let Some(m) = message {
                    ctx_set(&mut ctx, "message", Value::Str(m.clone()));
                }
                with_map(&mut ctx, context);
                done(OutcomeKind::Success, None, ctx)
            }
            Outcome::Blocked { message, context } => {
                let mut ctx = Vec::new();
                if let Some(m) = message {
                    ctx_set(&mut ctx, "message", Value::Str(m.clone()));
                }
                with_map(&mut ctx, context);
                // Authored blocks carry no reason code (see docs/grue.md).
                done(OutcomeKind::Blocked, Some("unknown".to_owned()), ctx)
            }
            Outcome::Default { context } => {
                let mut ctx = Vec::new();
                with_map(&mut ctx, context);
                done(OutcomeKind::Default, None, ctx)
            }
            Outcome::Redirect { target, verb, args } => Interpreted {
                redirect: Some(Action::Do {
                    target: *target,
                    verb: *verb,
                    args: args.clone(),
                }),
                ..done(OutcomeKind::Redirect, None, Vec::new())
            },
            Outcome::RedirectTo { room } => {
                // A `:through` barrier reroutes the movement: the runtime
                // reads `redirect_to` from the context.
                let mut ctx = Vec::new();
                ctx_set(&mut ctx, "redirect_to", Value::Entity(*room));
                Interpreted {
                    redirect: Some(Action::Go { room: *room }),
                    ..done(OutcomeKind::Redirect, None, ctx)
                }
            }
        }
    }

    /// Applies `list`'s mutations and collects its output in list order,
    /// then interprets its outcome; runs `:on-enter` if the player moved and
    /// counts a move on success (`_process_effect_list`).
    pub(crate) fn process_effect_list(&mut self, list: &EffectList) -> ActionResult {
        let player = self.game.player;
        let before = self.object_location(player);
        let mut applied = Vec::new();
        let mut output = Vec::new();
        for effect in list.items() {
            match effect {
                Effect::Mutation(m) => match self.apply_mutation(m) {
                    Ok(description) => applied.push(description),
                    Err(e) => return ActionResult::from_error(&e, "Error processing effect list"),
                },
                Effect::Output(o) => output.push(self.collect_output(o)),
                Effect::Outcome(_) => {}
            }
        }
        let mut interpreted = self.interpret_outcome(list.outcome());
        let after = self.object_location(player);
        if after != before
            && let Some(after) = after
            && let Some(on_enter) = self.check_room_on_enter(after, before)
        {
            applied.extend(on_enter.effects_applied);
            for (k, v) in on_enter.context {
                ctx_set(&mut interpreted.context, &k, v);
            }
        }
        if interpreted.outcome == OutcomeKind::Success {
            self.increment_moves();
        }
        ActionResult {
            reason: interpreted.reason,
            context: interpreted.context,
            default_action: interpreted.redirect,
            effects_applied: applied,
            output,
            ..ActionResult::new(interpreted.outcome)
        }
    }

    /// Counts a move on the player.
    pub(crate) fn increment_moves(&mut self) {
        let player = self.game.player;
        let moves = self.game.n.moves;
        let current = match self.raw_property(player, moves) {
            Some(Value::Int(n)) => n,
            _ => 0,
        };
        self.set_engine_property(player, moves, Value::Int(current.wrapping_add(1)));
    }

    /// Applies setup mutations (test `:setup`, inline test setup, the REPL):
    /// the same engine as an effect list's mutations, with no outcome.
    /// Setup that moves the player into a room runs that room's `:on-enter`,
    /// even when the player is already there.
    ///
    /// # Errors
    /// `bad-effect` for anything in `built` that is not a mutation, or
    /// whatever applying a mutation raises. Mutations before the failing one
    /// stay applied.
    pub fn apply_setup(&mut self, built: &Value) -> Result<Vec<String>> {
        let effects = crate::effects::flatten_effects(built)?;
        let player = self.game.player;
        let mut applied = Vec::new();
        for effect in &effects {
            let from_room = self.object_location(player);
            let Effect::Mutation(m) = effect else {
                let name = effect.name();
                return Err(GrueError::bad_effect(format!(
                    "'{name}' is not a mutation; setup only applies dec, dequeue, expose, inc, \
                     move, queue, set, set-in, take"
                )));
            };
            applied.push(self.apply_mutation(m)?);
            if let Mutation::Move {
                obj,
                dest: Some(dest),
            } = m
                && *obj == player
                && self.is_room(*dest)
            {
                self.check_room_on_enter(*dest, from_room);
            }
        }
        Ok(applied)
    }
}
