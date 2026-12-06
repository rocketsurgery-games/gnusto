//! `grue-repl GAME`: explore a Grue game directly, with no LLM.
//!
//! On a terminal, lines are read with `rustyline` (editing, in-memory history). Otherwise they
//! are read plainly and the prompt is written to stdout, as Python's `input("grue> ")` does, so
//! a scripted session's output is the same text on both implementations.

use std::io::{self, BufRead, IsTerminal, Write};
use std::process::ExitCode;

use grue_repl::{PROMPT, Repl, load_game, normalize};
use rustyline::DefaultEditor;
use rustyline::error::ReadlineError;

fn main() -> ExitCode {
    let Some(arg) = std::env::args().nth(1) else {
        println!("Usage: grue-repl <file.grue>");
        println!("\nExample: grue-repl examples/outside-door.grue");
        return ExitCode::FAILURE;
    };
    let path = normalize(&arg);
    if !path.exists() {
        println!("Error: {} not found", path.display());
        return ExitCode::FAILURE;
    }
    match run(&path) {
        Ok(code) => code,
        // A closed pipe ends the session quietly.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("grue-repl: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(path: &std::path::Path) -> io::Result<ExitCode> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "Loading {}...", path.display())?;
    out.flush()?;
    let game = match load_game(path) {
        Ok(game) => game,
        Err(e) => {
            eprintln!("grue-repl: {e}");
            return Ok(ExitCode::FAILURE);
        }
    };
    let mut repl = match Repl::new(game, out, grue::saves_root()) {
        Ok(repl) => repl,
        Err(e) => {
            eprintln!("grue-repl: {}", e.message);
            return Ok(ExitCode::FAILURE);
        }
    };
    repl.banner(path)?;
    if io::stdin().is_terminal() {
        interactive(&mut repl)?;
    } else {
        plain(&mut repl)?;
    }
    repl.out().flush()?;
    Ok(ExitCode::SUCCESS)
}

/// Lines from a pipe or file: no echo, the prompt written before each read.
fn plain<W: Write>(repl: &mut Repl<W>) -> io::Result<()> {
    let mut stdin = io::stdin().lock();
    let mut line = String::new();
    loop {
        write!(repl.out(), "{PROMPT}")?;
        repl.out().flush()?;
        line.clear();
        if stdin.read_line(&mut line)? == 0 {
            return repl.goodbye_on_eof();
        }
        if !repl.line(&line)? {
            return Ok(());
        }
    }
}

/// Lines from a terminal, edited by `rustyline`.
fn interactive<W: Write>(repl: &mut Repl<W>) -> io::Result<()> {
    let mut editor = DefaultEditor::new().map_err(io::Error::other)?;
    loop {
        repl.out().flush()?;
        match editor.readline(PROMPT) {
            Ok(line) => {
                if !line.trim().is_empty() {
                    let _ = editor.add_history_entry(line.as_str());
                }
                if !repl.line(&line)? {
                    return Ok(());
                }
            }
            Err(ReadlineError::Eof | ReadlineError::Interrupted) => {
                return repl.goodbye_on_eof();
            }
            Err(e) => return Err(io::Error::other(e)),
        }
    }
}
