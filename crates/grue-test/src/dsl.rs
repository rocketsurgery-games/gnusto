//! The Grue-native test DSL: a port of `src/grue/test/dsl.py`.
//!
//! ```scheme
//! (test "complete puzzle"
//!   :setup ((move @player @room))
//!   (do @door :unlock @key)
//!   (assert (has-flag? @door open))
//!   (until (loc? @player @goal) (do @movement :go north))
//!   (run walkthrough/segment)
//!   (assert (victory? true)))
//!
//! (test-group "door tests" :setup ((move @player @room))
//!   (test "opens" (do @door :open) (assert (outcome? success))))
//! ```
//!
//! Body forms: `do`, `go`, `wait`/`advance`, `until`, `run`, `assert`, and
//! the inline setup forms (`move`, `take`, `set`, `set-in`, `inc`, `dec`,
//! `queue`, `dequeue`, `expose`). The semantics are Python's, quirks
//! included wherever they reach a verdict or a trace; each is noted where it
//! is ported.

use std::collections::HashMap;
use std::rc::Rc;

use grue::{ActionResult, Game, GrueError, Interner, Json, OutcomeKind, Runtime, Value};
use grue_syntax::{Expr, ExprKind, parse_all, to_string};

use crate::trace::{TraceWriter, encode_result};

/// The forms that apply a mutation when written in a test body.
const SETUP_FORMS: [&str; 9] = [
    "move", "take", "set", "set-in", "inc", "dec", "queue", "dequeue", "expose",
];

/// The predicates `assert` checks itself, rather than evaluating.
const EXPECTATION_PREDICATES: [&str; 14] = [
    "outcome?",
    "context?",
    "output?",
    "death?",
    "victory?",
    "player-at?",
    "has-flag?",
    "no-flag?",
    "not-flag?",
    "loc?",
    "prop?",
    "queued?",
    "not-queued?",
    "queue-countdown?",
];

/// The predicates that check the last action result.
const RESULT_PREDICATES: [&str; 5] = ["outcome?", "context?", "output?", "death?", "victory?"];

fn is_expectation(name: &str) -> bool {
    EXPECTATION_PREDICATES.contains(&name)
}

/// The most iterations an `(until ...)` runs.
const MAX_ITERATIONS: usize = 100;

/// The result of running one test.
#[derive(Clone, Debug)]
pub struct TestResult {
    /// The test's name (`GROUP / TEST` inside a group).
    pub name: String,
    /// Whether it passed.
    pub passed: bool,
    /// Every failure message.
    pub failures: Vec<String>,
    /// A test-level exception's message.
    pub error: Option<String>,
    /// Its kind: what traces record.
    pub error_kind: Option<String>,
}

impl TestResult {
    fn errored(name: &str, message: &str) -> TestResult {
        TestResult {
            name: name.to_owned(),
            passed: false,
            failures: Vec::new(),
            error: Some(message.to_owned()),
            error_kind: None,
        }
    }
}

/// The result of running a test suite (one test file).
#[derive(Clone, Debug, Default)]
pub struct TestSuiteResult {
    /// The world that was loaded.
    pub world_path: String,
    /// The test file.
    pub test_path: String,
    /// One result per test, in file order.
    pub results: Vec<TestResult>,
}

impl TestSuiteResult {
    /// Tests that passed.
    #[must_use]
    pub fn passed(&self) -> usize {
        self.results.iter().filter(|r| r.passed).count()
    }

    /// Tests that failed an assertion (and did not raise).
    #[must_use]
    pub fn failed(&self) -> usize {
        self.results
            .iter()
            .filter(|r| !r.passed && r.error.is_none())
            .count()
    }

    /// Tests that raised.
    #[must_use]
    pub fn errored(&self) -> usize {
        self.results.iter().filter(|r| r.error.is_some()).count()
    }

    /// All tests.
    #[must_use]
    pub fn total(&self) -> usize {
        self.results.len()
    }
}

/// What can go wrong inside a step: a Grue error, or a misuse of the DSL
/// (`usage`, which no Grue program can raise).
enum Fail {
    Usage(String),
    Grue(GrueError),
}

impl Fail {
    fn kind(&self) -> &'static str {
        match self {
            Fail::Usage(_) => "usage",
            Fail::Grue(e) => e.kind.as_str(),
        }
    }

    fn message(&self) -> String {
        match self {
            Fail::Usage(m) => m.clone(),
            Fail::Grue(e) => e.message.clone(),
        }
    }
}

impl From<GrueError> for Fail {
    fn from(e: GrueError) -> Fail {
        Fail::Grue(e)
    }
}

fn usage<T>(message: impl Into<String>) -> Result<T, Fail> {
    Err(Fail::Usage(message.into()))
}

/// Python's `==` between two runtime values, which is looser than Grue's `=`:
/// an entity equals the string of its name, `0 == false`, `1 == true`.
fn loose_eq(a: &Value, b: &Value, names: &Interner) -> bool {
    let text = |v: &Value| match v {
        Value::Str(s) => Some(s.to_string()),
        Value::Entity(n) => Some(names.resolve(*n).to_owned()),
        _ => None,
    };
    let int = |v: &Value| match v {
        Value::Int(i) => Some(*i),
        Value::Bool(b) => Some(i64::from(*b)),
        _ => None,
    };
    match (a, b) {
        (Value::Nil, Value::Nil) => true,
        (Value::Keyword(x), Value::Keyword(y)) | (Value::Symbol(x), Value::Symbol(y)) => x == y,
        (Value::List(x), Value::List(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| loose_eq(p, q, names))
        }
        _ => match (text(a), text(b), int(a), int(b)) {
            (Some(x), Some(y), _, _) => x == y,
            (_, _, Some(x), Some(y)) => x == y,
            _ => a == b,
        },
    }
}

/// Python's `str(value)` as the failure messages print it.
fn py_str(v: &Value, names: &Interner) -> String {
    match v {
        Value::Nil => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::Str(s) => s.to_string(),
        other => grue::display(other, names),
    }
}

/// Runs `.test.grue` suites against a game.
pub struct Runner {
    game: Rc<Game>,
    /// The interner the test source is read with: the game's names, extended
    /// by the test file. Every runtime of this runner starts from a clone.
    names: Interner,
    tracer: Option<TraceWriter>,
    /// `(defn ...)` forms of the test file so far; each test's runtime gets
    /// them (Python shares one function table across the file's tests).
    defns: Vec<Expr>,
    /// `(def NAME VALUE)` of the test file: action lists for `(run NAME)`.
    globals: HashMap<String, Expr>,
    last_result: Option<ActionResult>,
    wait_turns: Vec<Vec<ActionResult>>,
    until_iterations: i64,
}

impl Runner {
    /// A runner over `game`, optionally writing a trace.
    #[must_use]
    pub fn new(game: Rc<Game>, tracer: Option<TraceWriter>) -> Runner {
        let names = game.names().clone();
        Runner {
            game,
            names,
            tracer,
            defns: Vec::new(),
            globals: HashMap::new(),
            last_result: None,
            wait_turns: Vec::new(),
            until_iterations: 0,
        }
    }

    /// The trace written so far, if tracing.
    pub fn take_tracer(&mut self) -> Option<TraceWriter> {
        self.tracer.take()
    }

    // --- small helpers -----------------------------------------------------

    fn text(&self, e: &Expr) -> String {
        to_string(e, &self.names)
    }

    /// The name of a symbol expression.
    fn sym(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Symbol(n) => Some(self.names.resolve(*n).to_owned()),
            _ => None,
        }
    }

    fn keyword(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Keyword(n) => Some(self.names.resolve(*n).to_owned()),
            _ => None,
        }
    }

    fn set_at(&mut self, at: Option<String>) {
        if let Some(t) = &mut self.tracer {
            t.at = at;
        }
    }

    fn set_iter(&mut self, iter: Option<i64>) {
        if let Some(t) = &mut self.tracer {
            t.iter = iter;
        }
    }

    fn rec(&mut self, rt: &Runtime, kind: &str, form: Option<&Expr>, fields: Vec<(&str, Json)>) {
        if let Some(t) = &mut self.tracer {
            let text = form.map(|f| to_string(f, &self.names));
            t.record(Some(rt), kind, text.as_deref(), fields);
        }
    }

    /// A test or group name from its name expression.
    fn name_of(&self, e: &Expr) -> String {
        match &e.kind {
            ExprKind::Str(s) => s.clone(),
            ExprKind::Symbol(n) => self.names.resolve(*n).to_owned(),
            _ => self.text(e),
        }
    }

    // --- tests -------------------------------------------------------------

    /// Runs one `(test NAME ...)` form.
    pub fn run_test(&mut self, form: &[Expr], trace_name: Option<&str>) -> TestResult {
        if form.len() < 2 {
            return TestResult::errored("<invalid>", "Test form too short");
        }
        let name = self.name_of(&form[1]);
        let items: Vec<&Expr> = form[2..].iter().collect();
        self.run_items(&name, &items, None, trace_name)
    }

    /// Runs a test whose body is `items` (everything after its name). A
    /// group passes the combined `setup` it has already extracted.
    fn run_items(
        &mut self,
        name: &str,
        items: &[&Expr],
        group_setup: Option<(Vec<&Expr>, Vec<&Expr>)>,
        trace_name: Option<&str>,
    ) -> TestResult {
        if self.tracer.is_none() {
            return self.run_test_impl(name, items, group_setup).0;
        }
        let traced = trace_name.unwrap_or(name).to_owned();
        if let Some(t) = &mut self.tracer {
            t.begin_test(&traced);
        }
        let (result, rt) = self.run_test_impl(name, items, group_setup);
        if let Some(t) = &mut self.tracer {
            t.end_test(
                rt.as_ref(),
                result.passed,
                &result.failures,
                result.error_kind.as_deref(),
            );
        }
        result
    }

    /// `(test NAME :setup S (do ...) (assert ...) ...)`.
    fn run_test_impl(
        &mut self,
        name: &str,
        items: &[&Expr],
        group_setup: Option<(Vec<&Expr>, Vec<&Expr>)>,
    ) -> (TestResult, Option<Runtime>) {
        let mut setup_effects: Vec<&Expr> = Vec::new();
        let mut forms: Vec<&Expr> = Vec::new();
        let mut i = 0;
        while i < items.len() {
            let item = items[i];
            if let ExprKind::Keyword(key) = &item.kind {
                if i + 1 >= items.len() {
                    let key = self.names.resolve(*key);
                    return (
                        TestResult::errored(name, &format!("Missing value for :{key}")),
                        None,
                    );
                }
                if self.names.resolve(*key) == "setup"
                    && let ExprKind::List(list) = &items[i + 1].kind
                {
                    setup_effects = list.iter().collect();
                }
                i += 2;
            } else if matches!(&item.kind, ExprKind::List(l) if !l.is_empty()) {
                forms.push(item);
                i += 1;
            } else {
                i += 1;
            }
        }
        if let Some((group, own)) = group_setup {
            // A group's setup runs first, then the test's own.
            let mut combined = group;
            combined.extend(own);
            setup_effects = combined;
        }
        if forms.is_empty() {
            return (TestResult::errored(name, "Test has no body forms"), None);
        }

        let mut rt = match Runtime::with_names(Rc::clone(&self.game), self.names.clone()) {
            Ok(rt) => rt,
            Err(e) => {
                return (
                    TestResult {
                        error_kind: Some(e.kind.as_str().to_owned()),
                        ..TestResult::errored(name, &e.message)
                    },
                    None,
                );
            }
        };
        for defn in &self.defns {
            // These evaluated when the file was read; they cannot fail now.
            let _ = rt.interp().eval(defn, &None);
        }
        self.last_result = None;
        if let Some(t) = &mut self.tracer {
            t.record(Some(&rt), "start", None, Vec::new());
        }

        let mut all_failures: Vec<String> = Vec::new();
        let outcome = (|| -> Result<(), Fail> {
            for (idx, effect) in setup_effects.iter().enumerate() {
                self.set_at(Some(format!("setup.{}", idx + 1)));
                if let Err(e) = Self::apply_setup(&mut rt, effect) {
                    self.rec(
                        &rt,
                        "setup",
                        Some(effect),
                        vec![("error", Json::str(e.kind()))],
                    );
                    return Err(e);
                }
                self.rec(&rt, "setup", Some(effect), vec![("error", Json::Null)]);
            }
            for (idx, form) in forms.iter().enumerate() {
                self.set_at(Some((idx + 1).to_string()));
                let failures = self.run_form(&mut rt, form, idx + 1);
                all_failures.extend(failures);
            }
            Ok(())
        })();
        let result = match outcome {
            Ok(()) => TestResult {
                name: name.to_owned(),
                passed: all_failures.is_empty(),
                failures: all_failures,
                error: None,
                error_kind: None,
            },
            Err(e) => TestResult {
                name: name.to_owned(),
                passed: false,
                failures: Vec::new(),
                error: Some(e.message()),
                error_kind: Some(e.kind().to_owned()),
            },
        };
        (result, Some(rt))
    }

    /// Evaluates a setup form and applies the mutations it builds.
    fn apply_setup(rt: &mut Runtime, form: &Expr) -> Result<(), Fail> {
        let built = rt.interp().eval(form, &None)?;
        rt.apply_setup(&built)?;
        Ok(())
    }

    /// Runs one form of a test body and returns its failures.
    fn run_form(&mut self, rt: &mut Runtime, form: &Expr, idx: usize) -> Vec<String> {
        let ExprKind::List(items) = &form.kind else {
            return vec![format!("Form {idx}: Invalid form")];
        };
        if items.is_empty() {
            return vec![format!("Form {idx}: Invalid form")];
        }
        let Some(head) = self.sym(&items[0]) else {
            return vec![format!("Form {idx}: Form must start with symbol")];
        };
        match head.as_str() {
            "assert" => {
                let failures = self.run_assert(rt, items, idx);
                self.rec(
                    rt,
                    "assert",
                    Some(form),
                    vec![
                        ("passed", Json::Bool(failures.is_empty())),
                        (
                            "failures",
                            Json::Arr(failures.iter().map(|f| Json::str(f)).collect()),
                        ),
                    ],
                );
                failures
            }
            "until" => {
                let failures = self.run_until(rt, items, idx);
                self.set_at(Some(idx.to_string()));
                self.set_iter(None);
                let iterations = self.until_iterations;
                self.rec(
                    rt,
                    "until",
                    Some(form),
                    vec![
                        ("iterations", Json::Int(iterations)),
                        ("passed", Json::Bool(failures.is_empty())),
                        (
                            "failures",
                            Json::Arr(failures.iter().map(|f| Json::str(f)).collect()),
                        ),
                    ],
                );
                failures
            }
            "do" | "wait" | "advance" | "go" => self.run_action_form(rt, form, idx),
            "run" => self.run_run(rt, items, idx),
            name if SETUP_FORMS.contains(&name) => {
                // Inline setup: the same constructor calls as :setup, applied now.
                match Self::apply_setup(rt, form) {
                    Ok(()) => {
                        self.rec(rt, "effect", Some(form), vec![("error", Json::Null)]);
                        Vec::new()
                    }
                    Err(e) => {
                        self.rec(
                            rt,
                            "effect",
                            Some(form),
                            vec![("error", Json::str(e.kind()))],
                        );
                        vec![format!("Form {idx}: Setup error - {}", e.message())]
                    }
                }
            }
            other => vec![format!("Form {idx}: Unknown form type '{other}'")],
        }
    }

    /// `(do ...)`, `(go ...)`, `(wait ...)`: executes it, remembers the
    /// result for the assertions that follow, and fails the test on an engine
    /// error.
    fn run_action_form(&mut self, rt: &mut Runtime, form: &Expr, idx: usize) -> Vec<String> {
        match self.execute_action(rt, form) {
            Ok(result) => {
                self.last_result = Some(result);
                self.fail_on_engine_error(&idx.to_string())
            }
            Err(e) => vec![format!("Form {idx}: {}", e.message())],
        }
    }

    /// Fails the test if the last result is an engine error: those are bugs,
    /// never intended game outcomes.
    fn fail_on_engine_error(&self, idx: &str) -> Vec<String> {
        match &self.last_result {
            Some(r) if r.outcome == OutcomeKind::Error => {
                let detail = r.error.clone().unwrap_or_else(|| "engine error".to_owned());
                vec![format!("Form {idx}: engine error: {detail}")]
            }
            _ => Vec::new(),
        }
    }

    /// `(run ACTION-LIST)`: executes a list of actions.
    fn run_run(&mut self, rt: &mut Runtime, items: &[Expr], idx: usize) -> Vec<String> {
        if items.len() < 2 {
            return vec![format!("Run {idx}: Missing action list")];
        }
        let mut list_expr = items[1].clone();
        if let Some(sym) = self.sym(&list_expr) {
            match self.globals.get(&sym) {
                Some(found) => list_expr = found.clone(),
                None => return vec![format!("Run {idx}: Unknown symbol '{sym}'")],
            }
        }
        let mut actions: Vec<Expr> = Vec::new();
        if let ExprKind::List(parts) = &list_expr.kind {
            let quoted = parts.len() == 2 && self.sym(&parts[0]).as_deref() == Some("quote");
            if quoted {
                match &parts[1].kind {
                    ExprKind::List(inner) => actions.clone_from(inner),
                    _ => return vec![format!("Run {idx}: Quoted value must be a list")],
                }
            } else {
                actions.clone_from(parts);
            }
        }
        if actions.is_empty() {
            return vec![format!("Run {idx}: Empty action list")];
        }
        let mut failures = Vec::new();
        for (i, action) in actions.iter().enumerate() {
            let i = i + 1;
            if !matches!(action.kind, ExprKind::List(_)) {
                failures.push(format!("Run {idx}.{i}: Invalid action (not a list)"));
                continue;
            }
            self.set_at(Some(format!("{idx}.{i}")));
            match self.execute_action(rt, action) {
                Ok(result) => {
                    self.last_result = Some(result);
                    failures.extend(self.fail_on_engine_error(&format!("{idx}.{i}")));
                }
                Err(e) => failures.push(format!("Run {idx}.{i}: {}", e.message())),
            }
        }
        failures
    }

    // --- assert ------------------------------------------------------------

    /// `(assert PREDICATE)`: the expectation predicates are checked here;
    /// anything else is evaluated against the world.
    fn run_assert(&mut self, rt: &mut Runtime, items: &[Expr], idx: usize) -> Vec<String> {
        let Some(predicate) = items.get(1) else {
            return vec![format!("Assert {idx}: Missing predicate")];
        };
        let head = match &predicate.kind {
            ExprKind::List(p) if !p.is_empty() => self.sym(&p[0]),
            _ => None,
        };
        if let Some(head) = head.filter(|h| is_expectation(h)) {
            if RESULT_PREDICATES.contains(&head.as_str()) && self.last_result.is_none() {
                return vec![format!(
                    "Assert {idx}: {} - no action result to check",
                    self.text(predicate)
                )];
            }
            // A state predicate with no action taken uses a dummy result.
            let result = self
                .last_result
                .clone()
                .unwrap_or_else(|| ActionResult::new(OutcomeKind::Success));
            return self
                .check_expectation(rt, &result, predicate)
                .into_iter()
                .map(|f| format!("Assert {idx}: {f}"))
                .collect();
        }
        match rt.interp().eval(predicate, &None) {
            Ok(v) if v.is_truthy() => Vec::new(),
            Ok(_) => vec![format!("Assert {idx}: {} is false", self.text(predicate))],
            Err(e) => vec![format!(
                "Assert {idx}: Error evaluating {}: {}",
                self.text(predicate),
                e.message
            )],
        }
    }

    /// The expected value of a predicate argument, as a runtime value. A list
    /// or map form stays an unevaluated form in Python and is never equal to
    /// a value; it becomes a function here (equal only to itself), which no
    /// property or context entry can be.
    fn expected(&self, e: &Expr) -> Value {
        match &e.kind {
            ExprKind::Symbol(n) => Value::str(self.names.resolve(*n)),
            ExprKind::Str(s) => Value::str(s),
            ExprKind::Int(i) => Value::Int(*i),
            ExprKind::Bool(b) => Value::Bool(*b),
            ExprKind::Keyword(n) => Value::Keyword(*n),
            ExprKind::List(_) | ExprKind::Map(_) => Value::Fn(Rc::new(grue::Function::Builtin(
                grue::Builtin::new("unevaluated form", 0, None, |_, _| Ok(Value::Nil)),
            ))),
        }
    }

    /// The runtime's entity for a name written in a predicate, if the world
    /// has state for it.
    fn object(rt: &mut Runtime, name: &str) -> Option<grue::Name> {
        let n = rt.interp().names().get(name)?;
        rt.has_object(n).then_some(n)
    }

    #[allow(clippy::too_many_lines)]
    fn check_expectation(
        &mut self,
        rt: &mut Runtime,
        result: &ActionResult,
        pred: &Expr,
    ) -> Vec<String> {
        let ExprKind::List(p) = &pred.kind else {
            return vec![format!("Invalid predicate: {}", self.text(pred))];
        };
        let Some(name) = p.first().and_then(|h| self.sym(h)) else {
            return vec![format!(
                "Predicate must start with symbol: {}",
                self.text(pred)
            )];
        };
        let arity = |n: usize, usage: &str| -> Option<String> {
            (p.len() != n + 1).then(|| {
                format!(
                    "{usage} requires {n} argument{}",
                    if n == 1 { "" } else { "s" }
                )
            })
        };
        let one = |f: String| vec![f];
        match name.as_str() {
            "outcome?" => {
                if let Some(f) = arity(1, "(outcome? EXPECTED)") {
                    return one(f);
                }
                let expected = self.name_or_str_plain(&p[1]);
                if Some(result.outcome.as_str()) == expected.as_deref() {
                    Vec::new()
                } else {
                    one(format!(
                        "Expected outcome '{}', got '{}'",
                        expected.unwrap_or_else(|| self.text(&p[1])),
                        result.outcome.as_str()
                    ))
                }
            }
            "context?" => {
                if let Some(f) = arity(2, "(context? KEY VALUE)") {
                    return one(f);
                }
                let key = self.name_or_str_plain(&p[1]).unwrap_or_default();
                // `true` / `false` written as symbols become booleans.
                let expected = match &p[2].kind {
                    ExprKind::Symbol(n) => {
                        let text = self.names.resolve(*n);
                        match text.to_lowercase().as_str() {
                            "true" => Value::Bool(true),
                            "false" => Value::Bool(false),
                            _ => Value::str(text),
                        }
                    }
                    _ => self.expected(&p[2]),
                };
                // `dict(result.context)`: the last entry of a key wins.
                let found = result.context.iter().rev().find(|(k, _)| *k == key);
                match found {
                    None => one(format!("Context missing key '{key}'")),
                    Some((_, v)) if !loose_eq(v, &expected, rt.names()) => one(format!(
                        "Context['{key}'] expected '{}', got '{}'",
                        py_str(&expected, rt.names()),
                        py_str(v, rt.names())
                    )),
                    Some(_) => Vec::new(),
                }
            }
            "output?" => {
                if let Some(f) = arity(1, "(output? TEXT)") {
                    return one(f);
                }
                let expected = match &p[1].kind {
                    ExprKind::Symbol(n) => self.names.resolve(*n).to_owned(),
                    ExprKind::Str(s) => s.clone(),
                    ExprKind::Int(i) => i.to_string(),
                    ExprKind::Bool(true) => "True".to_owned(),
                    ExprKind::Bool(false) => "False".to_owned(),
                    _ => self.text(&p[1]),
                };
                if result.output.iter().any(|o| o.text.contains(&expected)) {
                    Vec::new()
                } else {
                    let shown = if result.output.is_empty() {
                        "(no output)".to_owned()
                    } else {
                        result
                            .output
                            .iter()
                            .map(|o| o.text.as_str())
                            .collect::<Vec<_>>()
                            .join(" | ")
                    };
                    one(format!(
                        "Expected output containing '{expected}', got: {shown}"
                    ))
                }
            }
            "player-at?" => {
                if let Some(f) = arity(1, "(player-at? ROOM)") {
                    return one(f);
                }
                let expected = self.name_or_str_plain(&p[1]);
                let actual = rt
                    .player_location()
                    .map(|l| rt.names().resolve(l).to_owned())
                    .unwrap_or_default();
                if expected.as_deref() == Some(actual.as_str()) {
                    Vec::new()
                } else {
                    one(format!(
                        "Expected player at '{}', got '{actual}'",
                        expected.unwrap_or_else(|| self.text(&p[1]))
                    ))
                }
            }
            "has-flag?" | "no-flag?" | "not-flag?" => {
                let usage = format!("({name} OBJ FLAG)");
                if let Some(f) = arity(2, &usage) {
                    return one(f);
                }
                let obj = self.name_or_str_plain(&p[1]).unwrap_or_default();
                // Flag names are lowercase properties.
                let flag = self
                    .name_or_str_plain(&p[2])
                    .unwrap_or_default()
                    .to_lowercase();
                let Some(entity) = Self::object(rt, &obj) else {
                    return one(format!("Unknown object: {obj}"));
                };
                let set = rt
                    .interp()
                    .names()
                    .get(&flag)
                    .and_then(|f| rt.raw_property(entity, f))
                    .is_some_and(|v| v.is_flag_set());
                match (name.as_str(), set) {
                    ("has-flag?", false) => {
                        one(format!("Object '{obj}' missing property '{flag}'"))
                    }
                    ("has-flag?", true) | (_, false) => Vec::new(),
                    (_, true) => one(format!("Object '{obj}' has unexpected property '{flag}'")),
                }
            }
            "loc?" => {
                if let Some(f) = arity(2, "(loc? OBJ EXPECTED)") {
                    return one(f);
                }
                let obj = self.name_or_str_plain(&p[1]).unwrap_or_default();
                let expected = self.name_or_str_plain(&p[2]);
                // `nil` means no location.
                let expected = expected.filter(|e| e != "nil");
                let Some(entity) = Self::object(rt, &obj) else {
                    return one(format!("Unknown object: {obj}"));
                };
                let actual = rt
                    .object_location(entity)
                    .map(|l| rt.names().resolve(l).to_owned());
                if actual == expected {
                    Vec::new()
                } else {
                    let show = |v: &Option<String>| v.clone().unwrap_or_else(|| "None".to_owned());
                    one(format!(
                        "Object '{obj}' at '{}', expected '{}'",
                        show(&actual),
                        show(&expected)
                    ))
                }
            }
            "prop?" => {
                if let Some(f) = arity(3, "(prop? OBJ PROP EXPECTED)") {
                    return one(f);
                }
                let obj = self.name_or_str_plain(&p[1]).unwrap_or_default();
                let prop = self.name_or_str_plain(&p[2]).unwrap_or_default();
                // No `true`/`false`/`nil` conversion here: a symbol is its name.
                let expected = self.expected(&p[3]);
                let Some(entity) = Self::object(rt, &obj) else {
                    return one(format!("Unknown object: {obj}"));
                };
                let actual = rt
                    .interp()
                    .names()
                    .get(&prop)
                    .and_then(|n| rt.raw_property(entity, n))
                    .unwrap_or(Value::Nil);
                if loose_eq(&actual, &expected, rt.names()) {
                    Vec::new()
                } else {
                    one(format!(
                        "Property '{obj}.{prop}' is '{}', expected '{}'",
                        py_str(&actual, rt.names()),
                        py_str(&expected, rt.names())
                    ))
                }
            }
            "queued?" => {
                if let Some(f) = arity(1, "(queued? EVENT)") {
                    return one(f);
                }
                // The event's name, without a leading `@`.
                let event = self.name_or_str_plain(&p[1]).unwrap_or_default();
                let event = event.strip_prefix('@').unwrap_or(&event).to_owned();
                if Self::queued(rt, &event).is_some() {
                    Vec::new()
                } else {
                    one(format!("Event '{event}' is not queued"))
                }
            }
            "not-queued?" => {
                if let Some(f) = arity(1, "(not-queued? EVENT)") {
                    return one(f);
                }
                // The name is taken as written: `@event` never matches the
                // queue's plain names, so this passes vacuously for an entity.
                let event = self.name_or_str_plain(&p[1]).unwrap_or_default();
                if Self::queued(rt, &event).is_some() {
                    one(format!("Event '{event}' should not be queued"))
                } else {
                    Vec::new()
                }
            }
            "queue-countdown?" => {
                if let Some(f) = arity(2, "(queue-countdown? EVENT N)") {
                    return one(f);
                }
                let event = self.name_or_str_plain(&p[1]).unwrap_or_default();
                // `nil` means indefinite; any other symbol never equals a number.
                let expected: Option<Value> = match &p[2].kind {
                    ExprKind::Symbol(n) if self.names.resolve(*n) == "nil" => None,
                    ExprKind::Int(i) => Some(Value::Int(*i)),
                    _ => Some(Value::Nil),
                };
                let shown = match &p[2].kind {
                    ExprKind::Int(i) => i.to_string(),
                    ExprKind::Symbol(n) => self.names.resolve(*n).to_owned(),
                    _ => self.text(&p[2]),
                };
                match Self::queued(rt, &event) {
                    None => one(format!(
                        "Event '{event}' is not queued (expected countdown {})",
                        if expected.is_none() {
                            "None".to_owned()
                        } else {
                            shown
                        }
                    )),
                    Some(actual) => {
                        let same = match (&actual, &expected) {
                            (None, None) => true,
                            (Some(a), Some(Value::Int(e))) => a == e,
                            _ => false,
                        };
                        if same {
                            Vec::new()
                        } else {
                            one(format!(
                                "Event '{event}' countdown is {}, expected {}",
                                actual.map_or_else(|| "None".to_owned(), |a| a.to_string()),
                                if expected.is_none() {
                                    "None".to_owned()
                                } else {
                                    shown
                                }
                            ))
                        }
                    }
                }
            }
            "death?" | "victory?" => {
                let usage = format!("({name} EXPECTED)");
                if let Some(f) = arity(1, &usage) {
                    return one(f);
                }
                let expected = match &p[1].kind {
                    ExprKind::Symbol(n) => Some(self.names.resolve(*n).to_lowercase() == "true"),
                    ExprKind::Bool(b) => Some(*b),
                    _ => None,
                };
                let key = if name == "death?" { "death" } else { "victory" };
                // The first `death`/`victory` key of the context; no such key
                // is neither true nor false, so `(death? false)` fails then.
                let actual = result
                    .context
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| *v == Value::Bool(true));
                if actual.is_some() && actual == expected {
                    Vec::new()
                } else {
                    let show = |v: Option<bool>| match v {
                        None => "None".to_owned(),
                        Some(true) => "True".to_owned(),
                        Some(false) => "False".to_owned(),
                    };
                    one(format!(
                        "Expected {key}={}, got {key}={}",
                        show(expected),
                        show(actual)
                    ))
                }
            }
            _ => match rt.interp().eval(pred, &None) {
                Ok(v) if v.is_truthy() => Vec::new(),
                Ok(_) => one(format!("Predicate failed: {}", self.text(pred))),
                Err(e) => one(format!(
                    "Error evaluating {}: {}",
                    self.text(pred),
                    e.message
                )),
            },
        }
    }

    /// A symbol's name or a string's text (not a keyword's).
    fn name_or_str_plain(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Symbol(n) => Some(self.names.resolve(*n).to_owned()),
            ExprKind::Str(s) => Some(s.clone()),
            _ => None,
        }
    }

    /// The countdown of the event queued under the plain name `event`.
    fn queued(rt: &Runtime, event: &str) -> Option<Option<i64>> {
        rt.queue()
            .into_iter()
            .find(|(e, _)| rt.names().resolve(*e).strip_prefix('@') == Some(event))
            .map(|(_, countdown)| countdown)
    }

    // --- until -------------------------------------------------------------

    /// `(until PREDICATE ACTION...)`: loops until the predicate is true (at
    /// most 100 times). The body's results are not kept for assertions. A
    /// body item that is not a list is noted and skipped; an action that
    /// raises ends the loop.
    fn run_until(&mut self, rt: &mut Runtime, items: &[Expr], idx: usize) -> Vec<String> {
        let mut failures = Vec::new();
        if items.len() < 3 {
            failures.push(format!(
                "Until {idx}: Requires predicate and at least one action"
            ));
            return failures;
        }
        let predicate = &items[1];
        let actions = &items[2..];
        self.until_iterations = 0;
        for iteration in 0..MAX_ITERATIONS {
            match rt.interp().eval(predicate, &None) {
                Ok(v) if v.is_truthy() => return failures,
                Ok(_) => {}
                Err(e) => {
                    failures.push(format!(
                        "Until {idx}: Error evaluating predicate: {}",
                        e.message
                    ));
                    return failures;
                }
            }
            let this = i64::try_from(iteration + 1).unwrap_or(i64::MAX);
            self.until_iterations = this;
            for (i, action) in actions.iter().enumerate() {
                let i = i + 1;
                self.set_at(Some(format!("{idx}.{i}")));
                self.set_iter(Some(this));
                if !matches!(action.kind, ExprKind::List(_)) {
                    failures.push(format!("Until {idx}.{i}: Invalid action"));
                    continue;
                }
                if let Err(e) = self.execute_action(rt, action) {
                    failures.push(format!("Until {idx}.{i}: {}", e.message()));
                    return failures;
                }
            }
        }
        failures.push(format!(
            "Until {idx}: Max iterations ({MAX_ITERATIONS}) reached, condition {} never became true",
            self.text(predicate)
        ));
        failures
    }

    // --- actions -----------------------------------------------------------

    /// Executes an action form and returns its result, recording a trace
    /// step.
    fn execute_action(&mut self, rt: &mut Runtime, action: &Expr) -> Result<ActionResult, Fail> {
        if self.tracer.is_none() {
            return self.execute_action_impl(rt, action);
        }
        let kind = match &action.kind {
            ExprKind::List(items) if !items.is_empty() => {
                self.sym(&items[0]).unwrap_or_else(|| "action".to_owned())
            }
            _ => "action".to_owned(),
        };
        self.wait_turns.clear();
        match self.execute_action_impl(rt, action) {
            Err(e) => {
                self.rec(
                    rt,
                    &kind,
                    Some(action),
                    vec![("result", Json::Null), ("error", Json::str(e.kind()))],
                );
                Err(e)
            }
            Ok(result) => {
                let mut fields = vec![
                    ("result", encode_result(&result, rt)),
                    ("error", Json::Null),
                ];
                if kind == "wait" || kind == "advance" {
                    let turns = self
                        .wait_turns
                        .iter()
                        .map(|turn| Json::Arr(turn.iter().map(|r| encode_result(r, rt)).collect()))
                        .collect();
                    fields.push(("turns", Json::Arr(turns)));
                }
                self.rec(rt, &kind, Some(action), fields);
                Ok(result)
            }
        }
    }

    fn execute_action_impl(
        &mut self,
        rt: &mut Runtime,
        action: &Expr,
    ) -> Result<ActionResult, Fail> {
        let ExprKind::List(items) = &action.kind else {
            return usage(format!("Invalid action: {}", self.text(action)));
        };
        if items.is_empty() {
            return usage(format!("Invalid action: {}", self.text(action)));
        }
        let Some(name) = self.sym(&items[0]) else {
            return usage(format!(
                "Action must start with symbol: {}",
                self.text(action)
            ));
        };
        match name.as_str() {
            "do" => {
                // (do TARGET :verb arg ...)
                let rest = &items[1..];
                if rest.len() < 2 {
                    return usage("(do TARGET :verb ...) requires target and verb");
                }
                let Some(target) = self.sym(&rest[0]) else {
                    return usage(format!("Target must be a symbol: {}", self.text(&rest[0])));
                };
                let Some(verb) = self.keyword(&rest[1]) else {
                    return usage(format!("Verb must be a keyword: {}", self.text(&rest[1])));
                };
                let args = rest[2..].iter().map(|a| rt.action_arg(a)).collect();
                Ok(rt.do_action(&target, &verb, args))
            }
            "go" => {
                // (go :direction D)
                let mut direction: Option<Value> = None;
                let mut i = 1;
                while i < items.len() {
                    if let Some(key) = self.keyword(&items[i]) {
                        let Some(value) = items.get(i + 1) else {
                            return usage(format!("Missing value for :{key}"));
                        };
                        if key == "direction" {
                            direction = Some(match &value.kind {
                                ExprKind::Symbol(n) => Value::str(self.names.resolve(*n)),
                                _ => rt.action_arg(value),
                            });
                        }
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                let Some(direction) = direction else {
                    return usage("(go ...) requires :direction");
                };
                Ok(rt.do_action("_movement", "go", vec![direction]))
            }
            "wait" | "advance" => {
                // Passes N turns (default 1), processing queued events each
                // turn; gives the first event error, else the last event
                // result.
                // (`true` is Python's int 1.)
                let count = match items.get(1).map(|e| &e.kind) {
                    None | Some(ExprKind::Bool(true)) => 1,
                    Some(ExprKind::Int(n)) if *n >= 1 => *n,
                    Some(_) => return usage(format!("({name} N): N must be a positive integer")),
                };
                let mut last: Option<ActionResult> = None;
                for _ in 0..count {
                    let results = rt.process_events();
                    self.wait_turns.push(results.clone());
                    for r in &results {
                        // Surface the first event error across all turns.
                        if r.outcome == OutcomeKind::Error {
                            return Ok(r.clone());
                        }
                    }
                    if let Some(r) = results.last() {
                        last = Some(r.clone());
                    }
                }
                Ok(last.unwrap_or_else(|| {
                    let mut r = ActionResult::new(OutcomeKind::Success);
                    r.context.push(("waited".to_owned(), Value::Bool(true)));
                    r
                }))
            }
            other => usage(format!("Unknown action type: {other}")),
        }
    }

    // --- groups and suites -------------------------------------------------

    /// Runs a `(test-group NAME :setup EFFECTS (test ...) ...)`: the group's
    /// setup runs before each test, then the test's own; each test gets a
    /// fresh world.
    pub fn run_test_group(&mut self, form: &[Expr]) -> Vec<TestResult> {
        if form.len() < 2 {
            return vec![TestResult::errored(
                "<invalid group>",
                "Test-group form too short",
            )];
        }
        let group_name = self.name_of(&form[1]);
        let mut group_setup: Vec<&Expr> = Vec::new();
        let mut nested: Vec<&[Expr]> = Vec::new();
        let mut i = 2;
        while i < form.len() {
            let item = &form[i];
            if let ExprKind::Keyword(key) = &item.kind {
                if i + 1 >= form.len() {
                    let key = self.names.resolve(*key);
                    return vec![TestResult::errored(
                        &group_name,
                        &format!("Missing value for :{key}"),
                    )];
                }
                if self.names.resolve(*key) == "setup"
                    && let ExprKind::List(list) = &form[i + 1].kind
                {
                    group_setup = list.iter().collect();
                }
                i += 2;
            } else if let ExprKind::List(parts) = &item.kind
                && !parts.is_empty()
            {
                if self.sym(&parts[0]).as_deref() == Some("test") {
                    nested.push(parts);
                }
                i += 1;
            } else {
                i += 1;
            }
        }

        let mut results = Vec::new();
        for test in nested {
            // A nested `(test)` with no name is a test error, as at top level.
            if test.len() < 2 {
                results.push(TestResult::errored(
                    &format!("{group_name} / <invalid>"),
                    "Test form too short",
                ));
                continue;
            }
            let test_name = test.get(1).map(|e| self.name_of(e)).unwrap_or_default();
            let full_name = format!("{group_name} / {test_name}");
            // The test's own :setup, and everything else in order.
            let mut own_setup: Vec<&Expr> = Vec::new();
            let mut others: Vec<&Expr> = Vec::new();
            let mut j = 2;
            while j < test.len() {
                let item = &test[j];
                if self.keyword(item).as_deref() == Some("setup") && j + 1 < test.len() {
                    if let ExprKind::List(list) = &test[j + 1].kind {
                        own_setup = list.iter().collect();
                    }
                    j += 2;
                } else {
                    others.push(item);
                    j += 1;
                }
            }
            let mut result = self.run_items(
                &test_name,
                &others,
                Some((group_setup.clone(), own_setup)),
                Some(&full_name),
            );
            result.name = full_name;
            results.push(result);
        }
        results
    }

    /// Runs every test in `source`.
    ///
    /// # Errors
    /// The reader's error if `source` does not read.
    pub fn run_suite(&mut self, source: &str) -> Result<Vec<TestResult>, GrueError> {
        let forms = parse_all(source, &mut self.names)?;
        let mut results = Vec::new();
        for form in &forms {
            let ExprKind::List(items) = &form.kind else {
                continue;
            };
            let Some(head) = items.first().and_then(|h| self.sym(h)) else {
                continue;
            };
            match head.as_str() {
                "test" => results.push(self.run_test(items, None)),
                "test-group" => results.extend(self.run_test_group(items)),
                "defn" => {
                    // A function for the file's tests. Checked once here, as
                    // Python evaluates it into the shared table.
                    let mut scratch =
                        grue::Interp::new(self.names.clone(), Rc::new(grue::EmptyWorld));
                    match scratch.eval(form, &None) {
                        Ok(_) => self.defns.push(form.clone()),
                        Err(e) => results.push(TestResult {
                            name: format!(
                                "defn {}",
                                items
                                    .get(1)
                                    .map_or_else(|| "?".to_owned(), |n| self.text(n))
                            ),
                            passed: false,
                            failures: Vec::new(),
                            error: Some(e.message.clone()),
                            error_kind: Some(e.kind.as_str().to_owned()),
                        }),
                    }
                }
                "def" if items.len() >= 3 => match self.sym(&items[1]) {
                    Some(name) => {
                        self.globals.insert(name, items[2].clone());
                    }
                    None => results.push(TestResult::errored(
                        &format!("def {}", self.text(&items[1])),
                        "def name must be a symbol",
                    )),
                },
                _ => {}
            }
        }
        Ok(results)
    }
}

/// Runs the tests of `test_source` against `game`, writing a trace if
/// `tracer` is given.
///
/// # Errors
/// The reader's error if the source does not read.
pub fn run_tests(
    game: Rc<Game>,
    world_path: &str,
    test_path: &str,
    test_source: &str,
    tracer: Option<TraceWriter>,
) -> Result<(TestSuiteResult, Option<TraceWriter>), GrueError> {
    let mut runner = Runner::new(game, tracer);
    let results = runner.run_suite(test_source)?;
    let suite = TestSuiteResult {
        world_path: world_path.to_owned(),
        test_path: test_path.to_owned(),
        results,
    };
    Ok((suite, runner.take_tracer()))
}
