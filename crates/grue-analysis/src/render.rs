//! Render specs and briefs for Grue entities (the "variant" model): a port of
//! `src/grue/render.py`.
//!
//! An entity's illustration is keyed by a small, finite set of **variants**.
//! Asset keys are derived from the entity name plus a variant tag, so authors
//! never maintain filenames. Keys carry no extension; the resolver finds the
//! file on disk (see [`find_asset`](crate::find_asset)).
//!
//! ```text
//! @microwave + :open  ->  microwave-open  ->  assets/microwave-open.jpg
//! ```
//!
//! A variant tag is a **keyword** (`:open`), distinct from a string. `:render`
//! selects the current variant, and is one of:
//!
//! - absent: a single variant, key `<base>`;
//! - a keyword `:tag`: key `<base>-<tag>`;
//! - a string `"key"`: that verbatim key (one image shared by several
//!   entities, such as a door reusing its room's art);
//! - `(fn () ...)` returning a keyword (`<base>-<tag>`), a string (verbatim)
//!   or `nil` (`<base>`).
//!
//! `:rdesc` is the generation **brief**: a string for the single variant, or a
//! map from variant tag to brief. The variant set is therefore declared data,
//! so the keyset is enumerable without running anything
//! ([`build_render_manifest`]), and [`lint_render`] checks the declarations
//! against what a selector can return and read.
//!
//! The world's `:visual-style` supplies the shared style preamble
//! ([`assemble_style`]), the per-kind aspect ratio ([`render_aspect`]) and, put
//! together with a brief, the full prompt ([`assemble_brief`]).
//!
//! ```
//! use grue_analysis::{assemble_brief, build_render_manifest};
//!
//! let world = grue::parse_sources(&[(
//!     "demo.grue",
//!     "(world :name \"Demo\" :player @p
//!        :visual-style (:prompt \"Inked.\"))
//!      (object @p)
//!      (object @lamp
//!        :render (fn () (if (:lit ?self) :on :off))
//!        :properties (:lit false)
//!        :rdesc (:on \"A lit lamp.\" :off \"A dark lamp.\"))",
//! )])
//! .unwrap();
//! let manifest = build_render_manifest(&world);
//! assert_eq!(manifest[0].key, "lamp-off");
//! let brief = assemble_brief(
//!     &world.visual_style,
//!     &world.names,
//!     manifest[0].brief.as_deref(),
//!     Some("object"),
//! );
//! assert_eq!(brief, "Inked. A dark lamp.");
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use grue::{GrueEvent, GrueObject, GrueRoom, GrueWorld, Interp, Rdesc, Value, VisualStyle};
use grue_syntax::{Expr, ExprKind, Interner};

use crate::lint::{LintFinding, Severity};

/// Why an asset key could not be resolved.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// The `:render` spec is not something that can select a variant: not a
    /// keyword, string or `(fn () ...)`, or a selector that returned some
    /// other kind of value.
    #[error("{0}")]
    Invalid(String),
    /// The selector raised a Grue error while it ran.
    #[error(transparent)]
    Eval(#[from] grue::GrueError),
}

/// The base asset name of an entity: `@microwave` is `microwave`.
#[must_use]
pub fn asset_base(entity: &str) -> &str {
    entity.trim_start_matches('@')
}

/// What kind of entity a manifest entry or render spec belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityKind {
    /// A room.
    Room,
    /// An object (also characters and scenery).
    Object,
    /// An event with a beat catalog.
    Event,
}

impl EntityKind {
    /// `"room"`, `"object"` or `"event"`: the `kind` of the JSON manifest and
    /// the key into `:visual-style :kinds`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Room => "room",
            Self::Object => "object",
            Self::Event => "event",
        }
    }
}

/// The render-related fields of a room, object or event, borrowed from the
/// world. Build one with `Renderable::from(&room)` (or an object or event).
#[derive(Clone, Copy, Debug)]
pub struct Renderable<'w> {
    kind: EntityKind,
    render: Option<&'w Expr>,
    rdesc: Option<&'w Rdesc>,
    description: Option<&'w Expr>,
}

impl<'w> From<&'w GrueRoom> for Renderable<'w> {
    fn from(room: &'w GrueRoom) -> Self {
        Self {
            kind: EntityKind::Room,
            render: room.render.as_ref(),
            rdesc: room.rdesc.as_ref(),
            description: room.description.as_ref(),
        }
    }
}

impl<'w> From<&'w GrueObject> for Renderable<'w> {
    fn from(object: &'w GrueObject) -> Self {
        Self {
            kind: EntityKind::Object,
            render: object.render.as_ref(),
            rdesc: object.rdesc.as_ref(),
            description: object.description.as_ref(),
        }
    }
}

impl<'w> From<&'w GrueEvent> for Renderable<'w> {
    /// An event has a beat catalog (`:rdesc`) but no `:render` selector.
    fn from(event: &'w GrueEvent) -> Self {
        Self {
            kind: EntityKind::Event,
            render: None,
            rdesc: event.rdesc.as_ref(),
            description: None,
        }
    }
}

impl<'w> Renderable<'w> {
    /// Whether the entity has art: it declares a `:render` selector or an
    /// `:rdesc`.
    #[must_use]
    pub fn is_renderable(&self) -> bool {
        self.render.is_some() || self.rdesc.is_some()
    }

    /// The `:render` selector, if the entity has one.
    #[must_use]
    pub fn render_spec(&self) -> Option<&'w Expr> {
        self.render
    }

    /// The declared variant tags (the keys of the `:rdesc` map, in definition
    /// order), or `None` for a single-brief or absent `:rdesc`.
    #[must_use]
    pub fn variants(&self) -> Option<Vec<&'w str>> {
        match self.rdesc {
            Some(Rdesc::Variants(map)) => Some(map.keys().map(String::as_str).collect()),
            _ => None,
        }
    }

    /// Every asset key the entity can resolve to, from declarations alone: a
    /// string `:render` is its own key; else one key per declared variant;
    /// else the keyword tag or the base name. Does not run the selector.
    #[must_use]
    pub fn keyset(&self, entity: &str, names: &Interner) -> BTreeSet<String> {
        if let Some(Expr {
            kind: ExprKind::Str(key),
            ..
        }) = self.render
        {
            return BTreeSet::from([key.clone()]);
        }
        let base = asset_base(entity);
        if let Some(variants) = self.variants()
            && !variants.is_empty()
        {
            return variants.iter().map(|v| format!("{base}-{v}")).collect();
        }
        if let Some(Expr {
            kind: ExprKind::Keyword(tag),
            ..
        }) = self.render
        {
            return BTreeSet::from([format!("{base}-{}", names.resolve(*tag))]);
        }
        if self.is_renderable() {
            return BTreeSet::from([base.to_owned()]);
        }
        BTreeSet::new()
    }

    /// The brief for `variant`, or the single brief.
    ///
    /// - an `:rdesc` map gives the brief for `variant` (none without one);
    /// - an `:rdesc` string is that brief;
    /// - no `:rdesc` falls back to `:description` when it is a plain string.
    ///
    /// A map entry that is not a string literal counts as no brief.
    #[must_use]
    pub fn brief_for_variant(&self, variant: Option<&str>) -> Option<String> {
        match self.rdesc {
            Some(Rdesc::Variants(map)) => {
                let entry = map.get(variant?)?;
                string_literal(entry)
            }
            Some(Rdesc::Brief(text)) => Some(text.clone()),
            None => self.description.and_then(string_literal),
        }
    }
}

fn string_literal(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Str(s) => Some(s.clone()),
        _ => None,
    }
}

/// Maps a `:render` value (or a selector's result) to an asset key.
fn interpret(base: &str, value: &Value, names: &Interner) -> Result<String, RenderError> {
    match value {
        Value::Nil => Ok(base.to_owned()),
        Value::Keyword(tag) => Ok(format!("{base}-{}", names.resolve(*tag))),
        Value::Str(s) if s.is_empty() => Ok(base.to_owned()),
        Value::Str(s) => Ok(s.to_string()),
        // An entity is a string in the Python port, so it reads as a verbatim key.
        Value::Entity(n) => Ok(names.resolve(*n).to_owned()),
        other => Err(RenderError::Invalid(format!(
            ":render must yield a keyword tag or a string key, got {}",
            other.type_name()
        ))),
    }
}

/// The body forms of a `(fn () body ...)` selector, or `None` for anything
/// else. Several forms are an implicit `do`: the last one is the value.
fn selector_body<'e>(spec: Option<&'e Expr>, names: &Interner) -> Option<&'e [Expr]> {
    let ExprKind::List(items) = &spec?.kind else {
        return None;
    };
    match items.as_slice() {
        [head, _, body @ ..] if !body.is_empty() && is_symbol(head, "fn", names) => Some(body),
        _ => None,
    }
}

fn is_symbol(expr: &Expr, text: &str, names: &Interner) -> bool {
    matches!(&expr.kind, ExprKind::Symbol(n) if names.resolve(*n) == text)
}

/// The extension-less asset key for an entity's current state.
///
/// - no `:render`: `<base>`;
/// - a keyword: `<base>-<name>` (a literal variant tag);
/// - a string: that string, verbatim (a shared key);
/// - `(fn () ...)`: the selector body is run in `interp` with `?self` bound
///   to the entity, and its keyword, string or `nil` result is interpreted
///   the same way.
///
/// A keyword tag and a string key are distinct: `:open` is `<base>-open` while
/// `"open"` is the key `open`. The selector sees every function the world
/// defines (take `interp` from a [`grue::Runtime`]); `?self` stays bound in
/// `interp` afterwards.
///
/// ```
/// use std::rc::Rc;
///
/// use grue::{Game, Runtime};
/// use grue_analysis::resolve_asset_key;
///
/// let world = grue::parse_sources(&[(
///     "demo.grue",
///     "(world :player @p)
///      (object @p)
///      (object @door :properties (:open true)
///        :render (fn () (if (:open ?self) :open :shut)))",
/// )])
/// .unwrap();
/// let game = Rc::new(Game::new(world).unwrap());
/// let mut runtime = Runtime::new(Rc::clone(&game)).unwrap();
///
/// let render = game.world().objects["@door"].render.as_ref();
/// assert_eq!(resolve_asset_key("@door", render, runtime.interp()).unwrap(), "door-open");
/// ```
///
/// # Errors
/// [`RenderError::Invalid`] if the spec is not a keyword, string or
/// `(fn params body)`, or the selector returns another kind of value;
/// [`RenderError::Eval`] if running the selector fails (an unknown entity, an
/// undeclared property read, ...).
pub fn resolve_asset_key(
    entity: &str,
    render: Option<&Expr>,
    interp: &mut Interp,
) -> Result<String, RenderError> {
    let base = asset_base(entity);
    let Some(spec) = render else {
        return Ok(base.to_owned());
    };
    match &spec.kind {
        ExprKind::Str(s) if s.is_empty() => Ok(base.to_owned()),
        ExprKind::Str(s) => Ok(s.clone()),
        ExprKind::Keyword(tag) => Ok(format!("{base}-{}", interp.names().resolve(*tag))),
        ExprKind::List(items) if is_fn_head(items, interp.names()) => {
            if items.len() < 3 {
                return Err(RenderError::Invalid(format!(
                    "fn requires params and body, got {}",
                    grue_syntax::to_string(spec, interp.names())
                )));
            }
            let Some(name) = interp.names().get(entity) else {
                return Err(grue::GrueError::new(
                    grue::ErrorKind::UnknownEntity,
                    format!("Unknown entity: {entity}"),
                )
                .into());
            };
            interp.bind("?self", Value::Entity(name));
            let value = interp.eval(&items[2], &None)?;
            interpret(base, &value, interp.names())
        }
        _ => Err(RenderError::Invalid(format!(
            ":render selector must be a keyword, string, or (fn () ...), got {}",
            describe(spec)
        ))),
    }
}

fn is_fn_head(items: &[Expr], names: &Interner) -> bool {
    items.first().is_some_and(|h| is_symbol(h, "fn", names))
}

fn describe(expr: &Expr) -> &'static str {
    match expr.kind {
        ExprKind::Symbol(_) => "symbol",
        ExprKind::Keyword(_) => "keyword",
        ExprKind::Str(_) => "string",
        ExprKind::Int(_) => "integer",
        ExprKind::Bool(_) => "boolean",
        ExprKind::List(_) => "list",
        ExprKind::Map(_) => "map",
    }
}

// --- style and briefs ----------------------------------------------------------

/// A scalar style value as Python's `str()` writes it, or `None` for a list
/// or map (not style text; the port treats it as absent).
fn py_str(expr: &Expr, names: &Interner) -> Option<String> {
    match &expr.kind {
        ExprKind::Str(s) => Some(s.clone()),
        ExprKind::Int(n) => Some(n.to_string()),
        ExprKind::Bool(b) => Some(if *b { "True" } else { "False" }.to_owned()),
        ExprKind::Symbol(n) => {
            let name = names.resolve(*n);
            Some(if name.eq_ignore_ascii_case("nil") {
                "None".to_owned()
            } else {
                name.to_owned()
            })
        }
        ExprKind::Keyword(n) => Some(format!(":{}", names.resolve(*n))),
        ExprKind::List(_) | ExprKind::Map(_) => None,
    }
}

/// A style value's text when it is truthy: not `false`, `nil`, `0` or `""`.
fn style_text(expr: &Expr, names: &Interner) -> Option<String> {
    let falsy = match &expr.kind {
        ExprKind::Str(s) => s.is_empty(),
        ExprKind::Int(n) => *n == 0,
        ExprKind::Bool(b) => !*b,
        ExprKind::Symbol(n) => names.resolve(*n).eq_ignore_ascii_case("nil"),
        _ => false,
    };
    if falsy { None } else { py_str(expr, names) }
}

/// The per-kind overrides for `kind` from `:visual-style :kinds`.
fn kind_style<'s>(style: &'s VisualStyle, kind: Option<&str>) -> Option<&'s grue::Properties> {
    style.kinds.as_ref()?.get(kind.filter(|k| !k.is_empty())?)
}

/// The shared style preamble prepended to every brief.
///
/// Built from the world's `:visual-style` `:prompt` and `:palette`
/// (`Palette: ....`). With a `kind` (`"room"`, `"object"`, `"event"`), that
/// kind's `:prompt` under `:kinds` is appended after the base prompt, so a
/// base style still applies with framing specific to rooms or objects.
///
/// Structured `:swatches` deliberately stay out: raw hex codes make image
/// models draw a literal colour chart. They drive the UI chrome only.
#[must_use]
pub fn assemble_style(style: &VisualStyle, names: &Interner, kind: Option<&str>) -> String {
    let text = |e: &Expr| style_text(e, names);
    let mut parts = Vec::new();
    parts.extend(style.properties.get("prompt").and_then(text));
    parts.extend(
        kind_style(style, kind)
            .and_then(|k| k.get("prompt"))
            .and_then(text),
    );
    if let Some(palette) = style.properties.get("palette").and_then(text) {
        parts.push(format!("Palette: {palette}."));
    }
    parts.join(" ")
}

/// A full generation prompt: the style preamble ([`assemble_style`], kind
/// aware) followed by the entity's brief. Empty parts are left out.
#[must_use]
pub fn assemble_brief(
    style: &VisualStyle,
    names: &Interner,
    brief: Option<&str>,
    kind: Option<&str>,
) -> String {
    let style = assemble_style(style, names, kind);
    [Some(style.as_str()), brief]
        .into_iter()
        .flatten()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The output aspect ratio for an entity `kind`: the kind's `:aspect-ratio`
/// under `:kinds` if set, else the world's, else `"1:1"`. `names` is the
/// world's interner.
#[must_use]
pub fn render_aspect(style: &VisualStyle, names: &Interner, kind: Option<&str>) -> String {
    if let Some(aspect) = kind_style(style, kind)
        .and_then(|k| k.get("aspect-ratio"))
        .and_then(|e| style_text(e, names))
    {
        return aspect;
    }
    style
        .properties
        .get("aspect-ratio")
        .and_then(|e| py_str(e, names))
        .unwrap_or_else(|| "1:1".to_owned())
}

// --- static analysis of selectors (the "explosion guard") ----------------------
//
// A selector is interpreted abstractly, without running it, to recover the
// finite set of variant tags it can return (its codomain) and the state paths
// it reads. With the declared variants (the `:rdesc` keys) that gives the exact
// keyset to pre-generate, and bounds the scene-variant cross-product.

/// What a [`RenderRead`] reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReadKind {
    /// A property: `(:prop X)`.
    Prop,
    /// A location: `(loc X)`, `(held? X)` or `(in-room? X)`.
    Loc,
    /// A queue: `(queued? E)`.
    Queue,
}

/// A state path read by a `:render` selector.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RenderRead {
    /// What is read.
    pub kind: ReadKind,
    /// `"self"`, an `@entity`, or `None` when the target cannot be attributed
    /// (and always for queues, which no entity owns).
    pub owner: Option<String>,
    /// The property for [`ReadKind::Prop`], the event for
    /// [`ReadKind::Queue`], else `None`.
    pub detail: Option<String>,
}

/// `self` / `?self` is `"self"`; `@name` is itself; anything else is `None`.
fn owner_of(expr: &Expr, names: &Interner) -> Option<String> {
    let ExprKind::Symbol(n) = expr.kind else {
        return None;
    };
    let name = names.resolve(n);
    match name {
        "self" | "?self" => Some("self".to_owned()),
        _ if name.starts_with('@') => Some(name.to_owned()),
        _ => None,
    }
}

/// The state paths a `:render` selector reads, in the order a walk finds
/// them, each once. Empty for a literal or absent selector. Recognizes the
/// reads a pure selector can use: `(:prop X ...)`, `(queued? E)`,
/// `(held? X)`, `(loc X)` and `(in-room? X ...)`.
///
/// (Python returns a set, whose order varies between runs; the order here is
/// fixed.)
#[must_use]
pub fn render_reads(spec: Option<&Expr>, names: &Interner) -> Vec<RenderRead> {
    let mut reads = Vec::new();
    for form in selector_body(spec, names).unwrap_or_default() {
        collect_reads(form, names, &mut reads);
    }
    reads
}

fn collect_reads(expr: &Expr, names: &Interner, reads: &mut Vec<RenderRead>) {
    let mut add = |read: RenderRead| {
        if !reads.contains(&read) {
            reads.push(read);
        }
    };
    match &expr.kind {
        ExprKind::Map(pairs) => {
            for (k, v) in pairs {
                collect_reads(k, names, reads);
                collect_reads(v, names, reads);
            }
        }
        ExprKind::List(items) if !items.is_empty() => {
            match &items[0].kind {
                ExprKind::Keyword(prop) if items.len() >= 2 => {
                    add(RenderRead {
                        kind: ReadKind::Prop,
                        owner: owner_of(&items[1], names),
                        detail: Some(names.resolve(*prop).to_owned()),
                    });
                    for item in &items[2..] {
                        collect_reads(item, names, reads);
                    }
                    return;
                }
                ExprKind::Symbol(head) if items.len() >= 2 => match names.resolve(*head) {
                    "loc" | "held?" | "in-room?" => {
                        add(RenderRead {
                            kind: ReadKind::Loc,
                            owner: owner_of(&items[1], names),
                            detail: None,
                        });
                        for item in &items[2..] {
                            collect_reads(item, names, reads);
                        }
                        return;
                    }
                    "queued?" => {
                        let event = match items[1].kind {
                            ExprKind::Symbol(n) => Some(names.resolve(n).to_owned()),
                            _ => None,
                        };
                        add(RenderRead {
                            kind: ReadKind::Queue,
                            owner: None,
                            detail: event,
                        });
                        return;
                    }
                    _ => {}
                },
                _ => {}
            }
            for item in items {
                collect_reads(item, names, reads);
            }
        }
        _ => {}
    }
}

/// The finite set of variant tag names a selector can return, or `None` when
/// some reachable branch can produce a value that cannot be proven (the
/// codomain is not statically bounded) or the selector is not a `(fn ...)`.
///
/// Evaluates the *shape* of the selector body (`if`, `cond`, `when`, `unless`,
/// `do`), collecting keyword leaves. Branches yielding `nil`, a boolean or a
/// verbatim string key contribute no tag but stay provable.
#[must_use]
pub fn render_codomain(spec: Option<&Expr>, names: &Interner) -> Option<BTreeSet<String>> {
    let body = selector_body(spec, names)?.last()?;
    let (tags, exact) = codomain_of(body, names);
    exact.then_some(tags)
}

fn codomain_of(expr: &Expr, names: &Interner) -> (BTreeSet<String>, bool) {
    match &expr.kind {
        ExprKind::Keyword(tag) => return (BTreeSet::from([names.resolve(*tag).to_owned()]), true),
        ExprKind::Str(_) | ExprKind::Bool(_) => return (BTreeSet::new(), true),
        ExprKind::List(items) if !items.is_empty() => {
            if let ExprKind::Symbol(head) = items[0].kind {
                match names.resolve(head) {
                    "if" => {
                        let branches = items.get(2..).unwrap_or_default();
                        if branches.is_empty() {
                            return (BTreeSet::new(), false);
                        }
                        return union(branches.iter(), names);
                    }
                    "when" | "unless" => {
                        // The last body form, or nil when the test fails.
                        return if items.len() >= 3 {
                            codomain_of(&items[items.len() - 1], names)
                        } else {
                            (BTreeSet::new(), true)
                        };
                    }
                    "cond" => {
                        let mut tags = BTreeSet::new();
                        let mut exact = true;
                        for clause in &items[1..] {
                            match &clause.kind {
                                ExprKind::List(parts) if parts.len() >= 2 => {
                                    let (t, e) = codomain_of(&parts[parts.len() - 1], names);
                                    tags.extend(t);
                                    exact &= e;
                                }
                                _ => exact = false,
                            }
                        }
                        return (tags, exact);
                    }
                    "do" | "begin" | "progn" => {
                        return if items.len() >= 2 {
                            codomain_of(&items[items.len() - 1], names)
                        } else {
                            (BTreeSet::new(), true)
                        };
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    // Any other form is not a provable literal tag.
    (BTreeSet::new(), false)
}

fn union<'e>(
    branches: impl Iterator<Item = &'e Expr>,
    names: &Interner,
) -> (BTreeSet<String>, bool) {
    let mut tags = BTreeSet::new();
    let mut exact = true;
    for branch in branches {
        let (t, e) = codomain_of(branch, names);
        tags.extend(t);
        exact &= e;
    }
    (tags, exact)
}

/// The beat tags an event body emits via `(success/blocked/victory ...
/// :context {:render :tag})`, and whether the set is exact: false if any
/// `:render` value is not a literal keyword.
#[must_use]
pub fn event_render_tags(body: &Expr, names: &Interner) -> (BTreeSet<String>, bool) {
    let mut tags = BTreeSet::new();
    let mut exact = true;
    collect_beats(body, names, &mut tags, &mut exact);
    (tags, exact)
}

fn is_keyword(expr: &Expr, text: &str, names: &Interner) -> bool {
    matches!(&expr.kind, ExprKind::Keyword(n) if names.resolve(*n) == text)
}

fn collect_beats(expr: &Expr, names: &Interner, tags: &mut BTreeSet<String>, exact: &mut bool) {
    match &expr.kind {
        ExprKind::Map(pairs) => {
            for (k, v) in pairs {
                collect_beats(k, names, tags, exact);
                collect_beats(v, names, tags, exact);
            }
        }
        ExprKind::List(items) if !items.is_empty() => {
            if let ExprKind::Symbol(head) = items[0].kind
                && matches!(names.resolve(head), "success" | "blocked" | "victory")
            {
                for i in 1..items.len().saturating_sub(1) {
                    if is_keyword(&items[i], "context", names)
                        && let ExprKind::Map(pairs) = &items[i + 1].kind
                    {
                        for (k, v) in pairs {
                            if is_keyword(k, "render", names) {
                                if let ExprKind::Keyword(tag) = v.kind {
                                    tags.insert(names.resolve(tag).to_owned());
                                } else {
                                    *exact = false;
                                }
                            }
                        }
                    }
                }
            }
            for item in items {
                collect_beats(item, names, tags, exact);
            }
        }
        _ => {}
    }
}

// --- manifest and lint -----------------------------------------------------------

/// One pre-generatable image: an asset key and its per-entity brief.
///
/// `brief` is the entity's own `:rdesc` text only. The shared style preamble
/// is not repeated in every entry; the full prompt is
/// `assemble_brief(&world.visual_style, &world.names, brief, Some(kind))`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestEntry {
    /// The extension-less asset key, such as `microwave-open`.
    pub key: String,
    /// The owning entity: `@microwave` for a room or object, the bare name for
    /// an event.
    pub entity: String,
    /// Whether it belongs to a room, object or event.
    pub kind: EntityKind,
    /// The variant tag, or `None` for a single-variant entity.
    pub variant: Option<String>,
    /// The entity's brief for this variant, if it has one.
    pub brief: Option<String>,
}

/// Every renderable room, object and event, in that order, each in
/// definition order. Events count when they declare a beat catalog; their
/// keys are `<event>-<tag>`, like an entity's variants.
fn renderables(world: &GrueWorld) -> Vec<(&str, Renderable<'_>)> {
    let rooms = world
        .rooms
        .iter()
        .map(|(n, r)| (n.as_str(), Renderable::from(r)));
    let objects = world
        .objects
        .iter()
        .map(|(n, o)| (n.as_str(), Renderable::from(o)));
    let events = world
        .events
        .iter()
        .map(|(n, e)| (n.as_str(), Renderable::from(e)));
    rooms
        .chain(objects)
        .chain(events)
        .filter(|(_, r)| r.is_renderable())
        .collect()
}

/// Enumerates every pre-generatable image keyed by the world's render specs:
/// one entry per asset key in each renderable entity's [`keyset`](
/// Renderable::keyset), sorted by key. A key shared by several entities (a
/// door reusing its room's art) appears once, under the first entity in
/// room, object, event order. Pure and deterministic.
#[must_use]
pub fn build_render_manifest(world: &GrueWorld) -> Vec<ManifestEntry> {
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    for (name, entity) in renderables(world) {
        let variants = entity.variants().filter(|v| !v.is_empty());
        // Each asset key's variant tag.
        let key_variant: BTreeMap<String, &str> = variants
            .iter()
            .flatten()
            .map(|v| (format!("{}-{v}", asset_base(name)), *v))
            .collect();
        for key in entity.keyset(name, &world.names) {
            if !seen.insert(key.clone()) {
                continue;
            }
            let variant = key_variant.get(&key).copied();
            entries.push(ManifestEntry {
                brief: entity.brief_for_variant(variant),
                variant: variant.map(str::to_owned),
                key,
                entity: name.to_owned(),
                kind: entity.kind,
            });
        }
    }
    entries.sort_by(|a, b| a.key.cmp(&b.key));
    entries
}

/// A Python-style `repr` of a string, for the lists in lint messages.
fn py_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                let _ = write!(out, "\\x{:02x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// A sorted list of strings as Python prints it: `['a', 'b']`.
fn py_list<'a>(items: impl IntoIterator<Item = &'a str>) -> String {
    let mut items: Vec<&str> = items.into_iter().collect();
    items.sort_unstable();
    format!(
        "[{}]",
        items
            .into_iter()
            .map(py_repr)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Statically checks render specs for the explosion-guard invariants.
///
/// Event rule (checked first):
/// 3. **Emitted beats are declared.** Every `(success/blocked :context
///    {:render :tag})` an event emits needs a matching `:rdesc` catalog entry
///    (error); a non-literal tag cannot be enumerated (warning); catalog
///    entries never emitted are unused (warning).
///
/// Entity rules, for each room and object whose `:render` is a `(fn ...)`:
/// 1. **Codomain within declared variants.** Every tag the selector can return
///    needs an `:rdesc` brief, so every selected key is generatable (error).
///    An unbounded selector with declared variants is a warning.
/// 2. **Locality.** A *room* render may not read foreign object or room state:
///    baking object state into a room image is what makes the scene-variant
///    cross-product explode. An *object* render may read only its own. Reads
///    of `self` (or its own `@name`) and of queues are always allowed.
#[must_use]
pub fn lint_render(world: &GrueWorld) -> Vec<LintFinding> {
    let mut findings = lint_event_beats(world);
    let names = &world.names;
    for (name, entity) in renderables(world) {
        if entity.kind == EntityKind::Event {
            continue; // handled above
        }
        let spec = entity.render;
        if selector_body(spec, names).is_none() {
            continue; // a literal or absent selector: nothing to interpret
        }
        let finding = |message: String, severity| LintFinding {
            entity: name.to_owned(),
            message,
            severity,
        };

        // Rule 1.
        match (entity.variants(), render_codomain(spec, names)) {
            (Some(variants), Some(codomain)) => {
                let extra: Vec<&str> = codomain
                    .iter()
                    .map(String::as_str)
                    .filter(|tag| !variants.contains(tag))
                    .collect();
                if !extra.is_empty() {
                    findings.push(finding(
                        format!(
                            ":render can return {} which have no :rdesc variant (declared: {}).",
                            py_list(extra),
                            py_list(variants.iter().copied())
                        ),
                        Severity::Error,
                    ));
                }
            }
            (Some(_), None) => findings.push(finding(
                ":render selector is not statically bounded; its returned variant tokens \
                 cannot be enumerated for pre-generation."
                    .to_owned(),
                Severity::Warning,
            )),
            _ => {}
        }

        // Rule 2.
        for read in render_reads(spec, names) {
            if read.kind == ReadKind::Queue {
                continue; // queues are global, temporal axes: always allowed
            }
            let Some(owner) = read.owner.as_deref() else {
                continue; // not attributable
            };
            if owner == "self" || owner == name {
                continue; // own state is always fine
            }
            let what = match read.kind {
                ReadKind::Prop => {
                    format!("(:{} {owner})", read.detail.as_deref().unwrap_or_default())
                }
                _ => format!("loc of {owner}"),
            };
            let message = if entity.kind == EntityKind::Room {
                format!(
                    "room :render reads foreign object state {what}; object state must live \
                     in floated subject panels, not baked into the room image."
                )
            } else {
                format!(
                    "object :render reads foreign state {what}; an object's variant must \
                     depend only on its own state."
                )
            };
            findings.push(finding(message, Severity::Error));
        }
    }
    findings
}

/// Rule 3: an event's emitted beat tags against its declared catalog.
fn lint_event_beats(world: &GrueWorld) -> Vec<LintFinding> {
    let mut findings = Vec::new();
    for (name, event) in &world.events {
        let catalog = Renderable::from(event).variants();
        let (tags, exact) = event_render_tags(&event.body, &world.names);
        // Only events that declare a catalog or emit beats are of interest.
        if catalog.is_none() && tags.is_empty() {
            continue;
        }
        let declared: BTreeSet<&str> = catalog.into_iter().flatten().collect();
        let tag_set: BTreeSet<&str> = tags.iter().map(String::as_str).collect();
        let finding = |message: String, severity| LintFinding {
            entity: name.clone(),
            message,
            severity,
        };

        let extra = tag_set.difference(&declared);
        if extra.clone().next().is_some() {
            findings.push(finding(
                format!(
                    "event emits beats {} with no :rdesc catalog entry (declared: {}).",
                    py_list(extra.copied()),
                    py_list(declared.iter().copied())
                ),
                Severity::Error,
            ));
        }
        if !exact {
            findings.push(finding(
                "event emits a :render beat tag that is not a literal keyword; the beat set \
                 cannot be enumerated for pre-generation."
                    .to_owned(),
                Severity::Warning,
            ));
        }
        let unused = declared.difference(&tag_set);
        if unused.clone().next().is_some() {
            findings.push(finding(
                format!(
                    "event declares :rdesc beats {} that are never emitted via \
                     (success/blocked :render ...).",
                    py_list(unused.copied())
                ),
                Severity::Warning,
            ));
        }
    }
    findings
}
