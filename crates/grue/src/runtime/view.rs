//! Read-only queries over a game and one state of it: the `runtime.py` side
//! of "where is everything and what can the player see".

use grue_syntax::Name;
use rustc_hash::FxHashSet;

use crate::game::Game;
use crate::gamestate::{EntityState, GameState};
use crate::state::{Exit, normalize_direction};

/// A game together with one of its states.
pub(crate) struct View<'a> {
    pub game: &'a Game,
    pub st: &'a GameState,
}

impl<'a> View<'a> {
    pub fn new(game: &'a Game, st: &'a GameState) -> Self {
        View { game, st }
    }

    fn ent(&self, e: Name) -> Option<&'a EntityState> {
        self.game.index.get(&e).map(|i| &self.st.entities[*i])
    }

    pub fn has_entity(&self, e: Name) -> bool {
        self.game.index.contains_key(&e)
            || self.game.events.contains_key(&e)
            || self.game.engine_entities.contains(&e)
    }

    pub fn location(&self, e: Name) -> Option<Name> {
        self.ent(e)?.location
    }

    pub fn is_room(&self, e: Name) -> bool {
        self.game
            .index
            .get(&e)
            .is_some_and(|i| self.game.entities[*i].is_room)
    }

    /// Whether the entity holds a truthy value for `prop`.
    pub fn flag(&self, e: Name, prop: Name) -> bool {
        self.ent(e)
            .and_then(|s| s.properties.get(&prop))
            .is_some_and(crate::Value::is_flag_set)
    }

    pub fn player_location(&self) -> Option<Name> {
        self.location(self.game.player)
    }

    /// The room containing `e`, found by walking up through containers
    /// (ZIL's `META-LOC`); `@global` answers itself.
    pub fn meta_location(&self, e: Name) -> Option<Name> {
        let mut current = e;
        let mut seen = FxHashSet::default();
        while seen.insert(current) {
            if self.is_room(current) {
                return Some(current);
            }
            let location = self.ent(current)?.location?;
            if location == self.game.n.global {
                return Some(location);
            }
            current = location;
        }
        None
    }

    /// The room the player is in, walking up through any vehicle.
    pub fn player_room(&self) -> Option<Name> {
        let location = self.player_location()?;
        if self.is_room(location) {
            Some(location)
        } else {
            self.meta_location(location)
        }
    }

    /// The vehicle the player is in, with `"on"` for a surface and `"in"`
    /// otherwise.
    pub fn player_vehicle(&self) -> Option<(Name, &'static str)> {
        let location = self.player_location()?;
        if self.is_room(location) || self.ent(location).is_none() {
            return None;
        }
        if self.flag(location, self.game.n.vehicle) {
            let prep = if self.flag(location, self.game.n.surface) {
                "on"
            } else {
                "in"
            };
            return Some((location, prep));
        }
        None
    }

    pub fn is_visible(&self, e: Name) -> bool {
        let Some(state) = self.ent(e) else {
            return false;
        };
        let n = &self.game.n;
        let player_room = self.player_room();
        let player_loc = self.player_location();
        // A room's `:visible` list overrides `:invisible`: it names known
        // scenery.
        if let Some(room) = player_room.and_then(|r| self.game.index.get(&r))
            && self.game.entities[*room].visible.contains(&e)
        {
            return true;
        }
        if self.flag(e, n.invisible) {
            return false;
        }
        let Some(location) = state.location else {
            return false;
        };
        if location == n.global || location == self.game.player {
            return true;
        }
        // The player is inside this object (sitting in a chair).
        if player_loc == Some(e) {
            return true;
        }
        if self.meta_location(e) != player_room {
            return false;
        }
        if Some(location) == player_room || Some(location) == player_loc {
            return true;
        }
        // In a container or on a surface: visible if the container is, and it
        // is a surface, transparent, or open.
        if self.ent(location).is_none() {
            return false;
        }
        let shows = self.flag(location, n.surface)
            || self.flag(location, n.transparent)
            || self.flag(location, n.open);
        shows && self.is_visible(location)
    }

    /// The entities located in `container`, in definition order.
    pub fn contents(&self, container: Name) -> Vec<Name> {
        self.game
            .entities
            .iter()
            .zip(self.st.entities.iter())
            .filter(|(_, s)| s.location == Some(container))
            .map(|(d, _)| d.name)
            .collect()
    }

    /// What the player carries (not `:invisible` things).
    pub fn inventory(&self) -> Vec<Name> {
        let player = self.game.player;
        self.contents(player)
            .into_iter()
            .filter(|e| *e != player && !self.flag(*e, self.game.n.invisible))
            .collect()
    }

    /// Every object the player can see, in definition order. For a room
    /// listing (`for_description`) the `:nodesc` ones are left out.
    pub fn visible_objects(&self, for_description: bool) -> Vec<Name> {
        self.game
            .entities
            .iter()
            .map(|d| d.name)
            .filter(|e| *e != self.game.player && self.is_visible(*e))
            .filter(|e| !(for_description && self.flag(*e, self.game.n.nodesc)))
            .collect()
    }

    /// The exit of the room `room` in `direction`: destination, via, blocked
    /// message.
    pub fn exit_from(&self, room: Option<Name>, direction: &str) -> Option<ExitFound<'a>> {
        let def = &self.game.entities[*self.game.index.get(&room?)?];
        if !def.is_room {
            return None;
        }
        let wanted = normalize_direction(direction);
        def.exits
            .iter()
            .find(|e| e.normalized == wanted)
            .map(|e| ExitFound {
                to: e.to,
                via: e.via,
                blocked: e.blocked.as_deref(),
            })
    }

    pub fn exit(&self, actor: Name, direction: &str) -> Option<Exit> {
        self.exit_from(self.location(actor), direction)
            .map(|e| Exit {
                destination: e.to,
                via: e.via,
            })
    }

    /// The traversable exits of the player's room: direction, destination.
    pub fn exits(&self) -> Vec<(String, Name)> {
        let Some(room) = self
            .player_room()
            .and_then(|r| self.game.index.get(&r))
            .map(|i| &self.game.entities[*i])
        else {
            return Vec::new();
        };
        room.exits
            .iter()
            .filter_map(|e| e.to.map(|to| (e.direction.clone(), to)))
            .collect()
    }
}

/// An exit found in a room.
pub(crate) struct ExitFound<'a> {
    pub to: Option<Name>,
    pub via: Option<Name>,
    pub blocked: Option<&'a str>,
}
