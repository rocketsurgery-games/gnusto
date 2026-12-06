//! Helpers shared by the integration tests.

#![allow(dead_code)] // each test binary uses some of these

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use gnusto::{GameState, KnowledgeGraph, Llm, Llms};
use lm::{Backend, Error, Request, Response};
use serde_json::{Map, Value as Json, json};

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

/// Masks the engine's error wording, as `harness_fixtures.mask_errors` does:
/// the runtime's error messages are free text and conformance compares error
/// kinds (`docs/conformance.md`). `[game error] <message>` keeps a trailing
/// ` (error)`.
pub fn mask_errors(value: &mut Json) {
    const TAG: &str = "[game error] ";
    match value {
        Json::String(s) if s.contains(TAG) => {
            let mut out = String::new();
            let mut rest = s.as_str();
            while let Some(i) = rest.find(TAG) {
                out.push_str(&rest[..i]);
                out.push_str(TAG);
                out.push_str("<message>");
                let after = &rest[i + TAG.len()..];
                let line_end = after.find('\n').unwrap_or(after.len());
                if after[..line_end].ends_with(" (error)") {
                    out.push_str(" (error)");
                }
                rest = &after[line_end..];
            }
            out.push_str(rest);
            *s = out;
        }
        Json::Array(items) => items.iter_mut().for_each(mask_errors),
        Json::Object(map) => map.values_mut().for_each(mask_errors),
        _ => {}
    }
}

/// The knowledge-graph queries `harness_fixtures.kg_outputs` asks.
pub fn knowledge_outputs(kg: &KnowledgeGraph, state: &GameState, full: bool) -> Json {
    let first_word = state.room_name.split_whitespace().next().unwrap_or("x");
    let mut out = Map::new();
    out.insert("map".into(), json!(kg.map_summary()));
    out.insert("entities".into(), json!(kg.entities_summary()));
    out.insert("history".into(), json!(kg.history(None, None, 20)));
    out.insert("recall_room".into(), json!(kg.recall(&state.room)));
    out.insert(
        "history_room".into(),
        json!(kg.history(None, Some(&state.room), 20)),
    );
    out.insert("search_room".into(), json!(kg.search(first_word)));
    out.insert("search_the".into(), json!(kg.search("the")));
    let shown: Vec<&str> = state
        .visible_objects
        .iter()
        .take(2)
        .chain(state.inventory.iter().take(1))
        .map(|o| o.id.as_str())
        .collect();
    let recalled: Map<String, Json> = shown
        .iter()
        .map(|id| ((*id).to_owned(), json!(kg.recall(id))))
        .collect();
    out.insert("recall_entities".into(), Json::Object(recalled));
    if full {
        let nodes: Vec<&String> = kg.nodes.keys().collect();
        let rooms: Vec<&String> = kg
            .nodes
            .iter()
            .filter(|(_, n)| n.kind == gnusto::NodeKind::Room)
            .map(|(id, _)| id)
            .collect();
        out.insert(
            "recall_all".into(),
            Json::Object(
                nodes
                    .iter()
                    .map(|n| ((*n).clone(), json!(kg.recall(n))))
                    .collect(),
            ),
        );
        out.insert(
            "history_all".into(),
            Json::Object(
                nodes
                    .iter()
                    .map(|n| ((*n).clone(), json!(kg.history(Some(n), None, 20))))
                    .collect(),
            ),
        );
        out.insert(
            "history_rooms".into(),
            Json::Object(
                rooms
                    .iter()
                    .map(|n| ((*n).clone(), json!(kg.history(None, Some(n), 20))))
                    .collect(),
            ),
        );
        let words = ["key", "door", "you", "turn", "@", "xyzzy-no-match"];
        out.insert(
            "search_all".into(),
            Json::Object(
                words
                    .iter()
                    .map(|w| ((*w).to_owned(), json!(kg.search(w))))
                    .collect(),
            ),
        );
        out.insert("recall_unknown".into(), json!(kg.recall("@nothing-here")));
    }
    Json::Object(out)
}

/// `scripts/tui_fixtures.py`'s `scrub`: `home` becomes `$HOME`, every
/// `YYYY-MM-DDTHH:MM:SS` becomes `<TIME>`.
pub fn scrub(text: &str, home: &str) -> String {
    let text = text.replace(home, "$HOME");
    let bytes = text.as_bytes();
    let shape = b"dddd-dd-ddTdd:dd:dd";
    let is_time = |at: usize| {
        at + shape.len() <= bytes.len()
            && shape.iter().enumerate().all(|(i, s)| match s {
                b'd' => bytes[at + i].is_ascii_digit(),
                c => bytes[at + i] == *c,
            })
    };
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if is_time(at) {
            out.extend_from_slice(b"<TIME>");
            at += shape.len();
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).unwrap()
}
