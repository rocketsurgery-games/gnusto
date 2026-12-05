//! Room-topology map and dangling-reference report: a port of
//! `src/grue/mapgraph.py`, the engine of `frotz map`.
//!
//! This is conversion support, distinct from the winnability analyses. It
//! walks the static room graph and reports
//!
//! 1. dangling references: exits `:to` a room that is not defined, `:via` or
//!    `:visible` an object that is not defined, and objects whose `:location`
//!    is an undefined entity ("limbo"). During an incremental conversion these
//!    are usually the frontier (rooms a later slice will add), so they are
//!    informational by default; a stray one is almost always a typo;
//! 2. the connectivity graph itself, as text or Graphviz DOT.
//!
//! ```
//! use grue_analysis::{build_map, format_text};
//!
//! let world = grue::parse_sources(&[(
//!     "demo.grue",
//!     "(world :name \"Demo\" :player @me)
//!      (room @a :description \"A\" :exits ((north :to @elsewhere)))
//!      (object @me :location @a)",
//! )])
//! .unwrap();
//! let report = build_map(&world);
//! assert_eq!(report.frontier(), ["@elsewhere"]);
//! assert!(format_text(&world, &report, false).contains("Frontier"));
//! ```

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;

use grue::{ExitTarget, GrueWorld};
use grue_syntax::ExprKind;

/// What kind of undefined entity a [`DanglingRef`] points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DanglingKind {
    /// An exit `:to` an undefined room: the conversion frontier.
    Exit,
    /// An exit `:via` an undefined door or boundary object.
    Via,
    /// A room `:visible` an undefined object.
    Visible,
    /// An object whose `:location` is an undefined entity.
    Location,
}

/// A reference from a defined entity to an undefined one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DanglingRef {
    /// What kind of reference it is.
    pub kind: DanglingKind,
    /// The room or object doing the referencing.
    pub source: String,
    /// Extra context: the exit direction for [`Exit`](DanglingKind::Exit) and
    /// [`Via`](DanglingKind::Via), else empty.
    pub detail: String,
    /// The undefined name being referenced.
    pub target: String,
}

/// The topology counts and dangling references of a world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapReport {
    /// Number of rooms.
    pub room_count: usize,
    /// Traversable exits (those with a `:to`).
    pub exit_count: usize,
    /// Message-only `:blocked` exits.
    pub blocked_count: usize,
    /// Every dangling reference, rooms first (in definition order), then
    /// objects.
    pub dangling: Vec<DanglingRef>,
}

impl MapReport {
    /// The dangling references of one kind.
    pub fn dangling_of(&self, kind: DanglingKind) -> impl Iterator<Item = &DanglingRef> {
        self.dangling.iter().filter(move |d| d.kind == kind)
    }

    /// The distinct undefined rooms referenced by exits, in first-seen order:
    /// the "what is left to wire" set.
    #[must_use]
    pub fn frontier(&self) -> Vec<&str> {
        let mut seen = HashSet::new();
        self.dangling_of(DanglingKind::Exit)
            .map(|d| d.target.as_str())
            .filter(|t| seen.insert(*t))
            .collect()
    }

    /// Whether `frotz map` exits non-zero. `strict` fails on any dangling
    /// reference (a "conversion complete" gate); `strict_refs` only on the
    /// typo-prone `:via` and `:visible` kinds, which name objects that should
    /// already exist.
    #[must_use]
    pub fn fails(&self, strict: bool, strict_refs: bool) -> bool {
        let typo = self
            .dangling
            .iter()
            .any(|d| matches!(d.kind, DanglingKind::Via | DanglingKind::Visible));
        (strict && !self.dangling.is_empty()) || (strict_refs && typo)
    }
}

/// Walks the world's rooms and objects and collects topology and dangling
/// references.
#[must_use]
pub fn build_map(world: &GrueWorld) -> MapReport {
    let known_entity =
        |name: &str| world.rooms.contains_key(name) || world.objects.contains_key(name);
    let mut dangling = Vec::new();
    let mut exit_count = 0;
    let mut blocked_count = 0;

    for (room_name, room) in &world.rooms {
        for exit in &room.exits {
            let dangle = |kind, target: &str| DanglingRef {
                kind,
                source: room_name.clone(),
                detail: exit.direction.clone(),
                target: target.to_owned(),
            };
            match &exit.target {
                ExitTarget::Blocked(_) => blocked_count += 1,
                ExitTarget::To(to) => {
                    exit_count += 1;
                    if !world.rooms.contains_key(to) {
                        dangling.push(dangle(DanglingKind::Exit, to));
                    }
                }
            }
            if let Some(via) = &exit.via
                && !known_entity(via)
            {
                dangling.push(dangle(DanglingKind::Via, via));
            }
        }
        for visible in &room.visible {
            if !known_entity(visible) {
                dangling.push(DanglingRef {
                    kind: DanglingKind::Visible,
                    source: room_name.clone(),
                    detail: String::new(),
                    target: visible.clone(),
                });
            }
        }
    }

    for (object_name, object) in &world.objects {
        if let Some(location) = &object.location
            && !known_entity(location)
        {
            dangling.push(DanglingRef {
                kind: DanglingKind::Location,
                source: object_name.clone(),
                detail: String::new(),
                target: location.clone(),
            });
        }
    }

    MapReport {
        room_count: world.rooms.len(),
        exit_count,
        blocked_count,
        dangling,
    }
}

/// A direction word as the text report abbreviates it: `north` is `N`;
/// others are upper-cased.
fn abbreviate(direction: &str) -> String {
    match direction {
        "north" => "N".to_owned(),
        "south" => "S".to_owned(),
        "east" => "E".to_owned(),
        "west" => "W".to_owned(),
        "ne" => "NE".to_owned(),
        "nw" => "NW".to_owned(),
        "se" => "SE".to_owned(),
        "sw" => "SW".to_owned(),
        "up" => "U".to_owned(),
        "down" => "D".to_owned(),
        "in" => "IN".to_owned(),
        "out" => "OUT".to_owned(),
        other => other.to_uppercase(),
    }
}

/// Whether a room is declared `:lit false` (the only value that marks it
/// dark).
fn is_dark(room: &grue::GrueRoom) -> bool {
    matches!(
        room.properties.get("lit").map(|e| &e.kind),
        Some(ExprKind::Bool(false))
    )
}

/// The text `frotz map` prints, without the final newline: a summary, the
/// frontier and dangling-reference sections, and with `show_rooms` a
/// per-room exit listing that marks dark rooms.
#[must_use]
pub fn format_text(world: &GrueWorld, report: &MapReport, show_rooms: bool) -> String {
    let mut lines: Vec<String> = Vec::new();
    let name = if world.name.is_empty() {
        "(unnamed world)"
    } else {
        &world.name
    };
    lines.push(format!("{name} — map"));
    lines.push(format!(
        "  {} rooms, {} traversable exits, {} blocked-message exits",
        report.room_count, report.exit_count, report.blocked_count
    ));

    let exit_d: Vec<_> = report.dangling_of(DanglingKind::Exit).collect();
    let mut via_d: Vec<_> = report.dangling_of(DanglingKind::Via).collect();
    let mut vis_d: Vec<_> = report.dangling_of(DanglingKind::Visible).collect();
    let mut loc_d: Vec<_> = report.dangling_of(DanglingKind::Location).collect();

    if !exit_d.is_empty() {
        lines.push(String::new());
        lines.push(format!(
            "Frontier — {} undefined rooms referenced by exits:",
            report.frontier().len()
        ));
        // Group by target room, listing who points at it.
        let mut by_target: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for d in &exit_d {
            by_target.entry(&d.target).or_default().push(format!(
                "{} {}",
                d.source,
                abbreviate(&d.detail)
            ));
        }
        for (target, mut sources) in by_target {
            sources.sort();
            lines.push(format!("  {target:<24} <- {}", sources.join(", ")));
        }
    }

    if !via_d.is_empty() {
        lines.push(String::new());
        lines.push(format!(
            "Dangling :via barriers ({}) — likely a typo:",
            via_d.len()
        ));
        via_d.sort_by(|a, b| (&a.target, &a.source).cmp(&(&b.target, &b.source)));
        for d in via_d {
            lines.push(format!(
                "  {:<24} <- {} {}",
                d.target,
                d.source,
                abbreviate(&d.detail)
            ));
        }
    }

    if !vis_d.is_empty() {
        lines.push(String::new());
        lines.push(format!(
            "Dangling :visible objects ({}) — likely a typo:",
            vis_d.len()
        ));
        vis_d.sort_by(|a, b| (&a.target, &a.source).cmp(&(&b.target, &b.source)));
        for d in vis_d {
            lines.push(format!("  {:<24} <- {}", d.target, d.source));
        }
    }

    if !loc_d.is_empty() {
        lines.push(String::new());
        lines.push(format!(
            "Objects in limbo ({}) — :location is an undefined entity:",
            loc_d.len()
        ));
        loc_d.sort_by(|a, b| a.source.cmp(&b.source));
        for d in loc_d {
            lines.push(format!("  {:<24} -> {}", d.source, d.target));
        }
    }

    if report.dangling.is_empty() {
        lines.push(String::new());
        lines.push(
            "  No dangling references — every exit, barrier, and location resolves.".to_owned(),
        );
    }

    if show_rooms {
        lines.push(String::new());
        lines.push("Rooms:".to_owned());
        let mut names: Vec<&String> = world.rooms.keys().collect();
        names.sort();
        for room_name in names {
            let room = &world.rooms[room_name];
            let parts: Vec<String> = room
                .exits
                .iter()
                .map(|exit| match &exit.target {
                    ExitTarget::To(to) => {
                        let mut tag = format!("{}->{to}", abbreviate(&exit.direction));
                        if let Some(via) = &exit.via {
                            let _ = write!(tag, "(via {via})");
                        }
                        tag
                    }
                    ExitTarget::Blocked(_) => format!("{}->[blocked]", abbreviate(&exit.direction)),
                })
                .collect();
            let flag = if is_dark(room) { " [dark]" } else { "" };
            lines.push(format!("  {room_name:<22}{flag} {}", parts.join("  ")));
        }
    }

    lines.join("\n")
}

/// The room graph as Graphviz DOT, without the final newline.
///
/// Defined rooms are solid boxes and undefined frontier rooms dashed gray.
/// Edges are labeled with the exit direction, and dashed when the exit has a
/// `:via`. Blocked-message exits are omitted (they have no destination), and
/// dark rooms are filled gray.
#[must_use]
pub fn to_dot(world: &GrueWorld) -> String {
    let mut lines = vec![
        "digraph map {".to_owned(),
        "  rankdir=LR;".to_owned(),
        "  node [shape=box, fontsize=10];".to_owned(),
    ];
    let mut frontier = std::collections::BTreeSet::new();

    for (room_name, room) in &world.rooms {
        for exit in &room.exits {
            let ExitTarget::To(to) = &exit.target else {
                continue;
            };
            if !world.rooms.contains_key(to) {
                frontier.insert(to.as_str());
            }
            let style = if exit.via.is_some() {
                " style=dashed"
            } else {
                ""
            };
            lines.push(format!(
                "  \"{room_name}\" -> \"{to}\" [label=\"{}\"{style}];",
                exit.direction
            ));
        }
    }
    for (room_name, room) in &world.rooms {
        if is_dark(room) {
            lines.push(format!(
                "  \"{room_name}\" [fillcolor=\"#dddddd\", style=filled];"
            ));
        }
    }
    for target in frontier {
        lines.push(format!(
            "  \"{target}\" [style=dashed, color=gray, fontcolor=gray];"
        ));
    }
    lines.push("}".to_owned());
    lines.join("\n")
}
