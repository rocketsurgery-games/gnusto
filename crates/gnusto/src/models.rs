//! Which model plays which role: Python's model aliases and environment
//! variables, as an [`lm::Config`].
//!
//! A port of `MODEL_ALIASES` and `resolve_llm_config` in `__main__.py`,
//! `LLMConfig` in `llm.py` and the `/hint` model of `commands.py`.
//! [`ModelSetup::resolve`] maps a `--model` argument (an alias or a `LiteLLM`
//! model id) and the environment onto three roles:
//!
//! | role        | model                                   | sampling        |
//! |-------------|-----------------------------------------|-----------------|
//! | `interpret` | `--model`, `GRUE_LLM_MODEL`, else Sonnet 4.5 | `GRUE_LLM_TEMPERATURE` (0.7), `GRUE_LLM_MAX_TOKENS` (2048) |
//! | `summarize` | the same as `interpret`                 | the same        |
//! | `hint`      | `GRUE_HINT_MODEL`, else Haiku 4.5       | 0.8, 512 tokens |
//!
//! A model id is `anthropic/<model>`, `gemini/<model>` or `openai/<model>`.
//! An OpenAI-compatible model is served from `GRUE_LLM_API_BASE`, and
//! `--model` with an `openai/` id and no `GRUE_LLM_API_BASE` means the local
//! server at [`LOCAL_API_BASE`]. A role with an API base is *local*: see
//! [`Llm::local`].
//!
//! Credentials are the environment's: `ANTHROPIC_OAUTH_TOKEN` or
//! `ANTHROPIC_API_KEY` (an `sk-ant-oat` token is sent as a bearer token),
//! `GEMINI_API_KEY`, `OPENAI_API_KEY`. `LM_MODE=record` or `replay` records or
//! replays the exchanges (`lm`'s own switch).

use lm::Backend;

use crate::llm::{Llm, Llms};

/// The aliases `--model` accepts, and the model each stands for.
pub const MODEL_ALIASES: [(&str, &str); 5] = [
    ("local", "openai/mlx-community/Qwen3-4B-4bit"),
    ("local8b", "openai/mlx-community/Qwen3-8B-4bit"),
    ("sonnet", "anthropic/claude-sonnet-5-5"),
    ("opus", "anthropic/claude-opus-5-5"),
    ("haiku", "anthropic/claude-haiku-5-5"),
];

/// Where the local model server listens.
pub const LOCAL_API_BASE: &str = "http://localhost:8800/v1";

/// The model when none is chosen.
pub const DEFAULT_MODEL: &str = "anthropic/claude-sonnet-5-5";

/// The `/hint` model when `GRUE_HINT_MODEL` is unset.
pub const DEFAULT_HINT_MODEL: &str = "anthropic/claude-haiku-5-5";

/// A model that cannot be mapped to a backend, or a bad setting.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    /// The id names a provider this port does not drive.
    #[error(
        "model `{0}`: expected anthropic/<model>, gemini/<model> or openai/<model> (or an alias: {aliases})",
        aliases = MODEL_ALIASES.map(|(a, _)| a).join(", ")
    )]
    Unsupported(String),
    /// A number setting that is not a number.
    #[error("{0} is not a number: `{1}`")]
    Number(&'static str, String),
}

/// How one role samples.
#[derive(Clone, Debug, PartialEq)]
pub struct Sampling {
    /// Temperature; `None` leaves it to the service. Anthropic's current
    /// models reject one, so an `anthropic/` model gets `None` unless
    /// `GRUE_LLM_TEMPERATURE` asks for one.
    pub temperature: Option<f32>,
    /// Token limit of a reply.
    pub max_tokens: u32,
    /// Served from an API base: a local model server.
    pub local: bool,
}

/// The models of a session as an [`lm::Config`] with the roles `interpret`,
/// `summarize` and `hint`, and how each role samples.
pub struct ModelSetup {
    /// The backends and roles.
    pub config: lm::Config,
    /// `interpret` and `summarize`.
    pub interpret: Sampling,
    /// `hint`.
    pub hint: Sampling,
}

impl ModelSetup {
    /// Resolves `model_arg` (`--model`) against the environment, read through
    /// `env` so that a test need not touch the real one.
    ///
    /// # Errors
    /// A model id this port cannot drive, or a malformed number setting.
    pub fn resolve(
        model_arg: Option<&str>,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<ModelSetup, ModelError> {
        let temperature = match env("GRUE_LLM_TEMPERATURE") {
            Some(t) => Some(
                t.parse::<f32>()
                    .map_err(|_| ModelError::Number("GRUE_LLM_TEMPERATURE", t))?,
            ),
            None => None,
        };
        let max_tokens = match env("GRUE_LLM_MAX_TOKENS") {
            Some(t) => t
                .parse::<u32>()
                .map_err(|_| ModelError::Number("GRUE_LLM_MAX_TOKENS", t))?,
            None => 2048,
        };
        let mut api_base = env("GRUE_LLM_API_BASE");
        let model = match model_arg {
            None => env("GRUE_LLM_MODEL").unwrap_or_else(|| DEFAULT_MODEL.to_owned()),
            Some(arg) => {
                let model = MODEL_ALIASES
                    .iter()
                    .find(|(alias, _)| *alias == arg)
                    .map_or(arg, |(_, id)| id);
                if model.starts_with("openai/") && api_base.is_none() {
                    api_base = Some(LOCAL_API_BASE.to_owned());
                }
                model.to_owned()
            }
        };
        let hint_model = env("GRUE_HINT_MODEL").unwrap_or_else(|| DEFAULT_HINT_MODEL.to_owned());

        let interpret = backend_toml("interpret", &model, api_base.as_deref(), env)?;
        let hint = backend_toml("hint", &hint_model, None, env)?;
        let toml = format!(
            "[roles]\ninterpret = \"interpret\"\nsummarize = \"interpret\"\nhint = \"hint\"\n\n{interpret}\n{hint}"
        );
        let config = lm::Config::parse(&toml).expect("the generated lm config parses");
        Ok(ModelSetup {
            config,
            interpret: Sampling {
                temperature: temperature.or_else(|| default_temperature(&model, 0.7)),
                max_tokens,
                local: api_base.is_some(),
            },
            hint: Sampling {
                temperature: default_temperature(&hint_model, 0.8),
                max_tokens: 512,
                local: false,
            },
        })
    }

    /// The three roles, each served by its configured backend.
    ///
    /// A backend is built when its role is first asked, which is when its
    /// credentials are read: a session on a local model never needs the
    /// `/hint` model's API key. [`check`](Self::check) builds `interpret` early.
    #[must_use]
    pub fn llms(&self) -> Llms {
        let role = |role: &str, s: &Sampling| {
            let served = Role {
                config: self.config.clone(),
                role: role.to_owned(),
            };
            Llm::new(Box::new(served), s.temperature, s.max_tokens, s.local)
        };
        Llms {
            interpret: role("interpret", &self.interpret),
            summarize: role("summarize", &self.interpret),
            hint: role("hint", &self.hint),
        }
    }

    /// Builds the `interpret` backend, so that a missing credential or a bad
    /// record or replay setting is an error at startup, not a failed first turn.
    ///
    /// # Errors
    /// The credential or setting that is missing.
    pub fn check(&self) -> Result<(), lm::Error> {
        self.config.backend("interpret").map(|_| ())
    }
}

/// `temperature`, except for Anthropic, whose current models reject one.
fn default_temperature(model: &str, temperature: f32) -> Option<f32> {
    (!model.starts_with("anthropic/")).then_some(temperature)
}

/// A role of the config, built on use.
struct Role {
    config: lm::Config,
    role: String,
}

impl Backend for Role {
    fn name(&self) -> String {
        format!("role:{}", self.role)
    }

    fn stream(
        &self,
        request: &lm::Request,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<lm::Response, lm::Error> {
        self.config.backend(&self.role)?.stream(request, on_text)
    }
}

/// The `[backends.<name>]` table for a `LiteLLM` model id.
fn backend_toml(
    name: &str,
    model: &str,
    api_base: Option<&str>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<String, ModelError> {
    // A JSON string is a valid TOML basic string.
    let quote = |s: &str| serde_json::Value::from(s).to_string();
    let (provider, id) = model
        .split_once('/')
        .ok_or_else(|| ModelError::Unsupported(model.to_owned()))?;
    Ok(match provider {
        "anthropic" => format!(
            "[backends.{name}]\nkind = \"anthropic\"\nmodel = {}\n",
            quote(id)
        ),
        "gemini" => format!(
            "[backends.{name}]\nkind = \"gemini\"\nmodel = {}\n",
            quote(id)
        ),
        "openai" => {
            let key = if env("OPENAI_API_KEY").is_some() {
                "api_key_env = \"OPENAI_API_KEY\"\n"
            } else {
                ""
            };
            format!(
                "[backends.{name}]\nkind = \"openai\"\nbase_url = {}\nmodel = {}\n{key}",
                quote(api_base.unwrap_or("https://api.openai.com/v1")),
                quote(id)
            )
        }
        _ => return Err(ModelError::Unsupported(model.to_owned())),
    })
}
