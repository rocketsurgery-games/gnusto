//! Abstract syntax tree for ZIL (port of `src/zil/ast.py`).
//!
//! ZIL is Lisp-like: atoms, integers, strings, forms `<OP args...>` (calls),
//! and lists `(items...)` (data and property lists). Every node carries the
//! 1-based line and column (in characters) where it started.

/// Source position of a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pos {
    pub line: u32,
    pub column: u32,
}

/// One ZIL syntax node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// A symbol such as `ROOM`, `,HERE`, `P?NORTH`.
    Atom { name: String, pos: Pos },
    /// An integer literal.
    Number { value: i128, pos: Pos },
    /// A double-quoted string.
    String { value: String, pos: Pos },
    /// `<OPERATOR args...>`
    Form { elements: Vec<Node>, pos: Pos },
    /// `(items...)`
    List { elements: Vec<Node>, pos: Pos },
}

impl Node {
    /// An atom at no particular position.
    pub fn atom(name: &str) -> Self {
        Node::Atom {
            name: name.to_string(),
            pos: Pos::default(),
        }
    }

    /// A number at no particular position.
    pub fn number(value: i128) -> Self {
        Node::Number {
            value,
            pos: Pos::default(),
        }
    }

    /// A string at no particular position.
    pub fn string(value: &str) -> Self {
        Node::String {
            value: value.to_string(),
            pos: Pos::default(),
        }
    }

    /// A form at no particular position.
    pub fn form(elements: Vec<Node>) -> Self {
        Node::Form {
            elements,
            pos: Pos::default(),
        }
    }

    /// A list at no particular position.
    pub fn list(elements: Vec<Node>) -> Self {
        Node::List {
            elements,
            pos: Pos::default(),
        }
    }

    /// Where the node started.
    pub fn pos(&self) -> Pos {
        match self {
            Node::Atom { pos, .. }
            | Node::Number { pos, .. }
            | Node::String { pos, .. }
            | Node::Form { pos, .. }
            | Node::List { pos, .. } => *pos,
        }
    }

    /// The atom's name, if this is an atom.
    pub fn as_atom(&self) -> Option<&str> {
        match self {
            Node::Atom { name, .. } => Some(name),
            _ => None,
        }
    }

    /// The elements, if this is a form or a list.
    pub fn elements(&self) -> Option<&[Node]> {
        match self {
            Node::Form { elements, .. } | Node::List { elements, .. } => Some(elements),
            _ => None,
        }
    }

    /// Whether this is a form.
    pub fn is_form(&self) -> bool {
        matches!(self, Node::Form { .. })
    }

    /// A form's operator: the name of its first element if that is an atom.
    pub fn operator(&self) -> Option<&str> {
        match self {
            Node::Form { elements, .. } => elements.first().and_then(Node::as_atom),
            _ => None,
        }
    }

    /// A form's elements after the operator (empty for non-forms).
    pub fn args(&self) -> &[Node] {
        match self {
            Node::Form { elements, .. } if !elements.is_empty() => &elements[1..],
            _ => &[],
        }
    }
}
