//! ZIL-to-Grue converter (port of `src/grue/converter.py`).
//!
//! Turns [`GameData`] into Grue source for manual refinement: rooms with
//! exits, objects with flags, locations and properties, and the ZIL source of
//! every routine as comments (`[NEEDS-TRANSLATION]`). Output is plain text,
//! written exactly as the Python converter wrote it, so the two can be
//! diffed byte for byte.
//!
//! Four deliberate differences from Python, each recorded in the yak:
//!
//! - Exits are emitted in the fixed order of [`DIRECTION_PROPERTIES`]; Python
//!   iterated a `set`, so its order changed from run to run.
//! - A synthesized barrier's behavior is `:through (fn () (success))`, the
//!   current behavior syntax; Python's `:through (cond ...)` no longer loads.
//! - Where Python crashed on an unhashable property value (a list or form
//!   where a routine or room name was expected), the value is simply not a
//!   known name.
//! - Where Python crashed calling `.lower()` on a non-string location, its
//!   `str()` is lower-cased instead.

use std::collections::HashSet;

use indexmap::IndexMap;

use crate::ast::Node;
use crate::extractor::{GameData, Routine, Value, ZilObject};
use crate::pyfmt::{py_str, repr_list, strip_is_empty, truthy};

/// Properties that are exits, in the order they are emitted.
///
/// Python declared these as a `set`, which iterates in an order that depends
/// on the process's string-hash seed. Rust fixes it to the order of the
/// original literal.
pub const DIRECTION_PROPERTIES: [&str; 12] = [
    "NORTH", "SOUTH", "EAST", "WEST", "NE", "NW", "SE", "SW", "UP", "DOWN", "IN", "OUT",
];

/// Properties not emitted under `:properties`: handled specially (location,
/// descriptions, flags, word lists, action routines, exits) or not needed.
const SKIP_PROPERTIES: [&str; 22] = [
    "IN",
    "DESC",
    "LDESC",
    "FDESC",
    "FLAGS",
    "SYNONYM",
    "ADJECTIVE",
    "ACTION",
    "GENERIC",
    "GLOBAL",
    "THINGS",
    "NORTH",
    "SOUTH",
    "EAST",
    "WEST",
    "NE",
    "NW",
    "SE",
    "SW",
    "UP",
    "DOWN",
    "OUT",
];

fn is_skipped(name: &str) -> bool {
    name == "LAND" || SKIP_PROPERTIES.contains(&name)
}

/// The buffers `convert` fills, in output order.
const BUFFER_NAMES: [&str; 8] = [
    "world.grue",
    "rooms.grue",
    "objects.grue",
    "barriers.grue",
    "reference/routines.grue",
    "reference/syntax.grue",
    "reference/globals.grue",
    "reference/constants.grue",
];

/// A ZIL AST node back to readable ZIL source. `indent` is the nesting depth
/// of the surrounding text (two spaces per level).
pub fn ast_to_zil(node: &Node, indent: usize) -> String {
    match node {
        Node::Atom { name, .. } => name.clone(),
        Node::Number { value, .. } => value.to_string(),
        Node::String { value, .. } => {
            format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
        }
        Node::Form { elements, .. } => {
            if elements.is_empty() {
                return "<>".to_string();
            }
            // Python builds the flat form first and then decides on its
            // length; the nested-compound test needs no text, so it goes
            // first and the flat form is only built when it is needed.
            let has_big_child = elements.iter().any(|e| match e {
                Node::Form { elements, .. } | Node::List { elements, .. } => elements.len() > 2,
                _ => false,
            });
            let flat = if has_big_child {
                None
            } else {
                let parts: Vec<String> = elements.iter().map(|e| ast_to_zil(e, indent)).collect();
                Some(parts.join(" "))
            };
            let multiline = match &flat {
                None => true,
                Some(content) => content.chars().count() > 60,
            };
            if multiline && elements.len() > 1 {
                let inner_indent = "  ".repeat(indent + 1);
                let mut out = String::from("<");
                for (i, e) in elements.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                        out.push_str(&inner_indent);
                    }
                    out.push_str(&ast_to_zil(e, indent + 1));
                }
                out.push('>');
                return out;
            }
            let content = flat.unwrap_or_else(|| {
                let parts: Vec<String> = elements.iter().map(|e| ast_to_zil(e, indent)).collect();
                parts.join(" ")
            });
            format!("<{content}>")
        }
        Node::List { elements, .. } => {
            if elements.is_empty() {
                return "()".to_string();
            }
            let parts: Vec<String> = elements.iter().map(|e| ast_to_zil(e, indent)).collect();
            format!("({})", parts.join(" "))
        }
    }
}

/// A routine back to ZIL source.
pub fn routine_to_zil(routine: &Routine) -> String {
    let mut arg_parts: Vec<&str> = routine.args.iter().map(String::as_str).collect();
    if !routine.aux_vars.is_empty() {
        arg_parts.push("\"AUX\"");
        arg_parts.extend(routine.aux_vars.iter().map(String::as_str));
    }
    if !routine.optional_args.is_empty() {
        arg_parts.push("\"OPT\"");
        arg_parts.extend(routine.optional_args.iter().map(String::as_str));
    }
    let mut lines = vec![format!(
        "<ROUTINE {} ({})",
        routine.name,
        arg_parts.join(" ")
    )];
    for form in &routine.body {
        for line in ast_to_zil(form, 1).split('\n') {
            lines.push(format!("  {line}"));
        }
    }
    lines.push(">".to_string());
    lines.join("\n")
}

/// A room exit.
struct ExitInfo {
    direction: String,
    to: String,
    /// The object with `through` behavior.
    via: Option<String>,
    /// The PER routine a barrier is synthesized from.
    via_routine: Option<String>,
}

/// Counts reported after a conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stats {
    pub rooms: usize,
    pub objects: usize,
    pub objects_with_actions: usize,
    pub unreferenced_routines: usize,
}

impl Stats {
    /// `(name, count)` pairs in the order Python's dict held them.
    pub fn entries(&self) -> [(&'static str, usize); 4] {
        [
            ("rooms", self.rooms),
            ("objects", self.objects),
            ("objects_with_actions", self.objects_with_actions),
            ("unreferenced_routines", self.unreferenced_routines),
        ]
    }
}

/// The result of converting ZIL to Grue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionResult {
    /// All files joined, in order.
    pub grue_source: String,
    /// File name to content, for every non-empty file, in output order.
    pub files: IndexMap<String, String>,
    pub warnings: Vec<String>,
    pub stats: Stats,
}

/// A name known to a map, if the value is a string (other values are
/// unhashable in Python and never names).
fn name_in<V>(map: &IndexMap<String, V>, value: &Value) -> bool {
    value.as_str().is_some_and(|s| map.contains_key(s))
}

/// `@lowercase` Grue entity name for a ZIL name: `TERMINAL-ROOM` is
/// `@terminal-room`.
fn entity_name(name: &str) -> String {
    format!("@{}", name.to_lowercase())
}

/// Escape a string for Grue output (backslash and double quote only).
fn escape_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn join_str(values: &[Value]) -> String {
    values.iter().map(py_str).collect::<Vec<_>>().join(" ")
}

struct Converter<'a> {
    data: &'a GameData,
    warnings: Vec<String>,
    referenced_routines: HashSet<String>,
    buffers: IndexMap<&'static str, String>,
    current: &'static str,
}

impl<'a> Converter<'a> {
    fn new(data: &'a GameData) -> Self {
        Self {
            data,
            warnings: Vec::new(),
            referenced_routines: HashSet::new(),
            buffers: BUFFER_NAMES.iter().map(|n| (*n, String::new())).collect(),
            current: "world.grue",
        }
    }

    fn emit(&mut self, line: &str) {
        let buf = self.buffers.get_mut(self.current).expect("known buffer");
        buf.push_str(line);
        buf.push('\n');
    }

    fn use_buffer(&mut self, name: &'static str) {
        self.current = name;
    }

    /// Emit the ZIL source of a routine, each line prefixed with `prefix`.
    fn emit_zil_comment(&mut self, prefix: &str, routine: &Routine) {
        for line in routine_to_zil(routine).split('\n') {
            self.emit(&format!("{prefix}{line}"));
        }
    }

    fn convert(
        mut self,
        name: &str,
        description: &str,
        starting_room: Option<&str>,
    ) -> ConversionResult {
        // === world.grue ===
        self.use_buffer("world.grue");
        self.write_header(name, description);
        self.emit("(world");
        self.emit(&format!("  :name \"{name}\""));
        if !description.is_empty() {
            self.emit(&format!("  :description \"{description}\""));
        }
        self.emit("  :player @player)");
        self.emit("");

        let start = match starting_room {
            Some(room) if !room.is_empty() => room.to_string(),
            _ => self.detect_starting_room(),
        };
        self.emit("; === PLAYER ===");
        self.emit("");
        self.emit("(object @player");
        self.emit(&format!("  :location {}", entity_name(&start)));
        self.emit("  :flags (PERSON))");
        self.emit("");

        // === rooms.grue ===
        self.use_buffer("rooms.grue");
        self.emit("; === ROOMS ===");
        self.emit(&format!(
            "; Generated from {} ZIL rooms",
            self.data.rooms.len()
        ));
        self.emit("");
        let mut rooms: Vec<&ZilObject> = self.data.rooms.values().collect();
        rooms.sort_by(|a, b| a.name.cmp(&b.name));
        let rooms_count = rooms.len();
        for room in rooms {
            self.convert_room(room);
        }

        // === objects.grue ===
        self.use_buffer("objects.grue");
        self.emit("; === OBJECTS ===");
        self.emit(&format!(
            "; Generated from {} ZIL objects",
            self.data.objects.len()
        ));
        self.emit("");
        let mut objects: Vec<&ZilObject> = self.data.objects.values().collect();
        objects.sort_by(|a, b| a.name.cmp(&b.name));
        let objects_count = objects.len();
        let mut objects_with_actions = 0;
        for obj in objects {
            if self.convert_object(obj) {
                objects_with_actions += 1;
            }
        }

        self.use_buffer("reference/routines.grue");
        let unreferenced_routines = self.emit_unreferenced_routines();
        self.use_buffer("reference/syntax.grue");
        self.emit_syntax_reference();
        self.use_buffer("reference/globals.grue");
        self.emit_globals_reference();
        self.use_buffer("reference/constants.grue");
        self.emit_constants_reference();

        let files: IndexMap<String, String> = self
            .buffers
            .iter()
            .filter(|(_, content)| !strip_is_empty(content))
            .map(|(name, content)| ((*name).to_string(), content.clone()))
            .collect();
        let grue_source = files.values().cloned().collect::<Vec<_>>().join("\n");
        ConversionResult {
            grue_source,
            files,
            warnings: self.warnings,
            stats: Stats {
                rooms: rooms_count,
                objects: objects_count,
                objects_with_actions,
                unreferenced_routines,
            },
        }
    }

    fn write_header(&mut self, name: &str, description: &str) {
        self.emit(&format!("; {name}"));
        self.emit("; Converted from ZIL source");
        if !description.is_empty() {
            self.emit(&format!("; {description}"));
        }
        self.emit(";");
        self.emit("; Objects marked [NEEDS-TRANSLATION] have ZIL source that needs");
        self.emit("; to be converted to GRUE behaviors by an LLM or human.");
        self.emit("");
    }

    fn detect_starting_room(&self) -> String {
        for name in ["WEST-OF-HOUSE", "LIVING-ROOM", "START", "TERMINAL-ROOM"] {
            if self.data.rooms.contains_key(name) {
                return name.to_string();
            }
        }
        match self.data.rooms.keys().next() {
            Some(first) => first.clone(),
            None => "START".to_string(),
        }
    }

    /// The routine named by an `ACTION` value, if there is one.
    fn action_routine(&self, action: &Value) -> Option<&'a Routine> {
        action.as_str().and_then(|n| self.data.routines.get(n))
    }

    /// Convert a room: the room form, and a barrier object per PER exit.
    fn convert_room(&mut self, room: &ZilObject) {
        let exits = self.extract_exits(room);
        let action = room
            .get_property_value("ACTION")
            .filter(|a| truthy(a))
            .cloned();

        if let Some(action) = &action {
            self.emit(&format!(
                "; [NEEDS-TRANSLATION] Room {}: ACTION {}",
                room.name,
                py_str(action)
            ));
        }
        self.emit(&format!("(room {}", entity_name(&room.name)));

        if let Some(desc) = room.get_property_value("DESC").filter(|v| truthy(v)) {
            self.emit(&format!(
                "  :description \"{}\"",
                escape_string(&py_str(desc))
            ));
        }
        if let Some(ldesc) = room.get_property_value("LDESC").filter(|v| truthy(v)) {
            self.emit(&format!("  :ldesc \"{}\"", escape_string(&py_str(ldesc))));
        }
        let flags = room.get_property_values("FLAGS");
        if !flags.is_empty() {
            self.emit(&format!("  :flags ({})", join_str(flags)));
        }

        if !exits.is_empty() {
            self.emit("  :exits");
            self.emit("    (");
            for exit in &exits {
                let dest = if exit.to == "?" {
                    "?".to_string()
                } else {
                    entity_name(&exit.to)
                };
                let mut parts = format!("{} :to {dest}", exit.direction);
                if let Some(via) = &exit.via {
                    parts.push_str(&format!(" :via {}", entity_name(via)));
                }
                self.emit(&format!("      ({parts})"));
            }
            self.emit("    )");
        }

        if let Some(action) = &action
            && let Some(routine) = self.action_routine(action)
        {
            self.referenced_routines.insert(routine.name.clone());
            self.emit("");
            self.emit("  ; --- Room ACTION Routine ---");
            self.emit_zil_comment("  ; ", routine);
            self.emit("  ; --- End Room ACTION Routine ---");
        }
        self.emit(")");
        self.emit("");

        // Barrier objects go to their own file, one per PER routine.
        let saved = self.current;
        self.use_buffer("barriers.grue");
        let mut emitted: HashSet<&str> = HashSet::new();
        for exit in &exits {
            if let Some(routine) = &exit.via_routine
                && emitted.insert(routine)
            {
                self.emit_barrier_object(&entity_name(&room.name), exit);
            }
        }
        self.current = saved;
    }

    /// Exits of a room, including conditional and PER exits.
    fn extract_exits(&mut self, room: &ZilObject) -> Vec<ExitInfo> {
        let mut exits = Vec::new();
        for direction in DIRECTION_PROPERTIES {
            let Some(prop) = room.get_property(direction) else {
                continue;
            };
            if prop.values.is_empty() {
                continue;
            }
            let values = &prop.values;
            let first = &values[0];

            // `IN` is also the container property.
            if direction == "IN" && (first.is_str("ROOMS") || first.is_str("LOCAL-GLOBALS")) {
                continue;
            }
            let dir = direction.to_lowercase();

            if first.is_str("TO") && values.len() >= 2 {
                // (DIRECTION TO ROOM) or (DIRECTION TO ROOM IF DOOR IS OPEN)
                let dest = py_str(&values[1]);
                let mut via = None;
                if values.len() >= 6 && values[2].is_str("IF") && values[4].is_str("IS") {
                    let door = py_str(&values[3]);
                    let state = py_str(&values[5]);
                    if state == "OPEN" {
                        via = Some(door);
                    } else {
                        self.warnings.push(format!(
                            "Room {}: {direction} has condition '{door} IS {state}' (non-OPEN not supported)",
                            room.name
                        ));
                    }
                }
                exits.push(ExitInfo {
                    direction: dir,
                    to: dest,
                    via,
                    via_routine: None,
                });
            } else if let Some(room_name) =
                first.as_str().filter(|s| self.data.rooms.contains_key(*s))
            {
                // (DIRECTION ROOM-NAME)
                exits.push(ExitInfo {
                    direction: dir,
                    to: room_name.to_string(),
                    via: None,
                    via_routine: None,
                });
            } else if first.is_str("PER") && values.len() >= 2 {
                // (DIRECTION PER ROUTINE): a barrier object stands in for it.
                let routine_name = py_str(&values[1]);
                let dest = self.infer_per_destination(&routine_name);
                exits.push(ExitInfo {
                    direction: dir,
                    to: dest,
                    via: Some(format!("{routine_name}-BARRIER")),
                    via_routine: Some(routine_name),
                });
            } else if first.is_str("NEXIT") || first.is_str("SORRY") {
                // No exit, or a blocked exit with a message: skipped for now.
            } else if first.as_str().is_some_and(|s| s.contains(' ')) {
                // A string with spaces is a blocked-exit message.
            } else if values.len() == 1 && !name_in(&self.data.rooms, first) {
                // A single non-room value: a blocked message or a constant.
            } else {
                self.warnings.push(format!(
                    "Room {}: {direction} has unrecognized pattern: {}...",
                    room.name,
                    repr_list(&values[..values.len().min(3)])
                ));
            }
        }
        exits
    }

    /// The destination of a PER routine if a room appears in it, else `?`.
    fn infer_per_destination(&self, routine_name: &str) -> String {
        let Some(routine) = self.data.routines.get(routine_name) else {
            return "?".to_string();
        };
        for form in routine.body.iter().rev() {
            if let Some(dest) = self.find_room_in_node(form) {
                return dest;
            }
        }
        "?".to_string()
    }

    /// The first room referenced in a node (`,ROOM` or `ROOM`), depth first.
    fn find_room_in_node(&self, node: &Node) -> Option<String> {
        match node {
            Node::Atom { name, .. } => {
                let name = name.strip_prefix(',').unwrap_or(name);
                self.data.rooms.contains_key(name).then(|| name.to_string())
            }
            Node::Form { elements, .. } | Node::List { elements, .. } => {
                elements.iter().find_map(|e| self.find_room_in_node(e))
            }
            _ => None,
        }
    }

    /// A synthesized barrier object for a PER exit. `room_name` is already
    /// an `@entity`.
    fn emit_barrier_object(&mut self, room_name: &str, exit: &ExitInfo) {
        let routine_name = exit.via_routine.as_deref().unwrap_or_default();
        let barrier_name = entity_name(exit.via.as_deref().unwrap_or_default());
        self.referenced_routines.insert(routine_name.to_string());

        let source = match self.data.routines.get(routine_name) {
            Some(routine) => routine_to_zil(routine),
            None => "; (routine not found)".to_string(),
        };
        self.emit(&format!(
            "; [NEEDS-TRANSLATION] Barrier object for {room_name} {} exit",
            exit.direction
        ));
        self.emit(&format!("; Synthesized from PER routine: {routine_name}"));
        self.emit("; ZIL Source:");
        for line in source.split('\n') {
            self.emit(&format!("; {line}"));
        }
        self.emit(&format!("(object {barrier_name}"));
        self.emit(&format!("  :location {room_name}"));
        self.emit("  :description \"passage\"");
        self.emit("  :flags (INVISIBLE)");
        self.emit("  :behaviors (");
        self.emit("    :through (fn () (success))))");
        self.emit("");
    }

    /// Convert an object. True if it has an `ACTION` property.
    fn convert_object(&mut self, obj: &ZilObject) -> bool {
        let action = obj.get_property_value("ACTION").cloned();
        if action.is_some() {
            self.emit(&format!("; [NEEDS-TRANSLATION] {}", obj.name));
        }
        self.emit(&format!("(object {}", entity_name(&obj.name)));

        if let Some(desc) = obj.get_property_value("DESC").filter(|v| truthy(v)) {
            self.emit(&format!(
                "  :description \"{}\"",
                escape_string(&py_str(desc))
            ));
        }

        // The long description, or the first-sight one when there is none
        // (`fdesc` is deprecated in Grue).
        let ldesc = obj.get_property_value("LDESC").filter(|v| truthy(v));
        let fdesc = obj.get_property_value("FDESC").filter(|v| truthy(v));
        if let Some(text) = ldesc.or(fdesc) {
            self.emit(&format!("  :ldesc \"{}\"", escape_string(&py_str(text))));
        }

        if let Some(loc) = obj.get_property_value("IN").filter(|v| truthy(v))
            && !["ROOMS", "LOCAL-GLOBALS", "GLOBAL-OBJECTS"]
                .iter()
                .any(|n| loc.is_str(n))
        {
            self.emit(&format!("  :location {}", entity_name(&py_str(loc))));
        }

        let flags = obj.get_property_values("FLAGS");
        if !flags.is_empty() {
            self.emit(&format!("  :flags ({})", join_str(flags)));
        }

        // Non-standard properties, as flattened keyword-value pairs.
        let mut props: Vec<String> = Vec::new();
        for (name, prop) in &obj.properties {
            if is_skipped(name) || prop.values.is_empty() {
                continue;
            }
            let name = name.to_lowercase();
            let text = match prop.values.as_slice() {
                [Value::Str(s)] => format!(":{name} \"{}\"", escape_string(s)),
                [Value::List(items)] => format!(":{name} ({})", join_str(items)),
                [other] => format!(":{name} {}", py_str(other)),
                many => format!(":{name} ({})", join_str(many)),
            };
            props.push(text);
        }
        if !props.is_empty() {
            self.emit(&format!("  :properties ({})", props.join(" ")));
        }

        let routine = action.as_ref().and_then(|a| self.action_routine(a));
        if let Some(routine) = routine {
            self.referenced_routines.insert(routine.name.clone());
            self.emit("");
            self.emit("  ; --- ZIL Source ---");
            self.emit_zil_comment("  ; ", routine);
            self.emit("  ; --- End ZIL Source ---");
            self.emit("");
            self.emit("  :behaviors (");
            self.emit("    ; TODO: Translate from ZIL source above");
            self.emit("  )");
        }
        self.emit(")");
        self.emit("");
        action.is_some()
    }

    /// Routines not tied to a room or object, as comments. Returns how many.
    fn emit_unreferenced_routines(&mut self) -> usize {
        let mut unreferenced: Vec<&Routine> = self
            .data
            .routines
            .values()
            .filter(|r| !self.referenced_routines.contains(&r.name))
            .collect();
        if unreferenced.is_empty() {
            return 0;
        }
        self.emit("; === UNREFERENCED ROUTINES ===");
        self.emit("; These routines are not directly tied to rooms or objects.");
        self.emit("; They may be utility functions, event handlers, or game logic.");
        self.emit("");
        let count = unreferenced.len();
        unreferenced.sort_by(|a, b| a.name.cmp(&b.name));
        for routine in unreferenced {
            self.emit(&format!("; --- {} ---", routine.name));
            self.emit_zil_comment("; ", routine);
            self.emit("");
        }
        count
    }

    fn emit_syntax_reference(&mut self) {
        if self.data.syntax.is_empty() {
            return;
        }
        self.emit("; === SYNTAX REFERENCE ===");
        self.emit("; Verb patterns defining valid command structures.");
        self.emit("");
        for syn in &self.data.syntax {
            let pattern = if syn.pattern.is_empty() {
                "(no args)".to_string()
            } else {
                syn.pattern.join(" ")
            };
            let filters = if syn.filters.is_empty() {
                String::new()
            } else {
                format!(" [{}]", syn.filters.join(", "))
            };
            let pre = if syn.pre_action.is_empty() {
                String::new()
            } else {
                format!(" PRE={}", syn.pre_action)
            };
            let line = format!("; {} {pattern}{filters} -> {}{pre}", syn.verb, syn.action);
            self.emit(&line);
        }
        self.emit("");
    }

    fn emit_globals_reference(&mut self) {
        if self.data.globals.is_empty() {
            return;
        }
        self.emit("; === GLOBALS REFERENCE ===");
        self.emit("; Game state variables.");
        self.emit("");
        let mut names: Vec<&String> = self.data.globals.keys().collect();
        names.sort();
        for name in names {
            let value = &self.data.globals[name].value;
            let text = match value {
                Value::None => "(uninitialized)".to_string(),
                Value::List(items) if items.is_empty() => "(empty)".to_string(),
                Value::List(items) => join_str(items),
                other => py_str(other),
            };
            // A multi-line value is commented line by line.
            let mut lines = text.split('\n');
            let first = lines.next().unwrap_or_default();
            self.emit(&format!("; {name} = {first}"));
            for line in lines {
                self.emit(&format!(";   {line}"));
            }
        }
        self.emit("");
    }

    fn emit_constants_reference(&mut self) {
        if self.data.constants.is_empty() {
            return;
        }
        self.emit("; === CONSTANTS REFERENCE ===");
        self.emit("; Named constant values.");
        self.emit("");
        let mut names: Vec<&String> = self.data.constants.keys().collect();
        names.sort();
        for name in names {
            let value = py_str(&self.data.constants[name].value);
            self.emit(&format!("; {name} = {value}"));
        }
        self.emit("");
    }
}

/// Convert ZIL game data to Grue source.
///
/// `starting_room` is auto-detected when `None` (or empty).
pub fn convert_zil_to_grue(
    data: &GameData,
    name: &str,
    description: &str,
    starting_room: Option<&str>,
) -> ConversionResult {
    Converter::new(data).convert(name, description, starting_room)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extractor::{Property, extract_game_data};
    use crate::parser::parse;

    fn convert(source: &str) -> ConversionResult {
        let data = extract_game_data(&parse(source, "<string>").unwrap());
        convert_zil_to_grue(&data, "Test Game", "", None)
    }

    // --- TestAstToZil ---

    #[test]
    fn atom() {
        assert_eq!(ast_to_zil(&Node::atom("FOO"), 0), "FOO");
    }

    #[test]
    fn number() {
        assert_eq!(ast_to_zil(&Node::number(42), 0), "42");
    }

    #[test]
    fn string() {
        assert_eq!(ast_to_zil(&Node::string("hello"), 0), "\"hello\"");
    }

    #[test]
    fn string_with_quotes() {
        assert_eq!(
            ast_to_zil(&Node::string("say \"hi\""), 0),
            "\"say \\\"hi\\\"\""
        );
    }

    #[test]
    fn string_with_backslash() {
        assert_eq!(ast_to_zil(&Node::string("a\\b"), 0), "\"a\\\\b\"");
    }

    #[test]
    fn simple_form() {
        let node = Node::form(vec![Node::atom("TELL"), Node::string("Hello")]);
        assert_eq!(ast_to_zil(&node, 0), "<TELL \"Hello\">");
    }

    #[test]
    fn simple_list() {
        let node = Node::list(vec![Node::atom("A"), Node::atom("B")]);
        assert_eq!(ast_to_zil(&node, 0), "(A B)");
    }

    #[test]
    fn empty_form_and_list() {
        assert_eq!(ast_to_zil(&Node::form(vec![]), 0), "<>");
        assert_eq!(ast_to_zil(&Node::list(vec![]), 0), "()");
    }

    #[test]
    fn nested_form() {
        let inner = Node::form(vec![Node::atom("VERB?"), Node::atom("TAKE")]);
        let outer = Node::form(vec![
            Node::atom("COND"),
            Node::list(vec![inner, Node::atom("RTRUE")]),
        ]);
        let result = ast_to_zil(&outer, 0);
        assert!(result.contains("<VERB? TAKE>"));
        assert!(result.contains("RTRUE"));
    }

    #[test]
    fn long_forms_break_after_the_operator() {
        let long = "x".repeat(70);
        let node = Node::form(vec![
            Node::atom("TELL"),
            Node::string(&long),
            Node::atom("CR"),
        ]);
        assert_eq!(
            ast_to_zil(&node, 1),
            format!("<TELL\n    \"{long}\"\n    CR>")
        );
    }

    #[test]
    fn sixty_characters_stay_on_one_line() {
        // The flat content `TELL "..."` is 60 characters with a 53-character
        // string, 61 with 54; only the longer one breaks.
        let flat = Node::form(vec![Node::atom("TELL"), Node::string(&"a".repeat(53))]);
        assert!(!ast_to_zil(&flat, 0).contains('\n'));
        let broken = Node::form(vec![Node::atom("TELL"), Node::string(&"a".repeat(54))]);
        assert!(ast_to_zil(&broken, 0).contains('\n'));
    }

    #[test]
    fn a_single_long_element_stays_flat() {
        let node = Node::form(vec![Node::atom(&"A".repeat(80))]);
        assert!(!ast_to_zil(&node, 0).contains('\n'));
    }

    #[test]
    fn big_child_forces_a_break() {
        let child = Node::list(vec![Node::atom("A"), Node::atom("B"), Node::atom("C")]);
        let node = Node::form(vec![Node::atom("FOO"), child]);
        assert_eq!(ast_to_zil(&node, 0), "<FOO\n  (A B C)>");
    }

    // --- TestRoutineToZil ---

    #[test]
    fn simple_routine() {
        let mut r = Routine::new("FOO-F");
        r.body = vec![Node::form(vec![Node::atom("RTRUE")])];
        let result = routine_to_zil(&r);
        assert!(result.contains("ROUTINE FOO-F ()"));
        assert!(result.contains("<RTRUE>"));
    }

    #[test]
    fn routine_with_args() {
        let mut r = Routine::new("BAR-F");
        r.args = vec!["X".into(), "Y".into()];
        r.aux_vars = vec!["Z".into()];
        let result = routine_to_zil(&r);
        assert!(result.contains("ROUTINE BAR-F (X Y"));
        assert!(result.contains("\"AUX\""));
        assert!(result.contains("Z)"));
    }

    #[test]
    fn routine_with_optional_args_after_aux() {
        let mut r = Routine::new("F");
        r.aux_vars = vec!["A".into()];
        r.optional_args = vec!["B".into()];
        assert_eq!(routine_to_zil(&r), "<ROUTINE F (\"AUX\" A \"OPT\" B)\n>");
    }

    // --- TestConversion ---

    #[test]
    fn conversion_returns_result() {
        let mut data = GameData::default();
        let mut room = ZilObject::new("TEST-ROOM", "room");
        room.properties.insert(
            "DESC".into(),
            Property {
                name: "DESC".into(),
                values: vec![Value::Str("A room".into())],
            },
        );
        room.set_property("FLAGS", vec![Value::Str("ONBIT".into())]);
        data.rooms.insert("TEST-ROOM".into(), room);

        let result = convert_zil_to_grue(&data, "Test Game", "", None);

        assert!(!result.grue_source.is_empty());
        assert!(result.grue_source.contains("Test Game"));
        // Entities are @lowercase.
        assert!(result.grue_source.contains("@test-room"));
        assert_eq!(result.stats.rooms, 1);
    }

    // --- Beyond the Python tests ---

    #[test]
    fn world_file_names_the_player_and_start_room() {
        let r = convert("<ROOM LIVING-ROOM (IN ROOMS)> <ROOM WEST-OF-HOUSE (IN ROOMS)>");
        let world = &r.files["world.grue"];
        assert!(world.starts_with("; Test Game\n; Converted from ZIL source\n;\n"));
        assert!(world.contains("(world\n  :name \"Test Game\"\n  :player @player)\n"));
        assert!(world.contains("(object @player\n  :location @west-of-house\n  :flags (PERSON))"));
    }

    #[test]
    fn starting_room_detection_and_override() {
        let data =
            extract_game_data(&parse("<ROOM B (IN ROOMS)> <ROOM A (IN ROOMS)>", "").unwrap());
        let r = convert_zil_to_grue(&data, "G", "", None);
        assert!(r.files["world.grue"].contains(":location @b"));
        let r = convert_zil_to_grue(&data, "G", "", Some("A"));
        assert!(r.files["world.grue"].contains(":location @a"));
        let none = convert_zil_to_grue(&GameData::default(), "G", "", None);
        assert!(none.files["world.grue"].contains(":location @start"));
    }

    #[test]
    fn description_appears_in_the_header_and_world_form() {
        let data = GameData::default();
        let r = convert_zil_to_grue(&data, "G", "About it", None);
        assert!(r.files["world.grue"].contains("; About it\n"));
        assert!(r.files["world.grue"].contains("  :description \"About it\"\n"));
    }

    #[test]
    fn rooms_and_objects_are_sorted_by_name() {
        let r = convert("<ROOM B (IN ROOMS)> <ROOM A (IN ROOMS)> <OBJECT Z> <OBJECT Y>");
        let rooms = &r.files["rooms.grue"];
        assert!(rooms.find("(room @a").unwrap() < rooms.find("(room @b").unwrap());
        let objects = &r.files["objects.grue"];
        assert!(objects.find("(object @y").unwrap() < objects.find("(object @z").unwrap());
    }

    #[test]
    fn direct_to_and_conditional_exits() {
        let r = convert(
            "<ROOM A (IN ROOMS) (NORTH TO B) (SOUTH B) (EAST TO B IF DOOR IS OPEN)
                (WEST TO B IF DOOR IS CLOSED)>
             <ROOM B (IN ROOMS)>",
        );
        let rooms = &r.files["rooms.grue"];
        assert!(rooms.contains(
            "      (north :to @b)\n      (south :to @b)\n      (east :to @b :via @door)\n      (west :to @b)\n"
        ));
        assert_eq!(
            r.warnings,
            ["Room A: WEST has condition 'DOOR IS CLOSED' (non-OPEN not supported)"]
        );
    }

    #[test]
    fn exits_follow_the_fixed_direction_order() {
        let r = convert("<ROOM A (IN ROOMS) (OUT TO A) (UP TO A) (NE TO A) (NORTH TO A)>");
        let rooms = &r.files["rooms.grue"];
        let at = |d: &str| rooms.find(&format!("({d} :to")).unwrap();
        assert!(at("north") < at("ne") && at("ne") < at("up") && at("up") < at("out"));
    }

    #[test]
    fn container_in_is_not_an_exit() {
        let r = convert("<ROOM A (IN ROOMS)> <ROOM B (IN LOCAL-GLOBALS)>");
        assert!(!r.files["rooms.grue"].contains(":exits"));
        assert!(r.warnings.is_empty());
    }

    #[test]
    fn blocked_and_unrecognised_exits() {
        let r = convert(
            "<ROOM A (IN ROOMS) (NORTH NEXIT) (SOUTH SORRY \"No.\") (EAST \"A wall here.\")
                (WEST 42) (UP 1 2 3 4)>",
        );
        assert!(!r.files["rooms.grue"].contains(":exits"));
        assert_eq!(
            r.warnings,
            ["Room A: UP has unrecognized pattern: [1, 2, 3]..."]
        );
    }

    #[test]
    fn per_exit_synthesizes_a_barrier_object() {
        let r = convert(
            "<ROOM A (IN ROOMS) (NORTH PER GO-F)>
             <ROOM B (IN ROOMS)>
             <ROUTINE GO-F () <COND (<FSET? ,DOOR ,OPENBIT> ,B) (T <RFALSE>)>>",
        );
        let rooms = &r.files["rooms.grue"];
        assert!(rooms.contains("(north :to @b :via @go-f-barrier)"));
        let barriers = &r.files["barriers.grue"];
        assert!(barriers.starts_with(
            "; [NEEDS-TRANSLATION] Barrier object for @a north exit\n; Synthesized from PER routine: GO-F\n; ZIL Source:\n; <ROUTINE GO-F ()\n"
        ));
        assert!(barriers.contains(
            "(object @go-f-barrier\n  :location @a\n  :description \"passage\"\n  :flags (INVISIBLE)\n  :behaviors (\n    :through (fn () (success))))\n"
        ));
        // The PER routine counts as referenced.
        assert_eq!(r.stats.unreferenced_routines, 0);
    }

    #[test]
    fn per_exit_with_unknown_routine_or_destination() {
        let r = convert(
            "<ROOM A (IN ROOMS) (NORTH PER GONE-F) (SOUTH PER NO-ROOM-F)> <ROUTINE NO-ROOM-F () <RTRUE>>",
        );
        let rooms = &r.files["rooms.grue"];
        assert!(rooms.contains("(north :to ? :via @gone-f-barrier)"));
        assert!(rooms.contains("(south :to ? :via @no-room-f-barrier)"));
        assert!(r.files["barriers.grue"].contains("; (routine not found)"));
    }

    #[test]
    fn two_exits_through_one_routine_share_a_barrier() {
        let r = convert("<ROOM A (IN ROOMS) (NORTH PER F) (SOUTH PER F)> <ROUTINE F () <RTRUE>>");
        assert_eq!(
            r.files["barriers.grue"]
                .matches("(object @f-barrier")
                .count(),
            1
        );
    }

    #[test]
    fn room_with_action_embeds_the_routine() {
        let r = convert("<ROOM A (IN ROOMS) (ACTION A-F)> <ROUTINE A-F (RARG) <RTRUE>>");
        let rooms = &r.files["rooms.grue"];
        assert!(rooms.contains("\n; [NEEDS-TRANSLATION] Room A: ACTION A-F\n(room @a\n"));
        assert!(rooms.contains("  ; --- Room ACTION Routine ---\n  ; <ROUTINE A-F (RARG)\n  ;   <RTRUE>\n  ; >\n  ; --- End Room ACTION Routine ---\n)"));
        assert_eq!(r.stats.unreferenced_routines, 0);
    }

    #[test]
    fn object_fields() {
        let r = convert(
            "<OBJECT LAMP (IN HALL) (DESC \"a \\\"brass\\\" lamp\") (FDESC \"First.\")
                (FLAGS TAKEBIT LIGHTBIT) (SIZE 5) (TEXT \"hi\") (PAIR 1 2) (ACTION LAMP-F)>
             <ROUTINE LAMP-F () <RTRUE>>",
        );
        assert_eq!(
            r.files["objects.grue"],
            "; === OBJECTS ===
; Generated from 1 ZIL objects

; [NEEDS-TRANSLATION] LAMP
(object @lamp
  :description \"a \\\"brass\\\" lamp\"
  :ldesc \"First.\"
  :location @hall
  :flags (TAKEBIT LIGHTBIT)
  :properties (:size 5 :text \"hi\" :pair (1 2))

  ; --- ZIL Source ---
  ; <ROUTINE LAMP-F ()
  ;   <RTRUE>
  ; >
  ; --- End ZIL Source ---

  :behaviors (
    ; TODO: Translate from ZIL source above
  )
)

"
        );
        assert_eq!(r.stats.objects_with_actions, 1);
    }

    #[test]
    fn ldesc_beats_fdesc_and_global_locations_are_dropped() {
        let r = convert(
            "<OBJECT A (IN GLOBAL-OBJECTS) (LDESC \"long\") (FDESC \"first\")>
             <OBJECT B (IN ROOMS)>",
        );
        let objects = &r.files["objects.grue"];
        assert!(objects.contains(":ldesc \"long\""));
        assert!(!objects.contains("first"));
        assert!(!objects.contains(":location"));
    }

    #[test]
    fn action_without_a_routine_is_marked_but_has_no_source() {
        let r = convert("<OBJECT A (ACTION MISSING-F)>");
        let objects = &r.files["objects.grue"];
        assert!(objects.contains("; [NEEDS-TRANSLATION] A\n"));
        assert!(!objects.contains(":behaviors"));
        assert_eq!(r.stats.objects_with_actions, 1);
    }

    #[test]
    fn skipped_properties_are_not_emitted() {
        let r = convert(
            "<OBJECT A (SYNONYM X) (ADJECTIVE Y) (GENERIC G) (THINGS (A B C)) (GLOBAL K) (LAND 1) (NORTH TO B) (CAPACITY 3)>",
        );
        assert!(r.files["objects.grue"].contains("  :properties (:capacity 3)\n"));
    }

    #[test]
    fn empty_valued_property_is_skipped() {
        let r = convert("<OBJECT A (EMPTY) (VALUE 0)>");
        assert!(r.files["objects.grue"].contains("  :properties (:value 0)\n"));
    }

    #[test]
    fn unreferenced_routines_are_sorted_comments() {
        let r = convert("<ROUTINE B () <RTRUE>> <ROUTINE A () <RFALSE>>");
        assert_eq!(
            r.files["reference/routines.grue"],
            "; === UNREFERENCED ROUTINES ===
; These routines are not directly tied to rooms or objects.
; They may be utility functions, event handlers, or game logic.

; --- A ---
; <ROUTINE A ()
;   <RFALSE>
; >

; --- B ---
; <ROUTINE B ()
;   <RTRUE>
; >

"
        );
        assert_eq!(r.stats.unreferenced_routines, 2);
    }

    #[test]
    fn syntax_reference_lines() {
        let r = convert(
            "<SYNTAX BARE> <SYNTAX TAKE OBJECT (HELD MANY) = V-TAKE PRE-TAKE> <SYNTAX LOOK = V-LOOK>",
        );
        assert_eq!(
            r.files["reference/syntax.grue"],
            "; === SYNTAX REFERENCE ===
; Verb patterns defining valid command structures.

; BARE (no args) -> 
; TAKE OBJECT [HELD, MANY] -> V-TAKE PRE=PRE-TAKE
; LOOK (no args) -> V-LOOK

"
        );
    }

    #[test]
    fn globals_and_constants_references() {
        let r = convert(
            "<GLOBAL B 0> <GLOBAL A> <GLOBAL L (1 X)> <GLOBAL E ()> <GLOBAL M \"one\ntwo\">
             <GLOBAL F <TABLE 1 2>>
             <CONSTANT Z 2> <CONSTANT Y \"s\"> <CONSTANT X <>>",
        );
        assert_eq!(
            r.files["reference/globals.grue"],
            "; === GLOBALS REFERENCE ===
; Game state variables.

; A = (uninitialized)
; B = 0
; E = (empty)
; F = {'_form': 'TABLE', '_args': [1, 2]}
; L = 1 X
; M = one
;   two

"
        );
        assert_eq!(
            r.files["reference/constants.grue"],
            "; === CONSTANTS REFERENCE ===
; Named constant values.

; X = []
; Y = s
; Z = 2

"
        );
    }

    #[test]
    fn empty_game_has_only_the_always_present_files() {
        let r = convert("");
        let names: Vec<&str> = r.files.keys().map(String::as_str).collect();
        assert_eq!(names, ["world.grue", "rooms.grue", "objects.grue"]);
        assert_eq!(r.stats, Stats::default());
    }

    #[test]
    fn combined_source_joins_files_with_a_blank_line() {
        let r = convert("<ROOM A (IN ROOMS)>");
        let joined = r.files.values().cloned().collect::<Vec<_>>().join("\n");
        assert_eq!(r.grue_source, joined);
    }

    #[test]
    fn non_string_values_use_python_formatting() {
        // A list-valued DESC prints as Python's list repr; a numeric
        // location is lower-cased text.
        let r = convert("<OBJECT A (DESC 42) (IN 7) (LDESC (1 2))>");
        let objects = &r.files["objects.grue"];
        assert!(objects.contains("  :description \"42\"\n"));
        assert!(objects.contains("  :ldesc \"[1, 2]\"\n"));
        assert!(objects.contains("  :location @7\n"));
    }
}
