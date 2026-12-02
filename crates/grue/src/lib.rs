//! The Grue language core. For now: the world model and the loader.
//!
//! A port of `src/grue/forms.py` and `src/grue/parser.py`. [`load_dir`] reads a
//! game directory into a [`GrueWorld`]; [`load_sources`] does the same for
//! text already in memory. Behavior bodies and conditions stay as
//! [`grue_syntax::Expr`] trees for the evaluator to come.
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
//! Bad input is reported with the file, line and column:
//!
//! ```
//! let err = grue::load_sources(&[("bad.grue", "(room)")]).unwrap_err();
//! assert_eq!(err.to_string(), "bad.grue:1:1: room requires a name");
//! ```

mod dump;
mod forms;
mod load;
mod source;
mod world;

pub use load::{LoadError, load_dir, load_sources, parse_sources};
pub use source::{Diagnostic, SourceFile, SourceMap};
pub use world::{
    Context, ExitTarget, GrueBehavior, GrueDefeat, GrueEvent, GrueExit, GrueFunction, GrueObject,
    GrueRoom, GrueVictory, GrueWorld, Param, ParamType, Properties, Rdesc, ScopedForm, VisualStyle,
};
