//! The effect and outcome constructors, and `(effects ...)`.
//!
//! Each constructor is an ordinary function whose arguments are evaluated
//! first (spec section 6); the checking and the values are in
//! [`crate::effects`].

use crate::effects::{build_effects, construct};
use crate::error::Result;
use crate::eval::Interp;
use crate::value::{Builtin, Value};

/// `fn(interp, args)` for the constructor `$name`.
macro_rules! constructor {
    ($name:literal) => {
        Builtin::new($name, 0, None, |interp, args| build($name, interp, args))
    };
}

pub(super) const TABLE: &[Builtin] = &[
    constructor!("move"),
    constructor!("take"),
    constructor!("set"),
    constructor!("set-in"),
    constructor!("inc"),
    constructor!("dec"),
    constructor!("queue"),
    constructor!("dequeue"),
    constructor!("expose"),
    constructor!("narrate"),
    constructor!("emphasize"),
    constructor!("sfx"),
    constructor!("say"),
    constructor!("focus"),
    constructor!("reveal"),
    constructor!("splash"),
    constructor!("success"),
    constructor!("blocked"),
    constructor!("victory"),
    constructor!("default"),
    constructor!("redirect"),
    Builtin::new("effects", 0, None, effects),
];

fn build(name: &str, interp: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    construct(name, args, interp.names())
        .expect("every name in the table is a constructor")
        .map(Value::from)
}

fn effects(_: &mut Interp<'_>, args: &[Value]) -> Result<Value> {
    build_effects(args).map(Value::from)
}
