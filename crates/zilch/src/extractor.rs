//! Extract game data from a parsed ZIL AST (port of `src/zil/extractor.py`):
//! `ROOM`, `OBJECT`, `ROUTINE`/`DEFINE`, `SYNTAX`, `CONSTANT`, `GLOBAL`,
//! `SYNONYM` and `DIRECTIONS` forms.

use indexmap::IndexMap;

use crate::ast::Node;

/// A value pulled out of the AST. Mirrors the Python values the extractor
/// produced: atoms and strings both become [`Value::Str`], a list becomes
/// [`Value::List`], and a form with an atom operator becomes a
/// `{"_form": op, "_args": [...]}` dict ([`Value::Form`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Python `None` (an uninitialised `GLOBAL`).
    None,
    Int(i128),
    Str(String),
    List(Vec<Value>),
    Form {
        form: String,
        args: Vec<Value>,
    },
}

impl Value {
    /// The text, if this is a string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Whether this is the string `s`.
    pub fn is_str(&self, s: &str) -> bool {
        self.as_str() == Some(s)
    }
}

/// A property on a room or object: `(NAME values...)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    pub name: String,
    pub values: Vec<Value>,
}

/// An `OBJECT` or `ROOM` definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZilObject {
    pub name: String,
    /// `"OBJECT"` or `"ROOM"`.
    pub kind: String,
    /// In definition order; a repeated property replaces the earlier one in
    /// place.
    pub properties: IndexMap<String, Property>,
    pub line: u32,
}

impl ZilObject {
    /// An object with no properties.
    pub fn new(name: &str, kind: &str) -> Self {
        Self {
            name: name.to_string(),
            kind: kind.to_string(),
            properties: IndexMap::new(),
            line: 0,
        }
    }

    /// Set a property to `values`, replacing any earlier one.
    pub fn set_property(&mut self, name: &str, values: Vec<Value>) {
        self.properties.insert(
            name.to_string(),
            Property {
                name: name.to_string(),
                values,
            },
        );
    }

    /// A property by name.
    pub fn get_property(&self, name: &str) -> Option<&Property> {
        self.properties.get(name)
    }

    /// The first value of a property, if it has any.
    pub fn get_property_value(&self, name: &str) -> Option<&Value> {
        self.properties.get(name).and_then(|p| p.values.first())
    }

    /// All values of a property (empty if it is absent).
    pub fn get_property_values(&self, name: &str) -> &[Value] {
        self.properties.get(name).map_or(&[], |p| &p.values)
    }
}

/// A `ROUTINE` (or `DEFINE`): a function with optional arguments and a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Routine {
    pub name: String,
    pub args: Vec<String>,
    pub optional_args: Vec<String>,
    pub aux_vars: Vec<String>,
    pub body: Vec<Node>,
    pub line: u32,
}

impl Routine {
    /// A routine with no arguments and an empty body.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            args: Vec::new(),
            optional_args: Vec::new(),
            aux_vars: Vec::new(),
            body: Vec::new(),
            line: 0,
        }
    }
}

/// A `SYNTAX` definition: `<SYNTAX TAKE OBJECT (HELD MANY HAVE) = V-TAKE PRE-TAKE>`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Syntax {
    pub verb: String,
    /// Words and objects in the pattern.
    pub pattern: Vec<String>,
    /// `HELD`, `FIND`, ... from the filter lists.
    pub filters: Vec<String>,
    pub action: String,
    pub pre_action: String,
    pub line: u32,
}

/// A `CONSTANT` definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Constant {
    pub name: String,
    pub value: Value,
    pub line: u32,
}

/// A `GLOBAL` definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Global {
    pub name: String,
    pub value: Value,
    pub line: u32,
}

/// Everything extracted from a ZIL source.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameData {
    pub objects: IndexMap<String, ZilObject>,
    pub rooms: IndexMap<String, ZilObject>,
    pub routines: IndexMap<String, Routine>,
    pub syntax: Vec<Syntax>,
    pub constants: IndexMap<String, Constant>,
    pub globals: IndexMap<String, Global>,
    pub synonyms: IndexMap<String, Vec<String>>,
    pub directions: Vec<String>,
}

/// The value of one node.
pub fn extract_value(node: &Node) -> Value {
    match node {
        Node::Atom { name, .. } => Value::Str(name.clone()),
        Node::Number { value, .. } => Value::Int(*value),
        Node::String { value, .. } => Value::Str(value.clone()),
        Node::List { elements, .. } => Value::List(elements.iter().map(extract_value).collect()),
        Node::Form { elements, .. } => match node.operator() {
            Some(op) => Value::Form {
                form: op.to_string(),
                args: node.args().iter().map(extract_value).collect(),
            },
            None => Value::List(elements.iter().map(extract_value).collect()),
        },
    }
}

/// A property from a list like `(IN ROOMS)` or `(DESC "text")`.
fn extract_property(list: &[Node]) -> Option<Property> {
    let name = list.first()?.as_atom()?;
    Some(Property {
        name: name.to_string(),
        values: list[1..].iter().map(extract_value).collect(),
    })
}

/// `<OBJECT NAME (PROP1 val) ...>` or `<ROOM NAME ...>`.
fn extract_object(form: &Node) -> Option<ZilObject> {
    let kind = form
        .operator()
        .filter(|op| matches!(*op, "OBJECT" | "ROOM"))?;
    let args = form.args();
    let name = args.first()?.as_atom()?;
    let mut obj = ZilObject::new(name, kind);
    obj.line = form.pos().line;
    for arg in &args[1..] {
        if let Node::List { elements, .. } = arg
            && let Some(prop) = extract_property(elements)
        {
            obj.properties.insert(prop.name.clone(), prop);
        }
    }
    Some(obj)
}

/// `<ROUTINE NAME (args "AUX" aux "OPT" opt) body...>`; `DEFINE` is the same.
fn extract_routine(form: &Node) -> Option<Routine> {
    form.operator()
        .filter(|op| matches!(*op, "ROUTINE" | "DEFINE"))?;
    let args = form.args();
    let name = args.first()?.as_atom()?;
    let mut routine = Routine::new(name);
    routine.line = form.pos().line;

    if let Some(Node::List {
        elements: arg_list, ..
    }) = args.get(1)
    {
        #[derive(Clone, Copy, PartialEq)]
        enum Mode {
            Args,
            Aux,
            Opt,
        }
        let mut mode = Mode::Args;
        for elem in arg_list {
            let var = match elem {
                Node::String { value, .. } => {
                    match value.to_uppercase().as_str() {
                        "AUX" => mode = Mode::Aux,
                        "OPT" | "OPTIONAL" => mode = Mode::Opt,
                        _ => {}
                    }
                    continue;
                }
                Node::Atom { name, .. } => name,
                // `(VAR DEFAULT)`: an argument with a default value.
                Node::List { elements, .. } => match elements.first().and_then(Node::as_atom) {
                    Some(name) => name,
                    None => continue,
                },
                _ => continue,
            };
            match mode {
                Mode::Args => routine.args.push(var.to_string()),
                Mode::Aux => routine.aux_vars.push(var.to_string()),
                Mode::Opt => routine.optional_args.push(var.to_string()),
            }
        }
        routine.body = args[2..].to_vec();
    } else {
        routine.body = args[1..].to_vec();
    }
    Some(routine)
}

/// `<SYNTAX VERB [PREP] OBJECT [(filters)] [= ACTION [PRE-ACTION]]>`.
fn extract_syntax(form: &Node) -> Option<Syntax> {
    if form.operator() != Some("SYNTAX") {
        return None;
    }
    let args = form.args();
    let first = args.first()?;
    let mut syntax = Syntax {
        line: form.pos().line,
        ..Syntax::default()
    };
    if let Some(verb) = first.as_atom() {
        syntax.verb = verb.to_string();
    }

    let mut i = 1;
    while i < args.len() {
        match &args[i] {
            Node::Atom { name, .. } if name == "=" => {
                // Everything after `=` is the action and the pre-action.
                i += 1;
                if let Some(action) = args.get(i).and_then(Node::as_atom) {
                    syntax.action = action.to_string();
                    i += 1;
                }
                if let Some(pre) = args.get(i).and_then(Node::as_atom) {
                    syntax.pre_action = pre.to_string();
                }
                break;
            }
            Node::Atom { name, .. } => syntax.pattern.push(name.clone()),
            // A filter list such as `(HELD MANY HAVE)`.
            Node::List { elements, .. } => {
                syntax
                    .filters
                    .extend(elements.iter().filter_map(Node::as_atom).map(String::from));
            }
            _ => {}
        }
        i += 1;
    }
    Some(syntax)
}

/// `<CONSTANT NAME value>`.
fn extract_constant(form: &Node) -> Option<Constant> {
    if form.operator() != Some("CONSTANT") {
        return None;
    }
    let args = form.args();
    if args.len() < 2 {
        return None;
    }
    Some(Constant {
        name: args[0].as_atom()?.to_string(),
        value: extract_value(&args[1]),
        line: form.pos().line,
    })
}

/// `<GLOBAL NAME [value]>`.
fn extract_global(form: &Node) -> Option<Global> {
    if form.operator() != Some("GLOBAL") {
        return None;
    }
    let args = form.args();
    Some(Global {
        name: args.first()?.as_atom()?.to_string(),
        value: args.get(1).map_or(Value::None, extract_value),
        line: form.pos().line,
    })
}

/// `<SYNONYM WORD ALIAS...>` (also `VERB-SYNONYM`, `PREP-SYNONYM`).
fn extract_synonym(form: &Node) -> Option<(String, Vec<String>)> {
    form.operator()
        .filter(|op| matches!(*op, "SYNONYM" | "VERB-SYNONYM" | "PREP-SYNONYM"))?;
    let args = form.args();
    if args.len() < 2 {
        return None;
    }
    let mut words = args.iter().filter_map(Node::as_atom).map(String::from);
    let word = words.next()?;
    let aliases: Vec<String> = words.collect();
    if aliases.is_empty() {
        return None;
    }
    Some((word, aliases))
}

/// All the game data in a parsed AST.
pub fn extract_game_data(ast: &[Node]) -> GameData {
    let mut data = GameData::default();
    for node in ast {
        let Some(op) = node.operator() else {
            continue;
        };
        match op {
            "OBJECT" | "ROOM" => {
                if let Some(obj) = extract_object(node) {
                    if obj.kind == "ROOM" {
                        data.rooms.insert(obj.name.clone(), obj);
                    } else {
                        data.objects.insert(obj.name.clone(), obj);
                    }
                }
            }
            "ROUTINE" | "DEFINE" => {
                if let Some(routine) = extract_routine(node) {
                    data.routines.insert(routine.name.clone(), routine);
                }
            }
            "SYNTAX" => data.syntax.extend(extract_syntax(node)),
            "CONSTANT" => {
                if let Some(constant) = extract_constant(node) {
                    data.constants.insert(constant.name.clone(), constant);
                }
            }
            "GLOBAL" => {
                if let Some(global) = extract_global(node) {
                    data.globals.insert(global.name.clone(), global);
                }
            }
            "SYNONYM" | "VERB-SYNONYM" | "PREP-SYNONYM" => {
                if let Some((word, aliases)) = extract_synonym(node) {
                    data.synonyms.entry(word).or_default().extend(aliases);
                }
            }
            "DIRECTIONS" => {
                let dirs: Vec<String> = node
                    .args()
                    .iter()
                    .filter_map(Node::as_atom)
                    .map(String::from)
                    .collect();
                if !dirs.is_empty() {
                    data.directions = dirs;
                }
            }
            _ => {}
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    fn data(source: &str) -> GameData {
        extract_game_data(&parse(source, "<string>").unwrap())
    }

    fn s(x: &str) -> Value {
        Value::Str(x.to_string())
    }

    fn strs(xs: &[&str]) -> Vec<Value> {
        xs.iter().map(|x| s(x)).collect()
    }

    // --- TestObjectExtraction ---

    #[test]
    fn simple_object() {
        let d = data("<OBJECT LAMP (IN PLAYER) (DESC \"A brass lamp\")>");
        let obj = &d.objects["LAMP"];
        assert_eq!(obj.name, "LAMP");
        assert_eq!(obj.kind, "OBJECT");
    }

    #[test]
    fn object_properties() {
        let d = data(
            "<OBJECT KEY
            (IN KITCHEN)
            (DESC \"A rusty key\")
            (SYNONYM KEY KEYS)
            (FLAGS TAKEBIT)>",
        );
        let obj = &d.objects["KEY"];
        assert_eq!(obj.get_property_value("IN"), Some(&s("KITCHEN")));
        assert_eq!(obj.get_property_value("DESC"), Some(&s("A rusty key")));
        assert_eq!(obj.get_property_values("FLAGS"), strs(&["TAKEBIT"]));
    }

    #[test]
    fn object_with_multiple_flags() {
        let d = data("<OBJECT BOX (FLAGS TAKEBIT CONTBIT OPENABLE)>");
        assert_eq!(
            d.objects["BOX"].get_property_values("FLAGS"),
            strs(&["TAKEBIT", "CONTBIT", "OPENABLE"])
        );
    }

    #[test]
    fn repeated_property_replaces_in_place() {
        let d = data("<OBJECT X (A 1) (B 2) (A 3)>");
        let keys: Vec<_> = d.objects["X"].properties.keys().collect();
        assert_eq!(keys, ["A", "B"]);
        assert_eq!(d.objects["X"].get_property_value("A"), Some(&Value::Int(3)));
    }

    #[test]
    fn property_helpers_on_missing_and_empty() {
        let d = data("<OBJECT X (EMPTY)>");
        let x = &d.objects["X"];
        assert!(x.get_property("EMPTY").is_some());
        assert_eq!(x.get_property_value("EMPTY"), None);
        assert_eq!(x.get_property_value("NOPE"), None);
        assert!(x.get_property_values("NOPE").is_empty());
    }

    // --- TestRoomExtraction ---

    #[test]
    fn simple_room() {
        let d = data("<ROOM KITCHEN (IN ROOMS)>");
        assert_eq!(d.rooms["KITCHEN"].kind, "ROOM");
    }

    #[test]
    fn room_with_exits() {
        let d = data(
            "<ROOM KITCHEN
            (IN ROOMS)
            (DESC \"A kitchen\")
            (NORTH TO HALLWAY)
            (SOUTH TO PANTRY)>",
        );
        let room = &d.rooms["KITCHEN"];
        assert_eq!(room.get_property_values("NORTH"), strs(&["TO", "HALLWAY"]));
        assert_eq!(room.get_property_values("SOUTH"), strs(&["TO", "PANTRY"]));
    }

    #[test]
    fn rooms_and_objects_separate() {
        let d = data("<ROOM KITCHEN (IN ROOMS)>\n<OBJECT LAMP (IN KITCHEN)>");
        assert!(d.rooms.contains_key("KITCHEN"));
        assert!(d.objects.contains_key("LAMP"));
        assert!(!d.objects.contains_key("KITCHEN"));
        assert!(!d.rooms.contains_key("LAMP"));
    }

    // --- TestRoutineExtraction ---

    #[test]
    fn simple_routine() {
        let d = data("<ROUTINE V-TAKE () <RTRUE>>");
        assert_eq!(d.routines["V-TAKE"].name, "V-TAKE");
        assert_eq!(d.routines["V-TAKE"].body.len(), 1);
    }

    #[test]
    fn routine_with_args() {
        let d = data("<ROUTINE MOVE-OBJ (OBJ DEST) <MOVE .OBJ .DEST>>");
        assert_eq!(d.routines["MOVE-OBJ"].args, ["OBJ", "DEST"]);
    }

    #[test]
    fn routine_with_aux_vars() {
        let d = data("<ROUTINE V-TAKE (\"AUX\" CNT TMP) <SETG CNT 0>>");
        assert_eq!(d.routines["V-TAKE"].aux_vars, ["CNT", "TMP"]);
    }

    #[test]
    fn routine_with_optional_args() {
        let d = data("<ROUTINE FOO (X \"OPT\" Y Z) <TELL .X>>");
        let r = &d.routines["FOO"];
        assert_eq!(r.args, ["X"]);
        assert_eq!(r.optional_args, ["Y", "Z"]);
    }

    #[test]
    fn routine_with_defaults_and_optional_keyword() {
        let d = data("<ROUTINE FOO ((A 1) \"optional\" (B 2) \"AUX\" (C)) <RTRUE>>");
        let r = &d.routines["FOO"];
        assert_eq!(r.args, ["A"]);
        assert_eq!(r.optional_args, ["B"]);
        assert_eq!(r.aux_vars, ["C"]);
    }

    #[test]
    fn routine_without_arg_list_takes_whole_body() {
        let d = data("<ROUTINE FOO <RTRUE> <RFALSE>>");
        assert_eq!(d.routines["FOO"].body.len(), 2);
    }

    #[test]
    fn define_as_routine() {
        let d = data("<DEFINE HELPER () <RTRUE>>");
        assert!(d.routines.contains_key("HELPER"));
    }

    // --- TestSyntaxExtraction ---

    #[test]
    fn simple_syntax() {
        let d = data("<SYNTAX TAKE OBJECT = V-TAKE>");
        assert_eq!(d.syntax.len(), 1);
        assert_eq!(d.syntax[0].verb, "TAKE");
        assert_eq!(d.syntax[0].action, "V-TAKE");
    }

    #[test]
    fn syntax_with_preaction() {
        let d = data("<SYNTAX TAKE OBJECT = V-TAKE PRE-TAKE>");
        assert_eq!(d.syntax[0].action, "V-TAKE");
        assert_eq!(d.syntax[0].pre_action, "PRE-TAKE");
    }

    #[test]
    fn syntax_with_filters() {
        let d = data("<SYNTAX TAKE OBJECT (HELD MANY HAVE) = V-TAKE>");
        assert_eq!(d.syntax[0].filters, ["HELD", "MANY", "HAVE"]);
    }

    #[test]
    fn syntax_with_prep() {
        let d = data("<SYNTAX PUT OBJECT IN OBJECT = V-PUT>");
        assert_eq!(d.syntax[0].verb, "PUT");
        assert_eq!(d.syntax[0].pattern, ["OBJECT", "IN", "OBJECT"]);
    }

    // --- TestConstantExtraction ---

    #[test]
    fn numeric_constant() {
        let d = data("<CONSTANT MAXSCORE 100>");
        assert_eq!(d.constants["MAXSCORE"].value, Value::Int(100));
    }

    #[test]
    fn string_constant() {
        let d = data("<CONSTANT TITLE \"Adventure\">");
        assert_eq!(d.constants["TITLE"].value, s("Adventure"));
    }

    #[test]
    fn atom_constant() {
        let d = data("<CONSTANT START-ROOM KITCHEN>");
        assert_eq!(d.constants["START-ROOM"].value, s("KITCHEN"));
    }

    #[test]
    fn form_constants() {
        let d = data("<CONSTANT A <+ 1 X>> <CONSTANT B <>> <CONSTANT C (1 2)>");
        assert_eq!(
            d.constants["A"].value,
            Value::Form {
                form: "+".into(),
                args: vec![Value::Int(1), s("X")]
            }
        );
        assert_eq!(d.constants["B"].value, Value::List(vec![]));
        assert_eq!(
            d.constants["C"].value,
            Value::List(vec![Value::Int(1), Value::Int(2)])
        );
    }

    // --- TestGlobalExtraction ---

    #[test]
    fn global_with_value() {
        let d = data("<GLOBAL SCORE 0>");
        assert_eq!(d.globals["SCORE"].value, Value::Int(0));
    }

    #[test]
    fn global_without_value() {
        let d = data("<GLOBAL HERE>");
        assert_eq!(d.globals["HERE"].value, Value::None);
    }

    // --- TestSynonymExtraction ---

    #[test]
    fn simple_synonym() {
        let d = data("<SYNONYM TAKE GET GRAB>");
        assert_eq!(d.synonyms["TAKE"], ["GET", "GRAB"]);
    }

    #[test]
    fn verb_synonym() {
        let d = data("<VERB-SYNONYM LOOK EXAMINE L>");
        assert_eq!(d.synonyms["LOOK"], ["EXAMINE", "L"]);
    }

    #[test]
    fn prep_synonym() {
        let d = data("<PREP-SYNONYM IN INTO INSIDE>");
        assert!(d.synonyms.contains_key("IN"));
    }

    #[test]
    fn repeated_synonyms_accumulate() {
        let d = data("<SYNONYM TAKE GET> <SYNONYM TAKE GRAB>");
        assert_eq!(d.synonyms["TAKE"], ["GET", "GRAB"]);
    }

    // --- TestDirectionsExtraction ---

    #[test]
    fn directions() {
        let d = data("<DIRECTIONS NORTH SOUTH EAST WEST UP DOWN>");
        assert_eq!(
            d.directions,
            ["NORTH", "SOUTH", "EAST", "WEST", "UP", "DOWN"]
        );
    }

    // --- TestCompleteGame ---

    #[test]
    fn mini_game() {
        let d = data(
            "
            <CONSTANT TITLE \"Mini Adventure\">
            <GLOBAL SCORE 0>
            <DIRECTIONS NORTH SOUTH>

            <ROOM START-ROOM
                (IN ROOMS)
                (DESC \"You are at the start\")
                (NORTH TO END-ROOM)>

            <ROOM END-ROOM
                (IN ROOMS)
                (DESC \"The end room\")
                (SOUTH TO START-ROOM)>

            <OBJECT LAMP
                (IN START-ROOM)
                (DESC \"A lamp\")
                (FLAGS TAKEBIT)>

            <ROUTINE V-LOOK ()
                <TELL \"You look around.\">>

            <SYNTAX LOOK = V-LOOK>
        ",
        );
        assert!(d.constants.contains_key("TITLE"));
        assert!(d.globals.contains_key("SCORE"));
        assert_eq!(d.rooms.len(), 2);
        assert_eq!(d.objects.len(), 1);
        assert_eq!(d.routines.len(), 1);
        assert_eq!(d.syntax.len(), 1);
        assert_eq!(d.directions, ["NORTH", "SOUTH"]);
    }
}
