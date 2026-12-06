//! Helpers shared by the integration tests.

#![allow(dead_code)] // each test binary uses some of these

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use gnusto::{Llm, Llms};
use lm::{Backend, Error, Request, Response};
use serde_json::Value as Json;

/// One scripted exchange: what the model is expected to be sent (if checked),
/// and what it answers.
pub struct Call {
    /// The request as JSON (`system`, `messages`, ...), compared when set.
    pub expect: Option<Json>,
    /// The reply text, or the text of a transport error.
    pub reply: Result<String, String>,
}

impl Call {
    /// An answer to whatever is asked.
    pub fn say(reply: &str) -> Call {
        Call {
            expect: None,
            reply: Ok(reply.to_owned()),
        }
    }
}

#[derive(Default)]
struct State {
    queue: VecDeque<Call>,
    seen: Vec<Request>,
    /// What went wrong, for the test to report: a panic in a backend would be
    /// swallowed into an `LLM error` block by the loop.
    problems: Vec<String>,
}

/// A scripted model: answers the queued calls in order, records every request,
/// and notes a request that is not the one expected, or arrives with nothing
/// queued.
#[derive(Clone, Default)]
pub struct Scripted {
    state: Arc<Mutex<State>>,
    /// How a request is turned to JSON for comparison (masking, normalising).
    #[allow(clippy::type_complexity)]
    view: Option<Arc<dyn Fn(&Request) -> Json + Send + Sync>>,
}

impl Scripted {
    pub fn new() -> Scripted {
        Scripted::default()
    }

    /// Compares requests through `view`.
    pub fn viewing(view: impl Fn(&Request) -> Json + Send + Sync + 'static) -> Scripted {
        Scripted {
            state: Arc::default(),
            view: Some(Arc::new(view)),
        }
    }

    pub fn queue(&self, calls: impl IntoIterator<Item = Call>) {
        self.state.lock().unwrap().queue.extend(calls);
    }

    /// The requests received so far.
    pub fn seen(&self) -> Vec<Request> {
        self.state.lock().unwrap().seen.clone()
    }

    /// How many calls are still queued.
    pub fn pending(&self) -> usize {
        self.state.lock().unwrap().queue.len()
    }

    /// Everything that went wrong so far.
    pub fn problems(&self) -> Vec<String> {
        self.state.lock().unwrap().problems.clone()
    }

    /// A role of a session served by this script.
    pub fn llm(&self, local: bool) -> Llm {
        Llm::new(Box::new(self.clone()), Some(0.7), 2048, local)
    }

    /// All three roles, served by this script, as in Python (one model).
    pub fn llms(&self) -> Llms {
        Llms {
            interpret: self.llm(false),
            summarize: self.llm(false),
            hint: self.llm(false),
        }
    }
}

impl Backend for Scripted {
    fn name(&self) -> String {
        "scripted".into()
    }

    fn stream(&self, request: &Request, on_text: &mut dyn FnMut(&str)) -> Result<Response, Error> {
        let mut state = self.state.lock().unwrap();
        state.seen.push(request.clone());
        let Some(call) = state.queue.pop_front() else {
            let n = state.seen.len();
            state
                .problems
                .push(format!("request {n} with nothing queued"));
            return Err(Error::Transport("script exhausted".into()));
        };
        if let (Some(expect), Some(view)) = (&call.expect, &self.view) {
            let actual = view(request);
            if &actual != expect {
                let n = state.seen.len();
                state.problems.push(format!(
                    "request {n} differs\n  python: {expect}\n  rust:   {actual}"
                ));
            }
        }
        match call.reply {
            Ok(text) => {
                on_text(&text);
                Ok(Response {
                    text,
                    model: "scripted".into(),
                    ..Response::default()
                })
            }
            Err(message) => Err(Error::Transport(message)),
        }
    }
}
