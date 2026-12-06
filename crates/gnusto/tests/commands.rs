//! The slash commands on a played session, and the debug view.

mod common;

use std::path::{Path, PathBuf};

use common::{Call, Scripted};
use gnusto::commands::{CommandAction, HELP_TEXT, Session, handle_command};
use gnusto::{ContentBlock, GameSession, Level, OpenGame, RuntimeEngine};
use grue::Runtime;
use serde_json::json;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A session on `games/<game>` with a scripted model.
fn session(game: &str, script: &Scripted) -> Session {
    let open = OpenGame::open(&root().join("games").join(game)).unwrap();
    let runtime = Runtime::new(open.game.clone()).unwrap();
    let engine = RuntimeEngine::new(runtime, Some(open.dir));
    GameSession::new(engine, script.llms()).unwrap()
}

fn saves() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("gt-")
        .tempdir_in("/tmp")
        .unwrap()
}

fn say(session: &mut Session, line: &str, saves: &Path) -> String {
    handle_command(line, session, saves)
        .blocks
        .iter()
        .filter_map(|b| b.text().map(str::to_owned))
        .collect::<Vec<_>>()
        .join("\n")
}

// --- the commands themselves -----------------------------------------------

#[test]
fn help_lists_every_command() {
    let script = Scripted::new();
    let mut s = session("testgame", &script);
    let dir = saves();
    for line in ["/help", "/h", "/?", "/HELP"] {
        assert_eq!(say(&mut s, line, dir.path()), HELP_TEXT, "{line}");
    }
    for command in [
        "/help", "/hint", "/look", "/save", "/load", "/saves", "/debug", "/state", "/history",
        "/kg", "/eval", "/clear", "/reset", "/quit",
    ] {
        assert!(HELP_TEXT.contains(command), "{command}");
    }
}

#[test]
fn unknown_commands_and_usage() {
    let script = Scripted::new();
    let mut s = session("testgame", &script);
    let dir = saves();
    assert_eq!(
        say(&mut s, "/frobnicate now", dir.path()),
        "Unknown command: /frobnicate"
    );
    assert_eq!(say(&mut s, "/", dir.path()), "Unknown command: /");
    assert_eq!(
        say(&mut s, "/debug maybe", dir.path()),
        "Usage: /debug [on|off]"
    );
    assert_eq!(
        say(&mut s, "/eval", dir.path()),
        "Usage: /eval <grue-expression>"
    );
}

#[test]
fn debug_toggles_and_turns_show_the_engine_answers() {
    let script = Scripted::new();
    let mut s = session("testgame", &script);
    let dir = saves();
    assert!(!s.debug);
    assert_eq!(say(&mut s, "/debug", dir.path()), "Debug mode: on");
    assert!(s.debug);
    assert_eq!(say(&mut s, "/d", dir.path()), "Debug mode: off");
    assert_eq!(say(&mut s, "/debug ON", dir.path()), "Debug mode: on");

    script.queue([Call::say(
        &json!({"actions": [{"tool": "do_action", "target": "@key", "verb": "take"}],
                "needs_player_input": true})
        .to_string(),
    )]);
    let mut shown = Vec::new();
    s.process_input("take the key", 10, &mut |blocks| {
        shown.extend_from_slice(blocks);
    })
    .unwrap();
    // The debug view comes before the blocks of the action it is about.
    let ContentBlock::Debug { label, content } = &shown[0] else {
        panic!("first block is {:?}", shown[0]);
    };
    assert_eq!(label, "(do @key :take)");
    assert!(content.contains("effects: "), "{content}");
    assert!(!matches!(shown[1], ContentBlock::Debug { .. }));

    // Off, no debug blocks.
    s.debug = false;
    script.queue([Call::say(
        r#"{"actions": [{"tool": "wait"}], "needs_player_input": true}"#,
    )]);
    let mut shown = Vec::new();
    s.process_input("wait", 10, &mut |blocks| shown.extend_from_slice(blocks))
        .unwrap();
    assert!(
        shown
            .iter()
            .all(|b| !matches!(b, ContentBlock::Debug { .. }))
    );
}

#[test]
fn eval_evaluates_and_applies_effects() {
    let script = Scripted::new();
    let mut s = session("testgame", &script);
    let dir = saves();
    assert_eq!(say(&mut s, "/eval (+ 1 2)", dir.path()), "=> 3");
    assert_eq!(say(&mut s, "/eval (loc @key)", dir.path()), "=> @cell");
    assert_eq!(
        say(&mut s, "/eval (print \"hi\")", dir.path()),
        "\"hi\"\n=> \"hi\""
    );
    // An effect constructor is applied to the game, as in grue-repl.
    assert_eq!(
        say(&mut s, "/eval (move @key @player)", dir.path()),
        "[OK: (move @key @player)]"
    );
    assert_eq!(say(&mut s, "/eval (loc @key)", dir.path()), "=> @player");
    let state = say(&mut s, "/state", dir.path());
    assert!(
        state.contains("**Inventory:**") && state.contains("brass key"),
        "{state}"
    );
    // Errors are error blocks.
    let result = handle_command("/eval (/ 1 0)", &mut s, dir.path());
    assert!(matches!(
        &result.blocks[0],
        ContentBlock::System { level: Level::Error, text } if text == "Error: Division by zero"
    ));
}

#[test]
fn save_and_load_round_trip_the_game_the_history_and_the_knowledge_graph() {
    let script = Scripted::new();
    let mut s = session("testgame", &script);
    let dir = saves();
    script.queue([Call::say(
        &json!({"actions": [{"tool": "do_action", "target": "@key", "verb": "take"}],
                "needs_player_input": true})
        .to_string(),
    )]);
    s.process_input("take the key", 10, &mut |_| {}).unwrap();
    assert_eq!(s.turn_history.len(), 1);
    s.summaries.push("Earlier: a cell.".to_owned());
    let saved = say(&mut s, "/save here", dir.path());
    assert!(
        saved.starts_with("Game saved to ") && saved.ends_with("here.save.grue"),
        "{saved}"
    );
    assert!(dir.path().join("Test Game/here.knowledge.json").exists());

    // A fresh session knows nothing; loading brings back all three.
    let mut fresh = session("testgame", &script);
    assert!(fresh.turn_history.is_empty());
    let loaded = say(&mut fresh, "/load here", dir.path());
    assert!(
        loaded.contains("Game loaded (1 turns, 1 summaries)"),
        "{loaded}"
    );
    assert_eq!(fresh.turn_history, s.turn_history);
    assert_eq!(fresh.summaries, s.summaries);
    assert_eq!(fresh.knowledge, s.knowledge);
    assert!(say(&mut fresh, "/eval (loc @key)", dir.path()).contains("@player"));

    assert!(say(&mut fresh, "/saves", dir.path()).contains("  here: "));
    let missing = handle_command("/load nothere", &mut fresh, dir.path());
    assert!(matches!(
        &missing.blocks[0],
        ContentBlock::System { level: Level::Error, text } if text == "No save found for slot 'nothere'"
    ));
}

#[test]
fn actions_for_the_front_end() {
    let script = Scripted::new();
    let mut s = session("testgame", &script);
    let dir = saves();
    let act = |s: &mut Session, line: &str| handle_command(line, s, dir.path());
    assert_eq!(act(&mut s, "/quit").action, Some(CommandAction::Quit));
    assert_eq!(act(&mut s, "/q").action, Some(CommandAction::Quit));
    assert_eq!(act(&mut s, "/clear").action, Some(CommandAction::Clear));
    let reset = act(&mut s, "/reset");
    assert_eq!(reset.action, Some(CommandAction::Reset));
    assert_eq!(
        reset.blocks,
        [ContentBlock::system("Game reset.", Level::Info)]
    );
}
