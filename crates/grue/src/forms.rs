//! Top-level form handlers: a port of `src/grue/forms.py`.
//!
//! [`dispatch`] reads one top-level form and updates the [`GrueWorld`]. The
//! Python decorator registry is the `match` in `dispatch`; the compiler now
//! checks that every handler exists.
//!
//! Where Python accepted malformed input without a word (a stray item inside
//! `:properties`, a second body expression in `(fn ...)`, a keyword list that
//! stops at a positional argument) these handlers report an error, and where it
//! ignored an unknown keyword they record a warning. No game relies on either;
//! see the `Decision:` notes on gnusto-4ef2.

use grue_syntax::{Expr, ExprKind, Span, to_string};
use indexmap::IndexMap;

use crate::world::{
    Context, DefKind, ExitTarget, GrueBehavior, GrueDefeat, GrueEvent, GrueExit, GrueFunction,
    GrueObject, GrueRoom, GrueVictory, GrueWorld, Param, ParamType, Properties, Rdesc, ScopedForm,
    VisualStyle,
};

/// A form that could not be interpreted: what is wrong and where.
#[derive(Debug)]
pub(crate) struct FormError {
    pub span: Span,
    pub message: String,
}

type Res<T> = Result<T, FormError>;

fn fail<T>(span: Span, message: impl Into<String>) -> Res<T> {
    Err(FormError {
        span,
        message: message.into(),
    })
}

/// Interprets the top-level `form` into `world`.
pub(crate) fn dispatch(world: &mut GrueWorld, form: &Expr) -> Res<()> {
    let mut b = Builder { w: world };
    b.dispatch(form)
}

/// Keyword arguments `:key value ...` in source order. A repeated key keeps
/// the last value, as Python did.
struct Kwargs<'a> {
    pairs: Vec<(String, &'a Expr)>,
}

impl<'a> Kwargs<'a> {
    fn get(&self, key: &str) -> Option<&'a Expr> {
        self.pairs.iter().rev().find(|(k, _)| k == key).map(|p| p.1)
    }
}

struct Builder<'w> {
    w: &'w mut GrueWorld,
}

/// The name of a nested form that may appear in an entity body.
const NESTED_FORMS: [&str; 2] = ["def", "defn"];

impl Builder<'_> {
    fn dispatch(&mut self, form: &Expr) -> Res<()> {
        let ExprKind::List(items) = &form.kind else {
            return fail(
                form.span,
                format!("Expected top-level form, got {}", self.show(form)),
            );
        };
        let Some(head) = items.first() else {
            return fail(form.span, "Expected top-level form, got ()");
        };
        let Some(head_name) = self.symbol(head) else {
            return fail(
                head.span,
                format!("Expected form name, got {}", self.show(head)),
            );
        };
        // Form names are case-insensitive (`(ROOM ...)`), as in Python.
        match head_name.to_lowercase().as_str() {
            "world" => self.world_form(items),
            "room" => self.room_form(form, items),
            "object" => self.object_form(form, items),
            "victory" => self.victory_form(items, form.span),
            "defeat" => self.defeat_form(items, form.span),
            "event" => self.event_form(form, items),
            "default" => self.default_form(items, form.span),
            "defn" => {
                let f = self.defn(form, items)?;
                self.w.definitions.push((DefKind::Defn, f.name.clone()));
                self.w.functions.insert(f.name.clone(), f);
                Ok(())
            }
            "def" => {
                let (name, value) = self.def(form, items)?;
                self.w.definitions.push((DefKind::Def, name.clone()));
                self.w.constants.insert(name, value);
                Ok(())
            }
            // Test forms belong to the test runner.
            "test" => Ok(()),
            other => fail(head.span, format!("Unknown top-level form: {other}")),
        }
    }

    // --- helpers -----------------------------------------------------------

    fn show(&self, e: &Expr) -> String {
        to_string(e, &self.w.names)
    }

    fn symbol(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Symbol(n) => Some(self.w.names.resolve(*n).to_owned()),
            _ => None,
        }
    }

    fn keyword(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Keyword(n) => Some(self.w.names.resolve(*n).to_owned()),
            _ => None,
        }
    }

    fn expect_symbol(&self, e: &Expr, what: &str) -> Res<String> {
        self.symbol(e).map_or_else(
            || {
                fail(
                    e.span,
                    format!("Expected {what} (symbol), got {}", self.show(e)),
                )
            },
            Ok,
        )
    }

    fn expect_string(&self, e: &Expr, what: &str) -> Res<String> {
        match &e.kind {
            ExprKind::Str(s) => Ok(s.clone()),
            _ => fail(
                e.span,
                format!("Expected {what} (string), got {}", self.show(e)),
            ),
        }
    }

    fn expect_list<'e>(&self, e: &'e Expr, what: &str) -> Res<&'e [Expr]> {
        match &e.kind {
            ExprKind::List(items) => Ok(items),
            _ => fail(
                e.span,
                format!("Expected {what} list, got {}", self.show(e)),
            ),
        }
    }

    fn warn(&mut self, span: Span, message: impl Into<String>) {
        let d = self.w.sources.diagnostic(span, message);
        self.w.warnings.push(d);
    }

    /// Parses `:key value` pairs; anything that is not a keyword is an error.
    /// Unknown and repeated keys are warnings.
    fn kwargs<'a>(&mut self, items: &'a [Expr], known: &[&str], what: &str) -> Res<Kwargs<'a>> {
        let mut pairs: Vec<(String, &'a Expr)> = Vec::new();
        let mut i = 0;
        while i < items.len() {
            let Some(key) = self.keyword(&items[i]) else {
                return fail(
                    items[i].span,
                    format!(
                        "Unexpected item in {what}: {}. Expected a keyword argument.",
                        self.show(&items[i])
                    ),
                );
            };
            let Some(value) = items.get(i + 1) else {
                return fail(
                    items[i].span,
                    format!("Missing value for keyword :{key} in {what}"),
                );
            };
            self.note_key(&pairs, &key, known, items[i].span, what);
            pairs.push((key, value));
            i += 2;
        }
        Ok(Kwargs { pairs })
    }

    fn note_key(
        &mut self,
        seen: &[(String, &Expr)],
        key: &str,
        known: &[&str],
        span: Span,
        what: &str,
    ) {
        if !known.contains(&key) {
            self.warn(span, format!("Unknown keyword :{key} in {what} (ignored)"));
        } else if seen.iter().any(|(k, _)| k == key) {
            self.warn(
                span,
                format!("Keyword :{key} repeated in {what}; the last one wins"),
            );
        }
    }

    /// Splits an entity body into nested `def`/`defn` forms and keyword
    /// arguments, which may be interleaved.
    fn entity_body<'a>(
        &mut self,
        items: &'a [Expr],
        known: &[&str],
        what: &str,
    ) -> Res<(Vec<&'a Expr>, Kwargs<'a>)> {
        let mut nested = Vec::new();
        let mut pairs: Vec<(String, &'a Expr)> = Vec::new();
        let mut i = 0;
        while i < items.len() {
            let item = &items[i];
            if let Some(key) = self.keyword(item) {
                let Some(value) = items.get(i + 1) else {
                    return fail(
                        item.span,
                        format!("Missing value for keyword :{key} in {what}"),
                    );
                };
                self.note_key(&pairs, &key, known, item.span, what);
                pairs.push((key, value));
                i += 2;
                continue;
            }
            let head = match &item.kind {
                ExprKind::List(l) => l.first().and_then(|h| self.symbol(h)),
                _ => None,
            };
            match head {
                Some(h) if NESTED_FORMS.contains(&h.as_str()) => nested.push(item),
                Some(h) => {
                    return fail(
                        item.span,
                        format!(
                            "Unexpected form ({h} ...) in {what} body. Only {NESTED_FORMS:?} \
                             forms are allowed. Did you mean to use a keyword like :{h}?"
                        ),
                    );
                }
                None => {
                    return fail(
                        item.span,
                        format!(
                            "Unexpected item in {what} body: {}. Expected keyword argument \
                             (like :description) or nested form (like (def ...)).",
                            self.show(item)
                        ),
                    );
                }
            }
            i += 1;
        }
        Ok((nested, Kwargs { pairs }))
    }

    fn flags(&self, e: &Expr) -> Res<Vec<String>> {
        let items = self.expect_list(e, "flags")?;
        items
            .iter()
            .map(|f| {
                self.symbol(f).map_or_else(
                    || {
                        fail(
                            f.span,
                            format!("Expected flag symbol, got {}", self.show(f)),
                        )
                    },
                    Ok,
                )
            })
            .collect()
    }

    /// `(:k v :k v ...)`. Values stay unevaluated expressions.
    fn properties(&self, e: &Expr) -> Res<Properties> {
        let items = self.expect_list(e, "properties")?;
        let mut props = Properties::new();
        let mut i = 0;
        while i < items.len() {
            let Some(key) = self.keyword(&items[i]) else {
                return fail(
                    items[i].span,
                    format!(
                        "Expected property keyword, got {}. Properties are written \
                         (:name value ...)",
                        self.show(&items[i])
                    ),
                );
            };
            let Some(value) = items.get(i + 1) else {
                return fail(items[i].span, format!("Missing value for property :{key}"));
            };
            props.insert(key, value.clone());
            i += 2;
        }
        Ok(props)
    }

    fn rdesc(&self, e: &Expr, where_: &str) -> Res<Rdesc> {
        match &e.kind {
            ExprKind::Str(s) => Ok(Rdesc::Brief(s.clone())),
            ExprKind::List(_) => Ok(Rdesc::Variants(self.properties(e)?)),
            _ => fail(
                e.span,
                format!(
                    "{where_} :rdesc must be a string or a (:variant \"brief\" ...) map, got {}",
                    self.show(e)
                ),
            ),
        }
    }

    /// `{:mechanism "push-bar" :note "auto-closing"}`: a map literal with
    /// keyword keys. Values are literal data, kept unevaluated.
    fn context(&self, e: &Expr) -> Res<Context> {
        let ExprKind::Map(pairs) = &e.kind else {
            return fail(
                e.span,
                format!(
                    "Expected a context map {{:key value ...}}, got {}",
                    self.show(e)
                ),
            );
        };
        pairs
            .iter()
            .map(|(k, v)| {
                let key = self.keyword(k).map_or_else(
                    || {
                        fail(
                            k.span,
                            format!("Context keys must be keywords, got {}", self.show(k)),
                        )
                    },
                    Ok,
                )?;
                Ok((key, v.clone()))
            })
            .collect()
    }

    fn exits(&mut self, e: &Expr) -> Res<Vec<GrueExit>> {
        let items = self.expect_list(e, "exits")?;
        let mut out = Vec::new();
        for item in items {
            let ExprKind::List(parts) = &item.kind else {
                return fail(
                    item.span,
                    format!("Expected exit form, got {}", self.show(item)),
                );
            };
            let Some(first) = parts.first() else {
                return fail(item.span, "Expected exit form, got ()");
            };
            let direction = self.expect_symbol(first, "exit direction")?;
            let kw = self.kwargs(
                &parts[1..],
                &["to", "via", "when", "blocked"],
                &format!("exit {direction}"),
            )?;
            let via = kw
                .get("via")
                .map(|v| self.expect_symbol(v, "exit via"))
                .transpose()?;
            let when = kw.get("when").cloned();
            // A message-only blocked exit (ZIL string/SORRY exit) carries a
            // message and no destination; :blocked and :to are exclusive.
            let target = match (kw.get("to"), kw.get("blocked")) {
                (Some(_), Some(_)) => {
                    return fail(
                        item.span,
                        format!("Exit {direction} cannot have both :to and :blocked"),
                    );
                }
                (_, Some(msg)) => {
                    ExitTarget::Blocked(self.expect_string(msg, "exit blocked message")?)
                }
                (Some(to), None) => ExitTarget::To(self.expect_symbol(to, "exit destination")?),
                (None, None) => {
                    return fail(
                        item.span,
                        format!("Exit {direction} missing :to destination"),
                    );
                }
            };
            out.push(GrueExit {
                direction,
                target,
                via,
                when,
            });
        }
        Ok(out)
    }

    /// `(?a ?b)` or `(?a :entity ?b)`. Names are kept as written.
    fn params(&self, items: &[Expr], require_question_mark: bool) -> Res<Vec<Param>> {
        let mut params = Vec::new();
        let mut i = 0;
        while i < items.len() {
            let p = &items[i];
            let Some(name) = self.symbol(p) else {
                return fail(
                    p.span,
                    format!("Expected parameter symbol, got {}", self.show(p)),
                );
            };
            if require_question_mark && !name.starts_with('?') {
                return fail(p.span, format!("Expected ?param, got {name}"));
            }
            let mut ty = None;
            if let Some(next) = items.get(i + 1)
                && let Some(type_name) = self.keyword(next)
            {
                ty = Some(match type_name.as_str() {
                    "entity" => ParamType::Entity,
                    "string" => ParamType::String,
                    "number" => ParamType::Number,
                    "symbol" => ParamType::Symbol,
                    _ => {
                        return fail(
                            next.span,
                            format!(
                                "Unknown parameter type :{type_name} for {name}. Expected one \
                                 of: entity, number, string, symbol"
                            ),
                        );
                    }
                });
                i += 1;
            }
            params.push(Param { name, ty });
            i += 1;
        }
        Ok(params)
    }

    /// `(:verb (fn (?p) body) :verb2 bare-function-name ...)`, or a symbol
    /// naming an earlier `def` of such a list.
    fn behaviors(&mut self, e: &Expr) -> Res<Vec<GrueBehavior>> {
        // A symbol refers to an earlier `(def name '(...))`.
        let resolved;
        let mut list = e;
        if let Some(name) = self.symbol(e) {
            let Some(value) = self.w.constants.get(&name) else {
                return fail(e.span, format!("Unknown behavior reference: {name}"));
            };
            let mut value = value;
            // `def` keeps the raw AST, quote included.
            if let ExprKind::List(l) = &value.kind
                && l.len() == 2
                && self.symbol(&l[0]).as_deref() == Some("quote")
            {
                value = &l[1];
            }
            if !matches!(value.kind, ExprKind::List(_)) {
                return fail(
                    e.span,
                    format!(
                        "Behavior reference '{name}' must be a quoted list, got {}",
                        self.show(value)
                    ),
                );
            }
            resolved = value.clone();
            list = &resolved;
        }
        let items = self.expect_list(list, "behaviors")?;

        let mut out = Vec::new();
        let mut i = 0;
        while i < items.len() {
            let Some(verb) = self.keyword(&items[i]) else {
                return fail(
                    items[i].span,
                    format!(
                        "Expected :verb in behaviors, got {}. Behaviors are written \
                         (:verb (fn (?params) body) ...)",
                        self.show(&items[i])
                    ),
                );
            };
            let Some(fn_expr) = items.get(i + 1) else {
                return fail(
                    items[i].span,
                    format!("Missing function or (fn ...) after :{verb}"),
                );
            };
            i += 2;

            // A bare symbol names a function; the behavior calls it with no
            // arguments, resolved at run time.
            if matches!(fn_expr.kind, ExprKind::Symbol(_)) {
                out.push(GrueBehavior {
                    verb,
                    params: Vec::new(),
                    body: Expr {
                        kind: ExprKind::List(vec![fn_expr.clone()]),
                        span: fn_expr.span,
                    },
                });
                continue;
            }

            let ExprKind::List(parts) = &fn_expr.kind else {
                return fail(
                    fn_expr.span,
                    format!(
                        "Expected (fn ...) or symbol after :{verb}, got {}",
                        self.show(fn_expr)
                    ),
                );
            };
            let Some(first) = parts.first() else {
                return fail(
                    fn_expr.span,
                    format!("Expected (fn ...) or symbol after :{verb}, got ()"),
                );
            };
            if self.symbol(first).as_deref() != Some("fn") {
                return fail(
                    first.span,
                    format!(
                        "Expected 'fn' or symbol after :{verb}, got {}",
                        self.show(first)
                    ),
                );
            }
            if parts.len() < 3 {
                return fail(
                    fn_expr.span,
                    format!("Expected (fn (params) body) for :{verb}"),
                );
            }
            let ExprKind::List(param_items) = &parts[1].kind else {
                return fail(
                    parts[1].span,
                    format!(
                        "In :{verb} params: expected a parameter list, got {}",
                        self.show(&parts[1])
                    ),
                );
            };
            let params = self.params(param_items, true)?;
            out.push(GrueBehavior {
                verb,
                params,
                body: self.do_body(&parts[2..]),
            });
        }
        Ok(out)
    }

    /// `(defn name (params) body...)` and the docstring variants.
    fn defn(&mut self, form: &Expr, items: &[Expr]) -> Res<GrueFunction> {
        if items.len() < 4 {
            return fail(
                form.span,
                format!(
                    "'defn' expects at least 3 arguments, got {}",
                    items.len() - 1
                ),
            );
        }
        let Some(name) = self.symbol(&items[1]) else {
            return fail(
                items[1].span,
                format!(
                    "'defn' name must be a symbol, got: {}",
                    self.show(&items[1])
                ),
            );
        };
        // `(defn name "doc" (params) body...)` or `(defn name (params) body...)`
        let (params_expr, body_exprs) = if matches!(items[2].kind, ExprKind::Str(_)) {
            (&items[3], &items[4..])
        } else {
            (&items[2], &items[3..])
        };
        let ExprKind::List(param_items) = &params_expr.kind else {
            return fail(
                params_expr.span,
                format!(
                    "'defn' params must be a list, got: {}",
                    self.show(params_expr)
                ),
            );
        };
        let params = self.params(param_items, false).map_err(|e| FormError {
            message: format!("In 'defn {name}' params: {}", e.message),
            ..e
        })?;
        // A leading string is a docstring (Scheme style) and is dropped.
        let body_exprs = match body_exprs.first() {
            Some(Expr {
                kind: ExprKind::Str(_),
                ..
            }) => &body_exprs[1..],
            _ => body_exprs,
        };
        if body_exprs.is_empty() {
            return fail(form.span, "'defn' requires at least one body expression");
        }
        let body = self.do_body(body_exprs);
        Ok(GrueFunction {
            name,
            params,
            body,
            span: form.span,
        })
    }

    /// One body form as it is, several wrapped in `(do ...)`: no form is ever
    /// dropped (spec section 2). `body_exprs` is not empty.
    fn do_body(&mut self, body_exprs: &[Expr]) -> Expr {
        match body_exprs {
            [one] => one.clone(),
            [first, .., last] => {
                let head = Expr {
                    kind: ExprKind::Symbol(self.w.names.intern("do")),
                    span: Span::new(first.span.start, first.span.start),
                };
                let mut list = vec![head];
                list.extend(body_exprs.iter().cloned());
                Expr {
                    kind: ExprKind::List(list),
                    span: first.span.cover(last.span),
                }
            }
            [] => unreachable!("a body has at least one form"),
        }
    }

    /// `(def name value)`; the value is stored unevaluated.
    fn def(&mut self, form: &Expr, items: &[Expr]) -> Res<(String, Expr)> {
        if items.len() != 3 {
            return fail(
                form.span,
                format!(
                    "'def' expects 2 arguments (name, value), got {}",
                    items.len() - 1
                ),
            );
        }
        let Some(name) = self.symbol(&items[1]) else {
            return fail(
                items[1].span,
                format!("'def' name must be a symbol, got: {}", self.show(&items[1])),
            );
        };
        Ok((name, items[2].clone()))
    }

    /// Nested `def`/`defn` forms, read with the same rules as top-level ones.
    fn scope(&mut self, nested: &[&Expr]) -> Res<Vec<ScopedForm>> {
        let mut out = Vec::new();
        for form in nested {
            let ExprKind::List(items) = &form.kind else {
                unreachable!("entity_body only collects lists")
            };
            if self.symbol(&items[0]).as_deref() == Some("def") {
                let (name, value) = self.def(form, items)?;
                out.push(ScopedForm::Def {
                    name,
                    value,
                    span: form.span,
                });
            } else {
                out.push(ScopedForm::Defn(self.defn(form, items)?));
            }
        }
        Ok(out)
    }

    // --- forms -------------------------------------------------------------

    fn world_form(&mut self, items: &[Expr]) -> Res<()> {
        let kw = self.kwargs(
            &items[1..],
            &[
                "name",
                "description",
                "intro",
                "visual-style",
                "player",
                "dark-message",
                "start-events",
            ],
            "world",
        )?;
        if let Some(e) = kw.get("name") {
            self.w.name = self.expect_string(e, "world name")?;
        }
        if let Some(e) = kw.get("description") {
            self.w.description = self.expect_string(e, "world description")?;
        }
        if let Some(e) = kw.get("intro") {
            self.w.intro = self.expect_string(e, "world intro")?;
        }
        if let Some(e) = kw.get("visual-style") {
            self.w.visual_style = self.visual_style(e)?;
        }
        if let Some(e) = kw.get("player") {
            self.w.player = self.expect_symbol(e, "world player")?;
        }
        if let Some(e) = kw.get("dark-message") {
            self.w.dark_message = self.expect_string(e, "world dark-message")?;
        }
        if let Some(e) = kw.get("start-events") {
            let ExprKind::List(list) = &e.kind else {
                return fail(e.span, "world :start-events must be a list of event names");
            };
            self.w.start_events = list
                .iter()
                .map(|x| self.expect_symbol(x, "start event"))
                .collect::<Res<_>>()?;
        }
        Ok(())
    }

    /// `:visual-style (:prompt ".." :swatches (..) :kinds (:room (..) ..))`.
    fn visual_style(&self, e: &Expr) -> Res<VisualStyle> {
        let mut props = self.properties(e)?;
        let swatches = props
            .shift_remove("swatches")
            .map(|s| self.properties(&s))
            .transpose()?;
        let kinds = props
            .shift_remove("kinds")
            .map(|k| {
                let items = self.expect_list(&k, "visual-style :kinds")?;
                let mut kinds: IndexMap<String, Properties> = IndexMap::new();
                let mut i = 0;
                while i < items.len() {
                    let Some(kind) = self.keyword(&items[i]) else {
                        return fail(
                            items[i].span,
                            format!(
                                "Expected kind keyword in :kinds, got {}",
                                self.show(&items[i])
                            ),
                        );
                    };
                    let Some(spec) = items.get(i + 1) else {
                        return fail(items[i].span, format!("Missing value for keyword :{kind}"));
                    };
                    kinds.insert(kind, self.properties(spec)?);
                    i += 2;
                }
                Ok(kinds)
            })
            .transpose()?;
        Ok(VisualStyle {
            properties: props,
            swatches,
            kinds,
        })
    }

    fn room_form(&mut self, form: &Expr, items: &[Expr]) -> Res<()> {
        let Some(name_expr) = items.get(1) else {
            return fail(form.span, "room requires a name");
        };
        let name = self.expect_symbol(name_expr, "room name")?;
        let what = format!("room {name}");
        let (nested, kw) = self.entity_body(
            &items[2..],
            &[
                "description",
                "ldesc",
                "flags",
                "exits",
                "properties",
                "behaviors",
                "visible",
                "render",
                "rdesc",
            ],
            &what,
        )?;
        let visible = match kw.get("visible") {
            None => Vec::new(),
            Some(v) => {
                let ExprKind::List(list) = &v.kind else {
                    return fail(
                        v.span,
                        format!("room :visible must be a list, got {}", self.show(v)),
                    );
                };
                list.iter()
                    .map(|x| self.expect_symbol(x, "visible item"))
                    .collect::<Res<_>>()?
            }
        };
        let room = GrueRoom {
            description: kw.get("description").cloned(),
            ldesc: kw.get("ldesc").cloned(),
            flags: kw
                .get("flags")
                .map(|e| self.flags(e))
                .transpose()?
                .unwrap_or_default(),
            exits: kw
                .get("exits")
                .map(|e| self.exits(e))
                .transpose()?
                .unwrap_or_default(),
            properties: kw
                .get("properties")
                .map(|e| self.properties(e))
                .transpose()?
                .unwrap_or_default(),
            behaviors: kw
                .get("behaviors")
                .map(|e| self.behaviors(e))
                .transpose()?
                .unwrap_or_default(),
            visible,
            scope: self.scope(&nested)?,
            render: kw.get("render").cloned(),
            rdesc: kw.get("rdesc").map(|e| self.rdesc(e, &what)).transpose()?,
            span: form.span,
            name,
        };
        self.note_redefinition(
            self.w.rooms.contains_key(&room.name),
            "room",
            &room.name,
            form.span,
        );
        self.w.rooms.insert(room.name.clone(), room);
        Ok(())
    }

    fn object_form(&mut self, form: &Expr, items: &[Expr]) -> Res<()> {
        let Some(name_expr) = items.get(1) else {
            return fail(form.span, "object requires a name");
        };
        let name = self.expect_symbol(name_expr, "object name")?;
        let what = format!("object {name}");
        let (nested, kw) = self.entity_body(
            &items[2..],
            &[
                "description",
                "ldesc",
                "location",
                "flags",
                "properties",
                "behaviors",
                "render",
                "rdesc",
                // Accepted by Python without effect; real games carry them.
                "fdesc",
                "text",
            ],
            &what,
        )?;
        let location = kw
            .get("location")
            .map(|e| self.expect_symbol(e, "object location"))
            .transpose()?
            .filter(|l| l != "nil");
        let obj = GrueObject {
            description: kw.get("description").cloned(),
            ldesc: kw.get("ldesc").cloned(),
            location,
            flags: kw
                .get("flags")
                .map(|e| self.flags(e))
                .transpose()?
                .unwrap_or_default(),
            properties: kw
                .get("properties")
                .map(|e| self.properties(e))
                .transpose()?
                .unwrap_or_default(),
            behaviors: kw
                .get("behaviors")
                .map(|e| self.behaviors(e))
                .transpose()?
                .unwrap_or_default(),
            scope: self.scope(&nested)?,
            render: kw.get("render").cloned(),
            rdesc: kw.get("rdesc").map(|e| self.rdesc(e, &what)).transpose()?,
            span: form.span,
            name,
        };
        self.note_redefinition(
            self.w.objects.contains_key(&obj.name),
            "object",
            &obj.name,
            form.span,
        );
        self.w.objects.insert(obj.name.clone(), obj);
        Ok(())
    }

    fn event_form(&mut self, form: &Expr, items: &[Expr]) -> Res<()> {
        let Some(name_expr) = items.get(1) else {
            return fail(form.span, "event requires a name");
        };
        let name = self.expect_symbol(name_expr, "event name")?;
        let what = format!("event {name}");
        let (nested, kw) =
            self.entity_body(&items[2..], &["on-turn", "location", "rdesc"], &what)?;
        let Some(body) = kw.get("on-turn") else {
            return fail(form.span, format!("event {name} requires :on-turn handler"));
        };
        let event = GrueEvent {
            location: kw
                .get("location")
                .map(|e| self.expect_symbol(e, "event location"))
                .transpose()?,
            body: body.clone(),
            scope: self.scope(&nested)?,
            rdesc: kw.get("rdesc").map(|e| self.rdesc(e, &what)).transpose()?,
            span: form.span,
            name,
        };
        self.note_redefinition(
            self.w.events.contains_key(&event.name),
            "event",
            &event.name,
            form.span,
        );
        self.w.events.insert(event.name.clone(), event);
        Ok(())
    }

    fn victory_form(&mut self, items: &[Expr], span: Span) -> Res<()> {
        let kw = self.kwargs(&items[1..], &["when", "context"], "victory")?;
        let Some(when) = kw.get("when") else {
            return fail(span, "victory requires :when condition");
        };
        let context = kw
            .get("context")
            .map(|c| self.context(c))
            .transpose()?
            .unwrap_or_default();
        self.w.victory = Some(GrueVictory {
            when: when.clone(),
            context,
        });
        Ok(())
    }

    fn defeat_form(&mut self, items: &[Expr], span: Span) -> Res<()> {
        let Some(name_expr) = items.get(1) else {
            return fail(span, "defeat requires a name");
        };
        let name = self.expect_symbol(name_expr, "defeat name")?;
        let kw = self.kwargs(&items[2..], &["when", "context"], &format!("defeat {name}"))?;
        let Some(when) = kw.get("when") else {
            return fail(span, "defeat requires :when condition");
        };
        let context = kw
            .get("context")
            .map(|c| self.context(c))
            .transpose()?
            .unwrap_or_default();
        self.w.defeat.insert(
            name.clone(),
            GrueDefeat {
                name,
                when: when.clone(),
                context,
            },
        );
        Ok(())
    }

    fn default_form(&mut self, items: &[Expr], span: Span) -> Res<()> {
        if items.len() != 3 {
            return fail(
                span,
                format!(
                    "Expected (default VERB BODY), got {} arguments",
                    items.len() - 1
                ),
            );
        }
        let verb = self.expect_symbol(&items[1], "default verb")?;
        self.w.defaults.insert(
            verb.clone(),
            GrueBehavior {
                verb,
                params: Vec::new(),
                body: items[2].clone(),
            },
        );
        Ok(())
    }

    fn note_redefinition(&mut self, exists: bool, kind: &str, name: &str, span: Span) {
        if exists {
            self.warn(
                span,
                format!("{kind} {name} defined again; the later definition replaces the earlier"),
            );
        }
    }
}
