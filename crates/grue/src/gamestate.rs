//! The mutable half of a game: where everything is, what its properties hold,
//! and the event queue.
//!
//! A [`GameState`] is built on persistent (structure-sharing) collections, so
//! **cloning it is O(1)**: that is a snapshot, and assigning the clone back is
//! a rollback. The runtime snapshots before every action and event, and
//! `frotz`'s state search takes one per successor.
//!
//! Entities never appear or vanish, so the entity table is a vector indexed by
//! position in [`Game::entities`]: contents and inventory list in definition
//! order. The queue keeps insertion order: re-queueing a queued event keeps
//! its place, dequeuing and queueing again moves it to the end.

use grue_syntax::Name;
use imbl::GenericHashMap;
use imbl::GenericVector;
use imbl::shared_ptr::RcK;
use rustc_hash::FxBuildHasher;

use crate::game::Game;
use crate::value::Value;

/// A persistent map of property name to value.
pub type PropertyMap = GenericHashMap<Name, Value, FxBuildHasher, RcK>;

/// The state of one room or object.
#[derive(Clone, Debug)]
pub struct EntityState {
    /// Where it is: a room, a container, the player; `None` for none.
    pub location: Option<Name>,
    /// Its properties.
    pub properties: PropertyMap,
}

/// One queued event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueueEntry {
    /// The event, `@name`.
    pub event: Name,
    /// Turns until it fires; `None` is indefinite.
    pub countdown: Option<i64>,
}

/// The whole mutable state of a game. See the [module docs](self).
#[derive(Clone, Debug)]
pub struct GameState {
    pub(crate) entities: GenericVector<EntityState, RcK>,
    pub(crate) queue: GenericVector<QueueEntry, RcK>,
}

impl GameState {
    /// The state a new game starts in: initial locations and properties, and
    /// the world's `:start-events` queued indefinitely.
    #[must_use]
    pub fn initial(game: &Game) -> GameState {
        let entities = game
            .entities
            .iter()
            .map(|def| EntityState {
                location: def.location,
                properties: def.properties.iter().cloned().collect(),
            })
            .collect();
        let mut queue = GenericVector::new();
        for event in &game.start_events {
            queue.push_back(QueueEntry {
                event: *event,
                countdown: None,
            });
        }
        GameState { entities, queue }
    }

    /// The state of the entity at `index`.
    #[must_use]
    pub fn entity(&self, index: usize) -> &EntityState {
        &self.entities[index]
    }

    /// The queue in firing order.
    pub fn queue(&self) -> impl Iterator<Item = &QueueEntry> {
        self.queue.iter()
    }

    pub(crate) fn queue_position(&self, event: Name) -> Option<usize> {
        self.queue.iter().position(|q| q.event == event)
    }

    /// The countdown of `event` if it is queued (`Some(None)` is queued
    /// indefinitely).
    #[must_use]
    pub fn countdown(&self, event: Name) -> Option<Option<i64>> {
        self.queue
            .iter()
            .find(|q| q.event == event)
            .map(|q| q.countdown)
    }

    pub(crate) fn set_location(&mut self, index: usize, location: Option<Name>) {
        let mut e = self.entities[index].clone();
        e.location = location;
        self.entities.set(index, e);
    }

    pub(crate) fn set_property(&mut self, index: usize, prop: Name, value: Value) {
        let mut e = self.entities[index].clone();
        e.properties.insert(prop, value);
        self.entities.set(index, e);
    }

    /// `(queue EVENT n)`: an already-queued event keeps its position.
    pub(crate) fn queue_event(&mut self, event: Name, countdown: Option<i64>) {
        let entry = QueueEntry { event, countdown };
        match self.queue_position(event) {
            Some(i) => {
                self.queue.set(i, entry);
            }
            None => self.queue.push_back(entry),
        }
    }

    pub(crate) fn clear_queue(&mut self) {
        self.queue.clear();
    }

    pub(crate) fn dequeue_event(&mut self, event: Name) {
        if let Some(i) = self.queue_position(event) {
            self.queue.remove(i);
        }
    }
}
