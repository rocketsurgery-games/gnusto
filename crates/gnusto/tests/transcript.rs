//! Python-vs-Rust conformance of the transcript tool: replays the runs of
//! `scripts/transcript_fixtures.py` through [`gnusto::transcript::run`].
//!
//! Python's `scripts/make_transcript.py` (its real `main`, argument parsing
//! included) was run on scripted sessions of every game with only the model
//! stubbed: a built-in-walkthrough run printed to stdout, a command file with
//! comments and summaries written with `-o`, a three-segment run through
//! `--save` and `--load`, and a run that ends the game. It recorded each run's
//! model calls, its stdout, the transcript file and the save files it left.
//! Here a scripted model answers every request with the recorded reply *after
//! requiring the request to equal Python's*; the transcript, the stdout and
//! the saves must be identical.
//!
//! The wording of engine errors is masked on both sides
//! (`docs/conformance.md`). The fixtures (`tests/transcript-fixtures/`,
//! gitignored) are written by `scripts/transcript_fixtures.py`, which
//! `scripts/check` runs first.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use common::{Call, Scripted, mask_errors};
use gnusto::transcript::{Options, WALKTHROUGH, load_commands, run};
use gnusto::{EMPTY_MESSAGE, GameSession, Llm, Llms, RuntimeEngine, agent_response_schema};
use grue::{Game, Runtime};
use lm::{Format, Part, Request};
use serde_json::{Value as Json, json};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A request as Python's `litellm.completion` saw it, masked.
fn view(schema: Json) -> impl Fn(&Request) -> Json + Send + Sync + 'static {
    move |request: &Request| {
        let mut messages = vec![json!({"role": "system", "content": request.system})];
        for m in &request.messages {
            let [Part::Text { text }] = &m.parts[..] else {
                panic!("a message of one text part")
            };
            messages.push(json!({"role": m.role, "content": text}));
        }
        let format = match &request.format {
            Format::Text => "text".to_owned(),
            Format::Json => "json_object".to_owned(),
            Format::Schema { name, schema: s } if *s == schema => format!("schema:{name}"),
            Format::Schema { name, .. } => format!("schema:{name} (not the Python schema)"),
            other => panic!("unexpected format {other:?}"),
        };
        let mut out = json!({
            "messages": messages,
            "temperature": request.temperature.unwrap().to_string(),
            "max_tokens": request.max_tokens.unwrap(),
            "format": format,
        });
        mask_errors(&mut out);
        out
    }
}

/// The recorded calls of a run, as scripted exchanges.
fn calls(run: &Json) -> Vec<Call> {
    run["calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| {
            let mut expect = call["request"].clone();
            mask_errors(&mut expect);
            for m in expect["messages"].as_array_mut().unwrap() {
                if m["content"] == "" {
                    m["content"] = json!(EMPTY_MESSAGE);
                }
            }
            let reply = &call["reply"];
            Call {
                expect: Some(expect),
                reply: match reply.get("text") {
                    Some(text) => Ok(text.as_str().unwrap().to_owned()),
                    None => Err(reply["error"].as_str().unwrap().to_owned()),
                },
            }
        })
        .collect()
}

/// Applies a setup effect, as the harness fixtures do.
fn apply_setup(rt: &mut Runtime, form: &str) {
    let names = rt.interp().names_mut();
    let form = grue_syntax::parse(form, names).expect("form reads");
    rt.interp()
        .eval(&form, &None)
        .and_then(|built| rt.apply_setup(&built))
        .expect("setup applies");
}

/// The flags of `make_transcript.py`, as the command line gives them.
fn parse_args(args: &[String], saves_root: &Path) -> (PathBuf, Options) {
    let mut game = PathBuf::from("games/zork1/");
    let mut commands = None;
    let mut options = Options {
        commands: Vec::new(),
        load: None,
        save: None,
        out: None,
        saves_root: saves_root.to_path_buf(),
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-o" | "--out" => options.out = Some(PathBuf::from(it.next().unwrap())),
            "-c" | "--commands" => commands = Some(PathBuf::from(it.next().unwrap())),
            "--load" => options.load = it.next().cloned(),
            "--save" => options.save = it.next().cloned(),
            _ => game = PathBuf::from(arg),
        }
    }
    options.commands = match commands {
        Some(path) => load_commands(&path).unwrap(),
        None => WALKTHROUGH.iter().map(|c| (*c).to_owned()).collect(),
    };
    (game, options)
}

/// Every save file under the root: path relative to it, and text.
fn saves_in(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(games) = std::fs::read_dir(root) else {
        return out;
    };
    for game in games {
        let game = game.unwrap().path();
        for file in std::fs::read_dir(&game).unwrap() {
            let file = file.unwrap().path();
            let name = file.file_name().unwrap().to_str().unwrap().to_owned();
            if name.ends_with(".save.grue") {
                let key = format!("{}/{name}", game.file_name().unwrap().to_str().unwrap());
                out.insert(key, std::fs::read_to_string(&file).unwrap());
            }
        }
    }
    out
}

/// What a replay compared.
#[derive(Default)]
struct Counts {
    scenarios: u64,
    runs: u64,
    prompts: u64,
    chars: u64,
}

fn first_difference(python: &str, rust: &str) -> String {
    let (p, r): (Vec<char>, Vec<char>) = (python.chars().collect(), rust.chars().collect());
    let at = p.iter().zip(&r).take_while(|(a, b)| a == b).count();
    let window = |c: &[char]| {
        c[at.saturating_sub(100)..(at + 100).min(c.len())]
            .iter()
            .collect::<String>()
    };
    format!(
        "at char {at} of {} (python) / {} (rust)\n  python: ...{}...\n  rust:   ...{}...",
        p.len(),
        r.len(),
        window(&p),
        window(&r)
    )
}

fn replay(file: &Path) -> Counts {
    let doc: Json = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let mut counts = Counts::default();
    for scenario in doc["scenarios"].as_array().unwrap() {
        counts.scenarios += 1;
        let name = format!("{} / {}", doc["game"], scenario["name"]);
        let home = tempfile::tempdir().unwrap();
        let saves_root = home.path().join(".gnusto").join("saves");
        let work = tempfile::tempdir().unwrap();
        let work_str = work.path().to_str().unwrap().to_owned();
        let mut setup: Vec<String> = scenario["setup"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f.as_str().unwrap().to_owned())
            .collect();

        for (i, recorded) in scenario["runs"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} / run {i}");
            for (file, text) in recorded["files"].as_object().unwrap() {
                std::fs::write(work.path().join(file), text.as_str().unwrap()).unwrap();
            }
            let args: Vec<String> = recorded["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap().replace("{dir}", &work_str))
                .collect();
            let (game, options) = parse_args(&args, &saves_root);

            let script = Scripted::viewing(view(agent_response_schema()));
            script.queue(calls(recorded));
            let llms = Llms {
                interpret: script.llm(false),
                summarize: script.llm(false),
                hint: Llm::new(Box::new(script.clone()), Some(0.8), 512, false),
            };
            let game_dir = repo_root().join(&game);
            let world = grue::load_dir(&game_dir).expect("game loads");
            let rt = Runtime::new(Rc::new(Game::new(world).expect("compiles"))).unwrap();
            let engine = RuntimeEngine::new(rt, Some(game_dir));
            let mut session = GameSession::new(engine, llms).expect("session starts");
            // The test hook: effects applied once, after the session starts.
            for form in setup.drain(..) {
                apply_setup(&mut session.engine.runtime, &form);
            }

            let stdout = run(&mut session, &options).expect("the tool runs");
            let mut actual = json!({
                "stdout": stdout.replace(&work_str, "{dir}"),
                "saves": saves_in(&saves_root),
            });
            if let Some(out) = &options.out {
                actual["out"] = json!(std::fs::read_to_string(out).unwrap());
            }
            mask_errors(&mut actual);

            let mut failures = Vec::new();
            for field in ["stdout", "out", "saves"] {
                let expected = recorded.get(field).cloned().unwrap_or(Json::Null);
                if expected != actual[field] {
                    failures.push(format!(
                        "{at}: {field} differs\n  {}",
                        first_difference(&expected.to_string(), &actual[field].to_string())
                    ));
                }
            }
            for problem in script.problems() {
                failures.push(format!("{at}: {problem}"));
            }
            let recorded_calls = recorded["calls"].as_array().unwrap().len();
            if script.seen().len() != recorded_calls {
                failures.push(format!(
                    "{at}: {} model calls, python made {recorded_calls}",
                    script.seen().len()
                ));
            }
            assert!(failures.is_empty(), "{}", failures.join("\n"));

            counts.runs += 1;
            counts.prompts += recorded_calls as u64;
            counts.chars += recorded
                .get("out")
                .unwrap_or(&recorded["stdout"])
                .as_str()
                .unwrap()
                .chars()
                .count() as u64;
        }
    }
    counts
}

#[test]
fn every_game_matches_python() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/transcript-fixtures");
    let mut fixtures: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|_| panic!("no fixtures: run scripts/transcript_fixtures.py"))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    fixtures.sort();
    assert!(
        !fixtures.is_empty(),
        "no fixtures: run scripts/transcript_fixtures.py"
    );
    let mut total = Counts::default();
    for fixture in fixtures {
        let counts = replay(&fixture);
        let doc: Json = serde_json::from_str(&std::fs::read_to_string(&fixture).unwrap()).unwrap();
        assert_eq!(
            json!({"scenarios": counts.scenarios, "runs": counts.runs, "prompts": counts.prompts,
                   "transcript_chars": counts.chars}),
            doc["counts"],
            "counts differ from Python's"
        );
        println!(
            "{}: {} scenarios, {} runs, {} model prompts, {} transcript characters identical",
            doc["game"].as_str().unwrap(),
            counts.scenarios,
            counts.runs,
            counts.prompts,
            counts.chars
        );
        total.scenarios += counts.scenarios;
        total.runs += counts.runs;
        total.prompts += counts.prompts;
        total.chars += counts.chars;
    }
    println!(
        "total: {} scenarios, {} runs, {} model prompts, {} transcript characters identical",
        total.scenarios, total.runs, total.prompts, total.chars
    );
}
