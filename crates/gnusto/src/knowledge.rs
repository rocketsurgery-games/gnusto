//! What the player has learned: rooms seen, things met, what happened.
//!
//! A port of `src/gnusto/knowledge.py`. It is player-scoped knowledge, not the
//! omniscient world: "last seen in the throne room at turn 5" is exactly what a
//! player would know, so staleness is a feature. [`KnowledgeGraph::observe_turn`]
//! records a turn; [`recall`](KnowledgeGraph::recall),
//! [`map_summary`](KnowledgeGraph::map_summary),
//! [`entities_summary`](KnowledgeGraph::entities_summary),
//! [`history`](KnowledgeGraph::history) and [`search`](KnowledgeGraph::search)
//! are the queries the agent's tools answer with, as text.
//!
//! The graph is saved as a JSON companion of a game save
//! ([`save`](KnowledgeGraph::save), [`load`](KnowledgeGraph::load)). The file
//! format is this crate's own, not Python's.

use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::blocks::ContentBlock;
use crate::state::GameState;

/// Whether a node is a room or a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    /// A room.
    Room,
    /// An object or character.
    Entity,
}

/// Something the player has encountered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KNode {
    /// `@lantern`, `@lair`.
    pub id: String,
    /// Room or entity.
    pub kind: NodeKind,
    /// `Brass Lantern`, `The Lair`.
    pub name: String,
    /// Full prose description (empty for a room not yet visited).
    pub description: String,
    /// The turn it was first seen.
    pub first_seen: u64,
    /// The turn it was last seen.
    pub last_seen: u64,
    /// What the player was told about it, one line per observation.
    pub observations: Vec<String>,
    /// Times entered (rooms only).
    pub visit_count: u64,
    /// The room or container it was last seen in (entities only); `@player`
    /// for the inventory.
    pub last_known_location: Option<String>,
}

/// A relationship the player has observed: an exit from one room to another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KEdge {
    /// The room it leaves.
    pub source: String,
    /// The kind of relationship (`exit`).
    pub relation: String,
    /// The room it reaches.
    pub target: String,
    /// The direction label.
    pub detail: String,
    /// The turn it was first observed.
    pub turn: u64,
}

/// Something that happened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KEvent {
    /// The turn.
    pub turn: u64,
    /// The room it happened in.
    pub room: String,
    /// A human-readable summary.
    pub text: String,
    /// The entities it mentions.
    pub entities: Vec<String>,
}

/// Why a knowledge graph could not be saved or loaded.
#[derive(Debug, thiserror::Error)]
pub enum KnowledgeError {
    /// The file could not be read or written.
    #[error("{}: {source}", path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// The file is not a knowledge graph.
    #[error("{}: {source}", path.display())]
    Format {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        source: serde_json::Error,
    },
    /// The save directory could not be made.
    #[error(transparent)]
    Save(#[from] grue::SaveError),
}

/// Accumulated player knowledge about the game world.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeGraph {
    /// Nodes by id, in the order they were first seen.
    pub nodes: IndexMap<String, KNode>,
    /// Observed relationships, in the order observed.
    pub edges: Vec<KEdge>,
    /// What happened, in order.
    pub events: Vec<KEvent>,
    /// Turns observed so far; the next turn's number.
    pub turn_count: u64,
    /// The room of the last observation, to tell entering from staying.
    current_room: Option<String>,
}

impl KnowledgeGraph {
    /// An empty graph.
    #[must_use]
    pub fn new() -> KnowledgeGraph {
        KnowledgeGraph::default()
    }

    // --- population ---------------------------------------------------------

    /// Records everything the player learned this turn: the room and what is
    /// visible, the command and each action's result as events, and what the
    /// narrative blocks revealed. Call it once per turn; for the initial state,
    /// before any command, pass `command: None`.
    pub fn observe_turn(
        &mut self,
        state: &GameState,
        command: Option<&str>,
        actions: &[String],
        results: &[String],
        blocks: &[ContentBlock],
    ) {
        let turn = self.turn_count;
        self.observe_room(state, turn);
        self.observe_entities(state, turn);

        if let Some(command) = command.filter(|c| !c.is_empty()) {
            let mut entities = extract_entity_ids(command);
            for action in actions {
                entities.extend(extract_entity_ids(action));
            }
            self.events.push(KEvent {
                turn,
                room: state.room.clone(),
                text: command.to_owned(),
                entities: unique(entities),
            });
        }

        for (action, result) in actions.iter().zip(results) {
            if !result.is_empty() && result != "Done." {
                self.events.push(KEvent {
                    turn,
                    room: state.room.clone(),
                    text: format!("{action}: {result}"),
                    entities: unique(extract_entity_ids(action)),
                });
            }
        }

        self.observe_blocks(blocks, turn, &state.room);
        self.turn_count += 1;
    }

    /// Creates or updates the room's node, and records its exits.
    fn observe_room(&mut self, state: &GameState, turn: u64) {
        let entered = self.current_room.as_deref() != Some(state.room.as_str());
        match self.nodes.get_mut(&state.room) {
            Some(node) => {
                node.last_seen = turn;
                node.description.clone_from(&state.room_description);
                if entered {
                    node.visit_count += 1;
                }
            }
            None => {
                self.nodes.insert(
                    state.room.clone(),
                    KNode {
                        id: state.room.clone(),
                        kind: NodeKind::Room,
                        name: state.room_name.clone(),
                        description: state.room_description.clone(),
                        first_seen: turn,
                        last_seen: turn,
                        observations: Vec::new(),
                        visit_count: 1,
                        last_known_location: None,
                    },
                );
            }
        }
        if entered {
            self.current_room = Some(state.room.clone());
        }

        for exit in &state.exits {
            let known = self.edges.iter().any(|e| {
                e.relation == "exit"
                    && e.source == state.room
                    && e.target == exit.destination_id
                    && e.detail == exit.direction
            });
            if !known {
                self.edges.push(KEdge {
                    source: state.room.clone(),
                    relation: "exit".to_owned(),
                    target: exit.destination_id.clone(),
                    detail: exit.direction.clone(),
                    turn,
                });
            }
            // A stub for a destination not seen yet.
            if !self.nodes.contains_key(&exit.destination_id) {
                self.nodes.insert(
                    exit.destination_id.clone(),
                    KNode {
                        id: exit.destination_id.clone(),
                        kind: NodeKind::Room,
                        name: exit.destination_name.clone(),
                        description: String::new(),
                        first_seen: turn,
                        last_seen: turn,
                        observations: Vec::new(),
                        visit_count: 0,
                        last_known_location: None,
                    },
                );
            }
        }
    }

    /// Creates or updates nodes for the visible objects and the inventory, and
    /// for what each holds directly.
    fn observe_entities(&mut self, state: &GameState, turn: u64) {
        for obj in &state.visible_objects {
            self.observe_entity(&obj.id, &obj.description, &state.room, turn);
            for child in &obj.contents {
                self.observe_entity(&child.id, &child.description, &obj.id, turn);
            }
        }
        for obj in &state.inventory {
            self.observe_entity(&obj.id, &obj.description, "@player", turn);
            for child in &obj.contents {
                self.observe_entity(&child.id, &child.description, &obj.id, turn);
            }
        }
    }

    fn observe_entity(&mut self, id: &str, description: &str, location: &str, turn: u64) {
        match self.nodes.get_mut(id) {
            Some(node) => {
                node.last_seen = turn;
                node.last_known_location = Some(location.to_owned());
                if !description.is_empty() && description != node.description {
                    description.clone_into(&mut node.description);
                }
            }
            None => {
                self.nodes.insert(
                    id.to_owned(),
                    KNode {
                        id: id.to_owned(),
                        kind: NodeKind::Entity,
                        name: description.to_owned(),
                        description: description.to_owned(),
                        first_seen: turn,
                        last_seen: turn,
                        observations: Vec::new(),
                        visit_count: 0,
                        last_known_location: Some(location.to_owned()),
                    },
                );
            }
        }
    }

    /// Extracts knowledge from the narrative blocks: what characters said, and
    /// what was revealed or focused on.
    fn observe_blocks(&mut self, blocks: &[ContentBlock], turn: u64, room: &str) {
        for block in blocks {
            match block {
                ContentBlock::Speak {
                    speaker,
                    text,
                    manner,
                    ..
                } if !speaker.is_empty() => {
                    let manner = manner
                        .as_deref()
                        .filter(|m| !m.is_empty())
                        .map_or_else(String::new, |m| format!(" ({m})"));
                    let line = format!("Turn {turn}: said{manner} \"{text}\"");
                    match self.nodes.get_mut(speaker) {
                        Some(node) => node.observations.push(line),
                        None => {
                            // A speaker not met yet gets a stub, with no
                            // manner in its note.
                            self.nodes.insert(
                                speaker.clone(),
                                KNode {
                                    id: speaker.clone(),
                                    kind: NodeKind::Entity,
                                    name: speaker.clone(),
                                    description: String::new(),
                                    first_seen: turn,
                                    last_seen: turn,
                                    observations: vec![format!("Turn {turn}: said \"{text}\"")],
                                    visit_count: 0,
                                    last_known_location: None,
                                },
                            );
                        }
                    }
                }
                ContentBlock::Reveal { text, entity, .. } => {
                    self.observe_seen(text, entity.as_deref(), "[reveal]", turn, room);
                }
                ContentBlock::Focus { text, entity, .. } => {
                    self.observe_seen(text, entity.as_deref(), "[focus]", turn, room);
                }
                _ => {}
            }
        }
    }

    /// A reveal or focus: a note on the entity's node, and an event.
    fn observe_seen(&mut self, text: &str, entity: Option<&str>, tag: &str, turn: u64, room: &str) {
        let entity = entity.filter(|e| !e.is_empty());
        if let Some(node) = entity.and_then(|e| self.nodes.get_mut(e)) {
            node.observations.push(format!("Turn {turn}: {text}"));
        }
        let mut entities = extract_entity_ids(text);
        if let Some(entity) = entity {
            entities.insert(0, entity.to_owned());
            entities = unique(entities);
        }
        self.events.push(KEvent {
            turn,
            room: room.to_owned(),
            text: format!("{tag} {text}"),
            entities,
        });
    }

    // --- queries ------------------------------------------------------------

    /// What the player knows about an entity.
    #[must_use]
    pub fn recall(&self, entity_id: &str) -> String {
        let Some(node) = self.nodes.get(entity_id) else {
            return format!("You don't recall anything about {entity_id}.");
        };
        let mut lines = vec![format!("## {} ({})", node.name, node.id)];
        if !node.description.is_empty() {
            lines.push(node.description.clone());
            lines.push(String::new());
        }

        if node.kind == NodeKind::Room {
            lines.push(format!("Visited {} time(s).", node.visit_count));
            if node.visit_count == 0 {
                lines.push("(Known but not yet visited.)".to_owned());
            }
            lines.push(format!(
                "First seen: turn {}. Last seen: turn {}.",
                node.first_seen, node.last_seen
            ));
            let exits = self.exit_strings(entity_id);
            if !exits.is_empty() {
                lines.push(format!("Known exits: {}", exits.join(", ")));
            }
        } else {
            let loc = self.describe_location(node.last_known_location.as_deref(), node.last_seen);
            lines.push(format!("Last seen: {loc}."));
            lines.push(format!("First seen: turn {}.", node.first_seen));
        }

        if !node.observations.is_empty() {
            lines.push(String::new());
            lines.push("### What you know".to_owned());
            for obs in &node.observations {
                lines.push(format!("- {obs}"));
            }
        }

        let related: Vec<&KEvent> = self
            .events
            .iter()
            .filter(|e| e.entities.iter().any(|x| x == entity_id))
            .collect();
        if !related.is_empty() {
            lines.push(String::new());
            lines.push("### Related events".to_owned());
            for ev in &related[related.len().saturating_sub(10)..] {
                lines.push(format!(
                    "- Turn {} ({}): {}",
                    ev.turn,
                    self.node_name(&ev.room),
                    ev.text
                ));
            }
        }
        lines.join("\n")
    }

    /// The explored rooms and their connections, in the order they were first
    /// seen.
    #[must_use]
    pub fn map_summary(&self) -> String {
        let mut rooms: Vec<&KNode> = self
            .nodes
            .values()
            .filter(|n| n.kind == NodeKind::Room)
            .collect();
        if rooms.is_empty() {
            return "You haven't explored anywhere yet.".to_owned();
        }
        rooms.sort_by_key(|r| r.first_seen);

        let mut lines = vec!["## Explored Map".to_owned()];
        for room in rooms {
            let visited = if room.visit_count > 0 {
                format!("visited {}x", room.visit_count)
            } else {
                "not yet visited".to_owned()
            };
            let exits = self.exit_strings(&room.id);
            if exits.is_empty() {
                lines.push(format!("- **{}** ({visited})", room.name));
            } else {
                lines.push(format!(
                    "- **{}** ({visited}) — {}",
                    room.name,
                    exits.join(", ")
                ));
            }
        }
        lines.join("\n")
    }

    /// The known objects and characters, most recently seen first.
    #[must_use]
    pub fn entities_summary(&self) -> String {
        let mut entities: Vec<&KNode> = self
            .nodes
            .values()
            .filter(|n| n.kind == NodeKind::Entity)
            .collect();
        if entities.is_empty() {
            return "No entities encountered yet.".to_owned();
        }
        entities.sort_by_key(|e| std::cmp::Reverse(e.last_seen));

        let mut lines = vec!["## Known Entities".to_owned()];
        for ent in entities {
            let loc = self.describe_location(ent.last_known_location.as_deref(), ent.last_seen);
            let notes = if ent.observations.is_empty() {
                String::new()
            } else {
                format!(", {} notes", ent.observations.len())
            };
            lines.push(format!("- **{}** ({}) — {loc}{notes}", ent.name, ent.id));
        }
        lines.join("\n")
    }

    /// Events in order, optionally of one entity and/or one room, the last
    /// `last_n` of them. With none, an entity's recall (so the agent always
    /// gets something), else a note that nothing happened.
    #[must_use]
    pub fn history(&self, entity_id: Option<&str>, room_id: Option<&str>, last_n: usize) -> String {
        let entity_id = entity_id.filter(|e| !e.is_empty());
        let room_id = room_id.filter(|r| !r.is_empty());
        let events: Vec<&KEvent> = self
            .events
            .iter()
            .filter(|e| entity_id.is_none_or(|id| e.entities.iter().any(|x| x == id)))
            .filter(|e| room_id.is_none_or(|r| e.room == r))
            .collect();

        if events.is_empty() {
            if let Some(id) = entity_id {
                return self.recall(id);
            }
            return format!("No events recorded for {}.", room_id.unwrap_or("this game"));
        }
        let events = &events[events.len().saturating_sub(last_n)..];

        let title = if let Some(room) = room_id {
            format!("## History: {}", self.node_name(room))
        } else if let Some(entity) = entity_id {
            format!("## History: {}", self.node_name(entity))
        } else {
            "## Recent History".to_owned()
        };
        let mut lines = vec![title];
        for ev in events {
            lines.push(format!(
                "- Turn {} ({}): {}",
                ev.turn,
                self.node_name(&ev.room),
                ev.text
            ));
        }
        lines.join("\n")
    }

    /// Full-text search across nodes (name, description, observations) and the
    /// last ten matching events.
    #[must_use]
    pub fn search(&self, keyword: &str) -> String {
        let needle = keyword.to_lowercase();
        let mut results: Vec<String> = Vec::new();

        for node in self.nodes.values() {
            if node.name.to_lowercase().contains(&needle)
                || node.description.to_lowercase().contains(&needle)
                || node
                    .observations
                    .iter()
                    .any(|o| o.to_lowercase().contains(&needle))
            {
                let loc = match (node.kind, node.last_known_location.as_deref()) {
                    (NodeKind::Entity, Some(at)) if !at.is_empty() => {
                        format!(" (last at {})", self.node_name(at))
                    }
                    (NodeKind::Room, _) if node.visit_count > 0 => {
                        format!(" (visited {}x)", node.visit_count)
                    }
                    (NodeKind::Room, _) => " (not visited)".to_owned(),
                    (NodeKind::Entity, _) => String::new(),
                };
                results.push(format!("- **{}** ({}){loc}", node.name, node.id));
            }
        }

        let matching: Vec<&KEvent> = self
            .events
            .iter()
            .filter(|e| e.text.to_lowercase().contains(&needle))
            .collect();
        for ev in &matching[matching.len().saturating_sub(10)..] {
            results.push(format!(
                "- Turn {} ({}): {}",
                ev.turn,
                self.node_name(&ev.room),
                ev.text
            ));
        }

        if results.is_empty() {
            return format!("No matches for '{keyword}'.");
        }
        format!("## Search: {keyword}\n{}", results.join("\n"))
    }

    // --- helpers ------------------------------------------------------------

    /// `direction -> Room name` for each known exit of `room`.
    fn exit_strings(&self, room: &str) -> Vec<String> {
        self.edges
            .iter()
            .filter(|e| e.source == room && e.relation == "exit")
            .map(|e| format!("{} -> {}", e.detail, self.node_name(&e.target)))
            .collect()
    }

    /// A node's name, `your inventory` for the player, else the id itself.
    fn node_name(&self, id: &str) -> String {
        if id == "@player" {
            return "your inventory".to_owned();
        }
        self.nodes
            .get(id)
            .map_or_else(|| id.to_owned(), |n| n.name.clone())
    }

    fn describe_location(&self, location: Option<&str>, turn: u64) -> String {
        match location {
            None | Some("") => "unknown location".to_owned(),
            Some("@player") => format!("in your inventory (turn {turn})"),
            Some(at) => format!("{} (turn {turn})", self.node_name(at)),
        }
    }

    // --- persistence --------------------------------------------------------

    /// The graph as JSON text.
    ///
    /// # Panics
    /// Never: the graph is plain data.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a knowledge graph is plain data")
    }

    /// A graph read back from [`to_json`](Self::to_json) text.
    ///
    /// # Errors
    /// The JSON error if `text` is not a knowledge graph.
    pub fn from_json(text: &str) -> Result<KnowledgeGraph, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// The companion file of a game's save slot under `root` (the saves root,
    /// see [`grue::saves_root`]): `<slot>.knowledge.json` beside
    /// `<slot>.save.grue`, the slot name reduced the same way.
    ///
    /// # Errors
    /// If the game's save directory cannot be made.
    pub fn path(root: &Path, game_name: &str, slot: &str) -> Result<PathBuf, KnowledgeError> {
        let save = grue::save_path(root, game_name, slot)?;
        let stem = save
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".save.grue"))
            .unwrap_or("default")
            .to_owned();
        Ok(save.with_file_name(format!("{stem}.knowledge.json")))
    }

    /// Saves the graph beside the game's save for `slot`; returns the file.
    ///
    /// # Errors
    /// If the directory or file cannot be written.
    pub fn save(
        &self,
        root: &Path,
        game_name: &str,
        slot: &str,
    ) -> Result<PathBuf, KnowledgeError> {
        let path = Self::path(root, game_name, slot)?;
        fs::write(&path, self.to_json()).map_err(|source| KnowledgeError::Io {
            path: path.clone(),
            source,
        })?;
        Ok(path)
    }

    /// Loads the graph saved for `slot`; an empty graph if there is none.
    ///
    /// # Errors
    /// If the file exists but cannot be read or is not a knowledge graph.
    pub fn load(
        root: &Path,
        game_name: &str,
        slot: &str,
    ) -> Result<KnowledgeGraph, KnowledgeError> {
        let path = Self::path(root, game_name, slot)?;
        if !path.exists() {
            return Ok(KnowledgeGraph::new());
        }
        let text = fs::read_to_string(&path).map_err(|source| KnowledgeError::Io {
            path: path.clone(),
            source,
        })?;
        KnowledgeGraph::from_json(&text).map_err(|source| KnowledgeError::Format { path, source })
    }
}

/// The `@entity-id` references in `text`: an `@` followed by one or more word
/// characters or hyphens.
#[must_use]
pub fn extract_entity_ids(text: &str) -> Vec<String> {
    let is_id = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let mut ids = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        let tail = &rest[at + 1..];
        let len: usize = tail
            .chars()
            .take_while(|c| is_id(*c))
            .map(char::len_utf8)
            .sum();
        if len > 0 {
            ids.push(format!("@{}", &tail[..len]));
        }
        rest = &tail[len..];
    }
    ids
}

/// `items` without repeats, in first-seen order.
fn unique(items: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    items
        .into_iter()
        .filter(|item| seen.insert(item.clone()))
        .collect()
}
