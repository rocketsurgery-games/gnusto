//! The world model: plain data for everything a Grue game defines.
//!
//! A port of the dataclasses in `src/grue/forms.py`. [`GrueWorld`] is what the
//! loader produces. Code (behavior bodies, conditions, descriptions that may
//! be functions) stays as [`Expr`] trees for the evaluator; names of entities,
//! flags and verbs are plain strings exactly as written in the source
//! (`@lobby`, not `lobby`).
//!
//! Every `IndexMap` keeps definition order, which is significant: contents,
//! inventory and event firing follow it. Redefining a name replaces the value
//! but keeps the original position, as a Python `dict` does.

use grue_syntax::{Expr, Interner, Span};
use indexmap::IndexMap;

use crate::source::{Diagnostic, SourceMap};

/// Property values in definition order, as written: `(:capacity 20 :open true)`.
///
/// Values are the unevaluated source expressions, so `@lamp` stays a symbol
/// expression, `{:a 1}` stays an [`ExprKind::Map`](grue_syntax::ExprKind::Map)
/// and a quoted list stays `(quote ...)`. Python lowers these to values at load
/// time; here that is left to the evaluator.
pub type Properties = IndexMap<String, Expr>;

/// A complete loaded game: the `world` metadata plus every definition.
#[derive(Debug)]
pub struct GrueWorld {
    /// `:name` of the `world` form.
    pub name: String,
    /// `:description` of the `world` form.
    pub description: String,
    /// `:intro`, shown at game start.
    pub intro: String,
    /// `:player`, the entity name of the player, such as `@player`.
    pub player: String,
    /// `:dark-message`, shown when the player's room is unlit.
    pub dark_message: String,
    /// `:start-events`: events queued indefinitely at game start.
    pub start_events: Vec<String>,
    /// World-level render style (`:visual-style`).
    pub visual_style: VisualStyle,
    /// Rooms by name.
    pub rooms: IndexMap<String, GrueRoom>,
    /// Objects by name.
    pub objects: IndexMap<String, GrueObject>,
    /// Turn-based events by name.
    pub events: IndexMap<String, GrueEvent>,
    /// The winning condition, if the game has one.
    pub victory: Option<GrueVictory>,
    /// Losing conditions by name.
    pub defeat: IndexMap<String, GrueDefeat>,
    /// Default behaviors by verb (`default` forms), including the built-in
    /// ones merged from `builtins.grue`.
    pub defaults: IndexMap<String, GrueBehavior>,
    /// Top-level constants (`(def name value)`), as unevaluated expressions.
    pub constants: IndexMap<String, Expr>,
    /// Every top-level `def` and `defn` of the game's own files, in definition
    /// order (a name defined twice appears twice). Constants are evaluated in
    /// this order, each seeing only the constants and functions before it
    /// (spec section 2). The built-in functions are not listed.
    pub definitions: Vec<(DefKind, String)>,
    /// Top-level functions (`defn`), including the built-in ones merged from
    /// `builtins.grue`.
    pub functions: IndexMap<String, GrueFunction>,
    /// The interner that owns every name in this world's [`Expr`] trees.
    pub names: Interner,
    /// The source text and file table the `Expr` spans index into.
    pub sources: SourceMap,
    /// Things the loader accepted but that look like mistakes: duplicate
    /// definitions, unknown keywords. Not part of the language.
    pub warnings: Vec<Diagnostic>,
}

impl Default for GrueWorld {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            intro: String::new(),
            player: String::new(),
            dark_message: "It is pitch black.".to_owned(),
            start_events: Vec::new(),
            visual_style: VisualStyle::default(),
            rooms: IndexMap::new(),
            objects: IndexMap::new(),
            events: IndexMap::new(),
            victory: None,
            defeat: IndexMap::new(),
            defaults: IndexMap::new(),
            constants: IndexMap::new(),
            definitions: Vec::new(),
            functions: IndexMap::new(),
            names: Interner::new(),
            sources: SourceMap::default(),
            warnings: Vec::new(),
        }
    }
}

/// Which top-level form a [`GrueWorld::definitions`] entry came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefKind {
    /// `(def name value)`
    Def,
    /// `(defn name (params) body)`
    Defn,
}

/// `:visual-style` of the `world` form: static render hooks such as `:prompt`,
/// `:palette` and `:aspect-ratio`, with two structured entries pulled out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VisualStyle {
    /// Every key except `:swatches` and `:kinds`.
    pub properties: Properties,
    /// `:swatches`, a map of colour token to hex string.
    pub swatches: Option<Properties>,
    /// `:kinds`, a map of entity kind (`:room`, `:object`) to that kind's own
    /// style keyword-map.
    pub kinds: Option<IndexMap<String, Properties>>,
}

/// A room. The `render` and `rdesc` fields mirror [`GrueObject`]'s.
#[derive(Clone, Debug, PartialEq)]
pub struct GrueRoom {
    /// The room's name, such as `@lobby`.
    pub name: String,
    /// `:description`: a string, or a function (`(fn () ...)`) returning one.
    pub description: Option<Expr>,
    /// `:ldesc`: the long description, a string or a function.
    pub ldesc: Option<Expr>,
    /// `:flags`.
    pub flags: Vec<String>,
    /// `:exits`.
    pub exits: Vec<GrueExit>,
    /// `:properties`.
    pub properties: Properties,
    /// `:behaviors`, in order.
    pub behaviors: Vec<GrueBehavior>,
    /// `:visible`: objects visible from this room.
    pub visible: Vec<String>,
    /// `(def ...)` and `(defn ...)` inside the room, visible only to its
    /// behaviors.
    pub scope: Vec<ScopedForm>,
    /// `:render`: a variant selector (keyword, string key or function).
    pub render: Option<Expr>,
    /// `:rdesc`: the brief for image generation.
    pub rdesc: Option<Rdesc>,
    /// The whole form.
    pub span: Span,
}

/// An object (also characters and scenery).
#[derive(Clone, Debug, PartialEq)]
pub struct GrueObject {
    /// The object's name, such as `@lamp`.
    pub name: String,
    /// `:description`: a string, or a function returning one.
    pub description: Option<Expr>,
    /// `:ldesc`: the long description, a string or a function.
    pub ldesc: Option<Expr>,
    /// `:location`; `None` for no `:location` and for `:location nil`.
    pub location: Option<String>,
    /// `:flags`.
    pub flags: Vec<String>,
    /// `:properties`.
    pub properties: Properties,
    /// `:behaviors`, in order.
    pub behaviors: Vec<GrueBehavior>,
    /// `(def ...)` and `(defn ...)` inside the object, visible only to its
    /// behaviors.
    pub scope: Vec<ScopedForm>,
    /// `:render`: a variant selector (keyword, string key or function).
    pub render: Option<Expr>,
    /// `:rdesc`: the brief for image generation.
    pub rdesc: Option<Rdesc>,
    /// The whole form.
    pub span: Span,
}

/// `:rdesc`: a single brief or a map from render variant to brief.
#[derive(Clone, Debug, PartialEq)]
pub enum Rdesc {
    /// `:rdesc "A brass lantern."`
    Brief(String),
    /// `:rdesc (:open "..." :closed "...")`, keyed by variant name.
    Variants(Properties),
}

/// A turn-based event, like a ZIL interrupt.
#[derive(Clone, Debug, PartialEq)]
pub struct GrueEvent {
    /// The event's name.
    pub name: String,
    /// `:location`: the event fires only while the player is here. (A literal
    /// `nil` is kept as the name `nil`, as in Python.)
    pub location: Option<String>,
    /// The `:on-turn` handler.
    pub body: Expr,
    /// `(def ...)` and `(defn ...)` inside the event.
    pub scope: Vec<ScopedForm>,
    /// `:rdesc`: the beat catalog.
    pub rdesc: Option<Rdesc>,
    /// The whole form.
    pub span: Span,
}

/// An exit from a room.
#[derive(Clone, Debug, PartialEq)]
pub struct GrueExit {
    /// The direction word, such as `north`.
    pub direction: String,
    /// Where it goes, or the message for a blocked exit.
    pub target: ExitTarget,
    /// `:via`: the door or boundary object.
    pub via: Option<String>,
    /// `:when`: a condition for the exit to be usable.
    pub when: Option<Expr>,
}

/// What an exit leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExitTarget {
    /// `:to ROOM`.
    To(String),
    /// `:blocked "message"`: no destination, just a refusal message.
    Blocked(String),
}

/// A behavior for a verb: `:take (fn () ...)`, or a `default` form.
#[derive(Clone, Debug, PartialEq)]
pub struct GrueBehavior {
    /// The verb, without the colon.
    pub verb: String,
    /// The parameters. Empty for defaults and for behaviors given as a bare
    /// function name.
    pub params: Vec<Param>,
    /// The body expression. For a behavior written as a bare function name
    /// `f`, this is the call `(f)`.
    pub body: Expr,
}

/// A parameter of a behavior or function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    /// The name exactly as written, including the leading `?`.
    pub name: String,
    /// The type annotation (`?x :number`), if any.
    pub ty: Option<ParamType>,
}

/// The type annotations a parameter may carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamType {
    /// `:entity`
    Entity,
    /// `:string`
    String,
    /// `:number`
    Number,
    /// `:symbol`
    Symbol,
}

impl ParamType {
    /// The annotation keyword's name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Entity => "entity",
            Self::String => "string",
            Self::Number => "number",
            Self::Symbol => "symbol",
        }
    }
}

/// A function defined with `defn`.
#[derive(Clone, Debug, PartialEq)]
pub struct GrueFunction {
    /// The function's name.
    pub name: String,
    /// The parameters. Type annotations are accepted but only meaningful on
    /// behaviors.
    pub params: Vec<Param>,
    /// The body. Several body expressions are wrapped in `(do ...)`, and a
    /// docstring is dropped.
    pub body: Expr,
    /// The whole form.
    pub span: Span,
}

/// A `def` or `defn` written inside a room, object or event.
#[derive(Clone, Debug, PartialEq)]
pub enum ScopedForm {
    /// `(def name value)`; the value is unevaluated.
    Def {
        /// The constant's name.
        name: String,
        /// The value expression.
        value: Expr,
        /// The whole form.
        span: Span,
    },
    /// `(defn name (params) body)`.
    Defn(GrueFunction),
}

/// The winning condition.
#[derive(Clone, Debug, PartialEq)]
pub struct GrueVictory {
    /// The condition.
    pub when: Expr,
    /// `:context`, a map literal of keyword keys; see [`Context`].
    pub context: Context,
}

/// A losing condition.
#[derive(Clone, Debug, PartialEq)]
pub struct GrueDefeat {
    /// The defeat's name.
    pub name: String,
    /// The condition.
    pub when: Expr,
    /// `:context`, a map literal of keyword keys; see [`Context`].
    pub context: Context,
}

/// A `:context` map literal: `{:mechanism "push-bar" :note "auto-closing"}`, as
/// `(key, value)` pairs in source order. Keys are keyword names, without the
/// colon; values are unevaluated expressions.
pub type Context = Vec<(String, Expr)>;
