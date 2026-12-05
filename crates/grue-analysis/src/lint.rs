//! Static lints for Grue game logic: a port of `src/grue/lint.py`.
//!
//! [`lint_world`] runs every lint and returns [`LintFinding`]s in a fixed
//! order (events, property writes, property reads, entity references). Each
//! lint is also public on its own. Lints inspect only what is statically
//! known; they never evaluate code, so a clean result is not a proof.
//!
//! Render specs have their own linter, `lint_render`, in the render module.
//!
//! ```
//! use grue_analysis::{Severity, lint_world};
//!
//! let world = grue::parse_sources(&[(
//!     "demo.grue",
//!     "(world :player @p)
//!      (room @r :description \"R\")
//!      (object @p :location @r)
//!      (event tick :on-turn (effects (set @p :missing 1) (success)))",
//! )])
//! .unwrap();
//! let findings = lint_world(&world);
//! assert_eq!(findings.len(), 1);
//! assert_eq!(findings[0].severity, Severity::Error);
//! assert!(findings[0].to_string().starts_with("[error] @p: writes undeclared property"));
//! ```

use std::collections::{HashMap, HashSet};
use std::fmt;

use grue::{ENGINE_ENTITIES, GrueWorld, Properties};
use grue_syntax::{Expr, ExprKind, Interner};

/// How serious a [`LintFinding`] is. An error is a crash waiting to happen on
/// some path; a warning is suspicious but not certain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// Raises at runtime whenever the path executes.
    Error,
    /// Likely a mistake, or data that code may misuse later.
    Warning,
}

impl Severity {
    /// `"error"` or `"warning"`, as printed.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

/// A static violation: of game logic (see [`lint_world`]) or of render
/// specs ([`lint_render`](crate::lint_render)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintFinding {
    /// The entity (or event, or `def NAME`, or `<world>`) it is about.
    pub entity: String,
    /// What is wrong and how to fix it.
    pub message: String,
    /// How serious it is.
    pub severity: Severity,
}

impl fmt::Display for LintFinding {
    /// `[severity] entity: message`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {}: {}",
            self.severity.as_str(),
            self.entity,
            self.message
        )
    }
}

/// The text `frotz lint` prints for `findings`, and whether the run fails.
///
/// `label` names the game in the all-clear line (Python uses the world's
/// `:name`, or the path given when it has none). Errors fail the run;
/// warnings fail it only when `strict`.
#[must_use]
pub fn lint_report(label: &str, findings: &[LintFinding], strict: bool) -> (String, bool) {
    if findings.is_empty() {
        return (format!("✓ {label}: no lint issues\n"), false);
    }
    let errors = findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    let mut out = String::new();
    for finding in findings {
        out.push_str(&finding.to_string());
        out.push('\n');
    }
    out.push_str(&format!(
        "\n{} issue(s) ({errors} error, {} warning)\n",
        findings.len(),
        findings.len() - errors
    ));
    (out, errors > 0 || strict)
}

/// Runs every game-logic lint.
#[must_use]
pub fn lint_world(world: &GrueWorld) -> Vec<LintFinding> {
    let mut findings = lint_events(world);
    findings.extend(lint_property_writes(world));
    findings.extend(lint_property_reads(world));
    findings.extend(lint_entity_refs(world));
    findings
}

// --- expression helpers ----------------------------------------------------

/// Calls `f` on `node` and every descendant, pre-order. A map visits its keys
/// and values in order.
fn walk<'a>(node: &'a Expr, f: &mut impl FnMut(&'a Expr)) {
    f(node);
    match &node.kind {
        ExprKind::List(items) => items.iter().for_each(|item| walk(item, f)),
        ExprKind::Map(pairs) => pairs.iter().for_each(|(k, v)| {
            walk(k, f);
            walk(v, f);
        }),
        _ => {}
    }
}

/// The elements of a list node; empty for any other node.
fn items_of(node: &Expr) -> &[Expr] {
    match &node.kind {
        ExprKind::List(items) => items,
        _ => &[],
    }
}

/// What the lints need to read a tree.
struct Lens<'a> {
    names: &'a Interner,
}

impl<'a> Lens<'a> {
    /// The head symbol of a symbol-headed list.
    fn head(&self, node: &Expr) -> Option<&'a str> {
        match &node.kind {
            ExprKind::List(items) => match items.first().map(|e| &e.kind) {
                Some(ExprKind::Symbol(n)) => Some(self.names.resolve(*n)),
                _ => None,
            },
            _ => None,
        }
    }

    /// The name of a keyword (without the colon) or symbol node.
    fn key_name(&self, node: &Expr) -> Option<&'a str> {
        match &node.kind {
            ExprKind::Keyword(n) | ExprKind::Symbol(n) => Some(self.names.resolve(*n)),
            _ => None,
        }
    }

    /// The event a `(queue @name ...)` argument names (`@name` is `name`).
    fn event_ref(&self, node: &Expr) -> Option<&'a str> {
        self.key_name(node)
            .map(|n| n.strip_prefix('@').unwrap_or(n))
    }

    fn is_symbol(&self, node: &Expr, text: &str) -> bool {
        matches!(&node.kind, ExprKind::Symbol(n) if self.names.resolve(*n) == text)
    }
}

/// Adds the forms of an entity's nested `def`/`defn`.
fn push_scoped<'w>(
    out: &mut Vec<(Option<&'w str>, &'w Expr)>,
    owner: Option<&'w str>,
    forms: &'w [grue::ScopedForm],
) {
    for form in forms {
        match form {
            grue::ScopedForm::Def { value, .. } => out.push((owner, value)),
            grue::ScopedForm::Defn(f) => out.push((owner, &f.body)),
        }
    }
}

/// Every code-bearing form with the entity that owns it (so `?self`
/// resolves), or `None` where `?self` is not statically bound: events,
/// defaults and free functions. Victory and defeat conditions are separate
/// ([`conditions`]).
fn owned_bodies(world: &GrueWorld) -> Vec<(Option<&str>, &Expr)> {
    let mut out = Vec::new();
    for (name, room) in &world.rooms {
        let owner = Some(name.as_str());
        out.extend(
            [&room.description, &room.ldesc, &room.render]
                .into_iter()
                .flatten()
                .map(|e| (owner, e)),
        );
        out.extend(room.behaviors.iter().map(|b| (owner, &b.body)));
        push_scoped(&mut out, owner, &room.scope);
        out.extend(
            room.exits
                .iter()
                .filter_map(|x| x.when.as_ref())
                .map(|e| (owner, e)),
        );
    }
    for (name, obj) in &world.objects {
        let owner = Some(name.as_str());
        out.extend(
            [&obj.description, &obj.ldesc, &obj.render]
                .into_iter()
                .flatten()
                .map(|e| (owner, e)),
        );
        out.extend(obj.behaviors.iter().map(|b| (owner, &b.body)));
        push_scoped(&mut out, owner, &obj.scope);
    }
    for event in world.events.values() {
        out.push((None, &event.body));
        push_scoped(&mut out, None, &event.scope);
    }
    out.extend(world.defaults.values().map(|b| (None, &b.body)));
    out.extend(world.functions.values().map(|f| (None, &f.body)));
    out
}

/// The victory and defeat conditions.
fn conditions(world: &GrueWorld) -> impl Iterator<Item = &Expr> {
    world
        .victory
        .iter()
        .map(|v| &v.when)
        .chain(world.defeat.values().map(|d| &d.when))
}

// --- dropped event chains ----------------------------------------------------

/// If `body` is `(condp = (:prop @ent) ...)`, the self-advancing multi-stage
/// counter idiom, returns `(entity, prop)`.
fn counter_dispatch<'a>(lens: &Lens<'a>, body: &Expr) -> Option<(&'a str, &'a str)> {
    let items = items_of(body);
    if lens.head(body) != Some("condp") || items.len() < 3 || !lens.is_symbol(&items[1], "=") {
        return None;
    }
    let dispatch = items_of(&items[2]);
    if dispatch.len() == 2
        && let ExprKind::Keyword(prop) = dispatch[0].kind
    {
        let entity = lens.key_name(&dispatch[1])?;
        return Some((entity, lens.names.resolve(prop)));
    }
    None
}

/// Does `body` `set`, `inc` or `dec` `(:prop entity)`, advancing the counter?
fn mutates_prop(lens: &Lens<'_>, body: &Expr, entity: &str, prop: &str) -> bool {
    let mut found = false;
    walk(body, &mut |node| {
        let items = items_of(node);
        if items.len() >= 3
            && matches!(lens.head(node), Some("set" | "inc" | "dec"))
            && lens.key_name(&items[1]) == Some(entity)
            && lens.key_name(&items[2]) == Some(prop)
        {
            found = true;
        }
    });
    found
}

/// A `(queue EVENT [countdown])` call's countdown, if the call names `event`.
fn queue_countdown<'e>(lens: &Lens<'_>, node: &'e Expr, event: &str) -> Option<Option<&'e Expr>> {
    let items = items_of(node);
    (lens.head(node) == Some("queue")
        && items.len() >= 2
        && lens.event_ref(&items[1]) == Some(event))
    .then(|| items.get(2))
}

/// Indefinite: omitted, or a negative literal (ZIL's -1). A computed
/// countdown is not provably finite, so it counts as indefinite too; `true`
/// and `false` count as the integers 1 and 0, as in Python.
fn is_indefinite(countdown: Option<&Expr>) -> bool {
    match countdown.map(|e| &e.kind) {
        Some(ExprKind::Int(n)) => *n < 0,
        Some(ExprKind::Bool(_)) => false,
        None | Some(_) => true,
    }
}

/// Flags self-advancing counter events that can only fire once.
///
/// An event is flagged when all of:
/// - its `:on-turn` body dispatches via `(condp = (:prop @ent) ...)` and
///   advances that same `(:prop @ent)` in a branch (a staged machine);
/// - every static `(queue <event> N)` site uses a finite, non-negative
///   countdown (never indefinite `nil`/negative), and at least one exists;
/// - the body never re-queues itself.
///
/// Under the one-shot queue contract such an event fires once and its later
/// stages are unreachable: almost always a dropped chain (the `compulsion`
/// bug). Fix by re-queuing in the advancing branches (`(queue X 1)`) or, if
/// it should run every turn, by queuing it indefinitely (`(queue X)`).
#[must_use]
pub fn lint_events(world: &GrueWorld) -> Vec<LintFinding> {
    let lens = Lens {
        names: &world.names,
    };
    let mut findings = Vec::new();
    for (name, event) in &world.events {
        let Some((entity, prop)) = counter_dispatch(&lens, &event.body) else {
            continue;
        };
        if !mutates_prop(&lens, &event.body, entity, prop) {
            continue; // dispatches on a counter but never advances it
        }
        let mut countdowns = Vec::new();
        for body in owned_bodies(world)
            .into_iter()
            .map(|(_, body)| body)
            .chain(conditions(world))
        {
            walk(body, &mut |node| {
                if let Some(c) = queue_countdown(&lens, node, name) {
                    countdowns.push(c);
                }
            });
        }
        if countdowns.is_empty() || countdowns.iter().any(|c| is_indefinite(*c)) {
            continue; // queued indefinitely, or never queued statically
        }
        let mut requeues = false;
        walk(&event.body, &mut |node| {
            requeues |= queue_countdown(&lens, node, name).is_some();
        });
        if requeues {
            continue; // a proper chain
        }
        findings.push(LintFinding {
            entity: name.clone(),
            message: format!(
                "event dispatches on and advances (:{prop} {entity}) across stages \
                 but is only queued with a finite countdown and never re-queues \
                 itself; under the one-shot queue contract it fires once, leaving \
                 later stages unreachable. Re-queue it in its advancing branches \
                 (e.g. (queue {name} 1)), or queue it indefinitely (queue {name})."
            ),
            severity: Severity::Warning,
        });
    }
    findings
}

// --- undeclared property reads and writes -----------------------------------

/// Capability flag to the state property it implies (mirrors the runtime's
/// `IMPLIED_PROPERTIES`).
const IMPLIED_PROPERTIES: [(&str, &str); 3] = [
    ("openable", "open"),
    ("wearable", "worn"),
    ("lightable", "lit"),
];

/// Python truthiness of a property value as the loader lowers it. A
/// non-empty list (even a quoted one) and every map are truthy.
fn truthy(lens: &Lens<'_>, value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Bool(b) => *b,
        ExprKind::Int(n) => *n != 0,
        ExprKind::Str(s) => !s.is_empty(),
        ExprKind::List(items) => !items.is_empty(),
        ExprKind::Symbol(n) => !lens.names.resolve(*n).eq_ignore_ascii_case("nil"),
        ExprKind::Keyword(_) | ExprKind::Map(_) => true,
    }
}

/// The properties `entity` declares: `description`, `location`, its own
/// properties and flags, and the state property each capability flag
/// implies. `None` for an entity the world does not define.
fn declared_properties(
    world: &GrueWorld,
    lens: &Lens<'_>,
    entity: &str,
) -> Option<HashSet<String>> {
    let (properties, flags): (&Properties, &[String]) = match world.objects.get(entity) {
        Some(obj) => (&obj.properties, &obj.flags),
        None => {
            let room = world.rooms.get(entity)?;
            (&room.properties, &room.flags)
        }
    };
    let mut declared: HashSet<String> = ["description", "location"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    declared.extend(properties.keys().cloned());
    declared.extend(flags.iter().cloned());
    for (capability, state) in IMPLIED_PROPERTIES {
        let on = flags.iter().any(|f| f == capability)
            || properties.get(capability).is_some_and(|v| truthy(lens, v));
        if on {
            declared.insert(state.to_owned());
        }
    }
    Some(declared)
}

/// The entity a property access targets, if statically resolvable: a literal
/// `@x`, or `?self` when the owning entity is known. Otherwise `None`
/// (`?actor`, a computed target): not verifiable, so skipped.
fn resolve_target<'a>(lens: &Lens<'a>, target: &Expr, owner: Option<&'a str>) -> Option<&'a str> {
    let ExprKind::Symbol(n) = target.kind else {
        return None;
    };
    let name = lens.names.resolve(n);
    if name.starts_with('@') {
        Some(name)
    } else if matches!(name, "?self" | "self") {
        owner
    } else {
        None
    }
}

/// Which accesses [`undeclared_accesses`] looks for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Write,
    Read,
}

fn undeclared_accesses(world: &GrueWorld, access: Access) -> Vec<LintFinding> {
    let lens = Lens {
        names: &world.names,
    };
    let mut findings = Vec::new();
    let mut declared_cache: HashMap<&str, Option<HashSet<String>>> = HashMap::new();
    let mut seen: HashSet<(&str, &str)> = HashSet::new();

    for (owner, body) in owned_bodies(world) {
        walk(body, &mut |node| {
            let items = items_of(node);
            let (target, prop) = match access {
                Access::Write => {
                    if items.len() < 3 || !matches!(lens.head(node), Some("set" | "inc" | "dec")) {
                        return;
                    }
                    let Some(prop) = lens.key_name(&items[2]) else {
                        return;
                    };
                    (&items[1], prop)
                }
                Access::Read => {
                    // A keyword read with no default: `(:prop target)`.
                    if items.len() != 2 {
                        return;
                    }
                    let ExprKind::Keyword(prop) = items[0].kind else {
                        return;
                    };
                    (&items[1], lens.names.resolve(prop))
                }
            };
            let Some(entity) = resolve_target(&lens, target, owner) else {
                return;
            };
            let declared = declared_cache
                .entry(entity)
                .or_insert_with(|| declared_properties(world, &lens, entity));
            let Some(declared) = declared else {
                return; // unknown entity target: can't verify
            };
            if declared.contains(prop) || !seen.insert((entity, prop)) {
                return;
            }
            let message = match access {
                Access::Write => format!(
                    "writes undeclared property (:{prop} {entity}); this raises \
                     'Undeclared property write' at runtime whenever that path \
                     executes. Declare :{prop} in the entity's :properties (with a \
                     default value)."
                ),
                Access::Read => format!(
                    "reads undeclared property (:{prop} {entity}); this raises \
                     'undeclared-property' at runtime whenever that path \
                     executes. Declare :{prop} in the entity's :properties, or \
                     give a default: (:{prop} {entity} default)."
                ),
            };
            findings.push(LintFinding {
                entity: entity.to_owned(),
                message,
                severity: Severity::Error,
            });
        });
    }
    findings
}

/// Flags `set`/`inc`/`dec` of a property the target entity never declares.
///
/// Grue is strict: writing an undeclared property raises at runtime, but only
/// when that path executes, so a write in a cold branch survives a green test
/// suite. Only targets that resolve statically are checked: a literal
/// `@entity`, or `?self` inside that entity's own behaviors. Writes to
/// `?actor` or computed targets are skipped.
#[must_use]
pub fn lint_property_writes(world: &GrueWorld) -> Vec<LintFinding> {
    undeclared_accesses(world, Access::Write)
}

/// Flags `(:prop TARGET)` reads of a property the target never declares.
///
/// Reading an undeclared property without a default raises
/// `undeclared-property` (`docs/grue-semantics.md` section 5), but only when
/// the path executes. Give a default, `(:prop TARGET default)`, or declare the
/// property. Like [`lint_property_writes`] this checks only statically
/// resolvable targets, where the error is certain.
#[must_use]
pub fn lint_property_reads(world: &GrueWorld) -> Vec<LintFinding> {
    undeclared_accesses(world, Access::Read)
}

// --- unknown entities -----------------------------------------------------------

/// Calls `f(@name, quoted)` for every entity literal under `node`; `quoted`
/// is true under `quote`/`quasiquote`, where the entity is data and not an
/// evaluated reference.
fn entity_refs<'a>(lens: &Lens<'a>, node: &Expr, quoted: bool, f: &mut impl FnMut(&'a str, bool)) {
    match &node.kind {
        ExprKind::Symbol(n) => {
            let name = lens.names.resolve(*n);
            if name.starts_with('@') {
                f(name, quoted);
            }
        }
        ExprKind::List(items) => {
            let in_quote = quoted || matches!(lens.head(node), Some("quote" | "quasiquote"));
            for item in items {
                entity_refs(lens, item, in_quote, f);
            }
        }
        ExprKind::Map(pairs) => {
            for (k, v) in pairs {
                entity_refs(lens, k, quoted, f);
                entity_refs(lens, v, quoted, f);
            }
        }
        _ => {}
    }
}

/// Flags `@name` references to an entity the world does not define.
///
/// An evaluated `@name` the world lacks is an `unknown-entity` error at
/// runtime (`docs/grue-semantics.md` section 2), but only when that path
/// runs. This reports them all statically: an error where the reference is
/// evaluated, a warning where it sits in quoted data (an entity list that
/// code may use later). The known entities are the world's rooms, objects and
/// events plus the engine's own (`@movement`). One finding per owner and name.
#[must_use]
pub fn lint_entity_refs(world: &GrueWorld) -> Vec<LintFinding> {
    let lens = Lens {
        names: &world.names,
    };
    let known = |name: &str| {
        world.rooms.contains_key(name)
            || world.objects.contains_key(name)
            || name
                .strip_prefix('@')
                .is_some_and(|event| world.events.contains_key(event))
            || ENGINE_ENTITIES.contains(&name)
    };
    let mut bodies: Vec<(String, &Expr)> = owned_bodies(world)
        .into_iter()
        .map(|(owner, body)| (owner.unwrap_or("<world>").to_owned(), body))
        .collect();
    bodies.extend(
        world
            .constants
            .iter()
            .map(|(name, expr)| (format!("def {name}"), expr)),
    );

    let mut findings = Vec::new();
    let mut seen: HashSet<(String, &str)> = HashSet::new();
    for (owner, body) in &bodies {
        entity_refs(&lens, body, false, &mut |name, quoted| {
            if known(name) || !seen.insert((owner.clone(), name)) {
                return;
            }
            let where_ = if quoted {
                "quoted data"
            } else {
                "an evaluated reference"
            };
            let advice = if quoted {
                "define it, or fix the name."
            } else {
                "this raises 'unknown-entity' at runtime whenever that path \
                 executes. Define it, or fix the name."
            };
            findings.push(LintFinding {
                entity: owner.clone(),
                message: format!("refers to unknown entity {name} ({where_}); {advice}"),
                severity: if quoted {
                    Severity::Warning
                } else {
                    Severity::Error
                },
            });
        });
    }
    findings
}
