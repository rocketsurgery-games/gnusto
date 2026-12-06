//! A real model's session, replayed (`gnusto-7107`).
//!
//! `tests/recorded/gemini-2.5-flash/` holds the three exchanges of a live
//! session on `games/testgame` (`look around`, `pick up the brass key`, `what
//! am I carrying?`), recorded by `lm` with `LM_MODE=record` after the fix, when
//! Gemini picked up the key. [`lm::Replay`] answers a request only if it is
//! byte for byte the recorded one, so this pins what was sent that worked:
//! the prompts and the schema, key order included. Sorted keys
//! (`args, direction, target, tool, verb`) made Gemini leave out the action's
//! `target`; with that order the request hashes to another key, nothing is
//! recorded for it, and the test fails with `NotRecorded`.
//!
//! The recording is the model's, not Python's: after a change to the prompts or
//! the state text, record it again:
//!
//! ```text
//! printf 'look around\npick up the brass key\nwhat am I carrying?\n' |
//!   LM_MODE=record cargo run -p gnusto --example play -- games/testgame --model gemini/gemini-2.5-flash
//! ```
//!
//! and copy `captures/lm/interpret-*.json` over the files here.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gnusto::{ContentBlock, GameSession, Llm, Llms, RuntimeEngine};
use grue::{Game, Runtime};
use lm::Replay;

fn replayed(dir: &Path) -> Llm {
    let replay = Replay {
        dir: dir.to_owned(),
        role: "interpret".to_owned(),
    };
    Llm::new(Box::new(replay), Some(0.7), 2048, false)
}

#[test]
fn a_recorded_gemini_session_picks_up_the_key() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recorded/gemini-2.5-flash");
    let game_path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/testgame");
    let world = grue::load_dir(&game_path).expect("game loads");
    let game = Rc::new(Game::new(world).expect("game compiles"));
    let engine = RuntimeEngine::new(Runtime::new(game).unwrap(), Some(game_path));
    let llms = Llms {
        interpret: replayed(&dir),
        summarize: replayed(&dir),
        hint: replayed(&dir),
    };
    let mut session = GameSession::new(engine, llms).unwrap();

    let mut shown: Vec<ContentBlock> = Vec::new();
    for command in [
        "look around",
        "pick up the brass key",
        "what am I carrying?",
    ] {
        let turn = session
            .process_input(command, 10, &mut |blocks| shown.extend_from_slice(blocks))
            .unwrap_or_else(|e| panic!("{command}: {e}"));
        assert!(
            !turn.text.starts_with("[LLM error"),
            "{command}: {} (not recorded? see the module docs)",
            turn.text
        );
    }

    let history = &session.turn_history;
    assert_eq!(history.len(), 3);
    assert_eq!(history[0].actions, ["look"]);
    assert_eq!(history[1].actions, ["take @key"]);
    assert_eq!(history[1].results, ["You pick up the key."]);
    assert_eq!(history[1].narrative, "You pick up the key.");
    assert!(history[2].actions.is_empty());
    assert!(
        shown
            .iter()
            .any(|b| b.text() == Some("You pick up the key."))
    );

    let state = gnusto::Engine::state(&mut session.engine).unwrap();
    let carried: Vec<&str> = state.inventory.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(carried, ["@key"]);
}
