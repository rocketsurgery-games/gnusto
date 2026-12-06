//! `generate` and `fill` end to end, without the network.
//!
//! The model is `lm`'s `Replay`: it serves the exchanges recorded in
//! `tests/replay/` (one JSON file per request, keyed by the request itself, so
//! a changed prompt, aspect ratio or reference encoding fails as "no recorded
//! exchange"). To re-record after such a change, run
//! `cargo test -p filfre --test replay -- --ignored bless`; it records against
//! a stand-in model that draws a small RGBA picture, so the tests also cover
//! the conversion to RGB JPEG.
//!
//! Tests that need to see the request itself use a capturing stand-in instead.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use filfre::cli::run;
use filfre::load::Io;
use image::{ImageFormat, Rgba, RgbaImage};
use lm::{Backend, Error, Image, Part, Recording, Replay, Request, Response};

const ROLE: &str = "filfre";

const GAME: &str = r#"
(world :name "Test Game" :player @player
  :visual-style (:prompt "Inked horror." :palette "dark blues" :aspect-ratio "1:1"))
(object @player :description "you")
(room @lab :description "Lab" :rdesc "An empty dingy lab.")
(object @microwave
  :description "microwave"
  :render (fn () (if (:open self) "open" "closed"))
  :rdesc (:open "Microwave, door open." :closed "Microwave, door closed."))
"#;

const WIDE_GAME: &str = r#"
(world :name "Wide" :player @player
  :visual-style (:prompt "Ink." :aspect-ratio "1:1" :kinds (:room (:aspect-ratio "2:1"))))
(object @player :description "you")
(room @lab :description "Lab" :rdesc "A lab.")
(object @lamp :description "lamp" :rdesc "A lamp.")
"#;

fn replay_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/replay")
}

/// A stand-in model: draws an 8x4 RGBA picture (right half transparent).
fn drawn_png() -> Vec<u8> {
    let img = RgbaImage::from_fn(8, 4, |x, _| {
        if x < 4 {
            Rgba([200, 30, 30, 255])
        } else {
            Rgba([30, 200, 30, 0])
        }
    });
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .unwrap();
    out
}

#[derive(Clone, Default)]
struct StandIn {
    seen: Arc<Mutex<Vec<Request>>>,
}

impl Backend for StandIn {
    fn name(&self) -> String {
        "stand-in".into()
    }

    fn stream(&self, request: &Request, _: &mut dyn FnMut(&str)) -> Result<Response, Error> {
        self.seen.lock().unwrap().push(request.clone());
        Ok(Response {
            model: self.name(),
            images: vec![Image::new("image/png", &drawn_png())],
            ..Response::default()
        })
    }
}

struct Ran {
    status: u8,
    stdout: String,
    stderr: String,
}

type Make<'a> = &'a dyn Fn() -> Result<Box<dyn Backend>, String>;

fn filfre(cwd: &Path, args: &[&str], make: Make<'_>) -> Ran {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
    };
    let argv = std::iter::once("filfre")
        .chain(args.iter().copied())
        .map(Into::into);
    let previous = std::env::current_dir().unwrap();
    // The CLI resolves relative paths against the working directory.
    std::env::set_current_dir(cwd).unwrap();
    let status = run(argv, &mut io, make);
    std::env::set_current_dir(previous).unwrap();
    Ran {
        status,
        stdout: String::from_utf8(out).unwrap(),
        stderr: String::from_utf8(err).unwrap(),
    }
}

fn replaying() -> Result<Box<dyn Backend>, String> {
    Ok(Box::new(Replay {
        dir: replay_dir(),
        role: ROLE.into(),
    }))
}

fn game(dir: &Path, source: &str) -> PathBuf {
    let game = dir.join("game");
    fs::create_dir_all(&game).unwrap();
    fs::write(game.join("game.grue"), source).unwrap();
    game
}

/// Serializes tests: the CLI reads relative paths from the process's working
/// directory, which `filfre()` changes.
static CWD: Mutex<()> = Mutex::new(());

macro_rules! serial {
    () => {
        let _guard = CWD
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
    };
}

/// Re-records `tests/replay/` (see the module docs).
#[test]
#[ignore = "writes tests/replay/"]
fn bless() {
    serial!();
    let _ = fs::remove_dir_all(replay_dir());
    let scratch = tempfile::tempdir().unwrap();
    game(scratch.path(), GAME);
    let recording = || -> Result<Box<dyn Backend>, String> {
        Ok(Box::new(Recording {
            inner: StandIn::default(),
            dir: replay_dir(),
            role: ROLE.into(),
        }))
    };
    let out = scratch.path().join("troll.png");
    for args in [
        vec!["fill", "game"],
        vec![
            "generate",
            "-p",
            "A troll under a bridge",
            "-o",
            out.to_str().unwrap(),
        ],
    ] {
        let ran = filfre(scratch.path(), &args, &recording);
        assert_eq!(ran.status, 0, "{args:?}: {}", ran.stderr);
    }
}

/// The text of a run with the timings scrubbed.
fn untimed(stdout: &str) -> String {
    let mut out = String::new();
    for line in stdout.lines() {
        let line = match line.rfind(" (") {
            Some(i) if line.trim_end().ends_with("s)") && line.contains("saved") => &line[..i],
            _ => line,
        };
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[test]
fn fill_writes_rgb_jpegs() {
    serial!();
    let dir = tempfile::tempdir().unwrap();
    let game = game(dir.path(), GAME);
    let ran = filfre(dir.path(), &["fill", "game"], &replaying);
    assert_eq!((ran.status, ran.stderr.as_str()), (0, ""), "{}", ran.stdout);
    let assets = game.join("assets");
    for key in ["lab", "microwave-closed", "microwave-open"] {
        let bytes = fs::read(assets.join(format!("{key}.jpg"))).unwrap();
        assert_eq!(&bytes[..3], [0xFF, 0xD8, 0xFF], "{key} is a JPEG");
        let img = image::load_from_memory(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (8, 4));
        assert!(!img.color().has_alpha());
    }
    let shown = untimed(&ran.stdout);
    let want = format!(
        "Game: Test Game\nAssets: game/assets\nAspect ratio: per kind (from :visual-style)\n\
         To generate: 3  (skipping 0 already on disk)\n\n\
         [1/3] lab (1:1) ...\n      saved {a}/lab.jpg\n\
         [2/3] microwave-closed (1:1) ...\n      saved {a}/microwave-closed.jpg\n\
         [3/3] microwave-open (1:1) ...\n      saved {a}/microwave-open.jpg\n\n\
         Generated 3 image(s).\n",
        a = "game/assets"
    );
    assert_eq!(shown, want);

    // A second run finds everything on disk and draws nothing (no backend).
    let again = filfre(dir.path(), &["fill", "game"], &|| Err("no model".into()));
    assert_eq!(again.status, 0, "{}", again.stderr);
    assert!(
        again
            .stdout
            .contains("To generate: 0  (skipping 3 already on disk)")
    );
}

#[test]
fn fill_force_replaces_an_asset_under_another_extension() {
    serial!();
    let dir = tempfile::tempdir().unwrap();
    let assets = game(dir.path(), GAME).join("assets");
    fs::create_dir(&assets).unwrap();
    fs::write(assets.join("lab.png"), b"old art").unwrap();

    let skipped = filfre(dir.path(), &["fill", "game", "--key", "lab"], &|| {
        Err("no model".into())
    });
    assert_eq!(skipped.status, 0, "{}", skipped.stderr);
    assert!(assets.join("lab.png").is_file());

    let ran = filfre(
        dir.path(),
        &["fill", "game", "--key", "lab", "--force"],
        &replaying,
    );
    assert_eq!(ran.status, 0, "{}", ran.stderr);
    assert!(!assets.join("lab.png").exists());
    assert!(assets.join("lab.jpg").is_file());
}

#[test]
fn generate_saves_what_the_model_drew() {
    serial!();
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("deep/er/troll.png");
    let ran = filfre(
        dir.path(),
        &[
            "generate",
            "--prompt",
            "A troll under a bridge",
            "-o",
            out.to_str().unwrap(),
        ],
        &replaying,
    );
    assert_eq!((ran.status, ran.stderr.as_str()), (0, ""), "{}", ran.stdout);
    assert_eq!(fs::read(&out).unwrap(), drawn_png());
    assert!(ran.stdout.contains(&format!("Output: {}", out.display())));
    assert!(ran.stdout.contains("Aspect ratio: 1:1\nSeed: 0\n"));
    assert!(ran.stdout.contains("\nPrompt:\nA troll under a bridge\n\n"));
    assert!(
        ran.stdout
            .contains("--- Generating 1 image(s) via NanoBanana ---")
    );
    assert!(
        ran.stdout
            .contains(&format!("\nSaved to {}\n", out.display()))
    );
}

#[test]
fn generate_converts_when_the_extension_names_another_format() {
    serial!();
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("troll.jpg");
    let ran = filfre(
        dir.path(),
        &[
            "gen",
            "-p",
            "A troll under a bridge",
            "-o",
            out.to_str().unwrap(),
            "-n",
            "2",
        ],
        &replaying,
    );
    assert_eq!(ran.status, 0, "{}", ran.stderr);
    let bytes = fs::read(&out).unwrap();
    assert_eq!(image::guess_format(&bytes).unwrap(), ImageFormat::Jpeg);
    assert!(ran.stdout.contains("[image 2]") && ran.stdout.contains("(seed=1)"));
    assert!(ran.stdout.contains("[average]"));
}

#[test]
fn an_unrecorded_request_is_an_error() {
    serial!();
    let dir = tempfile::tempdir().unwrap();
    let ran = filfre(
        dir.path(),
        &["generate", "-p", "never recorded", "-o", "x.png"],
        &replaying,
    );
    assert_eq!(ran.status, 1);
    assert!(
        ran.stderr.starts_with("Error: no recorded exchange"),
        "{}",
        ran.stderr
    );
    assert!(!dir.path().join("x.png").exists());
}

#[test]
fn drawing_without_a_key_is_an_error_naming_the_variables() {
    serial!();
    let dir = tempfile::tempdir().unwrap();
    let make = || Err("no API key: set GEMINI_API_KEY (or GOOGLE_API_KEY)".to_owned());
    let ran = filfre(dir.path(), &["generate", "-p", "x", "-o", "x.png"], &make);
    assert_eq!(ran.status, 1);
    assert_eq!(
        ran.stderr,
        "Error: no API key: set GEMINI_API_KEY (or GOOGLE_API_KEY)\n"
    );
}

#[test]
fn generate_sends_the_references_after_the_prompt_with_the_seed() {
    serial!();
    let dir = tempfile::tempdir().unwrap();
    for (name, w, h) in [("a.png", 6, 3), ("b.png", 2, 5)] {
        image::RgbImage::new(w, h)
            .save(dir.path().join(name))
            .unwrap();
    }
    let model = StandIn::default();
    let make = || -> Result<Box<dyn Backend>, String> { Ok(Box::new(model.clone())) };
    let ran = filfre(
        dir.path(),
        &[
            "generate",
            "-p",
            "A scene",
            "-r",
            "a.png",
            "--reference",
            "b.png",
            "--aspect-ratio",
            "16:9",
            "--seed",
            "3",
            "-o",
            "scene.png",
        ],
        &make,
    );
    assert_eq!((ran.status, ran.stderr.as_str()), (0, ""), "{}", ran.stdout);
    assert!(ran.stdout.starts_with("Loading 2 reference image(s)...\n"));
    assert!(ran.stdout.contains("References: 2 image(s)"));

    let seen = model.seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].format,
        lm::Format::Image {
            aspect_ratio: Some("16:9".into())
        }
    );
    let parts = &seen[0].messages[0].parts;
    assert_eq!(
        parts[0],
        Part::text(
            "Generate an image based on the following description, using the provided \
             reference images for visual consistency and composition. Seed: 3.\n\nA scene"
        )
    );
    let sizes: Vec<(u32, u32)> = parts[1..]
        .iter()
        .map(|p| {
            let Part::Image { mime, data } = p else {
                panic!("not an image: {p:?}")
            };
            assert_eq!(mime, "image/png");
            let bytes = lm::Image {
                mime: mime.clone(),
                data: data.clone(),
            }
            .bytes()
            .unwrap();
            let img = image::load_from_memory(&bytes).unwrap();
            (img.width(), img.height())
        })
        .collect();
    assert_eq!(sizes, [(6, 3), (2, 5)]);
}

#[test]
fn fill_asks_for_each_keys_aspect_ratio_unless_one_is_forced() {
    serial!();
    let dir = tempfile::tempdir().unwrap();
    game(dir.path(), WIDE_GAME);
    let aspects = |args: &[&str]| {
        let model = StandIn::default();
        let make = || -> Result<Box<dyn Backend>, String> { Ok(Box::new(model.clone())) };
        let ran = filfre(dir.path(), args, &make);
        assert_eq!(ran.status, 0, "{}", ran.stderr);
        let seen = model.seen.lock().unwrap();
        seen.iter()
            .map(|r| {
                let lm::Format::Image {
                    aspect_ratio: Some(a),
                } = &r.format
                else {
                    panic!()
                };
                let Part::Text { text } = &r.messages[0].parts[0] else {
                    panic!()
                };
                assert_eq!(r.messages[0].parts.len(), 1, "no references");
                (text.clone(), a.clone())
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        aspects(&["fill", "game", "--force"]),
        [
            ("Ink. A lab.".into(), "2:1".into()),
            ("Ink. A lamp.".into(), "1:1".into())
        ]
    );
    assert_eq!(
        aspects(&[
            "fill",
            "game",
            "--force",
            "--aspect-ratio",
            "3:2",
            "--key",
            "lamp"
        ]),
        [("Ink. A lamp.".into(), "3:2".into())]
    );
}
