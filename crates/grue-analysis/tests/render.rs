//! Conformance for the render manifest, briefs and `frotz render` report
//! against Python's `grue.render` and `frotz render`.
//!
//! `tests/fixtures/render/` (gitignored, written by `scripts/analysis_fixtures.py`)
//! holds, for small worlds (`cases.json`, with the asset files they sit beside)
//! and every game (`games.json`): the exact stdout and exit status of
//! `frotz render` in seven flag combinations, the style, aspect ratio and
//! assembled brief per kind, and what `resolve_asset_key` gives for every
//! selector in the initial state.

use std::fs;
use std::path::{Path, PathBuf};

use std::rc::Rc;

use grue::{Game, GrueWorld, Runtime};
use grue_analysis::{
    RenderError, RenderOptions, Renderable, assemble_brief, assemble_style, build_render_manifest,
    render_aspect, render_json, render_report, resolve_asset_key,
};
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> Value {
    let path = root()
        .join("crates/grue-analysis/tests/fixtures/render")
        .join(name);
    assert!(
        path.is_file(),
        "no fixtures: run `uv run python scripts/analysis_fixtures.py` (scripts/check does it)"
    );
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The flags of each recorded run: the test-only stand-in for `frotz render`'s
/// argument parsing.
fn options(run: &str) -> (RenderOptions, bool) {
    let mut o = RenderOptions::default();
    let mut json = false;
    match run {
        "plain" => {}
        "briefs" => o.briefs = true,
        "json" => json = true,
        "strict" => o.strict = true,
        "quiet" => o.quiet = true,
        "verbose" => o.verbose = true,
        "verbose_briefs_strict" => {
            o.verbose = true;
            o.briefs = true;
            o.strict = true;
        }
        other => panic!("unknown run {other}"),
    }
    (o, json)
}

/// What `frotz render <path> <flags>` prints and returns, with `scrub` (the
/// directory the fixture ran in) written `<DIR>`, as the fixtures have it.
fn frotz_render(
    world: &GrueWorld,
    path: &Path,
    run: &str,
    scrub: &str,
    replace: &str,
) -> (String, i64) {
    let (options, json) = options(run);
    let (text, fails) = if json {
        render_json(world, path)
    } else {
        render_report(world, path, options)
    };
    (text.replace(scrub, replace), i64::from(fails))
}

/// What `resolve_asset_key` gives for each selector, as (entity, result): the
/// key, or the error's kind (`render-error` for a bad selector value). Takes
/// its own copy of the world, which becomes the played game.
fn resolved_keys(world: GrueWorld) -> Vec<(String, Result<String, String>)> {
    let Ok(game) = Game::new(world) else {
        return Vec::new();
    };
    let game = Rc::new(game);
    let Ok(mut runtime) = Runtime::new(Rc::clone(&game)) else {
        return Vec::new();
    };
    let world = game.world();
    let interp = runtime.interp();
    // Rooms, then objects, as Python walks them.
    let rooms = world
        .rooms
        .iter()
        .map(|(n, r)| (n, r.render.as_ref(), Renderable::from(r)));
    let objects = world
        .objects
        .iter()
        .map(|(n, o)| (n, o.render.as_ref(), Renderable::from(o)));
    rooms
        .chain(objects)
        .filter(|(_, render, entity)| render.is_some() && entity.is_renderable())
        .map(|(name, render, _)| {
            let result = resolve_asset_key(name, render, interp).map_err(|e| match e {
                RenderError::Invalid(_) => "render-error".to_owned(),
                RenderError::Eval(e) => e.kind.as_str().to_owned(),
            });
            (name.clone(), result)
        })
        .collect()
}

/// Compares everything the fixture records for one world; returns the number
/// of outputs compared.
fn compare(
    label: &str,
    world: &GrueWorld,
    reload: &dyn Fn() -> GrueWorld,
    path: &Path,
    scrub: (&str, &str),
    recorded: &Value,
    failures: &mut Vec<String>,
) -> usize {
    let mut compared = 0;

    for (run, want) in recorded["runs"].as_object().unwrap() {
        let (text, status) = frotz_render(world, path, run, scrub.0, scrub.1);
        if text != want["stdout"].as_str().unwrap() || status != want["status"].as_i64().unwrap() {
            failures.push(format!("{label} ({run}):\n{text}\nstatus {status}"));
        }
        compared += 1;
    }

    let api = &recorded["api"];
    let kinds = [
        None,
        Some("room"),
        Some("object"),
        Some("event"),
        Some("other"),
    ];
    for kind in kinds {
        let key = kind.unwrap_or("None");
        let style = assemble_style(&world.visual_style, &world.names, kind);
        let aspect = render_aspect(&world.visual_style, &world.names, kind);
        if style != api["style"][key].as_str().unwrap() {
            failures.push(format!("{label}: style for {key}: {style:?}"));
        }
        if aspect != api["aspect"][key].as_str().unwrap() {
            failures.push(format!("{label}: aspect for {key}: {aspect:?}"));
        }
        compared += 2;
    }

    let assembled: Vec<Value> = build_render_manifest(world)
        .iter()
        .map(|e| {
            let kind = e.kind.as_str();
            Value::Array(vec![
                e.key.clone().into(),
                assemble_brief(
                    &world.visual_style,
                    &world.names,
                    e.brief.as_deref(),
                    Some(kind),
                )
                .into(),
                render_aspect(&world.visual_style, &world.names, Some(kind)).into(),
            ])
        })
        .collect();
    if Value::Array(assembled.clone()) != api["assembled"] {
        failures.push(format!("{label}: assembled briefs {assembled:?}"));
    }
    compared += assembled.len();

    let keys = resolved_keys(reload());
    let want_keys = api["keys"].as_array().unwrap();
    let have: Vec<Value> = keys
        .iter()
        .map(|(name, r)| {
            let result = match r {
                Ok(key) => serde_json::json!({"ok": key}),
                Err(kind) => serde_json::json!({"error": kind}),
            };
            serde_json::json!([name, result])
        })
        .collect();
    // Python's runtime does not exist for a world with no valid player; the
    // fixture then has no keys, and neither does a world Interp cannot load.
    if api["runtime"].as_bool().unwrap() && have != *want_keys {
        failures.push(format!("{label}: resolved keys {have:?} vs {want_keys:?}"));
    }
    compared += want_keys.len();
    compared
}

#[test]
fn cases_match_python() {
    let cases = fixture("cases.json");
    let cases = cases.as_array().unwrap();
    let mut failures = Vec::new();
    let mut compared = 0;
    for case in cases {
        let dir = tempfile::tempdir().unwrap();
        let tmp = dir.path().to_str().unwrap().to_owned();
        let source = case["source"].as_str().unwrap();
        let path = dir.path().join("case.grue");
        fs::write(&path, source).unwrap();
        let files = case["files"].as_array().unwrap();
        if !files.is_empty() {
            fs::create_dir(dir.path().join("assets")).unwrap();
            for f in files {
                fs::write(dir.path().join("assets").join(f.as_str().unwrap()), "").unwrap();
            }
        }
        let world = grue::load_sources(&[("case.grue", source)]).unwrap();
        compared += compare(
            case["name"].as_str().unwrap(),
            &world,
            &|| grue::load_sources(&[("case.grue", source)]).unwrap(),
            &path,
            (&tmp, "<DIR>"),
            case,
            &mut failures,
        );
    }
    println!("{} render cases compared ({compared} outputs)", cases.len());
    assert!(
        failures.is_empty(),
        "render differs:\n{}",
        failures.join("\n---\n")
    );
}

#[test]
fn games_match_python() {
    let games = fixture("games.json");
    let games = games.as_object().unwrap();
    assert!(!games.is_empty());
    let prefix = format!("{}/", root().canonicalize().unwrap().display());
    let mut failures = Vec::new();
    let mut compared = 0;
    for (name, recorded) in games {
        let path = root().canonicalize().unwrap().join("games").join(name);
        let world = grue::load_dir(&path).unwrap();
        compared += compare(
            name,
            &world,
            &|| grue::load_dir(&path).unwrap(),
            &path,
            (&prefix, ""),
            recorded,
            &mut failures,
        );
    }
    println!(
        "{} games rendered ({compared} outputs), identical",
        games.len()
    );
    assert!(
        failures.is_empty(),
        "render differs:\n{}",
        failures.join("\n---\n")
    );
}
