//! The Grue language core: the world model, the loader and the evaluator.
//!
//! A port of `src/grue/forms.py`, `src/grue/parser.py` and the pure part of
//! `src/grue/expr.py`. [`load_dir`] reads a game directory into a
//! [`GrueWorld`]; [`load_sources`] does the same for text already in memory.
//! Behavior bodies and conditions stay as [`grue_syntax::Expr`] trees, which
//! [`Interp`] evaluates to [`Value`]s against a [`WorldState`]. The semantics
//! are those of `docs/grue-semantics.md`; `tests/conformance/eval.grue` is
//! their executable form.
//!
//! ```
//! let world = grue::load_sources(&[(
//!     "mini.grue",
//!     "(world :name \"Mini\" :player @me)
//!      (room @hall :description \"A hall.\" :exits ((north :to @attic)))
//!      (room @attic :description \"An attic.\")",
//! )])
//! .unwrap();
//! assert_eq!(world.name, "Mini");
//! assert_eq!(world.rooms.len(), 2);
//! ```
//!
//! Evaluating needs no game at all:
//!
//! ```
//! let mut interp = grue::Interp::bare();
//! let v = interp.eval_source("(let ((?x 20)) (+ ?x 22))").unwrap();
//! assert_eq!(grue::readable(&v, interp.names()), "42");
//! let err = interp.eval_source("(/ 1 0)").unwrap_err();
//! assert_eq!(err.kind, grue::ErrorKind::DivByZero);
//! ```
//!
//! Bad input is reported with the file, line and column:
//!
//! ```
//! let err = grue::load_sources(&[("bad.grue", "(room)")]).unwrap_err();
//! assert_eq!(err.to_string(), "bad.grue:1:1: room requires a name");
//! ```

mod builtins;
mod dump;
mod effects;
mod env;
mod error;
mod eval;
mod forms;
mod game;
mod gamestate;
mod load;
mod print;
mod runtime;
mod save;
mod source;
mod state;
mod statedump;
mod value;
mod world;

pub use effects::{
    CONSTRUCTORS, Effect, EffectList, Mutation, MutationKind, Outcome, Output, as_effect_list,
    build_effects, construct, flatten_effects,
};
pub use env::Env;
pub use error::{ErrorKind, GrueError, MAX_CALL_DEPTH, Result};
pub use eval::{ACTION_BINDINGS, Bindings, Interp};
pub use game::{Behavior, EntityDef, EventDef, ExitDef, Game, GameError, Scope};
pub use gamestate::{EntityState, GameState, PropertyMap, QueueEntry};
pub use grue_syntax::{Interner, Name};
pub use load::{LoadError, load_dir, load_sources, parse_sources};
pub use print::{display, quote_string, readable, write_display, write_quoted, write_readable};
pub use runtime::{Action, ActionResult, OutcomeKind, OutputLine, Runtime};
pub use save::{
    Loaded, SAVE_VERSION, SaveData, SaveEntry, SaveError, SavedObject, SavedQueue, decode_save,
    list_saves, load_game, load_text, render_save, save_dir, save_game, save_path, saves_root,
    turn_map,
};
pub use source::{Diagnostic, SourceFile, SourceMap};
pub use state::{ENGINE_ENTITIES, EmptyWorld, Exit, WorldState};
pub use statedump::{Json, canonical_json, dump_state, encode_value, write_json};
pub use value::{Builtin, BuiltinFn, Closure, Function, List, Map, Value};
pub use world::{
    Context, DefKind, ExitTarget, GrueBehavior, GrueDefeat, GrueEvent, GrueExit, GrueFunction,
    GrueObject, GrueRoom, GrueVictory, GrueWorld, Param, ParamType, Properties, Rdesc, ScopedForm,
    VisualStyle,
};
