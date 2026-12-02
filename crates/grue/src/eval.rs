//! The evaluator: a port of `ExprEvaluator` in `src/grue/expr.py`, implementing
//! `docs/grue-semantics.md` sections 1-5 and 8.
//!
//! [`Interp`] evaluates [`Expr`] trees to [`Value`]s. Evaluation is pure: it
//! reads the world through [`WorldState`] and never changes it.
//!
//! # Names
//!
//! A bare symbol is a variable, resolved in this order (spec section 2): the
//! lexical environment, the action bindings and entity scope the runtime set
//! with [`Interp::bind`], the nine implicit action bindings (which read `nil`
//! when unset), then constants, functions and builtins. `?x` and `x` are
//! different names. `@name` is an entity literal and must exist in the world.
//! The same resolution applies to the head of a call, so a lexical variable
//! holding a function shadows a global function of the same name; the special
//! forms are not variables and cannot be shadowed.
//!
//! # Depth
//!
//! A call made while [`MAX_CALL_DEPTH`] calls are active is a
//! `recursion-limit` error. The native stack is never what stops a program:
//! every [`Interp::eval`] runs under [`stacker::maybe_grow`], so deep
//! evaluation moves onto heap-allocated stack segments instead of overflowing.

use std::rc::Rc;

use grue_syntax::{Expr, ExprKind, Interner, Name, Span, parse_all};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::builtins;
use crate::env::{self, Env};
use crate::error::{ErrorKind, GrueError, MAX_CALL_DEPTH, Result};
use crate::state::{EmptyWorld, WorldState};
use crate::value::{Closure, Function, Map, Value};
use crate::world::{DefKind, GrueWorld};

/// The implicit action bindings (spec section 2): each reads `nil` when the
/// action did not supply it.
pub const ACTION_BINDINGS: [&str; 9] = [
    "?self",
    "?actor",
    "?with",
    "?on",
    "?in",
    "?to",
    "?topic",
    "?direction",
    "?value",
];

/// The parameter type annotations `(fn (?x :number) ...)` accepts. They are
/// checked for spelling and then ignored: only behaviors use them.
const PARAM_TYPES: [&str; 4] = ["entity", "number", "string", "symbol"];

/// Special forms: the heads whose arguments are not all evaluated first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Special {
    Fn,
    Defn,
    If,
    When,
    Cond,
    Let,
    Match,
    Condp,
    And,
    Or,
    Not,
    Do,
    ThreadFirst,
    ThreadLast,
    CondThreadFirst,
    CondThreadLast,
    Quote,
    Quasiquote,
    For,
    Doseq,
    Prop,
    Queued,
}

const SPECIAL_FORMS: [(&str, Special); 22] = [
    ("fn", Special::Fn),
    ("defn", Special::Defn),
    ("if", Special::If),
    ("when", Special::When),
    ("cond", Special::Cond),
    ("let", Special::Let),
    ("match", Special::Match),
    ("condp", Special::Condp),
    ("and", Special::And),
    ("or", Special::Or),
    ("not", Special::Not),
    ("do", Special::Do),
    ("->", Special::ThreadFirst),
    ("->>", Special::ThreadLast),
    ("cond->", Special::CondThreadFirst),
    ("cond->>", Special::CondThreadLast),
    ("quote", Special::Quote),
    ("quasiquote", Special::Quasiquote),
    ("for", Special::For),
    ("doseq", Special::Doseq),
    ("prop", Special::Prop),
    ("queued?", Special::Queued),
];

/// Names the evaluator itself needs, interned once.
struct Syms {
    special: FxHashMap<Name, Special>,
    action_bindings: FxHashSet<Name>,
    unquote: Name,
    unquote_splicing: Name,
    wildcard: Name,
    question_wildcard: Name,
    /// Hidden variables that carry values into the call forms synthesized by
    /// the threading macros and `condp`. Their names contain a space, so no
    /// source text can spell them.
    hidden_a: Name,
    hidden_b: Name,
}

/// Names that printing an effect needs even if no source mentioned them.
const PRINTED_NAMES: [&str; 2] = ["context", "to"];

impl Syms {
    fn new(names: &mut Interner) -> Syms {
        for name in PRINTED_NAMES {
            names.intern(name);
        }
        Syms {
            special: SPECIAL_FORMS
                .iter()
                .map(|(text, form)| (names.intern(text), *form))
                .collect(),
            action_bindings: ACTION_BINDINGS.iter().map(|b| names.intern(b)).collect(),
            unquote: names.intern("unquote"),
            unquote_splicing: names.intern("unquote-splicing"),
            wildcard: names.intern("_"),
            question_wildcard: names.intern("?_"),
            hidden_a: names.intern(" a"),
            hidden_b: names.intern(" b"),
        }
    }
}

/// The variables the runtime provides while an action or event runs: action
/// bindings, entity-scope values and entity-scope functions, by exact name.
pub type Bindings = FxHashMap<Name, Value>;

/// The evaluator.
pub struct Interp {
    pub(crate) names: Interner,
    pub(crate) world: Rc<dyn WorldState>,
    constants: FxHashMap<Name, Value>,
    functions: FxHashMap<Name, Value>,
    natives: FxHashMap<Name, Value>,
    bindings: Bindings,
    depth: usize,
    syms: Syms,
    /// What `print` wrote, one entry per value, until taken.
    output: Vec<String>,
}

impl Interp {
    /// An evaluator over `world` with only the native builtins. `names` must
    /// be the interner that every [`Expr`] you will evaluate was read with,
    /// or a clone of it (see [`Interner`]).
    pub fn new(mut names: Interner, world: Rc<dyn WorldState>) -> Interp {
        let syms = Syms::new(&mut names);
        let natives = builtins::natives(&mut names);
        Interp {
            names,
            world,
            constants: FxHashMap::default(),
            functions: FxHashMap::default(),
            natives,
            bindings: FxHashMap::default(),
            depth: 0,
            syms,
            output: Vec::new(),
        }
    }

    /// An evaluator for a loaded game: the built-in Grue functions and the
    /// game's own functions are defined, and the game's constants are
    /// evaluated once, in definition order (spec section 2), each seeing only
    /// the constants and functions defined before it.
    ///
    /// `names` must be a clone of `world.names`, extended by anything that
    /// built `state` from the world (see
    /// [`Runtime::new`](crate::Runtime::new)).
    ///
    /// # Errors
    /// The error of the first constant that fails to evaluate, such as
    /// `unbound` for a forward reference.
    pub fn load(world: &GrueWorld, state: Rc<dyn WorldState>, names: Interner) -> Result<Interp> {
        let mut interp = Interp::new(names, state);
        let game_defns: FxHashSet<&str> = world
            .definitions
            .iter()
            .filter(|(kind, _)| *kind == DefKind::Defn)
            .map(|(_, name)| name.as_str())
            .collect();
        // The built-ins are visible to every constant; a game function of the
        // same name replaces one.
        for (name, f) in &world.functions {
            if !game_defns.contains(name.as_str()) {
                interp.install(name, f);
            }
        }
        for (kind, name) in &world.definitions {
            match kind {
                DefKind::Defn => interp.install(name, &world.functions[name]),
                DefKind::Def => {
                    let value = interp.eval(&world.constants[name], &None)?;
                    let key = interp.names.intern(name);
                    interp.constants.insert(key, value);
                }
            }
        }
        Ok(interp)
    }

    /// An evaluator with no world: no entities, and only the built-in
    /// functions (`first`, `empty?`, ...) and natives.
    #[must_use]
    pub fn bare() -> Interp {
        let world = crate::load_sources(&[]).expect("the built-ins load");
        Interp::load(&world, Rc::new(EmptyWorld), world.names.clone())
            .expect("the built-ins evaluate")
    }

    fn install(&mut self, name: &str, f: &crate::world::GrueFunction) {
        let params = f
            .params
            .iter()
            .map(|p| self.names.intern(&p.name))
            .collect();
        let key = self.names.intern(name);
        self.functions
            .insert(key, closure(params, Rc::new(f.body.clone()), None));
    }

    /// The interner every name in a value of this evaluator belongs to.
    #[must_use]
    pub fn names(&self) -> &Interner {
        &self.names
    }

    /// The entity naming the event `name` (with or without its `@`).
    pub(crate) fn event_entity(&mut self, name: &str) -> Name {
        self.names
            .intern(&format!("@{}", name.trim_start_matches('@')))
    }

    pub(crate) fn push_output(&mut self, line: String) {
        self.output.push(line);
    }

    /// The lines `print` has written since the last call, oldest first.
    /// (`print` is for the REPL and debugging; the evaluator itself has no
    /// stdout.)
    pub fn take_output(&mut self) -> Vec<String> {
        std::mem::take(&mut self.output)
    }

    /// Defines (or replaces) the global function `name`.
    pub fn define_function(&mut self, name: &str, params: &[&str], body: Expr) {
        let params = params.iter().map(|p| self.names.intern(p)).collect();
        let key = self.names.intern(name);
        self.functions
            .insert(key, closure(params, Rc::new(body), None));
    }

    /// Sets a variable the runtime provides while an action or event runs: an
    /// action binding (`?self`) or an entity-scope value. `name` is exact.
    pub fn bind(&mut self, name: &str, value: Value) {
        let key = self.names.intern(name);
        self.bindings.insert(key, value);
    }

    /// Replaces the runtime-provided variables, returning the previous ones
    /// (to restore when the action or event is done).
    pub fn replace_bindings(&mut self, bindings: Bindings) -> Bindings {
        std::mem::replace(&mut self.bindings, bindings)
    }

    /// The interner, for reading source that will be evaluated here.
    pub fn names_mut(&mut self) -> &mut Interner {
        &mut self.names
    }

    /// The name `text`, interned if new.
    pub fn intern(&mut self, text: &str) -> Name {
        self.names.intern(text)
    }

    /// The global function `name` (a game function or a built-in), if any.
    #[must_use]
    pub fn function(&self, name: &str) -> Option<Value> {
        self.names
            .get(name)
            .and_then(|n| self.functions.get(&n).cloned())
    }

    /// Reads `source` and evaluates each form in order, returning the last
    /// value (`nil` for no forms). A form can see the functions defined by
    /// the forms before it.
    ///
    /// # Errors
    /// `parse-error` if `source` does not read, or the error of the first form
    /// that fails.
    pub fn eval_source(&mut self, source: &str) -> Result<Value> {
        let forms = parse_all(source, &mut self.names)?;
        let mut result = Value::Nil;
        for form in &forms {
            result = self.eval(form, &None)?;
        }
        Ok(result)
    }

    /// Evaluates `expr` in `env`.
    ///
    /// # Errors
    /// Any Grue error; its span, if it has one, is the innermost form that
    /// failed.
    pub fn eval(&mut self, expr: &Expr, env: &Env) -> Result<Value> {
        stacker::maybe_grow(128 * 1024, 4 * 1024 * 1024, || self.eval_inner(expr, env))
    }

    fn eval_inner(&mut self, expr: &Expr, env: &Env) -> Result<Value> {
        match &expr.kind {
            ExprKind::Int(i) => Ok(Value::Int(*i)),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Str(s) => Ok(Value::str(s)),
            ExprKind::Keyword(n) => Ok(Value::Keyword(*n)),
            ExprKind::Symbol(n) => self
                .eval_symbol(*n, env, "variable")
                .map_err(|e| e.at(expr.span)),
            ExprKind::Map(pairs) => {
                let mut entries = Vec::with_capacity(pairs.len());
                for (k, v) in pairs {
                    let k = self.eval(k, env)?;
                    entries.push((k, self.eval(v, env)?));
                }
                Ok(Value::Map(Map::from_pairs(entries)))
            }
            ExprKind::List(items) => self.eval_list(items, env).map_err(|e| e.at(expr.span)),
        }
    }

    fn eval_symbol(&mut self, n: Name, env: &Env, what: &str) -> Result<Value> {
        let text = self.names.resolve(n);
        if text.starts_with('@') {
            return if self.world.has_entity(n) {
                Ok(Value::Entity(n))
            } else {
                Err(GrueError::new(
                    ErrorKind::UnknownEntity,
                    format!("Unknown entity: {text}"),
                ))
            };
        }
        if text.eq_ignore_ascii_case("nil") {
            return Ok(Value::Nil);
        }
        if let Some(v) = env::lookup(env, n).or_else(|| self.bindings.get(&n)) {
            return Ok(v.clone());
        }
        if let Some(v) = self.world.global(n) {
            return v;
        }
        self.resolve(n, env)
            .ok_or_else(|| GrueError::unbound(format!("Unbound {what}: {}", self.names.resolve(n))))
    }

    /// The value of the variable `n`, in the order of spec section 2.
    fn resolve(&self, n: Name, env: &Env) -> Option<Value> {
        env::lookup(env, n)
            .or_else(|| self.bindings.get(&n))
            .cloned()
            .or_else(|| self.syms.action_bindings.contains(&n).then_some(Value::Nil))
            .or_else(|| self.constants.get(&n).cloned())
            .or_else(|| self.functions.get(&n).cloned())
            .or_else(|| self.natives.get(&n).cloned())
    }

    fn eval_list(&mut self, items: &[Expr], env: &Env) -> Result<Value> {
        let Some(head) = items.first() else {
            return Err(GrueError::type_error(
                "Cannot evaluate empty list () - use nil or '() for empty values",
            ));
        };
        let args = &items[1..];
        let f = match &head.kind {
            ExprKind::Symbol(n) => {
                if let Some(special) = self.syms.special.get(n).copied() {
                    return self.eval_special(special, items, env);
                }
                self.eval_symbol(*n, env, "function")
                    .map_err(|e| e.at(head.span))?
            }
            ExprKind::Keyword(key) => return self.eval_keyword_lookup(*key, args, env),
            ExprKind::List(_) => self.eval(head, env)?,
            _ => {
                return Err(GrueError::type_error(format!(
                    "Expected function name or expression, got: {}",
                    grue_syntax::to_string(head, &self.names)
                )));
            }
        };
        if !matches!(f, Value::Fn(_)) {
            return Err(GrueError::type_error(format!(
                "Cannot call non-function: {}",
                crate::print::readable(&f, &self.names)
            )));
        }
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            values.push(self.eval(arg, env)?);
        }
        self.call(&f, values)
    }

    /// Calls the function `f` with evaluated `args`.
    ///
    /// # Errors
    /// `type-error` if `f` is not a function, `arity` for the wrong number of
    /// arguments, `recursion-limit` past [`MAX_CALL_DEPTH`] active calls, or
    /// whatever the body raises.
    pub fn call(&mut self, f: &Value, args: Vec<Value>) -> Result<Value> {
        let Value::Fn(func) = f else {
            return Err(GrueError::type_error(format!(
                "Cannot call non-function: {}",
                crate::print::readable(f, &self.names)
            )));
        };
        let func = Rc::clone(func);
        match &*func {
            Function::Closure(c) => {
                if args.len() != c.params.len() {
                    return Err(GrueError::arity(format!(
                        "Function expects {} arguments, got {}",
                        c.params.len(),
                        args.len()
                    )));
                }
                if self.depth >= MAX_CALL_DEPTH {
                    return Err(GrueError::new(
                        ErrorKind::RecursionLimit,
                        format!("call depth over {MAX_CALL_DEPTH} (runaway recursion?)"),
                    ));
                }
                let mut call_env = c.env.clone();
                for (param, arg) in c.params.iter().zip(args) {
                    call_env = env::extend(&call_env, *param, arg);
                }
                self.depth += 1;
                let result = self.eval(&c.body, &call_env);
                self.depth -= 1;
                result
            }
            Function::Builtin(b) => {
                if !b.accepts(args.len()) {
                    return Err(GrueError::arity(format!(
                        "'{}' expects {}, got {}",
                        b.name,
                        arg_range(b.min_args, b.max_args),
                        args.len()
                    )));
                }
                (b.func)(self, &args)
            }
        }
    }

    // --- special forms -------------------------------------------------------

    fn eval_special(&mut self, form: Special, items: &[Expr], env: &Env) -> Result<Value> {
        match form {
            Special::Fn => self.sf_fn(items, env),
            Special::Defn => self.sf_defn(items),
            Special::If => self.sf_if(items, env),
            Special::When => self.sf_when(items, env),
            Special::Cond => self.sf_cond(items, env),
            Special::Let => self.sf_let(items, env),
            Special::Match => self.sf_match(items, env),
            Special::Condp => self.sf_condp(items, env),
            Special::And => self.sf_and(items, env),
            Special::Or => self.sf_or(items, env),
            Special::Not => self.sf_not(items, env),
            Special::Do => self.eval_body(&items[1..], env),
            Special::ThreadFirst => self.sf_thread(items, env, false),
            Special::ThreadLast => self.sf_thread(items, env, true),
            Special::CondThreadFirst => self.sf_cond_thread(items, env, false),
            Special::CondThreadLast => self.sf_cond_thread(items, env, true),
            Special::Quote => {
                arity_exact("quote", items, 1)?;
                Ok(Value::from_datum(&items[1], &self.names))
            }
            Special::Quasiquote => {
                arity_exact("quasiquote", items, 1)?;
                self.quasi(&items[1], env)
            }
            Special::For => self.sf_for(items, env, true),
            Special::Doseq => self.sf_for(items, env, false),
            Special::Prop => builtins::sf_prop(self, items, env),
            Special::Queued => builtins::sf_queued(self, items, env),
        }
    }

    /// Evaluates `exprs` in order and returns the last value (`nil` if none).
    pub(crate) fn eval_body(&mut self, exprs: &[Expr], env: &Env) -> Result<Value> {
        let mut result = Value::Nil;
        for e in exprs {
            result = self.eval(e, env)?;
        }
        Ok(result)
    }

    fn sf_fn(&mut self, items: &[Expr], env: &Env) -> Result<Value> {
        if items.len() < 3 {
            return Err(GrueError::arity(format!(
                "'fn' expects (fn (params) body), got {} elements",
                items.len()
            )));
        }
        let ExprKind::List(param_exprs) = &items[1].kind else {
            return Err(GrueError::type_error(format!(
                "'fn' params must be a list, got {}",
                grue_syntax::to_string(&items[1], &self.names)
            )));
        };
        let params = self.parse_params(param_exprs)?;
        let body = self.body_expr(&items[2..]);
        Ok(closure(params, Rc::new(body), env.clone()))
    }

    /// The parameter names of `(fn (?x :number ?y) ...)`: names exactly as
    /// written, each optionally followed by a type keyword that is checked and
    /// dropped.
    fn parse_params(&self, list: &[Expr]) -> Result<Vec<Name>> {
        let mut params = Vec::new();
        let mut i = 0;
        while i < list.len() {
            let ExprKind::Symbol(name) = &list[i].kind else {
                return Err(GrueError::type_error(format!(
                    "In 'fn' params: Expected parameter symbol, got {}",
                    grue_syntax::to_string(&list[i], &self.names)
                )));
            };
            params.push(*name);
            i += 1;
            if let Some(Expr {
                kind: ExprKind::Keyword(ty),
                ..
            }) = list.get(i)
            {
                let ty = self.names.resolve(*ty);
                if !PARAM_TYPES.contains(&ty) {
                    return Err(GrueError::type_error(format!(
                        "In 'fn' params: Unknown parameter type :{ty} for {}. Expected one of: {}",
                        self.names.resolve(*name),
                        PARAM_TYPES.join(", ")
                    )));
                }
                i += 1;
            }
        }
        Ok(params)
    }

    /// One body expression, or several wrapped in `(do ...)`.
    fn body_expr(&mut self, body: &[Expr]) -> Expr {
        match body {
            [one] => one.clone(),
            many => {
                let span = many[0].span.cover(many[many.len() - 1].span);
                let head = Expr {
                    kind: ExprKind::Symbol(self.names.intern("do")),
                    span: Span::new(span.start, span.start),
                };
                let mut list = vec![head];
                list.extend(many.iter().cloned());
                Expr {
                    kind: ExprKind::List(list),
                    span,
                }
            }
        }
    }

    fn sf_defn(&mut self, items: &[Expr]) -> Result<Value> {
        if items.len() != 4 {
            return Err(GrueError::arity(format!(
                "'defn' expects 3 arguments (name, params, body), got {}",
                items.len() - 1
            )));
        }
        let ExprKind::Symbol(name) = &items[1].kind else {
            return Err(GrueError::type_error(format!(
                "'defn' name must be a symbol, got: {}",
                grue_syntax::to_string(&items[1], &self.names)
            )));
        };
        let ExprKind::List(param_exprs) = &items[2].kind else {
            return Err(GrueError::type_error(format!(
                "'defn' params must be a list, got: {}",
                grue_syntax::to_string(&items[2], &self.names)
            )));
        };
        let mut params = Vec::with_capacity(param_exprs.len());
        for p in param_exprs {
            let ExprKind::Symbol(p) = &p.kind else {
                return Err(GrueError::type_error(format!(
                    "'defn' parameter must be a symbol, got: {}",
                    grue_syntax::to_string(p, &self.names)
                )));
            };
            params.push(*p);
        }
        let body = Rc::new(items[3].clone());
        self.functions.insert(*name, closure(params, body, None));
        Ok(Value::Nil)
    }

    fn sf_if(&mut self, items: &[Expr], env: &Env) -> Result<Value> {
        if !(3..=4).contains(&items.len()) {
            return Err(GrueError::arity(format!(
                "'if' expects 2-3 arguments, got {}",
                items.len() - 1
            )));
        }
        if self.eval(&items[1], env)?.is_truthy() {
            self.eval(&items[2], env)
        } else if let Some(otherwise) = items.get(3) {
            self.eval(otherwise, env)
        } else {
            Ok(Value::Nil)
        }
    }

    fn sf_when(&mut self, items: &[Expr], env: &Env) -> Result<Value> {
        if items.len() < 3 {
            return Err(GrueError::arity(format!(
                "'when' expects at least 2 arguments, got {}",
                items.len() - 1
            )));
        }
        if self.eval(&items[1], env)?.is_truthy() {
            self.eval_body(&items[2..], env)
        } else {
            Ok(Value::Nil)
        }
    }

    fn sf_cond(&mut self, items: &[Expr], env: &Env) -> Result<Value> {
        for clause in &items[1..] {
            let ExprKind::List(parts) = &clause.kind else {
                return Err(self.bad_clause("cond", clause));
            };
            if parts.len() < 2 {
                return Err(self.bad_clause("cond", clause));
            }
            if self.eval(&parts[0], env)?.is_truthy() {
                return self.eval_body(&parts[1..], env);
            }
        }
        Ok(Value::Nil)
    }

    fn bad_clause(&self, form: &str, clause: &Expr) -> GrueError {
        GrueError::type_error(format!(
            "Invalid {form} clause: {}",
            grue_syntax::to_string(clause, &self.names)
        ))
    }

    fn sf_let(&mut self, items: &[Expr], env: &Env) -> Result<Value> {
        if items.len() < 3 {
            return Err(GrueError::arity(format!(
                "'let' expects at least 2 arguments, got {}",
                items.len() - 1
            )));
        }
        let ExprKind::List(bindings) = &items[1].kind else {
            return Err(GrueError::type_error(format!(
                "'let' bindings must be a list, got {}",
                grue_syntax::to_string(&items[1], &self.names)
            )));
        };
        // let* semantics: each value sees the bindings before it.
        let mut env = env.clone();
        for binding in bindings {
            let pair = match &binding.kind {
                ExprKind::List(pair) if pair.len() == 2 => pair,
                _ => {
                    return Err(GrueError::type_error(format!(
                        "'let' binding must be (name value), got {}",
                        grue_syntax::to_string(binding, &self.names)
                    )));
                }
            };
            let ExprKind::Symbol(name) = &pair[0].kind else {
                return Err(GrueError::type_error(format!(
                    "'let' binding name must be a symbol, got {}",
                    grue_syntax::to_string(&pair[0], &self.names)
                )));
            };
            let value = self.eval(&pair[1], &env)?;
            env = env::extend(&env, *name, value);
        }
        self.eval_body(&items[2..], &env)
    }

    fn sf_and(&mut self, items: &[Expr], env: &Env) -> Result<Value> {
        let mut result = Value::Bool(true);
        for e in &items[1..] {
            result = self.eval(e, env)?;
            if !result.is_truthy() {
                break;
            }
        }
        Ok(result)
    }

    fn sf_or(&mut self, items: &[Expr], env: &Env) -> Result<Value> {
        let mut result = Value::Nil;
        for e in &items[1..] {
            result = self.eval(e, env)?;
            if result.is_truthy() {
                break;
            }
        }
        Ok(result)
    }

    fn sf_not(&mut self, items: &[Expr], env: &Env) -> Result<Value> {
        if items.len() != 2 {
            return Err(GrueError::arity(format!(
                "'not' expects 1 argument, got {}",
                items.len() - 1
            )));
        }
        Ok(Value::Bool(!self.eval(&items[1], env)?.is_truthy()))
    }

    fn sf_match(&mut self, items: &[Expr], env: &Env) -> Result<Value> {
        if items.len() < 3 {
            return Err(GrueError::arity(
                "'match' requires values and at least one clause",
            ));
        }
        let ExprKind::List(value_exprs) = &items[1].kind else {
            return Err(GrueError::type_error(
                "'match' first argument must be a list of expressions",
            ));
        };
        let mut values = Vec::with_capacity(value_exprs.len());
        for e in value_exprs {
            values.push(self.eval(e, env)?);
        }
        for clause in &items[2..] {
            let ExprKind::List(parts) = &clause.kind else {
                return Err(self.bad_clause("match", clause));
            };
            if parts.len() < 2 {
                return Err(self.bad_clause("match", clause));
            }
            let ExprKind::List(pattern) = &parts[0].kind else {
                return Err(GrueError::type_error(format!(
                    "Match pattern must be a list, got: {}",
                    grue_syntax::to_string(&parts[0], &self.names)
                )));
            };
            if pattern.len() != values.len() {
                return Err(GrueError::arity(format!(
                    "Pattern length {} doesn't match values length {}",
                    pattern.len(),
                    values.len()
                )));
            }
            if let Some(matched) = self.match_pattern(pattern, &values, env)? {
                return self.eval(&parts[1], &matched);
            }
        }
        Ok(Value::Nil)
    }

    /// Matches `pattern` against `values`: `_` or `?_` match anything, another
    /// `?name` binds, `@name` matches that entity, `nil` matches nil, any
    /// other symbol matches that symbol, and any other form is evaluated and
    /// compared. Returns the environment extended with the bindings.
    fn match_pattern(
        &mut self,
        pattern: &[Expr],
        values: &[Value],
        env: &Env,
    ) -> Result<Option<Env>> {
        let mut bound = env.clone();
        for (pat, value) in pattern.iter().zip(values) {
            let ExprKind::Symbol(n) = &pat.kind else {
                if self.eval(pat, env)? != *value {
                    return Ok(None);
                }
                continue;
            };
            if *n == self.syms.wildcard || *n == self.syms.question_wildcard {
                continue;
            }
            let text = self.names.resolve(*n);
            if text.starts_with('?') {
                bound = env::extend(&bound, *n, value.clone());
            } else if text.starts_with('@') {
                if *value != Value::Entity(*n) {
                    return Ok(None);
                }
            } else if text.eq_ignore_ascii_case("nil") {
                if *value != Value::Nil {
                    return Ok(None);
                }
            } else if *value != Value::Symbol(*n) {
                return Ok(None);
            }
        }
        Ok(Some(bound))
    }

    fn sf_condp(&mut self, items: &[Expr], env: &Env) -> Result<Value> {
        if items.len() < 4 {
            return Err(GrueError::arity(
                "'condp' requires pred, expr, and at least one clause",
            ));
        }
        let pred = &items[1];
        let expr_value = self.eval(&items[2], env)?;
        let clauses = &items[3..];
        let mut i = 0;
        while i + 1 < clauses.len() {
            let test = &clauses[i];
            // A bare symbol test is data (like `case` in other Lisps), unless
            // it names a lexical variable; entity, keyword, `true`/`false` and
            // `nil` literals evaluate as usual.
            let test_value = match &test.kind {
                ExprKind::Symbol(n) if self.is_data_symbol(*n, env) => Value::Symbol(*n),
                _ => self.eval(test, env)?,
            };
            // (pred test expr), with both values passed through hidden
            // variables so that symbols and nil are not re-evaluated.
            let call_env = env::extend(env, self.syms.hidden_a, test_value);
            let call_env = env::extend(&call_env, self.syms.hidden_b, expr_value.clone());
            let call = Self::synthesized(
                pred.span,
                vec![
                    pred.clone(),
                    Self::hidden(self.syms.hidden_a, pred.span),
                    Self::hidden(self.syms.hidden_b, pred.span),
                ],
            );
            if self.eval(&call, &call_env)?.is_truthy() {
                return self.eval(&clauses[i + 1], env);
            }
            i += 2;
        }
        match clauses.get(i) {
            Some(default) => self.eval(default, env),
            None => Ok(Value::Nil),
        }
    }

    fn is_data_symbol(&self, n: Name, env: &Env) -> bool {
        let text = self.names.resolve(n);
        !text.starts_with('@') && !text.eq_ignore_ascii_case("nil") && env::lookup(env, n).is_none()
    }

    fn hidden(name: Name, span: Span) -> Expr {
        Expr {
            kind: ExprKind::Symbol(name),
            span,
        }
    }

    fn synthesized(span: Span, items: Vec<Expr>) -> Expr {
        Expr {
            kind: ExprKind::List(items),
            span,
        }
    }

    /// `(-> x step ...)` and `(->> x step ...)`: each step is called with the
    /// running value as its first (or last) argument; a step that is not a
    /// non-empty list is called with the value alone.
    fn sf_thread(&mut self, items: &[Expr], env: &Env, last: bool) -> Result<Value> {
        let name = if last { "->>" } else { "->" };
        if items.len() < 2 {
            return Err(GrueError::arity(format!(
                "'{name}' requires an initial value"
            )));
        }
        let mut value = self.eval(&items[1], env)?;
        for step in &items[2..] {
            value = self.thread_step(value, step, env, last)?;
        }
        Ok(value)
    }

    fn sf_cond_thread(&mut self, items: &[Expr], env: &Env, last: bool) -> Result<Value> {
        let name = if last { "cond->>" } else { "cond->" };
        if items.len() < 2 {
            return Err(GrueError::arity(format!(
                "'{name}' requires an initial value"
            )));
        }
        let mut value = self.eval(&items[1], env)?;
        let mut clauses = items[2..].chunks_exact(2);
        for pair in &mut clauses {
            if self.eval(&pair[0], env)?.is_truthy() {
                value = self.thread_step(value, &pair[1], env, last)?;
            }
        }
        Ok(value)
    }

    fn thread_step(&mut self, value: Value, step: &Expr, env: &Env, last: bool) -> Result<Value> {
        let carried = Self::hidden(self.syms.hidden_a, step.span);
        let call = match &step.kind {
            ExprKind::List(parts) if !parts.is_empty() => {
                let mut call = Vec::with_capacity(parts.len() + 1);
                if last {
                    call.extend(parts.iter().cloned());
                    call.push(carried);
                } else {
                    call.push(parts[0].clone());
                    call.push(carried);
                    call.extend(parts[1..].iter().cloned());
                }
                call
            }
            _ => vec![step.clone(), carried],
        };
        let call = Self::synthesized(step.span, call);
        let env = env::extend(env, self.syms.hidden_a, value);
        self.eval(&call, &env)
    }

    fn quasi(&mut self, e: &Expr, env: &Env) -> Result<Value> {
        match &e.kind {
            ExprKind::List(parts) => {
                if let Some(head) = Self::head_symbol(parts) {
                    if head == self.syms.unquote && parts.len() == 2 {
                        return self.eval(&parts[1], env);
                    }
                    if head == self.syms.unquote_splicing {
                        return Err(GrueError::type_error(
                            "unquote-splicing (,@) not valid outside of a list",
                        ));
                    }
                }
                let mut out = Vec::with_capacity(parts.len());
                for part in parts {
                    if let ExprKind::List(inner) = &part.kind
                        && inner.len() == 2
                        && Self::head_symbol(inner) == Some(self.syms.unquote_splicing)
                    {
                        let spliced = self.eval(&inner[1], env)?;
                        match &spliced {
                            Value::List(items) => out.extend(items.iter().cloned()),
                            Value::Nil => {}
                            other => {
                                return Err(GrueError::type_error(format!(
                                    "unquote-splicing (,@) requires a list, got {}",
                                    other.type_name()
                                )));
                            }
                        }
                    } else {
                        out.push(self.quasi(part, env)?);
                    }
                }
                Ok(Value::list(out))
            }
            ExprKind::Map(pairs) => {
                let mut entries = Vec::with_capacity(pairs.len());
                for (k, v) in pairs {
                    let k = self.quasi(k, env)?;
                    entries.push((k, self.quasi(v, env)?));
                }
                Ok(Value::Map(Map::from_pairs(entries)))
            }
            _ => Ok(Value::from_datum(e, &self.names)),
        }
    }

    fn head_symbol(parts: &[Expr]) -> Option<Name> {
        match parts.first().map(|p| &p.kind) {
            Some(ExprKind::Symbol(n)) => Some(*n),
            _ => None,
        }
    }

    /// `(for (?x xs ?y ys) body)` collects the body's values, one per
    /// combination; `(doseq ...)` evaluates the body for each and returns
    /// nil. Several bindings nest like loops, later ones seeing earlier ones.
    fn sf_for(&mut self, items: &[Expr], env: &Env, collect: bool) -> Result<Value> {
        let name = if collect { "for" } else { "doseq" };
        if items.len() != 3 {
            return Err(GrueError::arity(format!(
                "'{name}' expects 2 arguments (bindings body), got {}",
                items.len() - 1
            )));
        }
        let ExprKind::List(binding_exprs) = &items[1].kind else {
            return Err(GrueError::type_error(format!(
                "'{name}' bindings must be a list, got {}",
                grue_syntax::to_string(&items[1], &self.names)
            )));
        };
        if binding_exprs.len() % 2 != 0 {
            return Err(GrueError::arity(format!(
                "'{name}' bindings must have even number of elements (var seq pairs)"
            )));
        }
        if binding_exprs.is_empty() {
            return Err(GrueError::arity(format!(
                "'{name}' requires at least one binding pair"
            )));
        }
        let mut pairs = Vec::new();
        for pair in binding_exprs.chunks_exact(2) {
            let ExprKind::Symbol(var) = &pair[0].kind else {
                return Err(GrueError::type_error(format!(
                    "'{name}' binding variable must be a symbol, got {}",
                    grue_syntax::to_string(&pair[0], &self.names)
                )));
            };
            pairs.push((*var, &pair[1]));
        }
        let mut out = Vec::new();
        self.iterate(name, &pairs, &items[2], env, collect.then_some(&mut out))?;
        Ok(if collect {
            Value::list(out)
        } else {
            Value::Nil
        })
    }

    fn iterate(
        &mut self,
        form: &str,
        pairs: &[(Name, &Expr)],
        body: &Expr,
        env: &Env,
        mut out: Option<&mut Vec<Value>>,
    ) -> Result<()> {
        let Some(((var, seq_expr), rest)) = pairs.split_first() else {
            let value = self.eval(body, env)?;
            if let Some(out) = out {
                out.push(value);
            }
            return Ok(());
        };
        let seq = self.eval(seq_expr, env)?;
        let items = match &seq {
            Value::List(items) => items.clone(),
            Value::Nil => crate::value::List::new(Vec::new()),
            other => {
                return Err(GrueError::type_error(format!(
                    "'{form}' sequence must be a list, got {}",
                    other.type_name()
                )));
            }
        };
        for item in items.iter() {
            let inner = env::extend(env, *var, item.clone());
            self.iterate(form, rest, body, &inner, out.as_deref_mut())?;
        }
        Ok(())
    }

    /// `(:key target [default])`: a map's value for the key, or an entity's
    /// property. A list is not a map (spec section 5).
    fn eval_keyword_lookup(&mut self, key: Name, args: &[Expr], env: &Env) -> Result<Value> {
        if args.is_empty() || args.len() > 2 {
            return Err(GrueError::arity(format!(
                "Keyword lookup requires 1-2 arguments: (:{} obj [default])",
                self.names.resolve(key)
            )));
        }
        let target = self.eval(&args[0], env)?;
        let default = match args.get(1) {
            Some(d) => Some(self.eval(d, env)?),
            None => None,
        };
        match &target {
            Value::Map(map) => Ok(map
                .get(&Value::Keyword(key))
                .cloned()
                .or(default)
                .unwrap_or(Value::Nil)),
            Value::List(_) => Err(GrueError::type_error(format!(
                "Cannot look up ':{}' in a list (a list is not a map)",
                self.names.resolve(key)
            ))),
            Value::Entity(entity) => {
                if self.world.has_property(*entity, key) {
                    self.world.property(*entity, key)
                } else if let Some(default) = default {
                    Ok(default)
                } else {
                    Err(GrueError::new(
                        ErrorKind::UndeclaredProperty,
                        format!(
                            "Undeclared property read: (:{k} {e}); declare it on the entity or give a default (:{k} {e} default)",
                            k = self.names.resolve(key),
                            e = self.names.resolve(*entity)
                        ),
                    ))
                }
            }
            other => default.ok_or_else(|| {
                GrueError::type_error(format!(
                    "Cannot look up ':{}' on {}",
                    self.names.resolve(key),
                    other.type_name()
                ))
            }),
        }
    }
}

/// A closure value.
pub(crate) fn closure(params: Vec<Name>, body: Rc<Expr>, env: Env) -> Value {
    Value::Fn(Rc::new(Function::Closure(Closure { params, body, env })))
}

fn arity_exact(form: &str, items: &[Expr], n: usize) -> Result<()> {
    if items.len() - 1 == n {
        Ok(())
    } else {
        Err(GrueError::arity(format!(
            "'{form}' requires exactly {n} argument{}",
            if n == 1 { "" } else { "s" }
        )))
    }
}

/// "2 arguments", "1-3 arguments", "at least 1 argument": for messages.
pub(crate) fn arg_range(min: usize, max: Option<usize>) -> String {
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    match max {
        Some(max) if max == min => format!("{min} argument{}", plural(min)),
        Some(max) => format!("{min}-{max} arguments"),
        None => format!("at least {min} argument{}", plural(min)),
    }
}
