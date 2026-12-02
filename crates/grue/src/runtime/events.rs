//! The event queue, one turn at a time (`docs/grue-semantics.md` section 7).
//!
//! Events fire in queue-insertion order. Countdowns follow the ZIL `CLOCKER`
//! contract:
//!
//! * `N >= 1`: one-shot. Decrement each turn; at `1` it fires this turn and
//!   is dequeued. To repeat, the body re-queues itself (the chain idiom).
//! * `0`: one-shot, fires this turn and is dequeued.
//! * `nil` or negative: indefinite. Fires every turn until the body
//!   dequeues it.
//!
//! A one-shot is dequeued *before* its body runs, so a body that re-queues
//! itself survives, as ZIL clears `C-RTN` before the `APPLY`.

use std::rc::Rc;

use grue_syntax::Name;

use super::{ActionResult, OutcomeKind, Runtime};
use crate::eval::Bindings;
use crate::game::EventDef;
use crate::value::Value;

impl Runtime {
    /// Fires the events that are due this turn, in queue order, each
    /// atomically, and returns their results in order.
    pub fn process_events(&mut self) -> Vec<ActionResult> {
        let player_room = self.player_room();
        let queued: Vec<Name> = self.queue().into_iter().map(|(e, _)| e).collect();
        let game = Rc::clone(&self.game);
        let mut results = Vec::new();
        for event in queued {
            // An event queued under a name with no handler never fires.
            let Some(def) = game.events.get(&event) else {
                continue;
            };
            if let Some(location) = &def.location
                && player_room.map(|r| self.interp.names().resolve(r)) != Some(location.as_str())
            {
                continue;
            }
            // The queue is read again here, not taken from the start of the
            // turn: an event that an earlier event dequeued reads as having no
            // countdown, and fires like an indefinite one.
            let countdown = self.queue_countdown(event).flatten();
            if let Some(n) = countdown
                && n > 1
            {
                self.world
                    .state
                    .borrow_mut()
                    .queue_event(event, Some(n - 1));
                continue;
            }
            // One-shot events dequeue before their body runs.
            if countdown.is_some_and(|n| n >= 0) {
                self.world.state.borrow_mut().dequeue_event(event);
            }
            let mut result = self.evaluate_event(def);
            result.event_name = Some(def.name.clone());
            results.push(result);
        }
        results
    }

    /// Evaluates an event's body atomically: an error rolls back everything
    /// the event did.
    fn evaluate_event(&mut self, def: &EventDef) -> ActionResult {
        let snapshot = self.snapshot();
        let mut bindings = Bindings::default();
        for (name, f) in &def.scope.functions {
            bindings.insert(*name, f.clone());
        }
        for (name, v) in &def.scope.values {
            bindings.insert(*name, v.clone());
        }
        bindings.insert(self.game.n.actor, Value::Entity(self.game.player));
        let old = self.interp.replace_bindings(bindings);
        let result = self.interp.eval(&def.body, &None);
        let result = match result {
            Err(e) => ActionResult::from_error(&e, &format!("Error evaluating event {}", def.name)),
            Ok(v) => {
                let r = self.effect_list_result(&v);
                self.check_death_context(&r);
                self.check_victory_context(&r);
                r
            }
        };
        self.interp.replace_bindings(old);
        if result.outcome == OutcomeKind::Error {
            self.restore(snapshot);
        }
        result
    }
}
