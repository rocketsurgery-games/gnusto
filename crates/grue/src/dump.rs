//! A canonical JSON dump of a [`GrueWorld`], for conformance tests.
//!
//! `scripts/dump_world.py` writes the same JSON from the Python loader, and
//! `tests/world_dump.rs` requires the two to be equal. The dump is a test
//! artifact, not an API: it is shaped to be easy to produce from Python's
//! `GrueWorld`, not to be read back.
//!
//! Conventions (Python's side follows them):
//! - Code (behavior bodies, conditions, descriptions, `def` values) appears as
//!   its `to_string` text.
//! - Data values (property values, `:context`, `:rdesc` maps, `:visual-style`)
//!   appear as JSON, lowered the way Python's `sexpr_to_value` does, with one
//!   JSON shape per Grue type: `nil` is `null`, a string, integer or boolean is
//!   itself, a keyword is `{"kw": "name"}`, an entity is `{"entity": "@name"}`,
//!   any other symbol is `{"sym": "name"}`, a list is an array, and a map is
//!   `{"map": [[key, value], ...]}`. A map's keys are compared with Grue's `=`,
//!   so a repeated key keeps its first position and its last value.
//! - Insertion-ordered tables (rooms, properties, ...) are arrays of
//!   `[key, value]` pairs, because their order is part of the world; structs
//!   are objects (whose keys the comparison does not order).
//! - Parameter names are kept as written, `?` included. Spans and warnings are
//!   not dumped.

use grue_syntax::{Expr, ExprKind, Interner, to_string};
use indexmap::IndexMap;
use serde_json::{Value, json};

use crate::world::{
    Context, ExitTarget, GrueBehavior, GrueDefeat, GrueEvent, GrueExit, GrueFunction, GrueObject,
    GrueRoom, GrueVictory, GrueWorld, Param, ParamType, Properties, Rdesc, ScopedForm,
};

impl GrueWorld {
    /// The canonical JSON dump of this world; see the [module docs](self).
    #[must_use]
    pub fn to_json(&self) -> Value {
        let d = Dump { names: &self.names };
        let vs = &self.visual_style;
        json!({
            "name": self.name,
            "description": self.description,
            "intro": self.intro,
            "player": self.player,
            "dark_message": self.dark_message,
            "start_events": self.start_events,
            "visual_style": {
                "properties": d.props(&vs.properties),
                "swatches": vs.swatches.as_ref().map(|s| d.props(s)),
                "kinds": vs.kinds.as_ref().map(|k| {
                    pairs(k, |p| d.props(p))
                }),
            },
            "rooms": pairs(&self.rooms, |r| d.room(r)),
            "objects": pairs(&self.objects, |o| d.object(o)),
            "events": pairs(&self.events, |e| d.event(e)),
            "victory": self.victory.as_ref().map(|v| d.victory(v)),
            "defeat": pairs(&self.defeat, |x| d.defeat(x)),
            "defaults": pairs(&self.defaults, |b| d.behavior(b)),
            "constants": pairs(&self.constants, |e| d.code(e)),
            "functions": pairs(&self.functions, |f| d.function(f)),
        })
    }
}

fn pairs<V>(map: &IndexMap<String, V>, f: impl Fn(&V) -> Value) -> Value {
    Value::Array(map.iter().map(|(k, v)| json!([k, f(v)])).collect())
}

struct Dump<'a> {
    names: &'a Interner,
}

impl Dump<'_> {
    fn code(&self, e: &Expr) -> Value {
        Value::String(to_string(e, self.names))
    }

    fn opt_code(&self, e: Option<&Expr>) -> Value {
        e.map_or(Value::Null, |e| self.code(e))
    }

    /// A data value, lowered like Python's `sexpr_to_value`.
    fn value(&self, e: &Expr) -> Value {
        match &e.kind {
            ExprKind::Symbol(n) => {
                let name = self.names.resolve(*n);
                if name.eq_ignore_ascii_case("nil") {
                    Value::Null
                } else if name.starts_with('@') {
                    json!({"entity": name})
                } else {
                    json!({"sym": name})
                }
            }
            ExprKind::Keyword(n) => json!({"kw": self.names.resolve(*n)}),
            ExprKind::Str(s) => Value::String(s.clone()),
            ExprKind::Int(i) => json!(i),
            ExprKind::Bool(b) => json!(b),
            ExprKind::List(items) => Value::Array(items.iter().map(|i| self.value(i)).collect()),
            ExprKind::Map(kvs) => {
                let mut entries: Vec<(Value, Value)> = Vec::new();
                for (k, v) in kvs {
                    let (k, v) = (self.value(k), self.value(v));
                    match entries.iter_mut().find(|(seen, _)| *seen == k) {
                        Some(entry) => entry.1 = v,
                        None => entries.push((k, v)),
                    }
                }
                json!({"map": entries.into_iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>()})
            }
        }
    }

    fn props(&self, p: &Properties) -> Value {
        pairs(p, |e| self.value(e))
    }

    fn rdesc(&self, r: Option<&Rdesc>) -> Value {
        match r {
            None => Value::Null,
            Some(Rdesc::Brief(s)) => Value::String(s.clone()),
            Some(Rdesc::Variants(p)) => self.props(p),
        }
    }

    fn context(&self, c: &Context) -> Value {
        Value::Array(c.iter().map(|(k, v)| json!([k, self.value(v)])).collect())
    }

    fn param(p: &Param) -> Value {
        json!({"name": p.name, "type": p.ty.map(ParamType::as_str)})
    }

    fn behavior(&self, b: &GrueBehavior) -> Value {
        json!({
            "verb": b.verb,
            "params": b.params.iter().map(Self::param).collect::<Vec<_>>(),
            "body": self.code(&b.body),
        })
    }

    fn function(&self, f: &GrueFunction) -> Value {
        json!({
            "name": f.name,
            "params": f.params.iter().map(|p| &p.name).collect::<Vec<_>>(),
            "body": self.code(&f.body),
        })
    }

    fn scope(&self, scope: &[ScopedForm]) -> Value {
        Value::Array(
            scope
                .iter()
                .map(|s| match s {
                    ScopedForm::Def { name, value, .. } => {
                        json!({"def": {"name": name, "value": self.code(value)}})
                    }
                    ScopedForm::Defn(f) => json!({"defn": self.function(f)}),
                })
                .collect(),
        )
    }

    fn exit(&self, e: &GrueExit) -> Value {
        let (to, blocked) = match &e.target {
            ExitTarget::To(t) => (Some(t), None),
            ExitTarget::Blocked(m) => (None, Some(m)),
        };
        json!({
            "direction": e.direction,
            "to": to,
            "blocked": blocked,
            "via": e.via,
            "when": self.opt_code(e.when.as_ref()),
        })
    }

    fn room(&self, r: &GrueRoom) -> Value {
        json!({
            "name": r.name,
            "description": self.opt_code(r.description.as_ref()),
            "ldesc": self.opt_code(r.ldesc.as_ref()),
            "flags": r.flags,
            "exits": r.exits.iter().map(|e| self.exit(e)).collect::<Vec<_>>(),
            "properties": self.props(&r.properties),
            "behaviors": r.behaviors.iter().map(|b| self.behavior(b)).collect::<Vec<_>>(),
            "visible": r.visible,
            "scope": self.scope(&r.scope),
            "render": self.opt_code(r.render.as_ref()),
            "rdesc": self.rdesc(r.rdesc.as_ref()),
        })
    }

    fn object(&self, o: &GrueObject) -> Value {
        json!({
            "name": o.name,
            "description": self.opt_code(o.description.as_ref()),
            "ldesc": self.opt_code(o.ldesc.as_ref()),
            "location": o.location,
            "flags": o.flags,
            "properties": self.props(&o.properties),
            "behaviors": o.behaviors.iter().map(|b| self.behavior(b)).collect::<Vec<_>>(),
            "scope": self.scope(&o.scope),
            "render": self.opt_code(o.render.as_ref()),
            "rdesc": self.rdesc(o.rdesc.as_ref()),
        })
    }

    fn event(&self, e: &GrueEvent) -> Value {
        json!({
            "name": e.name,
            "location": e.location,
            "body": self.code(&e.body),
            "scope": self.scope(&e.scope),
            "rdesc": self.rdesc(e.rdesc.as_ref()),
        })
    }

    fn victory(&self, v: &GrueVictory) -> Value {
        json!({"when": self.code(&v.when), "context": self.context(&v.context)})
    }

    fn defeat(&self, d: &GrueDefeat) -> Value {
        json!({"name": d.name, "when": self.code(&d.when), "context": self.context(&d.context)})
    }
}
