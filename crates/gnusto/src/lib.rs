//! The LLM-independent layer of the gnusto harness.
//!
//! A port of the parts of `src/gnusto` that sit between the game runtime
//! ([`grue`]) and the agent loop, the terminal UI and the web server:
//!
//! * [`state`]: [`game_state`] reads a running game into a [`GameState`]; its
//!   [`to_context_string`](GameState::to_context_string) is the text the LLM
//!   reads.
//! * [`ContentBlock`] is the vocabulary of everything shown to the player, and
//!   its JSON is the web UI's wire format. [`blocks_from_results`] turns a
//!   turn's engine results into blocks; [`blocks_to_text`] flattens blocks for
//!   the LLM; [`result_text`] is what the LLM is told an action did.
//!   [`build_room_block`] and [`build_scene_context`] add the pictures.
//! * [`KnowledgeGraph`] accumulates what the player has learned, answers the
//!   agent's `recall`, `map`, `history` and `search` tools, and saves as JSON.
//!
//! One turn, as a consumer drives it (see `tests/conformance.rs`):
//!
//! ```
//! use std::rc::Rc;
//! use gnusto::{KnowledgeGraph, Step, blocks_from_results, blocks_to_text, game_state};
//!
//! let world = grue::load_sources(&[(
//!     "mini.grue",
//!     "(world :name \"Mini\" :player @me)
//!      (room @hall :description \"Hall\" :properties (:lit true))
//!      (object @me :location @hall)
//!      (object @key :description \"a brass key\" :location @hall
//!        :properties (:takeable true))",
//! )])
//! .unwrap();
//! let mut rt = grue::Runtime::new(Rc::new(grue::Game::new(world).unwrap())).unwrap();
//! let mut kg = KnowledgeGraph::new();
//!
//! let state = game_state(&mut rt).unwrap();
//! kg.observe_turn(&state, None, &[], &[], &[]);
//! assert!(state.to_context_string().contains("- @key: a brass key"));
//!
//! let result = rt.do_action("@key", "take", vec![]);
//! let mut steps = vec![Step::from_do(&result)];
//! let events: Vec<_> = rt.process_events();
//! steps.extend(events.iter().map(Step::event));
//! let blocks = blocks_from_results(&steps, rt.names(), None);
//! println!("{}", blocks_to_text(&blocks));
//!
//! let state = game_state(&mut rt).unwrap();
//! kg.observe_turn(&state, Some("take the key"), &["take @key".into()], &[], &blocks);
//! assert!(kg.recall("@key").contains("in your inventory"));
//! ```
//!
//! The agent loop on top: [`GameSession::process_input`] runs one player
//! command through a model ([`Llms`], roles of an [`lm::Config`] built by
//! [`ModelSetup`]) and the game ([`Engine`]), emitting blocks as it goes.
//!
//! [`web`] serves the Svelte UI and its WebSocket protocol. [`transcript`] plays a command
//! file into a readable Markdown transcript, and [`memory`] saves and loads the agent's memory
//! with the game.
//!
//! Not here yet: the terminal UI and the LLM-narration mode.

mod agent;
mod blocks;
pub mod commands;
mod debug;
mod knowledge;
mod llm;
pub mod memory;
mod models;
mod open;
mod results;
mod scene;
mod state;
pub mod terminal_images;
pub mod transcript;
pub mod tui;
pub mod web;

pub use agent::{
    Command, EndState, Engine, Executed, GameSession, HintError, RuntimeEngine, Turn, TurnRecord,
    summarize_action,
};
pub use blocks::{
    Beat, ContentBlock, Deploy, EntityInfo, ExitDetail, ImageLayout, ImageSize, Intent, Level,
    RoomEnter, blocks_to_text,
};
pub use knowledge::{
    KEdge, KEvent, KNode, KnowledgeError, KnowledgeGraph, NodeKind, extract_entity_ids,
};
pub use llm::{
    Action, AgentResponse, EMPTY_MESSAGE, HINT_PROMPT, Llm, Llms, PARSING_ONLY_PROMPT, Prompt,
    SUMMARIZE_PROMPT, Tool, agent_response_schema, parse_response,
};
pub use models::{
    DEFAULT_HINT_MODEL, DEFAULT_MODEL, LOCAL_API_BASE, MODEL_ALIASES, ModelError, ModelSetup,
    Sampling,
};
pub use open::OpenGame;
pub use results::{
    EXAMINE_VERBS, Step, TEXT_CONTEXT_KEYS, blocks_from_results, focus_entity_for, result_text,
};
pub use scene::{SceneContext, SceneEntity, build_room_block, build_scene_context};
pub use state::{ExitInfo, GameState, ObjectInfo, RoomInfo, format_behavior, game_state};
