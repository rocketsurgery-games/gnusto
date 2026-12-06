//! The parse-only agent loop: a player's words in, the engine's blocks out.
//!
//! A port of `GameSession` in `src/gnusto/agent.py` in parse-only mode. The
//! model only *selects* actions; the engine writes every word the player
//! reads. [`GameSession::process_input`] runs one player command:
//!
//! 1. Build the conversation: the system prompt, the story so far, the recent
//!    turns, and the current state with the command.
//! 2. Ask the model for actions, run them in order, and stop the batch at the
//!    first blocked or failed one so the model re-plans from the real state.
//! 3. Show the engine's blocks (`on_blocks`), feed the results and the new
//!    state back, and ask again, until the model hands back to the player
//!    (`needs_player_input`), or the turn is a single one (an idle or bare
//!    `wait`, a `look`), or the same action blocks twice, or the game ends, or
//!    `max_iterations` calls were made.
//! 4. Record the turn, tell the knowledge graph, and compress the oldest turns
//!    once more than 25 actions are kept.
//!
//! The game itself sits behind [`Engine`], so the loop can be tested with a
//! scripted engine and a scripted model; [`RuntimeEngine`] is the real one.

use std::path::PathBuf;

use grue::{GrueError, Runtime, Value};

use crate::blocks::{ContentBlock, Level};
use crate::debug::{action_sexpr, compact_debug};
use crate::knowledge::{KnowledgeGraph, NodeKind};
use crate::llm::{
    Action, AgentResponse, HINT_PROMPT, Llms, PARSING_ONLY_PROMPT, Prompt, SUMMARIZE_PROMPT, Tool,
};
use crate::results::{Step, blocks_from_results, focus_entity_for, result_text};
use crate::scene::build_room_block;
use crate::state::{GameState, game_state};

/// How the game ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndState {
    /// The player died.
    Dead,
    /// The player won.
    Won,
}

impl EndState {
    /// The harness's out-of-world "the game is over" marker. The in-world
    /// ending text is the game's own.
    #[must_use]
    pub fn message(self) -> &'static str {
        match self {
            EndState::Won => "*** You have won ***\n\nThe game is over. Type /reset to play again.",
            EndState::Dead => {
                "*** You have died ***\n\nThe game is over. Type /reset to play again."
            }
        }
    }
}

/// One game action the loop hands to the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// `(do TARGET :verb ARG ...)`: an argument starting with `@` is an
    /// entity, an integer reads as one, anything else is text.
    Do {
        /// The entity.
        target: String,
        /// The verb.
        verb: String,
        /// The arguments.
        args: Vec<String>,
    },
    /// `(go DIRECTION)`.
    Go(String),
    /// `(wait)`.
    Wait,
}

/// What running a [`Command`] gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Executed {
    /// What the model is told it did (`result_text`).
    pub text: String,
    /// What the player sees.
    pub blocks: Vec<ContentBlock>,
    /// The player's own action was blocked or failed (events do not count).
    pub blocked: bool,
    /// What the engine answered, as the debug view shows it
    /// ([`compact_debug`]); empty for an action that did not reach the engine.
    pub details: String,
}

/// The running game, as the loop needs it.
pub trait Engine {
    /// What the agent can see now.
    ///
    /// # Errors
    /// The game could not describe itself.
    fn state(&mut self) -> Result<GameState, GrueError>;

    /// Whether the player has died or won (`@player :dead` / `:won`).
    fn end_state(&mut self) -> Option<EndState>;

    /// Runs a command, then the turn's events.
    ///
    /// # Errors
    /// The game could not describe itself afterwards.
    fn execute(&mut self, command: &Command) -> Result<Executed, GrueError>;

    /// The block a `look` shows: the current room.
    ///
    /// # Errors
    /// The game could not describe itself.
    fn room_block(&mut self) -> Result<ContentBlock, GrueError>;
}

/// An action argument as the agent hands it over: an integer if it reads as
/// one, else text (an `@` id becomes an entity inside `do_action`).
fn arg_value(arg: &str) -> Value {
    let digits = arg.trim_start_matches('-');
    if !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && let Ok(n) = arg.parse::<i64>()
    {
        return Value::Int(n);
    }
    Value::str(arg)
}

/// The game: a [`Runtime`] and the directory it was loaded from (its art).
pub struct RuntimeEngine {
    /// The running game.
    pub runtime: Runtime,
    /// The game's directory, where its images are.
    pub game_dir: Option<PathBuf>,
}

impl RuntimeEngine {
    /// A game to play.
    #[must_use]
    pub fn new(runtime: Runtime, game_dir: Option<PathBuf>) -> RuntimeEngine {
        RuntimeEngine { runtime, game_dir }
    }

    fn flag(&self, name: &str) -> bool {
        let Some(name) = self.runtime.names().get(name) else {
            return false;
        };
        // Python's truthiness: nil, false, 0 and "" are not set.
        match self.runtime.player_property(name) {
            None | Some(Value::Nil | Value::Bool(false) | Value::Int(0)) => false,
            Some(Value::Str(s)) => !s.is_empty(),
            Some(_) => true,
        }
    }
}

impl Engine for RuntimeEngine {
    fn state(&mut self) -> Result<GameState, GrueError> {
        game_state(&mut self.runtime)
    }

    fn end_state(&mut self) -> Option<EndState> {
        if self.flag("won") {
            Some(EndState::Won)
        } else if self.flag("dead") {
            Some(EndState::Dead)
        } else {
            None
        }
    }

    fn execute(&mut self, command: &Command) -> Result<Executed, GrueError> {
        let rt = &mut self.runtime;
        let (primary, is_go, focus_for) = match command {
            Command::Do { target, verb, args } => {
                let args = args.iter().map(|a| arg_value(a)).collect();
                (
                    Some(rt.do_action(target, verb, args)),
                    false,
                    Some((verb.as_str(), target.as_str())),
                )
            }
            Command::Go(direction) => (
                Some(rt.do_action("_movement", "go", vec![Value::str(direction)])),
                true,
                None,
            ),
            Command::Wait => (None, false, None),
        };
        // The turn's events fire after every action, as in the REPL.
        let events = rt.process_events();
        let mut steps: Vec<Step<'_>> = Vec::new();
        if let Some(result) = &primary {
            steps.push(if is_go {
                Step::from_go(result)
            } else {
                Step::from_do(result)
            });
        }
        steps.extend(events.iter().map(Step::event));

        // The focus rule reads the state after the action.
        let state = game_state(rt)?;
        let focus = focus_for.and_then(|(verb, target)| {
            focus_entity_for(verb, Some(target), &state, rt, self.game_dir.as_deref())
        });
        let blocks = blocks_from_results(&steps, rt.names(), focus.as_deref());
        let text = result_text(&steps, rt.names());
        let blocked = matches!(steps.first(), Some(Step::Blocked(_) | Step::Failed(_)));
        let primary = primary.as_ref().and(steps.first());
        let details = compact_debug(primary, &events, rt.names());
        Ok(Executed {
            text,
            blocks,
            blocked,
            details,
        })
    }

    fn room_block(&mut self) -> Result<ContentBlock, GrueError> {
        let state = game_state(&mut self.runtime)?;
        Ok(ContentBlock::RoomEnter(build_room_block(
            &state,
            &mut self.runtime,
            self.game_dir.as_deref(),
        )))
    }
}

/// A compact record of one player turn, for the history the model reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnRecord {
    /// The room the turn began in (`@room`).
    pub room: String,
    /// What the player typed.
    pub player_command: String,
    /// The actions run, as [`summarize_action`] writes them.
    pub actions: Vec<String>,
    /// What each action did, as told to the model.
    pub results: Vec<String>,
    /// The text the player saw.
    pub narrative: String,
}

impl TurnRecord {
    /// The turn in a few lines: the command and actions, then each result
    /// that says something.
    #[must_use]
    pub fn to_summary(&self) -> String {
        let actions = if self.actions.is_empty() {
            "no actions".to_owned()
        } else {
            self.actions.join(", ")
        };
        let mut lines = vec![format!(
            "[{}] {} → {actions}",
            self.room, self.player_command
        )];
        for (i, _) in self.actions.iter().enumerate() {
            if let Some(result) = self
                .results
                .get(i)
                .filter(|r| !r.is_empty() && *r != "Done.")
            {
                lines.push(format!("  → {result}"));
            }
        }
        lines.join("\n")
    }

    /// How many actions this turn counts for: a turn of none counts for one.
    fn weight(&self) -> usize {
        self.actions.len().max(1)
    }

    /// The turn as the conversation shows it: a user message and the
    /// assistant's narrative.
    fn push_to(&self, prompt: &mut Prompt) {
        let mut lines = vec![
            format!("[Previous turn in {}]", self.room),
            format!("Player: {}", self.player_command),
        ];
        for (i, action) in self.actions.iter().enumerate() {
            match self
                .results
                .get(i)
                .filter(|r| !r.is_empty() && *r != "Done.")
            {
                Some(result) => lines.push(format!("  {action}: {result}")),
                None => lines.push(format!("  {action}")),
            }
        }
        prompt.user(lines.join("\n"));
        prompt.assistant(self.narrative.clone());
    }
}

/// An action as one short line of history: `take @key`, `go north`.
#[must_use]
pub fn summarize_action(action: &Action) -> String {
    let target = action.target.as_deref();
    // Python formats a missing value as `None`.
    let shown = |v: Option<&str>| v.unwrap_or("None").to_owned();
    match &action.tool {
        Tool::DoAction => match action.args.as_deref() {
            Some(args) if !args.is_empty() => format!(
                "{} {} with {}",
                shown(action.verb.as_deref()),
                shown(target),
                args.join(", ")
            ),
            _ => format!("{} {}", shown(action.verb.as_deref()), shown(target)),
        },
        Tool::Move => format!("go {}", shown(action.direction.as_deref())),
        Tool::Wait => "wait".to_owned(),
        Tool::Recall | Tool::Map | Tool::History | Tool::Search => match target {
            Some(t) if !t.is_empty() => format!("{} {t}", action.tool.name()),
            _ => action.tool.name().to_owned(),
        },
        Tool::Look | Tool::Other(_) => format!("{}(...)", action.tool.name()),
    }
}

/// The identity of an action for the repeated-block guard.
type ActionKey = (
    Tool,
    Option<String>,
    Option<String>,
    Vec<String>,
    Option<String>,
);

fn action_key(action: &Action) -> ActionKey {
    (
        action.tool.clone(),
        action.target.clone(),
        action.verb.clone(),
        action.args.clone().unwrap_or_default(),
        action.direction.clone(),
    )
}

/// What the loop does to a batch that blocks.
///
/// This is the one place the batch stops: the first blocked or failed action
/// ends it, so the model re-plans from the real state rather than plowing
/// through speculative actions.
fn stops_batch(executed: &Executed) -> bool {
    executed.blocked
}

/// What a command did, once the loop is done with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    /// The text of the turn, as the history keeps it: the engine's words in
    /// order, separated by blank lines.
    pub text: String,
    /// What each action did, as told to the model, in order.
    pub results: Vec<String>,
}

/// Words that make a `wait` ask to keep waiting.
const SUSTAINED_WAIT: [&str; 6] = [
    " until ", " till ", " for ", " while ", " keep ", " as long",
];

/// Whether the command asks to wait FOR or UNTIL a condition. A bare `wait` is
/// one turn; only a qualified wait may go on turn after turn.
fn wait_is_sustained(input: &str) -> bool {
    let text = format!(" {} ", input.to_lowercase());
    SUSTAINED_WAIT.iter().any(|q| text.contains(q))
}

/// Verbs that, aimed at the room, mean `look`.
const LOOK_VERBS: [&str; 6] = ["look", "look-at", "lookat", "look-around", "examine", "x"];

/// An agent-driven game session.
pub struct GameSession<E: Engine> {
    /// The game.
    pub engine: E,
    /// The model roles.
    pub llms: Llms,
    /// The turns kept in full, oldest first.
    pub turn_history: Vec<TurnRecord>,
    /// Paragraphs standing in for the turns that were dropped, oldest first.
    pub summaries: Vec<String>,
    /// What the player has learned.
    pub knowledge: KnowledgeGraph,
    /// Show each action as the Grue form it comes to, and the engine's answer
    /// (as a [`ContentBlock::Debug`] before the action's own blocks).
    pub debug: bool,
    /// Actions kept in full detail.
    pub recent_actions: usize,
    /// Summarize when the actions kept exceed `recent_actions` plus this.
    pub pending_buffer_actions: usize,
}

impl<E: Engine> GameSession<E> {
    /// Starts a session and observes the initial state (turn 0, no command).
    ///
    /// # Errors
    /// The game could not describe itself.
    pub fn new(mut engine: E, llms: Llms) -> Result<GameSession<E>, GrueError> {
        let mut knowledge = KnowledgeGraph::new();
        knowledge.observe_turn(&engine.state()?, None, &[], &[], &[]);
        Ok(GameSession {
            engine,
            llms,
            turn_history: Vec::new(),
            summaries: Vec::new(),
            knowledge,
            debug: false,
            recent_actions: 15,
            pending_buffer_actions: 10,
        })
    }

    fn count_actions(&self) -> usize {
        self.turn_history.iter().map(TurnRecord::weight).sum()
    }

    /// Compresses the oldest turns once more than `recent_actions +
    /// pending_buffer_actions` actions are kept: whole turns, oldest first,
    /// until `pending_buffer_actions` actions are gone. The model writes a
    /// paragraph for them; if it fails, the paragraph is the turns' commands.
    fn maybe_summarize(&mut self) {
        if self.count_actions() <= self.recent_actions + self.pending_buffer_actions {
            return;
        }
        let mut dropped = Vec::new();
        let mut removed = 0;
        while !self.turn_history.is_empty() && removed < self.pending_buffer_actions {
            let turn = self.turn_history.remove(0);
            removed += turn.weight();
            dropped.push(turn);
        }

        let described: Vec<String> = dropped
            .iter()
            .map(|turn| {
                let mut lines = vec![format!("In {}: {}", turn.room, turn.player_command)];
                for (i, action) in turn.actions.iter().enumerate() {
                    if let Some(result) = turn
                        .results
                        .get(i)
                        .filter(|r| !r.is_empty() && *r != "Done.")
                    {
                        lines.push(format!("  {action}: {result}"));
                    }
                }
                lines.join("\n")
            })
            .collect();
        let mut prompt = Prompt::new(SUMMARIZE_PROMPT);
        prompt.user(described.join("\n\n"));

        match self.llms.summarize.chat(&prompt) {
            Ok(text) => self.summaries.push(text.trim().to_owned()),
            Err(_) => {
                let fallback: Vec<String> = dropped
                    .iter()
                    .map(|t| format!("[{}] {}", t.room, t.player_command))
                    .collect();
                self.summaries
                    .push(format!("(Summary unavailable: {})", fallback.join("; ")));
            }
        }
    }

    /// The conversation for a new command: the system prompt, the story so
    /// far, the recent turns, then the current state and the command.
    fn build_messages(&self, state: &GameState, player_command: &str) -> Prompt {
        let mut prompt = Prompt::new(PARSING_ONLY_PROMPT);
        if !self.summaries.is_empty() {
            prompt.user(format!("[Story so far:]\n{}", self.summaries.join("\n\n")));
            prompt.assistant("(Acknowledged - I'll continue narrating from here.)");
        }
        for turn in &self.turn_history {
            turn.push_to(&mut prompt);
        }
        prompt.user(format!(
            "{}\n\n---\n\nPlayer command: {player_command}",
            state.to_context_string()
        ));
        prompt
    }

    /// Whether `action` is a look: the `look` tool, or an examine or look verb
    /// aimed at the current room or at nothing (the model habitually targets
    /// the room, which is not an object and would fail as not here).
    fn is_look(&mut self, action: &Action) -> Result<bool, GrueError> {
        if action.tool == Tool::Look {
            return Ok(true);
        }
        if action.tool == Tool::DoAction
            && LOOK_VERBS.contains(&action.verb.as_deref().unwrap_or("").to_lowercase().as_str())
        {
            return Ok(match action.target.as_deref() {
                None | Some("") => true,
                Some(target) => target == self.engine.state()?.room,
            });
        }
        Ok(false)
    }

    /// Runs one action: a game action through the engine, a knowledge query
    /// through the graph.
    fn execute_action(&mut self, action: &Action) -> Result<Executed, GrueError> {
        let target = action.target.as_deref().unwrap_or("");
        let said = |text: String| Executed {
            text,
            blocks: Vec::new(),
            blocked: false,
            details: String::new(),
        };
        match &action.tool {
            Tool::DoAction => self.engine.execute(&Command::Do {
                target: target.to_owned(),
                verb: action.verb.clone().unwrap_or_default(),
                args: action.args.clone().unwrap_or_default(),
            }),
            Tool::Move => self
                .engine
                .execute(&Command::Go(action.direction.clone().unwrap_or_default())),
            Tool::Wait => self.engine.execute(&Command::Wait),
            Tool::Look => Ok(said("You look around.".to_owned())),
            Tool::Recall => Ok(said(self.knowledge.recall(target))),
            Tool::Map => Ok(said(self.knowledge.map_summary())),
            Tool::History => Ok(said(if target.is_empty() {
                self.knowledge.history(None, None, 20)
            } else if self
                .knowledge
                .nodes
                .get(target)
                .is_some_and(|n| n.kind == NodeKind::Room)
            {
                self.knowledge.history(None, Some(target), 20)
            } else {
                self.knowledge.history(Some(target), None, 20)
            })),
            Tool::Search => Ok(said(self.knowledge.search(target))),
            Tool::Other(name) => Ok(said(format!("Unknown action: {name}"))),
        }
    }

    /// Runs one player command. See the [module docs](self).
    ///
    /// `on_blocks` is called with the blocks the player should see, as each
    /// action produces them. A model error is shown as an error block, and
    /// ends the command without recording a turn.
    ///
    /// # Errors
    /// The game could not describe itself.
    pub fn process_input(
        &mut self,
        user_input: &str,
        max_iterations: usize,
        on_blocks: &mut dyn FnMut(&[ContentBlock]),
    ) -> Result<Turn, GrueError> {
        // A finished game stays finished until /reset.
        if let Some(ended) = self.engine.end_state() {
            let text = ended.message();
            on_blocks(&[ContentBlock::system(text, Level::Info)]);
            return Ok(Turn {
                text: text.to_owned(),
                results: Vec::new(),
            });
        }

        let initial_state = self.engine.state()?;
        let mut working = self.build_messages(&initial_state, user_input);

        let mut all_results: Vec<String> = Vec::new();
        let mut all_actions: Vec<String> = Vec::new();
        let mut narratives: Vec<String> = Vec::new();
        let mut all_blocks: Vec<ContentBlock> = Vec::new();
        // Actions that have already come back blocked: the same one blocking
        // again ends the command rather than banging on it.
        let mut seen_blocked: Vec<ActionKey> = Vec::new();
        let sustained_wait = wait_is_sustained(user_input);

        for _ in 0..max_iterations {
            let response: AgentResponse = match self.llms.interpret.chat_structured(&working) {
                Ok(response) => response,
                Err(e) => {
                    let mut message = e.to_string();
                    if message.chars().count() > 200 {
                        message = format!("{}...", message.chars().take(200).collect::<String>());
                    }
                    let text = format!("LLM error: {message}. Please try again.");
                    on_blocks(&[ContentBlock::system(text.clone(), Level::Error)]);
                    return Ok(Turn {
                        text: format!("[{text}]"),
                        results: Vec::new(),
                    });
                }
            };
            if response.actions.is_empty() {
                break;
            }

            let mut action_results: Vec<String> = Vec::new();
            let mut blocked_action: Option<&Action> = None;
            // A wait the engine had nothing to say about is idle: it shows a
            // beat, and ends the command instead of repeating into many turns.
            // Waiting FOR something goes on, because those turns do print.
            let mut idle_wait = false;
            // A bare wait is one turn even when events fire.
            let mut bare_wait = false;
            let mut did_look = false;
            for action in &response.actions {
                // The game may have ended during this batch.
                if self.engine.end_state().is_some() {
                    break;
                }
                let is_look = self.is_look(action)?;
                let summary = if is_look {
                    "look".to_owned()
                } else {
                    summarize_action(action)
                };
                let executed = if is_look {
                    Executed {
                        text: "You look around.".to_owned(),
                        blocks: Vec::new(),
                        blocked: false,
                        details: String::new(),
                    }
                } else {
                    self.execute_action(action)?
                };
                action_results.push(executed.text.clone());
                all_results.push(executed.text.clone());
                all_actions.push(summary);

                if self.debug {
                    on_blocks(&[ContentBlock::Debug {
                        label: action_sexpr(action),
                        content: executed.details.clone(),
                    }]);
                }

                if is_look {
                    // The current room, as ground truth; then the command ends.
                    let room = [self.engine.room_block()?];
                    did_look = true;
                    on_blocks(&room);
                    all_blocks.extend(room);
                    continue;
                }
                let mut blocks = executed.blocks.clone();
                if action.tool == Tool::Wait && blocks.is_empty() {
                    blocks = vec![ContentBlock::narrate("Time passes.")];
                    idle_wait = true;
                }
                if action.tool == Tool::Wait && !sustained_wait {
                    bare_wait = true;
                }
                if !blocks.is_empty() {
                    on_blocks(&blocks);
                    narratives.extend(blocks.iter().filter_map(|b| b.text().map(str::to_owned)));
                    all_blocks.extend(blocks);
                }
                if stops_batch(&executed) {
                    blocked_action = Some(action);
                    break;
                }
            }

            // The player died or won: the engine has already said how; add the
            // out-of-world banner and stop.
            if let Some(ended) = self.engine.end_state() {
                let banner = ContentBlock::system(ended.message(), Level::Info);
                narratives.push(ended.message().to_owned());
                on_blocks(std::slice::from_ref(&banner));
                all_blocks.push(banner);
                break;
            }

            if response.needs_player_input || idle_wait || bare_wait || did_look {
                break;
            }
            if let Some(action) = blocked_action {
                let key = action_key(action);
                if seen_blocked.contains(&key) {
                    break;
                }
                seen_blocked.push(key);
            }
            // Results and the new state go back for the next step.
            let results_text: Vec<String> =
                action_results.iter().map(|r| format!("- {r}")).collect();
            let state_context = self.engine.state()?.to_context_string();
            working.assistant(response.echo());
            working.user(format!(
                "Engine results:\n{}\n\n[Updated game state:]\n{state_context}\n\n\
                 Issue the next action(s) toward the player's request, or set \
                 needs_player_input=true if the request is fulfilled, you are \
                 blocked and cannot proceed, or a genuine player decision is \
                 required. Do not narrate.",
                results_text.join("\n")
            ));
        }

        let text = narratives.join("\n\n");
        let all_action_results = all_results.clone();
        self.turn_history.push(TurnRecord {
            room: initial_state.room,
            player_command: user_input.to_owned(),
            actions: all_actions.clone(),
            results: all_action_results.clone(),
            narrative: text.clone(),
        });

        let final_state = self.engine.state()?;
        self.knowledge.observe_turn(
            &final_state,
            Some(user_input),
            &all_actions,
            &all_action_results,
            &all_blocks,
        );
        self.maybe_summarize();
        Ok(Turn {
            text,
            results: all_results,
        })
    }

    /// Suggestions for what to try next (`/hint`): the `hint` role is shown the
    /// state, the last summary and the last five turns.
    ///
    /// # Errors
    /// The model's, or the game's.
    pub fn hint(&mut self) -> Result<String, HintError> {
        let state = self.engine.state()?;
        let mut history: Vec<String> = Vec::new();
        if let Some(last) = self.summaries.last() {
            history.push(format!("Earlier: {last}"));
        }
        let recent = self.turn_history.len().saturating_sub(5);
        history.extend(
            self.turn_history[recent..]
                .iter()
                .map(TurnRecord::to_summary),
        );
        let history = if history.is_empty() {
            "(no history yet)".to_owned()
        } else {
            history.join("\n")
        };
        let mut prompt = Prompt::new(HINT_PROMPT);
        prompt.user(format!(
            "{}\n\n## Recent history\n{history}",
            state.to_context_string()
        ));
        let text = self.llms.hint.chat(&prompt)?;
        Ok(if text.is_empty() {
            "No hints available.".to_owned()
        } else {
            text
        })
    }
}

/// Why a hint could not be had.
#[derive(Debug, thiserror::Error)]
pub enum HintError {
    /// The model failed.
    #[error(transparent)]
    Llm(#[from] lm::Error),
    /// The game could not describe itself.
    #[error(transparent)]
    Game(#[from] GrueError),
}
