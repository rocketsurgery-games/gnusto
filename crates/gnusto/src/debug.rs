//! The debug view of a turn (`/debug on`, `--debug`): each action as the
//! Grue form it comes to, and what the engine answered, in the compact format
//! of `_format_action_sexpr` and `_format_compact_debug` in
//! `src/gnusto/agent.py`.

use grue::{ActionResult, Interner, Value, readable};

use crate::llm::{Action, Tool};
use crate::results::{Step, blocked_message};

/// An action as the Grue form it stands for: `(do @door :open)`, `(go north)`.
/// A missing value reads `None`, as Python formats it.
#[must_use]
pub fn action_sexpr(action: &Action) -> String {
    let shown = |v: Option<&str>| v.unwrap_or("None").to_owned();
    let target = action.target.as_deref().filter(|t| !t.is_empty());
    match &action.tool {
        Tool::DoAction => {
            let mut form = format!(
                "(do {} :{}",
                shown(action.target.as_deref()),
                shown(action.verb.as_deref())
            );
            for arg in action.args.as_deref().unwrap_or_default() {
                form.push(' ');
                form.push_str(arg);
            }
            form + ")"
        }
        Tool::Move => format!("(go {})", shown(action.direction.as_deref())),
        Tool::Wait => "(wait)".to_owned(),
        Tool::Recall | Tool::Map | Tool::History | Tool::Search => match target {
            Some(t) => format!("(kg:{} {t})", action.tool.name()),
            None => format!("(kg:{})", action.tool.name()),
        },
        Tool::Look | Tool::Other(_) => format!("({} ...)", action.tool.name()),
    }
}

/// `key: value` for each context pair that has a value: `nil` and `""` are
/// left out (an event that fires with no text), `0` and `false` are kept.
fn context_lines(context: &[(String, Value)], names: &Interner, lines: &mut Vec<String>) {
    for (key, value) in context {
        match value {
            Value::Nil => {}
            Value::Str(s) if s.is_empty() => {}
            _ => lines.push(format!("{key}: {}", readable(value, names))),
        }
    }
}

/// The output stream, one line per entry: `@who: "words"` for speech, else
/// `kind: text`.
fn output_lines(result: &ActionResult, lines: &mut Vec<String>) {
    for line in &result.output {
        if line.text.is_empty() {
            continue;
        }
        match &line.entity {
            Some(entity) if line.kind == "say" && !entity.is_empty() => {
                lines.push(format!("{entity}: \"{}\"", line.text));
            }
            _ => lines.push(format!("{}: {}", line.kind, line.text)),
        }
    }
}

fn reason_line(result: &ActionResult, lines: &mut Vec<String>) {
    if let Some(reason) = result.reason.as_deref()
        && !reason.is_empty()
        && reason != "unknown"
    {
        lines.push(format!("description: {reason}"));
    }
}

/// The effects, the first after `effects: `, the rest aligned under it.
fn effects_lines(effects: &[String], lines: &mut Vec<String>) {
    for (i, effect) in effects.iter().enumerate() {
        if i == 0 {
            lines.push(format!("effects: {effect}"));
        } else {
            lines.push(format!("         {effect}"));
        }
    }
}

/// What the engine answered to an action: the player's action (`primary`),
/// then the events it fired.
#[must_use]
pub fn compact_debug(
    primary: Option<&Step<'_>>,
    events: &[ActionResult],
    names: &Interner,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    match primary {
        Some(Step::Result(result)) => {
            context_lines(&result.context, names, &mut lines);
            output_lines(result, &mut lines);
            reason_line(result, &mut lines);
            effects_lines(&result.effects_applied, &mut lines);
        }
        Some(Step::Blocked(result)) => {
            let reason = result.reason.as_deref().filter(|r| !r.is_empty());
            lines.push(format!("blocked: {}", reason.unwrap_or("unknown")));
            let message = blocked_message(result.reason.as_deref(), &result.context, names);
            if !message.is_empty() {
                lines.push(format!("message: {message}"));
            }
            output_lines(result, &mut lines);
        }
        Some(Step::Failed(message)) => lines.push(format!("error: {message}")),
        None => {}
    }
    for event in events {
        match event.event_name.as_deref().filter(|n| !n.is_empty()) {
            Some(name) => lines.push(format!("[event: {name}]")),
            None => lines.push("[triggered event]".to_owned()),
        }
        lines.push(format!("outcome: {}", event.outcome.as_str()));
        if let Some(error) = event.error.as_deref().filter(|e| !e.is_empty()) {
            lines.push(format!("error: {error}"));
        }
        context_lines(&event.context, names, &mut lines);
        output_lines(event, &mut lines);
        reason_line(event, &mut lines);
        effects_lines(&event.effects_applied, &mut lines);
    }
    lines.join("\n")
}
