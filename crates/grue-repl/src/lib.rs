//! The Grue REPL: a port of `src/grue/repl.py`.
//!
//! A session is lines of Grue: the REPL's own commands (`look`, `do`, `go`, `wait`, `save`, ...),
//! the effect constructors (`move`, `set`, ... applied by the runtime's one effect engine), and
//! any other expression, whose value is printed. The output text is Python's, byte for byte:
//! `scripts/repl_fixtures.py` records Python's sessions and the `session` test replays them here.
//!
//! [`Repl`] runs one line at a time against any writer, so a front end owns only line reading:
//! `main.rs` uses `rustyline` on a terminal and plain lines (with Python's `grue> ` prompt
//! text) otherwise.

mod pystr;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use chrono::{DateTime, Local};
use grue::{
    ActionResult, Game, GrueError, OutcomeKind, Runtime, SaveError, Value, load_dir, readable,
};
use grue_syntax::{Expr, ExprKind, parse, to_string};

use pystr::{str_expr, str_value, truthy};

/// The prompt Python's `input()` writes (to stdout, even when stdin is not a terminal).
pub const PROMPT: &str = "grue> ";

/// The `(help)` text: Python's module docstring.
const HELP: &str = include_str!("help.txt");

/// What a command leaves for the session loop to do.
enum Flow {
    /// `(quit)`.
    Quit,
    /// Nothing more: no game time passed.
    Idle,
    /// An action or a wait: the event queue runs this many times.
    Time(usize),
}

/// Why a line failed: the text, or the output stream.
enum Fail {
    /// A Grue error, printed as `[Error: ...]`.
    Eval(String),
    /// A reader error, printed as `[Parse error: ...]`.
    Parse(String),
    Io(io::Error),
}

impl From<io::Error> for Fail {
    fn from(e: io::Error) -> Self {
        Fail::Io(e)
    }
}

impl From<GrueError> for Fail {
    fn from(e: GrueError) -> Self {
        Fail::Eval(e.message)
    }
}

impl From<SaveError> for Fail {
    fn from(e: SaveError) -> Self {
        Fail::Eval(e.to_string())
    }
}

type Step = Result<Flow, Fail>;

fn usage<T>(message: impl Into<String>) -> Result<T, Fail> {
    Err(Fail::Eval(message.into()))
}

/// The effect constructors the REPL applies directly (`EffectDone`).
const EFFECTS: [&str; 9] = [
    "move", "take", "set", "set-in", "inc", "dec", "queue", "dequeue", "expose",
];

/// What `look` shows.
struct Location {
    room: String,
    description: String,
    visible: Vec<String>,
    exits: Vec<(String, String)>,
    /// The vehicle the player is in and `in`/`on`.
    vehicle: Option<(String, &'static str)>,
}

/// Loads a world file or directory as `grue-test` does.
///
/// # Errors
/// The message of the load or compile failure.
pub fn load_game(path: &Path) -> Result<Rc<Game>, String> {
    let world = if path.is_dir() {
        load_dir(path).map_err(|e| e.to_string())?
    } else {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        grue::load_sources(&[(
            &path.to_string_lossy(),
            &text.replace("\r\n", "\n").replace('\r', "\n"),
        )])
        .map_err(|e| e.to_string())?
    };
    Game::new(world).map(Rc::new).map_err(|e| e.to_string())
}

/// A game being explored, writing to `out`.
pub struct Repl<W: Write> {
    rt: Runtime,
    out: W,
    saves: PathBuf,
}

impl<W: Write> Repl<W> {
    /// A REPL on a game in its initial state; saves go under `saves` (`~/.gnusto/saves`).
    ///
    /// # Errors
    /// The error of a top-level constant that fails to evaluate.
    pub fn new(game: Rc<Game>, out: W, saves: PathBuf) -> Result<Self, GrueError> {
        Ok(Repl {
            rt: Runtime::new(game)?,
            out,
            saves,
        })
    }

    /// The writer.
    pub fn out(&mut self) -> &mut W {
        &mut self.out
    }

    /// The banner and the first `(look)`, as Python prints them after `Loading PATH...`.
    ///
    /// # Errors
    /// A write failure.
    pub fn banner(&mut self, path: &Path) -> io::Result<()> {
        let world = self.rt.game().world();
        let title = if world.name.is_empty() {
            path.file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        } else {
            world.name.clone()
        };
        let description = world.description.clone();
        writeln!(self.out, "\n{}", "=".repeat(50))?;
        writeln!(self.out, "  {title}")?;
        if !description.is_empty() {
            writeln!(self.out, "  {description}")?;
        }
        writeln!(self.out, "{}", "=".repeat(50))?;
        writeln!(self.out, "\nGrue REPL")?;
        writeln!(self.out, "Type (help) for commands.\n")?;
        if let Err(Fail::Io(e)) = self.cmd_look() {
            return Err(e);
        }
        writeln!(self.out)
    }

    /// Runs one input line. Returns `false` after `(quit)`.
    ///
    /// # Errors
    /// A write failure.
    pub fn line(&mut self, line: &str) -> io::Result<bool> {
        let line = line.trim();
        if line.is_empty() {
            return Ok(true);
        }
        let flow = match self.eval_line(line) {
            Ok(flow) => flow,
            Err(Fail::Io(e)) => return Err(e),
            Err(Fail::Eval(message)) => {
                writeln!(self.out, "[Error: {message}]")?;
                return Ok(true);
            }
            Err(Fail::Parse(message)) => {
                writeln!(self.out, "[Parse error: {message}]")?;
                return Ok(true);
            }
        };
        let turns = match flow {
            Flow::Quit => return Ok(false),
            Flow::Idle => 0,
            Flow::Time(n) => n,
        };
        // Events fire after each action that advances time; `(wait N)` runs the loop N times.
        for _ in 0..turns {
            for result in self.rt.process_events() {
                self.drain_prints()?;
                self.print_event(&result)?;
            }
            self.drain_prints()?;
        }
        self.check_end()?;
        Ok(true)
    }

    /// What Python prints when stdin ends or is interrupted.
    ///
    /// # Errors
    /// A write failure.
    pub fn goodbye_on_eof(&mut self) -> io::Result<()> {
        writeln!(self.out, "\nGoodbye!")
    }

    fn eval_line(&mut self, line: &str) -> Step {
        let expr = match parse(line, self.rt.interp().names_mut()) {
            Ok(expr) => expr,
            Err(e) => return Err(Fail::Parse(e.with_position(line))),
        };
        let ExprKind::List(items) = &expr.kind else {
            return usage("Expected S-expression list");
        };
        let Some(head) = items.first() else {
            return usage("Expected S-expression list");
        };
        let names = self.rt.names().clone();
        let cmd = match &head.kind {
            ExprKind::Keyword(_) => {
                let value = self.eval(&expr)?;
                return self.print_value(&value);
            }
            ExprKind::Symbol(name) => names.resolve(*name).to_lowercase(),
            _ => {
                return usage(format!(
                    "Expected command name, got {}",
                    str_expr(head, &names)
                ));
            }
        };
        let args = &items[1..];
        match cmd.as_str() {
            "quit" => {
                writeln!(self.out, "Goodbye!")?;
                Ok(Flow::Quit)
            }
            "help" => {
                writeln!(self.out, "{HELP}")?;
                Ok(Flow::Idle)
            }
            "look" => self.cmd_look(),
            "inventory" => self.cmd_inventory(),
            "exits" => self.cmd_exits(),
            "state" => self.cmd_state(),
            "reset" => {
                self.rt.reset()?;
                writeln!(self.out, "[Reset]")?;
                Ok(Flow::Idle)
            }
            "go" => self.cmd_go(args),
            "do" => self.cmd_do(args),
            "wait" | "advance" => self.cmd_wait(args),
            "queues" => self.cmd_queues(),
            "save" => self.cmd_save(args),
            "load" => self.cmd_load(args),
            "saves" => self.cmd_saves(),
            effect if EFFECTS.contains(&effect) => {
                // The same constructor call a behavior would make, applied by the one effect
                // engine (docs/grue-semantics.md section 6).
                let built = self.eval(&expr)?;
                self.rt.apply_setup(&built)?;
                writeln!(self.out, "[OK: {}]", to_string(&expr, &names))?;
                Ok(Flow::Idle)
            }
            _ => {
                let value = self.eval(&expr)?;
                self.print_value(&value)
            }
        }
    }

    /// Writes what `(print ...)` wrote: Python prints it as it is evaluated.
    fn drain_prints(&mut self) -> io::Result<()> {
        for line in self.rt.interp().take_output() {
            writeln!(self.out, "{line}")?;
        }
        Ok(())
    }

    /// Evaluates a form, then writes what it printed (also when it failed).
    fn eval(&mut self, expr: &Expr) -> Result<Value, Fail> {
        let result = self.rt.interp().eval(expr, &None);
        self.drain_prints()?;
        Ok(result?)
    }

    fn print_value(&mut self, value: &Value) -> Step {
        let text = readable(value, self.rt.names());
        writeln!(self.out, "=> {text}")?;
        Ok(Flow::Idle)
    }

    /// Python's `_to_string`: a symbol is its name, a string its text, anything else its
    /// displayed value.
    fn arg_text(&mut self, expr: &Expr) -> Result<String, Fail> {
        match &expr.kind {
            ExprKind::Symbol(_) | ExprKind::Str(_) => Ok(str_expr(expr, self.rt.names())),
            _ => {
                let value = self.eval(expr)?;
                Ok(grue::display(&value, self.rt.names()))
            }
        }
    }

    /// Python's `_to_value`: literals and bare words as the runtime reads action arguments,
    /// anything else evaluated.
    fn arg_value(&mut self, expr: &Expr) -> Result<Value, Fail> {
        match &expr.kind {
            ExprKind::Symbol(_) | ExprKind::Str(_) | ExprKind::Int(_) | ExprKind::Bool(_) => {
                Ok(self.rt.action_arg(expr))
            }
            _ => self.eval(expr),
        }
    }

    fn eval_source(&mut self, source: &str) -> Result<Value, Fail> {
        let result = self.rt.interp().eval_source(source);
        self.drain_prints()?;
        Ok(result?)
    }

    fn location(&mut self) -> Result<Location, Fail> {
        let names = self.rt.names().clone();
        let name = |n| names.resolve(n).to_owned();
        let room = self.rt.player_room().map_or_else(String::new, name);
        let description = self.eval_source("(room-description)")?;
        let description = str_value(&description, &names);
        let visible = self
            .rt
            .room_level_objects(true)?
            .into_iter()
            .map(name)
            .collect();
        let exits = self.exit_pairs()?;
        let vehicle = self.rt.player_vehicle().map(|(v, prep)| (name(v), prep));
        Ok(Location {
            room,
            description,
            visible,
            exits,
            vehicle,
        })
    }

    /// `(exits)` as `(direction, destination)` pairs.
    fn exit_pairs(&mut self) -> Result<Vec<(String, String)>, Fail> {
        let exits = self.eval_source("(exits)")?;
        let names = self.rt.names();
        Ok(match exits {
            Value::Map(map) => map
                .iter()
                .map(|(k, v)| (str_value(k, names), str_value(v, names)))
                .collect(),
            _ => Vec::new(),
        })
    }

    fn print_location(&mut self, loc: &Location) -> io::Result<()> {
        match &loc.vehicle {
            Some((vehicle, prep)) => {
                writeln!(self.out, "\n=== {}, {prep} {vehicle} ===", loc.room)?;
            }
            None => writeln!(self.out, "\n=== {} ===", loc.room)?,
        }
        writeln!(self.out, "{}", loc.description)?;
        if !loc.visible.is_empty() {
            writeln!(self.out, "\nVisible: {}", loc.visible.join(", "))?;
        }
        if !loc.exits.is_empty() {
            let list: Vec<String> = loc
                .exits
                .iter()
                .map(|(d, r)| format!("{d} -> {r}"))
                .collect();
            writeln!(self.out, "Exits: {}", list.join(", "))?;
        }
        Ok(())
    }

    // --- commands ---------------------------------------------------------------------------

    fn cmd_look(&mut self) -> Step {
        let loc = self.location()?;
        self.print_location(&loc)?;
        Ok(Flow::Idle)
    }

    fn cmd_inventory(&mut self) -> Step {
        let items = self.eval_source("(inventory)")?;
        let names = self.rt.names();
        let items: Vec<String> = match &items {
            Value::List(l) => l.iter().map(|v| str_value(v, names)).collect(),
            _ => Vec::new(),
        };
        if items.is_empty() {
            writeln!(self.out, "Inventory: (empty)")?;
        } else {
            writeln!(self.out, "Inventory: {}", items.join(", "))?;
        }
        Ok(Flow::Idle)
    }

    fn cmd_exits(&mut self) -> Step {
        let exits = self.exit_pairs()?;
        if exits.is_empty() {
            writeln!(self.out, "  (no exits)")?;
        }
        for (direction, dest) in exits {
            writeln!(self.out, "  {direction} -> {dest}")?;
        }
        Ok(Flow::Idle)
    }

    fn cmd_state(&mut self) -> Step {
        let names = self.rt.names().clone();
        let player = self.rt.player();
        let location = self
            .rt
            .player_location()
            .map_or_else(String::new, |l| names.resolve(l).to_owned());
        writeln!(self.out, "\n=== Game State ===")?;
        writeln!(self.out, "Player location: {location}")?;
        for prop in ["score", "moves"] {
            let key = self.rt.interp().intern(prop);
            let value = self.rt.read_property(player, key)?;
            let shown = if truthy(&value) {
                str_value(&value, &names)
            } else {
                "0".to_owned()
            };
            let label = if prop == "score" { "Score" } else { "Moves" };
            writeln!(self.out, "{label}: {shown}")?;
        }
        writeln!(self.out, "\nObjects:")?;
        let mut objects: Vec<(String, grue::Name)> = self
            .rt
            .entities()
            .into_iter()
            .filter(|e| !self.rt.is_room(*e))
            .map(|e| (names.resolve(e).to_owned(), e))
            .collect();
        objects.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, entity) in objects {
            let location = self
                .rt
                .object_location(entity)
                .map_or_else(|| "None".to_owned(), |l| names.resolve(l).to_owned());
            let mut flags: Vec<String> = self
                .rt
                .raw_properties(entity)
                .into_iter()
                .filter(|(_, v)| *v == Value::Bool(true))
                .map(|(k, _)| names.resolve(k).to_owned())
                .collect();
            flags.sort();
            let flags = if flags.is_empty() {
                "(none)".to_owned()
            } else {
                flags.join(", ")
            };
            writeln!(self.out, "  {name}: loc={location}, flags=[{flags}]")?;
        }
        Ok(Flow::Idle)
    }

    fn cmd_wait(&mut self, args: &[Expr]) -> Step {
        let mut turns = 1;
        if let Some(raw) = args.first() {
            // Python's `isinstance(raw, int)` holds for a bool too.
            let n = match raw.kind {
                ExprKind::Int(n) => Some(n),
                ExprKind::Bool(b) => Some(i64::from(b)),
                _ => None,
            };
            match n.and_then(|n| usize::try_from(n).ok()).filter(|n| *n >= 1) {
                Some(n) => turns = n,
                None => return usage("(wait N): N must be a positive integer"),
            }
        }
        if turns > 1 {
            writeln!(self.out, "[Time passes... x{turns}]")?;
        } else {
            writeln!(self.out, "[Time passes...]")?;
        }
        Ok(Flow::Time(turns))
    }

    fn cmd_queues(&mut self) -> Step {
        let queue = self.rt.queue();
        if queue.is_empty() {
            writeln!(self.out, "[Queue empty]")?;
        } else {
            writeln!(self.out, "[Event queue]")?;
            for (event, countdown) in queue {
                let when =
                    countdown.map_or_else(|| "indefinite".to_owned(), |n| format!("countdown={n}"));
                // Python keys the queue by the event's name, without the `@`.
                let event = self.rt.names().resolve(event);
                writeln!(self.out, "  {}: {when}", event.trim_start_matches('@'))?;
            }
        }
        Ok(Flow::Idle)
    }

    /// The optional save slot of `(save [slot])`.
    fn slot_arg(&mut self, args: &[Expr]) -> Result<String, Fail> {
        match args.first() {
            Some(expr) => self.arg_text(expr),
            None => Ok("default".to_owned()),
        }
    }

    fn game_name(&self) -> String {
        match self.rt.game().world().name.as_str() {
            "" => "unknown".to_owned(),
            name => name.to_owned(),
        }
    }

    fn cmd_save(&mut self, args: &[Expr]) -> Step {
        let slot = self.slot_arg(args)?;
        let path = grue::save_game(&self.rt, &self.saves, &slot, &[], &[])?;
        writeln!(self.out, "[Saved to {}]", path.display())?;
        Ok(Flow::Idle)
    }

    fn cmd_load(&mut self, args: &[Expr]) -> Step {
        let slot = self.slot_arg(args)?;
        let loaded = match grue::load_game(&mut self.rt, &self.saves, &slot) {
            Ok(loaded) => loaded,
            Err(SaveError::NotFound(_)) => {
                return usage(format!("No save found for slot '{slot}'"));
            }
            Err(e) => return Err(e.into()),
        };
        let loc = self.location()?;
        for warning in loaded.warnings {
            writeln!(self.out, "  Warning: {warning}")?;
        }
        writeln!(self.out, "[Loaded]")?;
        self.print_location(&loc)?;
        Ok(Flow::Idle)
    }

    fn cmd_saves(&mut self) -> Step {
        let saves = grue::list_saves(&self.saves, &self.game_name())?;
        if saves.is_empty() {
            writeln!(self.out, "[No saves]")?;
        } else {
            writeln!(self.out, "[Saves]")?;
            for save in saves {
                let stamp = timestamp(save.modified);
                writeln!(self.out, "  {}: {stamp}", save.slot)?;
            }
        }
        Ok(Flow::Idle)
    }

    // --- actions ----------------------------------------------------------------------------

    /// Python's `ActionError`: printed, not raised.
    fn action_error(&mut self, message: &str) -> Step {
        writeln!(self.out, "[ERROR: {message}]")?;
        Ok(Flow::Idle)
    }

    fn cmd_go(&mut self, args: &[Expr]) -> Step {
        match self.go(args) {
            Err(Fail::Eval(message)) => self.action_error(&message),
            other => other,
        }
    }

    fn go(&mut self, args: &[Expr]) -> Step {
        let Some(first) = args.first() else {
            return self.action_error("(go) requires a direction");
        };
        let direction = self.arg_text(first)?;
        let result = self
            .rt
            .do_action("_movement", "go", vec![Value::str(&direction)]);
        self.drain_prints()?;
        match result.outcome {
            OutcomeKind::Success => {
                let loc = self.location()?;
                self.print_done(&format!("moved {direction}"), &result)?;
                self.print_location(&loc)?;
                Ok(Flow::Time(1))
            }
            OutcomeKind::Blocked => {
                self.print_blocked(&result)?;
                Ok(Flow::Time(1))
            }
            _ => {
                let message = result
                    .error
                    .clone()
                    .or_else(|| result.reason.clone())
                    .unwrap_or_else(|| result.outcome.as_str().to_owned());
                self.action_error(&message)
            }
        }
    }

    fn cmd_do(&mut self, args: &[Expr]) -> Step {
        match self.do_(args) {
            Err(Fail::Eval(message)) => self.action_error(&message),
            other => other,
        }
    }

    fn do_(&mut self, args: &[Expr]) -> Step {
        let [target, verb, rest @ ..] = args else {
            return self.action_error("(do) requires TARGET :verb [args...]");
        };
        let ExprKind::Keyword(verb) = &verb.kind else {
            let shown = str_expr(&args[1], self.rt.names());
            return self.action_error(&format!("(do) verb must be a keyword, got {shown}"));
        };
        let verb = self.rt.names().resolve(*verb).to_owned();
        let target = self.arg_text(target)?;
        let mut values = Vec::new();
        for expr in rest {
            values.push(self.arg_value(expr)?);
        }
        let result = self.rt.do_action(&target, &verb, values);
        self.drain_prints()?;
        match result.outcome {
            OutcomeKind::Success => {
                self.print_done("", &result)?;
                Ok(Flow::Time(1))
            }
            OutcomeKind::Blocked => {
                self.print_blocked(&result)?;
                Ok(Flow::Time(1))
            }
            OutcomeKind::Default => {
                let action = result
                    .default_action
                    .as_ref()
                    .map_or_else(|| "None".to_owned(), |a| a.text(self.rt.names()));
                // A default outcome applied no effects.
                let result = ActionResult {
                    effects_applied: Vec::new(),
                    ..result
                };
                self.print_done(&format!("default: {action}"), &result)?;
                Ok(Flow::Time(1))
            }
            _ => {
                let message = result
                    .error
                    .clone()
                    .unwrap_or_else(|| result.outcome.as_str().to_owned());
                self.action_error(&message)
            }
        }
    }

    fn print_via(&mut self, result: &ActionResult) -> io::Result<()> {
        if !result.redirects.is_empty() {
            let names = self.rt.names();
            let chain: Vec<String> = result.redirects.iter().map(|r| r.text(names)).collect();
            writeln!(self.out, "[via {}]", chain.join(" -> "))?;
        }
        Ok(())
    }

    /// The ordered player-facing output: every type prints its text, `say` with the speaker.
    fn print_output(&mut self, result: &ActionResult) -> io::Result<()> {
        for line in &result.output {
            if line.kind == "say" {
                let speaker = line.entity.as_deref().unwrap_or("None");
                writeln!(self.out, "{speaker}: \"{}\"", line.text)?;
            } else {
                writeln!(self.out, "{}", line.text)?;
            }
        }
        Ok(())
    }

    /// `[OK: message, key=value, ...]` and the effects applied.
    fn print_done(&mut self, message: &str, result: &ActionResult) -> io::Result<()> {
        self.print_via(result)?;
        self.print_output(result)?;
        let names = self.rt.names();
        let context: Vec<String> = result
            .context
            .iter()
            .map(|(k, v)| format!("{k}={}", str_value(v, names)))
            .collect();
        let context = context.join(", ");
        if !message.is_empty() {
            if context.is_empty() {
                writeln!(self.out, "[OK: {message}]")?;
            } else {
                writeln!(self.out, "[OK: {message}, {context}]")?;
            }
        } else if !context.is_empty() {
            writeln!(self.out, "[OK: {context}]")?;
        } else {
            writeln!(self.out, "[OK]")?;
        }
        for effect in &result.effects_applied {
            writeln!(self.out, "  Effect: {effect}")?;
        }
        Ok(())
    }

    fn print_context(&mut self, result: &ActionResult) -> io::Result<()> {
        let names = self.rt.names();
        for (k, v) in &result.context {
            writeln!(self.out, "  {k}: {}", readable(v, names))?;
        }
        Ok(())
    }

    fn print_blocked(&mut self, result: &ActionResult) -> io::Result<()> {
        self.print_via(result)?;
        self.print_output(result)?;
        writeln!(
            self.out,
            "[BLOCKED: {}]",
            result.reason.as_deref().unwrap_or("unknown")
        )?;
        self.print_context(result)
    }

    fn print_event(&mut self, result: &ActionResult) -> io::Result<()> {
        let name = result.event_name.as_deref().unwrap_or("event");
        if result.outcome == OutcomeKind::Error {
            // A fired event that threw is loud, not a silent no-op (gnusto-160b).
            let error = result.error.as_deref().unwrap_or("engine error");
            return writeln!(self.out, "[EVENT ERROR: {name}] {error}");
        }
        writeln!(self.out, "[EVENT: {name}]")?;
        self.print_context(result)?;
        for effect in &result.effects_applied {
            writeln!(self.out, "  Effect: {effect}")?;
        }
        Ok(())
    }

    /// The victory and defeat messages, checked after every command.
    fn check_end(&mut self) -> io::Result<()> {
        if self.rt.check_victory() {
            writeln!(self.out, "\n*** VICTORY! ***")?;
            let context = self
                .rt
                .game()
                .world()
                .victory
                .as_ref()
                .map(|v| v.context.clone())
                .unwrap_or_default();
            for (key, expr) in context {
                // The context is read as data, not evaluated: `(+ 1 2)` prints as a list.
                let shown = readable(&Value::from_datum(&expr, self.rt.names()), self.rt.names());
                writeln!(self.out, "  {key}: {shown}")?;
            }
        }
        if let Some(defeat) = self.rt.check_defeat() {
            writeln!(self.out, "\n*** DEFEAT: {defeat} ***")?;
        }
        Ok(())
    }
}

/// A save's modification time as Python's `isoformat(timespec="seconds")` in local time.
fn timestamp(time: SystemTime) -> String {
    DateTime::<Local>::from(time)
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string()
}

/// Python's `Path(arg)` spelling of a path: no trailing slash, no leading `./`.
#[must_use]
pub fn normalize(arg: &str) -> PathBuf {
    use std::path::Component;
    let path: PathBuf = Path::new(arg)
        .components()
        .filter(|c| *c != Component::CurDir)
        .collect();
    if path.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        path
    }
}
