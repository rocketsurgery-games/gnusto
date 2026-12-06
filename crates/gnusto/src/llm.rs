//! The LLM side of the agent: what the model is told, what it may answer, and
//! how its answer is read.
//!
//! A port of `src/gnusto/llm.py` and the prompts of `src/gnusto/agent.py` and
//! `commands.py`, over the [`lm`] crate's [`Backend`](lm::Backend):
//!
//! * [`PARSING_ONLY_PROMPT`], [`SUMMARIZE_PROMPT`] and [`HINT_PROMPT`] are the
//!   Python prompts byte for byte (`src/prompts/*.txt`, dumped from Python and
//!   compared again by the conformance test).
//! * [`agent_response_schema`] is the structured-output schema, hand-written to
//!   equal `AGENT_RESPONSE_SCHEMA`. [`Tool`] is the one list of tools; the
//!   schema's `tool` enum is built from it.
//! * [`parse_response`] turns the reply into an [`AgentResponse`].
//! * [`Llm`] sends a [`Prompt`] to a backend as one role of the session.
//!
//! The session runs the model in parse-only mode (`parsing_only=True` in
//! Python, its default): the model picks actions and the engine writes all
//! text, so the response's `blocks` are never read here, though the schema still
//! offers them, as Python's does.

use lm::{Backend, Format, Message, Request};
use serde_json::{Value, json};

/// The system prompt: the model only selects actions.
pub const PARSING_ONLY_PROMPT: &str = include_str!("prompts/parse_only.txt");

/// The system prompt of the call that compresses old turns into a paragraph.
pub const SUMMARIZE_PROMPT: &str = include_str!("prompts/summarize.txt");

/// The system prompt of the `/hint` call.
pub const HINT_PROMPT: &str = include_str!("prompts/hint.txt");

/// What a message with no text is sent as. Python sends the empty string,
/// which Anthropic's API rejects (the `LiteLLM` layer papered over it); a turn
/// that printed nothing has an empty narrative, so this happens in real play.
pub const EMPTY_MESSAGE: &str = "(no output)";

/// An action or knowledge query the model asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tool {
    /// `do_action`: a verb on an entity.
    DoAction,
    /// `move`: one room in a direction.
    Move,
    /// `wait`: pass a turn.
    Wait,
    /// `look`: re-describe the room (free).
    Look,
    /// `recall`: what is known about an entity.
    Recall,
    /// `map`: the explored rooms.
    Map,
    /// `history`: what happened.
    History,
    /// `search`: knowledge by keyword.
    Search,
    /// A name the schema does not offer (a model off its schema); the loop
    /// answers `Unknown action: ...`.
    Other(String),
}

impl Tool {
    /// The tools the schema offers, in its order.
    pub const NAMES: [&'static str; 8] = [
        "do_action",
        "move",
        "wait",
        "look",
        "recall",
        "map",
        "history",
        "search",
    ];

    /// The tool called `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Tool {
        match name {
            "do_action" => Tool::DoAction,
            "move" => Tool::Move,
            "wait" => Tool::Wait,
            "look" => Tool::Look,
            "recall" => Tool::Recall,
            "map" => Tool::Map,
            "history" => Tool::History,
            "search" => Tool::Search,
            other => Tool::Other(other.to_owned()),
        }
    }

    /// The name, as in the schema.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Tool::DoAction => "do_action",
            Tool::Move => "move",
            Tool::Wait => "wait",
            Tool::Look => "look",
            Tool::Recall => "recall",
            Tool::Map => "map",
            Tool::History => "history",
            Tool::Search => "search",
            Tool::Other(name) => name,
        }
    }
}

/// One action the model asked for (`ActionRequest`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    /// What kind of action.
    pub tool: Tool,
    /// `do_action`: the entity; `recall`, `history`, `search`: the scope or
    /// keyword.
    pub target: Option<String>,
    /// `do_action`: the verb.
    pub verb: Option<String>,
    /// `do_action`: the arguments. `None` is a `null` the model sent, which
    /// the conversation echoes back as `null`; an absent field is `[]`.
    pub args: Option<Vec<String>>,
    /// `move`: the direction.
    pub direction: Option<String>,
}

impl Action {
    fn of(tool: Tool) -> Action {
        Action {
            tool,
            target: None,
            verb: None,
            args: Some(Vec::new()),
            direction: None,
        }
    }

    /// `do_action`: `verb` on `target`, with `args`.
    #[must_use]
    pub fn do_action(target: &str, verb: &str, args: &[&str]) -> Action {
        Action {
            target: Some(target.to_owned()),
            verb: Some(verb.to_owned()),
            args: Some(args.iter().map(|a| (*a).to_owned()).collect()),
            ..Action::of(Tool::DoAction)
        }
    }

    /// `move` in `direction`.
    #[must_use]
    pub fn go(direction: &str) -> Action {
        Action {
            direction: Some(direction.to_owned()),
            ..Action::of(Tool::Move)
        }
    }

    /// `wait`.
    #[must_use]
    pub fn wait() -> Action {
        Action::of(Tool::Wait)
    }

    /// `look`.
    #[must_use]
    pub fn look() -> Action {
        Action::of(Tool::Look)
    }

    /// The action as `json.dumps` writes it into the conversation: the five
    /// fields in a fixed order, with Python's separators.
    fn echo(&self) -> String {
        let text = |v: &Option<String>| v.as_deref().map_or("null".to_owned(), py_json_string);
        let args = match &self.args {
            None => "null".to_owned(),
            Some(args) => {
                let items: Vec<String> = args.iter().map(|a| py_json_string(a)).collect();
                format!("[{}]", items.join(", "))
            }
        };
        format!(
            "{{\"tool\": {}, \"target\": {}, \"verb\": {}, \"args\": {}, \"direction\": {}}}",
            py_json_string(self.tool.name()),
            text(&self.target),
            text(&self.verb),
            args,
            text(&self.direction),
        )
    }
}

/// What the model answered: actions to run, and whether to stop and hand back
/// to the player.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentResponse {
    /// The actions, in order.
    pub actions: Vec<Action>,
    /// Stop after running them, and wait for the player.
    pub needs_player_input: bool,
}

impl AgentResponse {
    /// The response as the assistant's turn in the conversation, as Python's
    /// `json.dumps({"actions": [...], "needs_player_input": ...})` writes it
    /// (ASCII-only, `", "` and `": "` separators).
    #[must_use]
    pub fn echo(&self) -> String {
        let actions: Vec<String> = self.actions.iter().map(Action::echo).collect();
        format!(
            "{{\"actions\": [{}], \"needs_player_input\": {}}}",
            actions.join(", "),
            self.needs_player_input
        )
    }
}

/// A string as Python's `json.dumps` (`ensure_ascii`) writes it.
fn py_json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            c => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
    out
}

/// Reads the model's reply (`_parse_structured_response`).
///
/// [`lm::Response::json`] has already dropped a `<think>` block and a code
/// fence. Missing fields take Python's defaults: no `tool` is `wait`, no
/// `args` is `[]`, no `needs_player_input` is false. A reply that is not a JSON
/// object is an empty response that hands back to the player (Python's parse
/// error, whose error block parse-only mode never shows).
#[must_use]
pub fn parse_response(reply: &lm::Response) -> AgentResponse {
    let Ok(Value::Object(data)) = reply.json::<Value>() else {
        return AgentResponse {
            actions: Vec::new(),
            needs_player_input: true,
        };
    };
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_owned);
    let actions = data
        .get("actions")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| Action {
                    tool: Tool::from_name(
                        item.get("tool").and_then(Value::as_str).unwrap_or("wait"),
                    ),
                    target: text(item.get("target")),
                    verb: text(item.get("verb")),
                    args: match item.get("args") {
                        None => Some(Vec::new()),
                        Some(Value::Array(args)) => Some(
                            args.iter()
                                .map(|a| a.as_str().map_or_else(|| a.to_string(), str::to_owned))
                                .collect(),
                        ),
                        Some(_) => None,
                    },
                    direction: text(item.get("direction")),
                })
                .collect()
        })
        .unwrap_or_default();
    AgentResponse {
        actions,
        needs_player_input: data
            .get("needs_player_input")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }
}

/// The structured-output schema of [`AgentResponse`]: `AGENT_RESPONSE_SCHEMA`
/// of `llm.py`.
///
/// Every object sets `additionalProperties`, and no `enum` sits on a nullable
/// type; Anthropic's strict mode rejects both (`gnusto-ntr.30`).
///
/// The order of the keys matters: a model fills a schema's properties in the
/// order it lists them. Gemini, given an action's properties as `args,
/// direction, target, tool, verb` (what sorted keys give), left out the
/// optional `target`, so every "take the key" failed (`gnusto-7107`). This is
/// Python's order, and it holds only because `serde_json` is built with
/// `preserve_order`; the tests pin it.
#[must_use]
pub fn agent_response_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "actions": {
                "type": "array",
                "description": "Game actions to execute. Execute these in order.",
                "items": {
                    "type": "object",
                    "properties": {
                        "tool": {
                            "type": "string",
                            "enum": Tool::NAMES,
                            "description": "The type of action or knowledge query. Use 'look' to re-describe the current room (a free action; do not use 'wait' for looking)."
                        },
                        "target": {
                            "type": "string",
                            "description": "For do_action: the object ID (e.g., @hacker, @door)"
                        },
                        "verb": {
                            "type": "string",
                            "description": "For do_action: the action verb (e.g., examine, take, ask)"
                        },
                        "args": {
                            "type": "array",
                            "items": {"type": "string"},
                            "description": "For do_action: arguments for the behavior. For <@param> parameters, pass an entity ID (e.g., \"@master-key\"). For <param> parameters (no @), pass a literal value."
                        },
                        "direction": {
                            "type": "string",
                            "description": "For move: the direction (north, south, etc.)"
                        }
                    },
                    "required": ["tool"],
                    "additionalProperties": false
                }
            },
            "blocks": {
                "type": "array",
                "description": "Content blocks for the narrative output. Each block has a type and text, plus optional fields.",
                "items": {
                    "type": "object",
                    "properties": {
                        "type": {
                            "type": "string",
                            "enum": [
                                "narrate", "speak", "think", "ambient", "reveal",
                                "focus", "caption", "splash", "sfx"
                            ],
                            "description": "Block type"
                        },
                        "text": {
                            "type": "string",
                            "description": "The text content of the block"
                        },
                        "speaker": {
                            "type": ["string", "null"],
                            "description": "For speak: the speaker entity ID (e.g., @hacker)"
                        },
                        "manner": {
                            "type": ["string", "null"],
                            "description": "For speak: how they say it (e.g., whispering, shouting)"
                        },
                        "entity": {
                            "type": ["string", "null"],
                            "description": "For reveal/focus/splash: the entity ID to show an image of"
                        },
                        "deploy": {
                            "type": "string",
                            "enum": ["feature", "inset", "background"],
                            "description": "For reveal/focus: how to surface the asset — 'feature' (large), 'inset' (small framed plate), 'background'. Omit for the default."
                        },
                        "beat": {
                            "type": "string",
                            "enum": ["aside", "normal", "emphasis"],
                            "description": "Pacing intent (engine maps to size/emphasis): 'emphasis' for a dramatic beat, 'aside' for a throwaway aside, omit/normal otherwise"
                        },
                        "group": {
                            "type": ["string", "null"],
                            "description": "For small panels (reveal/focus/caption/sfx): a shared tag binding CONSECUTIVE blocks into one comic TIER (a row). Give 2-3 adjacent small panels the same tag. Omit for standalone panels."
                        }
                    },
                    "required": ["type", "text"],
                    "additionalProperties": false
                }
            },
            "needs_player_input": {
                "type": "boolean",
                "description": "Set to true to stop and ask the player what to do next (e.g., something unexpected happened)"
            }
        },
        "required": ["actions", "needs_player_input"],
        "additionalProperties": false
    })
}

/// A conversation to send: the system prompt and the turns after it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prompt {
    /// The system prompt.
    pub system: String,
    /// User and assistant turns, oldest first.
    pub messages: Vec<Message>,
}

impl Prompt {
    /// A prompt with a system message and no turns.
    #[must_use]
    pub fn new(system: &str) -> Prompt {
        Prompt {
            system: system.to_owned(),
            messages: Vec::new(),
        }
    }

    /// Adds a user turn.
    pub fn user(&mut self, text: impl Into<String>) {
        self.messages.push(Message::user_text(text));
    }

    /// Adds an assistant turn.
    pub fn assistant(&mut self, text: impl Into<String>) {
        self.messages.push(Message::assistant_text(text));
    }
}

/// One role of the session: a backend and how to call it.
pub struct Llm {
    backend: Box<dyn Backend>,
    /// Sampling temperature; `None` leaves it to the service.
    pub temperature: Option<f32>,
    /// The reply's token limit.
    pub max_tokens: u32,
    /// A local model server (Python's `api_base`): the system prompt starts
    /// with `/no_think`, and a structured request asks for a JSON object, not
    /// a schema, which these servers do not all enforce.
    pub local: bool,
}

impl Llm {
    /// A role served by `backend`.
    #[must_use]
    pub fn new(
        backend: Box<dyn Backend>,
        temperature: Option<f32>,
        max_tokens: u32,
        local: bool,
    ) -> Llm {
        Llm {
            backend,
            temperature,
            max_tokens,
            local,
        }
    }

    /// The request for `prompt`: the schema, or JSON-object mode, for a
    /// structured call.
    #[must_use]
    pub fn request(&self, prompt: &Prompt, structured: bool) -> Request {
        let system = if self.local {
            format!("/no_think\n{}", prompt.system)
        } else {
            prompt.system.clone()
        };
        let mut messages = prompt.messages.clone();
        for message in &mut messages {
            for part in &mut message.parts {
                if let lm::Part::Text { text } = part
                    && text.is_empty()
                {
                    EMPTY_MESSAGE.clone_into(text);
                }
            }
        }
        let format = match (structured, self.local) {
            (false, _) => Format::Text,
            (true, true) => Format::Json,
            (true, false) => Format::Schema {
                name: "agent_response".to_owned(),
                schema: agent_response_schema(),
            },
        };
        Request {
            system: Some(system),
            messages,
            format,
            max_tokens: Some(self.max_tokens),
            temperature: self.temperature,
        }
    }

    /// Asks for the next actions (`chat_structured`).
    ///
    /// # Errors
    /// The backend's: a transport or service failure, after its retries.
    pub fn chat_structured(&self, prompt: &Prompt) -> Result<AgentResponse, lm::Error> {
        let reply = self.backend.complete(&self.request(prompt, true))?;
        Ok(parse_response(&reply))
    }

    /// Asks for plain text (`chat`): the summary, a hint.
    ///
    /// # Errors
    /// The backend's.
    pub fn chat(&self, prompt: &Prompt) -> Result<String, lm::Error> {
        Ok(self.backend.complete(&self.request(prompt, false))?.text)
    }
}

/// The three roles of a session, named as in the [`lm::Config`]: `interpret`
/// picks actions, `summarize` compresses old turns, `hint` answers `/hint`.
pub struct Llms {
    /// Picks the actions.
    pub interpret: Llm,
    /// Summarizes old turns (the same model as `interpret` unless configured).
    pub summarize: Llm,
    /// Suggests what to try (a cheaper model).
    pub hint: Llm,
}
