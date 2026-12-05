//! `frotz requires`: the static dependency tree for a goal, as text. A port of
//! `cmd_requires` and its constraint-expression parser in `src/frotz/cli.py`.
//!
//! [`requires`] returns exactly what the command writes to stdout and stderr and
//! the exit status it returns, for the options the command takes; the CLI crate
//! will only parse arguments and load the game.
//!
//! A goal is Grue syntax or shorthand (see [`parse_constraint_expr`]):
//!
//! | Goal | Meaning |
//! |------|---------|
//! | `@key@player` | `(= (:location @key) @player)` |
//! | `@door:locked=false` | `(= (:locked @door) false)` |
//! | `@frob:count>=2` | `(>= (:count @frob) 2)` |
//! | `queue:tick=true` | the event `tick` is queued |
//! | `(not (= (:location @axe) @player))` | `@axe:location != @player` |
//!
//! ```
//! use frotz_analysis::{RequiresOptions, analyze_effects, requires};
//!
//! let world = grue::parse_sources(&[(
//!     "demo.grue",
//!     "(world :name \"Demo\" :player @player)
//!      (room @hall :description \"A hall.\")
//!      (object @player :location @hall)
//!      (object @key :location @hall :properties (:takeable true))",
//! )])
//! .unwrap();
//! let effects = analyze_effects(&world);
//! let options = RequiresOptions {
//!     to: Some("@key@player".to_owned()),
//!     ..RequiresOptions::default()
//! };
//! let out = requires(&world, "demo.grue", &effects, &options);
//! assert_eq!(out.status, 0);
//! assert!(out.stdout.contains("via runtime:take"));
//! assert!(out.stdout.ends_with("Satisfiable from initial state: YES\n"));
//! ```

use std::collections::HashSet;
use std::fmt::Write;

use grue::GrueWorld;
use grue_syntax::{Expr, ExprKind, Interner, ParseError, Span, parse};

use crate::backward::{
    BackwardAnalyzer, Constraint, ConstraintNode, ConstraintTree, Op, build_victory_constraints,
};
use crate::effects::{EffectAnalysis, StateRef, Val};
use crate::pystr::{py_repr_str, py_str};

/// The options of `frotz requires`.
#[derive(Clone, Debug)]
pub struct RequiresOptions {
    /// `--to`: the goal, in Grue syntax or shorthand.
    pub to: Option<String>,
    /// `--victory`: use the game's victory condition as the goal.
    pub victory: bool,
    /// `--max-depth`: how deep to expand a `--to` goal. A victory goal always
    /// uses [`crate::DEFAULT_MAX_DEPTH`].
    pub max_depth: usize,
    /// `-q`: leave out the `Game:` and `Target:` header.
    pub quiet: bool,
}

impl Default for RequiresOptions {
    fn default() -> Self {
        Self {
            to: None,
            victory: false,
            max_depth: 12,
            quiet: false,
        }
    }
}

/// What `frotz requires` writes and returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequiresOutput {
    /// Standard output.
    pub stdout: String,
    /// Standard error.
    pub stderr: String,
    /// The exit status.
    pub status: i32,
}

/// Runs `frotz requires` on a loaded game. `label` stands in for the world's
/// name when it has none (the path given on the command line); `effects` is
/// `analyze_effects(world)`.
#[must_use]
pub fn requires(
    world: &GrueWorld,
    label: &str,
    effects: &EffectAnalysis,
    options: &RequiresOptions,
) -> RequiresOutput {
    let mut out = String::new();
    let fail = |stdout: String, message: String| RequiresOutput {
        stdout,
        stderr: format!("{message}\n"),
        status: 1,
    };
    let name = if world.name.is_empty() {
        label
    } else {
        &world.name
    };
    let analyzer = BackwardAnalyzer::new(world, effects);
    let initial = analyzer.initial_state();

    if options.victory {
        if world.victory.is_none() {
            return fail(
                out,
                "Error: game declares no (victory ...) condition".into(),
            );
        }
        let trees = build_victory_constraints(world, effects);
        if !options.quiet {
            let _ = write!(out, "Game: {name}\nTarget: victory\n\n");
        }
        for tree in &trees {
            render_requires_tree(&mut out, tree);
            out.push('\n');
        }
        let satisfiable = trees.iter().all(|t| t.is_satisfiable(initial));
        let _ = writeln!(
            out,
            "Satisfiable from initial state: {}",
            yes_no(satisfiable)
        );
        return RequiresOutput {
            stdout: out,
            stderr: String::new(),
            status: 0,
        };
    }

    let Some(goal) = options.to.as_deref().filter(|g| !g.is_empty()) else {
        return fail(out, "Error: provide a --to target or --victory".into());
    };
    let constraints = match parse_constraint_expr(goal) {
        Ok(constraints) => constraints,
        Err(e) => return fail(out, format!("Error parsing --to constraint: {e}")),
    };
    if !options.quiet {
        let _ = write!(out, "Game: {name}\nTarget: {goal}\n\n");
    }
    let mut analyzer = analyzer;
    let mut all_satisfiable = true;
    for constraint in constraints {
        let tree = analyzer.build_tree(constraint, options.max_depth);
        render_requires_tree(&mut out, &tree);
        if !tree.is_satisfiable(analyzer.initial_state()) {
            all_satisfiable = false;
        }
        out.push('\n');
    }
    let _ = writeln!(
        out,
        "Satisfiable from initial state: {}",
        yes_no(all_satisfiable)
    );
    RequiresOutput {
        stdout: out,
        stderr: String::new(),
        status: 0,
    }
}

fn yes_no(b: bool) -> &'static str {
    if b { "YES" } else { "NO" }
}

/// Writes a backward constraint node as an indented dependency tree.
///
/// Each node is a constraint that must hold; beneath it are the alternative
/// achievers (ways to make it true) and, under each, the preconditions they
/// need, recursively. A leaf says why it ends: already true, unachievable, no
/// achiever, or a cycle back to a constraint on the current path.
fn render_requires_tree(out: &mut String, tree: &ConstraintTree) {
    render_node(out, tree, tree.root(), 0, &HashSet::new());
}

fn render_node(
    out: &mut String,
    tree: &ConstraintTree,
    node: &ConstraintNode,
    indent: usize,
    on_path: &HashSet<Constraint>,
) {
    let pad = "  ".repeat(indent);
    let c = &node.constraint;
    if node.is_initial {
        let _ = writeln!(out, "{pad}{c}  [already true initially]");
        return;
    }
    if node.is_constant {
        let _ = writeln!(out, "{pad}{c}  [UNACHIEVABLE — nothing can set this]");
        return;
    }
    if node.achievers.is_empty() {
        let _ = writeln!(out, "{pad}{c}  [no achiever found]");
        return;
    }
    // A precondition that reappears on the current path is a cycle.
    if on_path.contains(c) {
        let _ = writeln!(out, "{pad}{c}  [↺ cycle]");
        return;
    }
    let mut on_path = on_path.clone();
    on_path.insert(c.clone());

    let _ = writeln!(out, "{pad}{c}");
    for achiever in &node.achievers {
        let _ = writeln!(out, "{pad}  via {}", achiever.behavior);
        if achiever.preconditions.is_empty() {
            let _ = writeln!(out, "{pad}    (no preconditions)");
            continue;
        }
        for precond in &achiever.preconditions {
            match tree.child_of(node, precond) {
                Some(child) => render_node(out, tree, child, indent + 2, &on_path),
                None => {
                    let _ = writeln!(out, "{pad}    {precond}  [?]");
                }
            }
        }
    }
}

// --- the goal parser ---------------------------------------------------------

/// The constraints a goal expression stands for: shorthand (`@obj@room`,
/// `@obj:prop>=value`, `queue:event=true`) or an s-expression of `=`, `!=`,
/// `>=`, `<=`, `>`, `<` over `(:location @obj)` / `(:prop @obj)` accessors,
/// with `not` (which flips `=` and `!=`) and `and`.
///
/// # Errors
/// The message `cli.py` raises: `Cannot parse constraint: '<goal>': <reason>`,
/// with the reason's wording (and Python's `repr` of any form it quotes).
pub fn parse_constraint_expr(goal: &str) -> Result<Vec<Constraint>, String> {
    let goal = goal.trim();
    if let Some(constraint) = parse_shorthand(goal) {
        return Ok(vec![constraint]);
    }
    let mut names = Interner::new();
    let wrap = |reason: String| format!("Cannot parse constraint: {}: {reason}", py_repr_str(goal));
    let expr = parse(goal, &mut names).map_err(|e| wrap(parse_error_text(&e, goal)))?;
    parse_sexpr_constraint(&expr, &names).map_err(wrap)
}

/// `SExprError`'s text: the message and where it happened, in Python's wording.
///
/// The Rust reader reports the same errors with different words, and for an
/// unterminated string at the start of the string where Python says where the
/// input ends. They are translated here, for the messages a goal can reach:
///
/// | Rust | Python |
/// |------|--------|
/// | `Unexpected token: ')'` | `Unexpected token: TokenType.RPAREN`, or `Unexpected ')' inside a map` |
/// | `Unexpected token: '}'` | `Unexpected '}'` |
/// | `Unterminated string` (at its start) | the same, at the end of the input |
/// | `Integer out of range` | `Integer literal out of 64-bit range: <text>` |
/// | `Map literal needs an even number of forms (key value pairs)` | `... (key value ...), got <n>` |
fn parse_error_text(e: &ParseError, source: &str) -> String {
    let start = e.span.start_line_col(source);
    let (message, at) = match e.message.as_str() {
        "Unexpected token: ')'" if innermost_open(source, e.span.start) == Some('{') => {
            ("Unexpected ')' inside a map".to_owned(), start)
        }
        "Unexpected token: ')'" => ("Unexpected token: TokenType.RPAREN".to_owned(), start),
        "Unexpected token: '}'" => ("Unexpected '}'".to_owned(), start),
        "Unterminated string" => (
            e.message.clone(),
            Span::new(source.len(), source.len()).start_line_col(source),
        ),
        "Integer out of range" => (
            format!(
                "Integer literal out of 64-bit range: {}",
                e.span.text(source)
            ),
            start,
        ),
        "Map literal needs an even number of forms (key value pairs)" => {
            let map = e.span.text(source);
            let inner = map.strip_prefix('{').unwrap_or(map);
            let inner = inner.strip_suffix('}').unwrap_or(inner);
            let forms = grue_syntax::parse_all(inner, &mut Interner::new()).map_or(0, |f| f.len());
            (
                format!("Map literal needs an even number of forms (key value ...), got {forms}"),
                start,
            )
        }
        other => (other.to_owned(), start),
    };
    format!("{message} at line {}, col {}", at.line, at.col)
}

/// The innermost `(` or `{` still open just before byte `upto` of `source`,
/// skipping strings and comments.
fn innermost_open(source: &str, upto: usize) -> Option<char> {
    let mut open = Vec::new();
    let mut chars = source[..upto].chars();
    while let Some(c) = chars.next() {
        match c {
            '(' | '{' => open.push(c),
            ')' | '}' => {
                open.pop();
            }
            '"' => {
                while let Some(s) = chars.next() {
                    match s {
                        '\\' => {
                            chars.next();
                        }
                        '"' => break,
                        _ => {}
                    }
                }
            }
            ';' => {
                for s in chars.by_ref() {
                    if s == '\n' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    open.last().copied()
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| is_word(c) || c == '-')
}

/// `@obj@room`, `@obj:prop OP value` or `queue:event=true|false`.
fn parse_shorthand(goal: &str) -> Option<Constraint> {
    // @obj@room: a location.
    if let Some(rest) = goal.strip_prefix('@')
        && let Some((obj, room)) = rest.split_once('@')
        && is_name(obj)
        && is_name(room)
    {
        return Some(Constraint::new(
            StateRef::location(&format!("@{obj}")),
            Op::Eq,
            Val::Str(format!("@{room}")),
        ));
    }
    // @obj:prop>=value: a property comparison.
    if let Some(rest) = goal.strip_prefix('@')
        && let Some((obj, rest)) = rest.split_once(':')
        && is_name(obj)
    {
        let prop_len = rest
            .find(|c: char| !(is_word(c) || c == '-'))
            .unwrap_or(rest.len());
        let (prop, after) = rest.split_at(prop_len);
        if !prop.is_empty() {
            for op in [">=", "<=", "!=", "="] {
                if let Some(value) = after.strip_prefix(op)
                    && !value.is_empty()
                    && !value.contains('\n')
                {
                    return Some(Constraint::new(
                        StateRef::property(&format!("@{obj}"), prop),
                        Op::from_name(op).expect("a comparison operator"),
                        parse_value(value),
                    ));
                }
            }
        }
    }
    // queue:event=true: an event's queue state.
    if goal
        .get(..6)
        .is_some_and(|p| p.eq_ignore_ascii_case("queue:"))
        && let Some((event, value)) = goal[6..].rsplit_once('=')
        && is_name(event)
        && matches!(value.to_lowercase().as_str(), "true" | "false")
    {
        return Some(Constraint::new(
            StateRef::queue(event),
            Op::Eq,
            Val::Bool(value.eq_ignore_ascii_case("true")),
        ));
    }
    None
}

/// A shorthand value: a boolean, `nil`/`none`/`null`, an integer, or text.
fn parse_value(text: &str) -> Val {
    let text = text.trim();
    match text.to_lowercase().as_str() {
        "true" => return Val::Bool(true),
        "false" => return Val::Bool(false),
        "nil" | "none" | "null" => return Val::Nil,
        _ => {}
    }
    match python_int(text) {
        Some(n) => Val::Int(n),
        None => Val::str(text),
    }
}

/// Python's `int(text)` for ASCII text: an optional sign and digits, with single
/// underscores between digits.
fn python_int(text: &str) -> Option<i64> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let valid = !digits.is_empty()
        && !digits.starts_with('_')
        && !digits.ends_with('_')
        && !digits.contains("__")
        && digits.chars().all(|c| c.is_ascii_digit() || c == '_');
    if !valid {
        return None;
    }
    let cleaned: String = text.chars().filter(|&c| c != '_').collect();
    cleaned.parse().ok()
}

type Parsed<T> = Result<T, String>;

fn parse_sexpr_constraint(expr: &Expr, names: &Interner) -> Parsed<Vec<Constraint>> {
    let ExprKind::List(items) = &expr.kind else {
        return Err(format!(
            "Expected s-expression, got: {}",
            py_str(expr, names)
        ));
    };
    if items.len() < 2 {
        return Err(format!(
            "Expected s-expression, got: {}",
            py_str(expr, names)
        ));
    }
    let ExprKind::Symbol(head) = items[0].kind else {
        return Err(format!(
            "Expected symbol, got: {}",
            py_str(&items[0], names)
        ));
    };
    let op_name = names.resolve(head);

    match op_name {
        // (not X): flip the operator.
        "not" => {
            let inner = parse_sexpr_constraint(&items[1], names)?;
            Ok(inner
                .into_iter()
                .map(|c| Constraint::new(c.state, c.op.negated(), c.value))
                .collect())
        }
        "and" => {
            let mut all = Vec::new();
            for item in &items[1..] {
                all.extend(parse_sexpr_constraint(item, names)?);
            }
            Ok(all)
        }
        _ => {
            let Some(op) = Op::from_name(op_name) else {
                return Err(format!("Unknown constraint operator: {op_name}"));
            };
            if items.len() != 3 {
                return Err(format!("Comparison needs 2 args: {}", py_str(expr, names)));
            }
            let state = parse_state_accessor(&items[1], names)?;
            let value = parse_sexpr_value(&items[2], names)?;
            Ok(vec![Constraint::new(state, op, value)])
        }
    }
}

/// `(:location @obj)` or `(:prop @obj name)` or `(:name @obj)`.
fn parse_state_accessor(expr: &Expr, names: &Interner) -> Parsed<StateRef> {
    let ExprKind::List(items) = &expr.kind else {
        return Err(format!("Expected accessor, got: {}", py_str(expr, names)));
    };
    if items.len() < 2 {
        return Err(format!("Expected accessor, got: {}", py_str(expr, names)));
    }
    let kw = match items[0].kind {
        ExprKind::Keyword(n) => names.resolve(n),
        _ => {
            return Err(format!(
                "Expected keyword accessor, got: {}",
                py_str(&items[0], names)
            ));
        }
    };
    match kw {
        "location" => Ok(StateRef::location(&parse_object_ref(&items[1], names)?)),
        "prop" | "property" => {
            if items.len() < 3 {
                return Err(":prop needs object and property name".to_owned());
            }
            let object = parse_object_ref(&items[1], names)?;
            let property = match &items[2].kind {
                ExprKind::Symbol(n) | ExprKind::Keyword(n) => names.resolve(*n).to_owned(),
                ExprKind::Str(s) => s.clone(),
                _ => {
                    return Err(format!(
                        "Expected symbol, got: {}",
                        py_str(&items[2], names)
                    ));
                }
            };
            Ok(StateRef::property(&object, &property))
        }
        // (:count @obj) and any other `(:prop @obj)`: that property.
        other => Ok(StateRef::property(
            &parse_object_ref(&items[1], names)?,
            other,
        )),
    }
}

/// `@obj`, or a bare symbol `obj` taken as `@obj`.
fn parse_object_ref(expr: &Expr, names: &Interner) -> Parsed<String> {
    match expr.kind {
        ExprKind::Symbol(n) => {
            let name = names.resolve(n);
            Ok(if name.starts_with('@') {
                name.to_owned()
            } else {
                format!("@{name}")
            })
        }
        _ => Err(format!(
            "Expected object reference, got: {}",
            py_str(expr, names)
        )),
    }
}

fn parse_sexpr_value(expr: &Expr, names: &Interner) -> Parsed<Val> {
    match &expr.kind {
        ExprKind::Symbol(n) => Ok(match names.resolve(*n) {
            "true" => Val::Bool(true),
            "false" => Val::Bool(false),
            "nil" | "none" => Val::Nil,
            other => Val::str(other),
        }),
        ExprKind::Bool(b) => Ok(Val::Bool(*b)),
        ExprKind::Int(n) => Ok(Val::Int(*n)),
        ExprKind::Str(s) => Ok(Val::Str(s.clone())),
        ExprKind::Keyword(_) | ExprKind::List(_) | ExprKind::Map(_) => {
            Err(format!("Cannot parse value: {}", py_str(expr, names)))
        }
    }
}
