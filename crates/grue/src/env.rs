//! The lexical environment: a persistent chain of bindings.
//!
//! `let`, function parameters, `for`/`doseq` and `match` bind by extending the
//! chain; closures keep the chain they were created in. A name is looked up
//! under its exact spelling, so `?x` and `x` are different variables.

use std::rc::Rc;

use grue_syntax::Name;

use crate::value::Value;

/// One binding and the rest of the chain.
#[derive(Debug)]
pub struct Binding {
    name: Name,
    value: Value,
    parent: Env,
}

/// A lexical environment. `None` is the empty environment.
pub type Env = Option<Rc<Binding>>;

/// `env` with `name` bound to `value`, shadowing any earlier binding.
#[must_use]
pub fn extend(env: &Env, name: Name, value: Value) -> Env {
    Some(Rc::new(Binding {
        name,
        value,
        parent: env.clone(),
    }))
}

/// The innermost binding of `name`, if any.
#[must_use]
pub fn lookup(env: &Env, name: Name) -> Option<&Value> {
    let mut at = env;
    while let Some(binding) = at {
        if binding.name == name {
            return Some(&binding.value);
        }
        at = &binding.parent;
    }
    None
}

impl Drop for Binding {
    /// Drops a long chain iteratively, so that a closure environment built by
    /// a long loop cannot overflow the native stack when it is released.
    fn drop(&mut self) {
        let mut next = self.parent.take();
        while let Some(rc) = next {
            match Rc::try_unwrap(rc) {
                Ok(mut binding) => next = binding.parent.take(),
                Err(_) => break,
            }
        }
    }
}
