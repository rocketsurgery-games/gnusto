//! From engine results to the block stream the player sees, and the text the
//! LLM reads.
//!
//! A port of `_blocks_from_results`, `_blocks_to_text`, `_focus_entity_for`
//! and the result formatting of `_eval_and_format` in `src/gnusto/agent.py`.
//!
//! [`blocks_from_results`] is the one place results become blocks: the
//! parse-only render stream and, flattened by [`blocks_to_text`], the LLM's
//! text both derive from it, so the two cannot drift. The engine owns all the
//! text; this only picks light presentation intent: an examine-style verb on an
//! entity with art surfaces one `focus` panel, dialogue becomes `speak`, the
//! rest is `narrate`.

use std::path::Path;

use grue::{ActionResult, Interner, OutcomeKind, Runtime, Value, display};

use crate::blocks::{ContentBlock, Deploy, Intent, Level, blocks_to_text};
use crate::scene::build_scene_context;
use crate::state::GameState;

/// Context keys that carry player-facing text, in display order. Games emit
/// text through terminator kwargs (`(success :message ...)`,
/// `(success :context {:description ...})`) as well as output effects; this is
/// the ordered set that is rendered, whatever order the context gave them in.
pub const TEXT_CONTEXT_KEYS: [&str; 5] =
    ["message", "description", "response", "hint", "transition"];

/// Verbs that examine an entity. In parse-only mode one of these on an entity
/// with art surfaces the entity's image as a `focus` panel.
pub const EXAMINE_VERBS: [&str; 14] = [
    "examine", "x", "look", "look-at", "lookat", "inspect", "read", "search", "study", "view",
    "describe", "watch", "check", "observe",
];

/// One result of a turn, as [`blocks_from_results`] needs to see it.
///
/// A turn is the player's action followed by the events it fired. Build the
/// first step with [`Step::from_do`] or [`Step::from_go`], and the rest with
/// [`Step::event`]. A `wait` has no result of its own: its steps are just the
/// events.
#[derive(Clone, Debug)]
pub enum Step<'a> {
    /// A result to render: its output, its reason, its context text. Also an
    /// event's result of any outcome (an `error` renders as an error block).
    Result(&'a ActionResult),
    /// The player's action was blocked: its output, then its message.
    Blocked(&'a ActionResult),
    /// The action could not run at all (`redirect`, `error`, or a REPL-level
    /// failure). Renders as an error block.
    Failed(String),
}

impl<'a> Step<'a> {
    /// The result of a `(do ...)` action, as the Python REPL classified it:
    /// `success` and `default` render, `blocked` is blocked, anything else
    /// (`error`, an unfollowed `redirect`) failed with the error text, else the
    /// outcome name.
    #[must_use]
    pub fn from_do(result: &'a ActionResult) -> Step<'a> {
        match result.outcome {
            OutcomeKind::Success | OutcomeKind::Default => Step::Result(result),
            OutcomeKind::Blocked => Step::Blocked(result),
            OutcomeKind::Error | OutcomeKind::Redirect => Step::Failed(
                non_empty(result.error.as_deref())
                    .unwrap_or_else(|| result.outcome.as_str())
                    .to_owned(),
            ),
        }
    }

    /// The result of a `(go ...)` action. As [`from_do`](Self::from_do), except
    /// that a `default` outcome fails, and a failure is described by the error,
    /// else the reason, else the outcome name.
    #[must_use]
    pub fn from_go(result: &'a ActionResult) -> Step<'a> {
        match result.outcome {
            OutcomeKind::Success => Step::Result(result),
            OutcomeKind::Blocked => Step::Blocked(result),
            OutcomeKind::Default | OutcomeKind::Error | OutcomeKind::Redirect => Step::Failed(
                non_empty(result.error.as_deref())
                    .or_else(|| non_empty(result.reason.as_deref()))
                    .unwrap_or_else(|| result.outcome.as_str())
                    .to_owned(),
            ),
        }
    }

    /// The result of an event that fired. A blocked event is not "blocked": its
    /// reason (unless it is the `unknown` placeholder) and context text render.
    #[must_use]
    pub fn event(result: &'a ActionResult) -> Step<'a> {
        Step::Result(result)
    }
}

fn non_empty(s: Option<&str>) -> Option<&str> {
    s.filter(|s| !s.is_empty())
}

/// The block stream for a turn's results, in order.
///
/// Every text channel is emitted in order across all steps: structured output
/// (`narrate`, `say`, ...), then the `reason`, then the
/// [`TEXT_CONTEXT_KEYS`] of the context. `focus` is the entity whose art the
/// first descriptive prose block should surface (see [`focus_entity_for`]).
///
/// A failed step or an `error` result is an error [`ContentBlock::System`]
/// block, never silently dropped.
#[must_use]
pub fn blocks_from_results(
    steps: &[Step<'_>],
    names: &Interner,
    focus: Option<&str>,
) -> Vec<ContentBlock> {
    let mut out = Emitter {
        blocks: Vec::new(),
        focus,
        focus_used: false,
    };
    for step in steps {
        match step {
            Step::Failed(message) => {
                out.error(non_empty(Some(message)).unwrap_or("internal error"));
            }
            Step::Result(result) if result.outcome == OutcomeKind::Error => {
                out.error(non_empty(result.error.as_deref()).unwrap_or("internal error"));
            }
            Step::Blocked(result) => {
                out.output(result);
                let message = blocked_message(result.reason.as_deref(), &result.context, names);
                if !message.is_empty() {
                    out.blocks.push(ContentBlock::narrate(message));
                }
            }
            Step::Result(result) => {
                out.output(result);
                // `unknown` is the placeholder reason of an authored
                // `(blocked ...)`, not text; a blocked event reaches here.
                if let Some(reason) = non_empty(result.reason.as_deref())
                    && reason != "unknown"
                {
                    out.prose(reason.to_owned());
                }
                for key in TEXT_CONTEXT_KEYS {
                    // `dict(context)`: a repeated key keeps its last value.
                    if let Some((_, value)) = result.context.iter().rev().find(|(k, _)| k == key) {
                        let text = display(value, names);
                        if !text.is_empty() {
                            out.prose(text);
                        }
                    }
                }
            }
        }
    }
    out.blocks
}

struct Emitter<'a> {
    blocks: Vec<ContentBlock>,
    focus: Option<&'a str>,
    focus_used: bool,
}

impl Emitter<'_> {
    fn error(&mut self, message: &str) {
        self.blocks.push(ContentBlock::system(
            format!("[game error] {message}"),
            Level::Error,
        ));
    }

    /// Descriptive prose: the first one of a turn carries the focus entity.
    fn prose(&mut self, text: String) {
        if let Some(entity) = self.focus
            && !self.focus_used
        {
            self.focus_used = true;
            self.blocks.push(ContentBlock::Focus {
                text,
                entity: Some(entity.to_owned()),
                deploy: Some(Deploy::Feature),
                intent: Intent::default(),
            });
        } else {
            self.blocks.push(ContentBlock::narrate(text));
        }
    }

    /// Each engine output type maps to its block; the game chose the semantic
    /// category.
    fn output(&mut self, result: &ActionResult) {
        for line in &result.output {
            if line.text.is_empty() {
                continue;
            }
            let text = line.text.clone();
            let entity = line.entity.clone();
            match line.kind {
                "say" => self.blocks.push(ContentBlock::speak(
                    entity.unwrap_or_else(|| "unknown".to_owned()),
                    text,
                )),
                "focus" => self.blocks.push(ContentBlock::Focus {
                    text,
                    entity,
                    deploy: Some(Deploy::Feature),
                    intent: Intent::default(),
                }),
                "reveal" => self.blocks.push(ContentBlock::Reveal {
                    text,
                    entity,
                    deploy: None,
                    intent: Intent::default(),
                }),
                "splash" => self.blocks.push(ContentBlock::Splash {
                    text,
                    entity,
                    intent: Intent::default(),
                }),
                "sfx" => self.blocks.push(ContentBlock::Sfx {
                    text,
                    intent: Intent::default(),
                }),
                "emphasize" => self.blocks.push(ContentBlock::Narrate {
                    text,
                    intent: Intent::beat(crate::blocks::Beat::Emphasis),
                }),
                // `narrate`, and any type this does not know.
                _ => self.prose(text),
            }
        }
    }
}

/// The player-facing message of a blocked action: the context's `message`, else
/// one generated from the reason code.
pub(crate) fn blocked_message(
    reason: Option<&str>,
    context: &[(String, Value)],
    names: &Interner,
) -> String {
    if let Some((_, value)) = context.iter().find(|(k, _)| k == "message") {
        return display(value, names);
    }
    let reason = non_empty(reason).unwrap_or("unknown");
    match reason {
        "not-here" => "You can't see any such thing.".to_owned(),
        "no-behavior" => "You can't do that.".to_owned(),
        "no-exit" => "You can't go that way.".to_owned(),
        "not-held" => "You're not holding that.".to_owned(),
        "not-open" => "It's not open.".to_owned(),
        "already-open" => "It's already open.".to_owned(),
        "already-closed" => "It's already closed.".to_owned(),
        "locked" => "It's locked.".to_owned(),
        "not-takeable" => "You can't take that.".to_owned(),
        other => format!("Blocked: {other}"),
    }
}

/// The entity whose art an examine-style `do` action should surface, if any.
///
/// Some when `verb` is an [`EXAMINE_VERBS`] verb, `target` is an entity (an
/// `@` id) other than the current room (already the establishing panel), and
/// the entity has resolvable art in the current scene. Call it for `do`
/// actions only.
pub fn focus_entity_for(
    verb: &str,
    target: Option<&str>,
    state: &GameState,
    runtime: &mut Runtime,
    game_dir: Option<&Path>,
) -> Option<String> {
    if !EXAMINE_VERBS.contains(&verb.to_lowercase().as_str()) {
        return None;
    }
    let target = target.filter(|t| t.starts_with('@') && *t != state.room)?;
    let scene = build_scene_context(state, runtime, game_dir);
    scene
        .get(target)
        .and_then(|e| e.image.as_ref())
        .map(|_| target.to_owned())
}

/// The text the LLM is told an action did: the turn's blocks flattened by
/// [`blocks_to_text`], marked `(blocked)` or `(error)` when the player's action
/// (the first step) was, and `Done.` when there is nothing to say. The model
/// sees no focus enrichment, only the engine's words.
#[must_use]
pub fn result_text(steps: &[Step<'_>], names: &Interner) -> String {
    let text = blocks_to_text(&blocks_from_results(steps, names, None));
    let text = match steps.first() {
        Some(Step::Blocked(_)) if text.is_empty() => "(action blocked)".to_owned(),
        Some(Step::Blocked(_)) => format!("{text} (blocked)").trim().to_owned(),
        Some(Step::Failed(_)) if text.is_empty() => "(action error)".to_owned(),
        Some(Step::Failed(_)) => format!("{text} (error)").trim().to_owned(),
        _ => text,
    };
    if text.is_empty() {
        "Done.".to_owned()
    } else {
        text
    }
}
