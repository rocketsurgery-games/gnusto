//! The partial evaluator: a port of `src/grue/reduce.py`.
//!
//! [`Reducer`] rewrites a Grue expression without running it. It inlines calls
//! to the world's `defn` functions, substitutes `(def ...)` constants, and folds
//! `if`, `cond`, `and`, `or`, `not` and `=` wherever a test is statically
//! known, so state dependencies (property reads, location checks) are left
//! visible for the effect analyzer that runs on the result.
//!
//! ```
//! use grue_analysis::reduce_expr;
//!
//! let mut world = grue::parse_sources(&[(
//!     "demo.grue",
//!     "(defn next-loc (loc west)
//!        (cond (?west (cond ((= ?loc @b) @a) (true @z))) (true @q)))",
//! )])
//! .unwrap();
//! let expr = grue_syntax::parse("(next-loc @b true)", &mut world.names).unwrap();
//! let reduced = reduce_expr(&world, &expr, 10);
//! assert_eq!(reduced.text(), "@a");
//! assert_eq!(reduced.stats.functions_inlined, 1);
//! ```
//!
//! # Faithful to Python, quirks included
//!
//! The output feeds frotz's effect analysis, which was built against Python's
//! results, so this port reproduces them exactly, including behavior that looks
//! accidental:
//!
//! - Parameters are bound under the name as written in the `defn` list, while a
//!   `?x` reference looks up `x`. A game's `(defn f (?x) ...)` therefore binds
//!   `?x`, which no reference ever finds, and its calls inline with the
//!   parameters left as free variables. (Python's tests use plain `(x)`
//!   parameters.)
//! - An inlined body also sees the caller's bindings.
//! - An `if` whose else branch is `false`, `0`, `""` or `()` is treated as having
//!   no else branch, as Python truthiness does.
//! - Static `=` follows Python's `==`, in which `1` equals `true`.
//! - `fn` keeps only its first body form, and `cond` clauses only their first
//!   result form.
//! - Constants substitute as written (unevaluated, not reduced further).

use std::collections::{HashMap, HashSet};

use grue::GrueWorld;
use grue_syntax::{Expr, ExprKind, Interner, Name, Span, to_string};

/// Counters for one [`Reducer`]'s work, accumulated over every
/// [`Reducer::reduce`] call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReductionStats {
    /// Calls to world functions that were replaced by their body.
    pub functions_inlined: usize,
    /// Conditionals, connectives and equalities decided statically.
    pub conditionals_simplified: usize,
    /// References to `(def ...)` constants that were substituted.
    pub constants_propagated: usize,
    /// Recursive calls left as calls because the depth limit was reached.
    pub recursion_limits_hit: usize,
}

/// The default inline depth limit, as in Python.
pub const DEFAULT_MAX_INLINE_DEPTH: usize = 10;

/// A partial evaluator over a [`GrueWorld`]'s functions and constants.
///
/// Expressions must have been read with the world's interner (`world.names`),
/// as every body in the world was. The reducer interns the few names it
/// creates (`nil`, `if`, ...) in a private copy of that interner, so results
/// are printed with [`Reducer::names`] or [`Reducer::to_string`].
pub struct Reducer<'w> {
    world: &'w GrueWorld,
    names: Interner,
    syms: Syms,
    max_inline_depth: usize,
    stats: ReductionStats,
    inline_stack: Vec<&'w str>,
}

/// Names the reducer constructs.
struct Syms {
    nil: Name,
    if_: Name,
    cond: Name,
    and: Name,
    or: Name,
    not: Name,
    eq: Name,
    let_: Name,
    fn_: Name,
    do_: Name,
    quasiquote: Name,
}

/// Parameter and `let` bindings, keyed by name without any leading `?`.
type Bindings = HashMap<String, Expr>;

impl<'w> Reducer<'w> {
    /// A reducer over `world` with the default inline depth limit.
    #[must_use]
    pub fn new(world: &'w GrueWorld) -> Self {
        let mut names = world.names.clone();
        let syms = Syms {
            nil: names.intern("nil"),
            if_: names.intern("if"),
            cond: names.intern("cond"),
            and: names.intern("and"),
            or: names.intern("or"),
            not: names.intern("not"),
            eq: names.intern("="),
            let_: names.intern("let"),
            fn_: names.intern("fn"),
            do_: names.intern("do"),
            quasiquote: names.intern("quasiquote"),
        };
        Self {
            world,
            names,
            syms,
            max_inline_depth: DEFAULT_MAX_INLINE_DEPTH,
            stats: ReductionStats::default(),
            inline_stack: Vec::new(),
        }
    }

    /// Sets how many times one function may be inlined inside itself.
    ///
    /// Recursion is cut off after two nested inlines of the same function
    /// regardless, so the limit only matters when set below 2.
    #[must_use]
    pub fn with_max_inline_depth(mut self, depth: usize) -> Self {
        self.max_inline_depth = depth;
        self
    }

    /// Reduces `expr` as far as possible. The result is equivalent to `expr`
    /// under any bindings of its free variables.
    pub fn reduce(&mut self, expr: &Expr) -> Expr {
        self.inline_stack.clear();
        self.go(expr, &Bindings::new())
    }

    /// What this reducer has done so far.
    #[must_use]
    pub fn stats(&self) -> &ReductionStats {
        &self.stats
    }

    /// The interner that resolves names in reduced expressions: the world's,
    /// plus the names the reducer added.
    #[must_use]
    pub fn names(&self) -> &Interner {
        &self.names
    }

    /// `expr` printed as source text.
    #[must_use]
    pub fn to_string(&self, expr: &Expr) -> String {
        to_string(expr, &self.names)
    }

    fn go(&mut self, expr: &Expr, b: &Bindings) -> Expr {
        // Expressions can nest deeply; grow the stack rather than overflow it.
        stacker::maybe_grow(64 * 1024, 1024 * 1024, || self.go_inner(expr, b))
    }

    fn go_inner(&mut self, expr: &Expr, b: &Bindings) -> Expr {
        match &expr.kind {
            ExprKind::Symbol(name) => self.symbol(expr, *name, b),
            ExprKind::Keyword(_) | ExprKind::Str(_) | ExprKind::Int(_) | ExprKind::Bool(_) => {
                expr.clone()
            }
            ExprKind::Map(pairs) => {
                let pairs = pairs
                    .iter()
                    .map(|(k, v)| {
                        let k = self.go(k, b);
                        (k, self.go(v, b))
                    })
                    .collect();
                mk(ExprKind::Map(pairs), expr.span)
            }
            ExprKind::List(items) if items.is_empty() => expr.clone(),
            ExprKind::List(items) => self.list(expr, items, b),
        }
    }

    fn symbol(&mut self, expr: &Expr, name: Name, b: &Bindings) -> Expr {
        let text = self.names.resolve(name);
        if let Some(bound) = b.get(strip_q(text)) {
            return bound.clone();
        }
        if let Some(value) = self.world.constants.get(text) {
            self.stats.constants_propagated += 1;
            return value.clone();
        }
        expr.clone()
    }

    fn all(&mut self, items: &[Expr], b: &Bindings) -> Vec<Expr> {
        items.iter().map(|item| self.go(item, b)).collect()
    }

    fn list(&mut self, expr: &Expr, items: &[Expr], b: &Bindings) -> Expr {
        let ExprKind::Symbol(head) = items[0].kind else {
            return mk(ExprKind::List(self.all(items, b)), expr.span);
        };
        let name = self.names.resolve(head).to_owned();
        match name.as_str() {
            "if" => self.if_(expr, items, b),
            "cond" => self.cond(expr, items, b),
            "and" => self.and_or(expr, items, b, true),
            "or" => self.and_or(expr, items, b, false),
            "not" => self.not(expr, items, b),
            "let" => self.let_(expr, items, b),
            "fn" => self.fn_(expr, items, b),
            "quote" => expr.clone(),
            "quasiquote" => self.quasiquote(expr, items, b),
            "=" => self.equality(expr, items, b),
            _ => {
                let world = self.world;
                if let Some((key, _)) = world.functions.get_key_value(&name) {
                    self.call(key, expr, items, b)
                } else {
                    mk(ExprKind::List(self.all(items, b)), expr.span)
                }
            }
        }
    }

    fn if_(&mut self, expr: &Expr, items: &[Expr], b: &Bindings) -> Expr {
        if items.len() < 3 {
            return expr.clone();
        }
        let cond = self.go(&items[1], b);
        // Python tests the else form for truthiness, so a falsy literal
        // (`false`, `0`, `""`, `()`) counts as no else branch.
        let else_expr = items.get(3).filter(|e| py_truthy(e));
        if let ExprKind::Bool(value) = cond.kind {
            self.stats.conditionals_simplified += 1;
            return if value {
                self.go(&items[2], b)
            } else if let Some(else_expr) = else_expr {
                self.go(else_expr, b)
            } else {
                self.nil(expr.span)
            };
        }
        let mut out = vec![sym(self.syms.if_, expr.span), cond, self.go(&items[2], b)];
        if let Some(else_expr) = else_expr {
            out.push(self.go(else_expr, b));
        }
        mk(ExprKind::List(out), expr.span)
    }

    /// `(cond (test result) ...)`. With unknown tests the structure is kept so
    /// the analysis sees which results go with which tests; only clauses whose
    /// test is a known constant are dropped, or end the `cond` when they come
    /// first or are known true.
    fn cond(&mut self, expr: &Expr, items: &[Expr], b: &Bindings) -> Expr {
        let mut clauses: Vec<Expr> = Vec::new();
        for clause in &items[1..] {
            let ExprKind::List(parts) = &clause.kind else {
                clauses.push(clause.clone());
                continue;
            };
            if parts.len() < 2 {
                clauses.push(clause.clone());
                continue;
            }
            let test = self.go(&parts[0], b);
            if let ExprKind::Bool(value) = test.kind {
                if !value {
                    self.stats.conditionals_simplified += 1;
                    continue;
                }
                if clauses.is_empty() {
                    self.stats.conditionals_simplified += 1;
                    return self.go(&parts[1], b);
                }
                // Known true after unknown clauses: keep it as the catch-all.
                let result = self.go(&parts[1], b);
                clauses.push(mk(ExprKind::List(vec![test, result]), clause.span));
                break;
            }
            let result = self.go(&parts[1], b);
            clauses.push(mk(ExprKind::List(vec![test, result]), clause.span));
        }
        if clauses.is_empty() {
            return self.nil(expr.span);
        }
        let mut out = vec![sym(self.syms.cond, expr.span)];
        out.extend(clauses);
        mk(ExprKind::List(out), expr.span)
    }

    /// `(and ...)` when `is_and`, else `(or ...)`: drop the arguments that
    /// cannot decide the result and stop at one that does.
    fn and_or(&mut self, expr: &Expr, items: &[Expr], b: &Bindings, is_and: bool) -> Expr {
        let mut args = Vec::new();
        for arg in &items[1..] {
            let reduced = self.go(arg, b);
            if let ExprKind::Bool(value) = reduced.kind {
                self.stats.conditionals_simplified += 1;
                if value != is_and {
                    return reduced;
                }
                continue;
            }
            args.push(reduced);
        }
        match args.len() {
            0 => mk(ExprKind::Bool(is_and), expr.span),
            1 => args.remove(0),
            _ => {
                let head = if is_and { self.syms.and } else { self.syms.or };
                args.insert(0, sym(head, expr.span));
                mk(ExprKind::List(args), expr.span)
            }
        }
    }

    fn not(&mut self, expr: &Expr, items: &[Expr], b: &Bindings) -> Expr {
        if items.len() != 2 {
            return expr.clone();
        }
        let reduced = self.go(&items[1], b);
        if let ExprKind::Bool(value) = reduced.kind {
            self.stats.conditionals_simplified += 1;
            return mk(ExprKind::Bool(!value), expr.span);
        }
        mk(
            ExprKind::List(vec![sym(self.syms.not, expr.span), reduced]),
            expr.span,
        )
    }

    /// `(= a b)`: true for equal expressions, false for two different
    /// `@entity` symbols, and the comparison of two literals.
    fn equality(&mut self, expr: &Expr, items: &[Expr], b: &Bindings) -> Expr {
        if items.len() != 3 {
            return mk(ExprKind::List(self.all(items, b)), expr.span);
        }
        let left = self.go(&items[1], b);
        let right = self.go(&items[2], b);
        if py_eq(&left, &right) {
            self.stats.conditionals_simplified += 1;
            return mk(ExprKind::Bool(true), expr.span);
        }
        if self.is_entity(&left) && self.is_entity(&right) {
            self.stats.conditionals_simplified += 1;
            return mk(ExprKind::Bool(false), expr.span);
        }
        if is_primitive(&left) && is_primitive(&right) {
            // Both are literals and unequal.
            self.stats.conditionals_simplified += 1;
            return mk(ExprKind::Bool(false), expr.span);
        }
        mk(
            ExprKind::List(vec![sym(self.syms.eq, expr.span), left, right]),
            expr.span,
        )
    }

    fn is_entity(&self, expr: &Expr) -> bool {
        matches!(&expr.kind, ExprKind::Symbol(n) if self.names.resolve(*n).starts_with('@'))
    }

    /// `(let ((name value) ...) body ...)`: bindings are sequential and
    /// bodies see all of them. The `let` itself is kept, with reduced values.
    fn let_(&mut self, expr: &Expr, items: &[Expr], b: &Bindings) -> Expr {
        if items.len() < 3 {
            return expr.clone();
        }
        let ExprKind::List(binding_list) = &items[1].kind else {
            return expr.clone();
        };
        let mut scope = b.clone();
        for binding in binding_list {
            if let ExprKind::List(parts) = &binding.kind
                && parts.len() >= 2
                && let ExprKind::Symbol(name) = parts[0].kind
            {
                let key = strip_q(self.names.resolve(name)).to_owned();
                let value = self.go(&parts[1], &scope);
                scope.insert(key, value);
            }
        }
        let bodies = self.all(&items[2..], &scope);

        let rebuilt = binding_list
            .iter()
            .map(|binding| {
                if let ExprKind::List(parts) = &binding.kind
                    && parts.len() >= 2
                    && let Some(value) = self.binding_name(&parts[0]).and_then(|n| scope.get(&n))
                {
                    mk(
                        ExprKind::List(vec![parts[0].clone(), value.clone()]),
                        binding.span,
                    )
                } else {
                    binding.clone()
                }
            })
            .collect();
        let mut out = vec![
            sym(self.syms.let_, expr.span),
            mk(ExprKind::List(rebuilt), items[1].span),
        ];
        out.extend(bodies);
        mk(ExprKind::List(out), expr.span)
    }

    /// The scope key a `let` binding's name form stands for: a symbol without
    /// its `?`, or the text of a non-symbol form (which Python looks up too).
    fn binding_name(&self, name: &Expr) -> Option<String> {
        match &name.kind {
            ExprKind::Symbol(n) => Some(strip_q(self.names.resolve(*n)).to_owned()),
            ExprKind::Str(s) => Some(strip_q(s).to_owned()),
            ExprKind::Int(n) => Some(n.to_string()),
            _ => None,
        }
    }

    /// `(fn (params) body)`: reduces the body with the parameters unshadowed
    /// by outer bindings. Only the first body form is kept.
    fn fn_(&mut self, expr: &Expr, items: &[Expr], b: &Bindings) -> Expr {
        if items.len() < 3 {
            return expr.clone();
        }
        let mut params = HashSet::new();
        if let ExprKind::List(ps) = &items[1].kind {
            for p in ps {
                if let ExprKind::Symbol(name) = p.kind {
                    params.insert(strip_q(self.names.resolve(name)).to_owned());
                }
            }
        }
        let inner: Bindings = b
            .iter()
            .filter(|(k, _)| !params.contains(*k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        // Several body forms are an implicit `do` (Python wraps them first).
        let mut forms: Vec<Expr> = items[2..].iter().map(|e| self.go(e, &inner)).collect();
        let body = if forms.len() == 1 {
            forms.remove(0)
        } else {
            forms.insert(0, sym(self.syms.do_, expr.span));
            mk(ExprKind::List(forms), expr.span)
        };
        mk(
            ExprKind::List(vec![sym(self.syms.fn_, expr.span), items[1].clone(), body]),
            expr.span,
        )
    }

    /// `` `x ``: only the unquoted parts are reduced.
    fn quasiquote(&mut self, expr: &Expr, items: &[Expr], b: &Bindings) -> Expr {
        if items.len() != 2 {
            return expr.clone();
        }
        let inner = self.quasi(&items[1], b);
        mk(
            ExprKind::List(vec![sym(self.syms.quasiquote, expr.span), inner]),
            expr.span,
        )
    }

    fn quasi(&mut self, expr: &Expr, b: &Bindings) -> Expr {
        match &expr.kind {
            ExprKind::List(items) => {
                if items.len() >= 2
                    && let ExprKind::Symbol(head) = items[0].kind
                    && matches!(self.names.resolve(head), "unquote" | "unquote-splicing")
                {
                    let reduced = self.go(&items[1], b);
                    return mk(ExprKind::List(vec![items[0].clone(), reduced]), expr.span);
                }
                let items = items.iter().map(|item| self.quasi(item, b)).collect();
                mk(ExprKind::List(items), expr.span)
            }
            ExprKind::Map(pairs) => {
                let pairs = pairs
                    .iter()
                    .map(|(k, v)| {
                        let k = self.quasi(k, b);
                        (k, self.quasi(v, b))
                    })
                    .collect();
                mk(ExprKind::Map(pairs), expr.span)
            }
            _ => expr.clone(),
        }
    }

    /// Inlines a call to the world function `name`, or leaves the call (with
    /// reduced arguments) when it is already being inlined twice over.
    fn call(&mut self, name: &'w str, expr: &Expr, items: &[Expr], b: &Bindings) -> Expr {
        let world = self.world;
        let func = &world.functions[name];
        let depth = self.inline_stack.iter().filter(|n| **n == name).count();
        if depth >= self.max_inline_depth || depth >= 2 {
            self.stats.recursion_limits_hit += 1;
            let mut out = vec![items[0].clone()];
            out.extend(self.all(&items[1..], b));
            return mk(ExprKind::List(out), expr.span);
        }
        let args = &items[1..];
        let mut scope = b.clone();
        for (i, param) in func.params.iter().enumerate() {
            let value = match args.get(i) {
                Some(arg) => self.go(arg, b),
                None => self.nil(expr.span),
            };
            scope.insert(param.name.clone(), value);
        }
        self.inline_stack.push(name);
        self.stats.functions_inlined += 1;
        let result = self.go(&func.body, &scope);
        self.inline_stack.pop();
        result
    }

    fn nil(&self, span: Span) -> Expr {
        sym(self.syms.nil, span)
    }
}

/// The result of [`reduce_expr`]: the expression, its counters, and the
/// interner that resolves its names.
#[derive(Debug)]
pub struct Reduction {
    /// The reduced expression.
    pub expr: Expr,
    /// What the reduction did.
    pub stats: ReductionStats,
    /// Resolves the names in [`Reduction::expr`].
    pub names: Interner,
}

impl Reduction {
    /// The reduced expression as source text.
    #[must_use]
    pub fn text(&self) -> String {
        to_string(&self.expr, &self.names)
    }
}

/// Reduces one expression with a fresh [`Reducer`] limited to `max_depth`
/// inlines of a function inside itself (Python's `reduce_expr`).
#[must_use]
pub fn reduce_expr(world: &GrueWorld, expr: &Expr, max_depth: usize) -> Reduction {
    let mut reducer = Reducer::new(world).with_max_inline_depth(max_depth);
    let expr = reducer.reduce(expr);
    Reduction {
        expr,
        stats: reducer.stats,
        names: reducer.names,
    }
}

fn sym(name: Name, span: Span) -> Expr {
    mk(ExprKind::Symbol(name), span)
}

fn mk(kind: ExprKind, span: Span) -> Expr {
    Expr { kind, span }
}

fn strip_q(name: &str) -> &str {
    name.strip_prefix('?').unwrap_or(name)
}

fn is_primitive(expr: &Expr) -> bool {
    matches!(
        expr.kind,
        ExprKind::Str(_) | ExprKind::Int(_) | ExprKind::Bool(_)
    )
}

/// Python truthiness of a parsed form: `false`, `0`, `""` and the empty list
/// are falsy; every other node is truthy.
fn py_truthy(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Bool(b) => *b,
        ExprKind::Int(n) => *n != 0,
        ExprKind::Str(s) => !s.is_empty(),
        ExprKind::List(items) => !items.is_empty(),
        _ => true,
    }
}

/// Python's `==` on parsed forms (spans ignored), where `1 == true`.
fn py_eq(a: &Expr, b: &Expr) -> bool {
    match (&a.kind, &b.kind) {
        (ExprKind::Symbol(x), ExprKind::Symbol(y))
        | (ExprKind::Keyword(x), ExprKind::Keyword(y)) => x == y,
        (ExprKind::Str(x), ExprKind::Str(y)) => x == y,
        (ExprKind::Int(x), ExprKind::Int(y)) => x == y,
        (ExprKind::Bool(x), ExprKind::Bool(y)) => x == y,
        (ExprKind::Int(n), ExprKind::Bool(t)) | (ExprKind::Bool(t), ExprKind::Int(n)) => {
            *n == i64::from(*t)
        }
        (ExprKind::List(x), ExprKind::List(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| py_eq(p, q))
        }
        (ExprKind::Map(x), ExprKind::Map(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|((k1, v1), (k2, v2))| py_eq(k1, k2) && py_eq(v1, v2))
        }
        _ => false,
    }
}
