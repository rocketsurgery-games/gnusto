//! Terminal image display: `tests/gnusto/test_terminal_images.py` ported, and
//! the escape bytes compared with Python's (`images.json` from
//! `scripts/tui_fixtures.py`).

use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use gnusto::terminal_images::{
    Placement, Protocol, TermEnv, display_dynamic_image, display_image, terminal_size,
    write_iterm2, write_kitty,
};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use serde_json::Value;

fn env(term: &str, program: &str, kitty: &str, wezterm: &str) -> TermEnv {
    TermEnv {
        term: term.to_owned(),
        term_program: program.to_owned(),
        kitty_window_id: kitty.to_owned(),
        wezterm_pane: wezterm.to_owned(),
    }
}

fn solid(color: [u8; 3]) -> DynamicImage {
    DynamicImage::ImageRgb8(RgbImage::from_pixel(10, 10, Rgb(color)))
}

fn save(dir: &Path, name: &str, image: &DynamicImage) -> PathBuf {
    let path = dir.join(name);
    image.save(&path).unwrap();
    path
}

// --- TestDetectProtocol ------------------------------------------------------

#[test]
fn detect_none() {
    assert_eq!(env("xterm", "", "", "").detect_protocol(), Protocol::None);
}

#[test]
fn detect_kitty_by_window_id() {
    assert_eq!(env("", "", "123", "").detect_protocol(), Protocol::Kitty);
}

#[test]
fn detect_kitty_by_term() {
    assert_eq!(
        env("xterm-kitty", "", "", "").detect_protocol(),
        Protocol::Kitty
    );
}

#[test]
fn detect_wezterm() {
    assert_eq!(env("", "", "", "1").detect_protocol(), Protocol::Kitty);
    assert_eq!(
        env("", "WezTerm", "", "").detect_protocol(),
        Protocol::Kitty
    );
}

#[test]
fn detect_iterm2() {
    assert_eq!(
        env("xterm", "iTerm.app", "", "").detect_protocol(),
        Protocol::Iterm2
    );
}

#[test]
fn detect_ghostty() {
    assert_eq!(
        env("ghostty", "", "", "").detect_protocol(),
        Protocol::Kitty
    );
    assert_eq!(
        env("", "ghostty", "", "").detect_protocol(),
        Protocol::Kitty
    );
}

// --- TestIsSupported ---------------------------------------------------------

#[test]
fn is_supported() {
    assert!(Protocol::Kitty.is_supported());
    assert!(Protocol::Iterm2.is_supported());
    assert!(!Protocol::None.is_supported());
}

// --- TestDisplayImage --------------------------------------------------------

#[test]
fn returns_false_when_unsupported() {
    let dir = tempfile::tempdir().unwrap();
    let path = save(dir.path(), "test.png", &solid([0, 0, 0]));
    let mut out = Vec::new();
    assert!(!display_image(Protocol::None, &path, Placement::default(), &mut out).unwrap());
    assert!(out.is_empty());
}

#[test]
fn returns_false_for_missing_file() {
    let mut out = Vec::new();
    let path = Path::new("/nonexistent/path.png");
    assert!(!display_image(Protocol::Kitty, path, Placement::default(), &mut out).unwrap());
    assert!(out.is_empty());
}

#[test]
fn returns_false_for_a_file_that_is_not_an_image() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.txt");
    std::fs::write(&path, "not an image").unwrap();
    let mut out = Vec::new();
    assert!(!display_image(Protocol::Kitty, &path, Placement::default(), &mut out).unwrap());
    assert!(out.is_empty());
}

#[test]
fn kitty_output_format() {
    let dir = tempfile::tempdir().unwrap();
    let path = save(dir.path(), "test.png", &solid([255, 0, 0]));
    let mut out = Vec::new();
    assert!(display_image(Protocol::Kitty, &path, Placement::default(), &mut out).unwrap());
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("\x1b_G"));
    assert!(out.contains("\x1b\\"));
}

#[test]
fn iterm2_output_format() {
    let dir = tempfile::tempdir().unwrap();
    let path = save(dir.path(), "test.png", &solid([0, 0, 255]));
    let mut out = Vec::new();
    assert!(display_image(Protocol::Iterm2, &path, Placement::default(), &mut out).unwrap());
    assert!(String::from_utf8(out).unwrap().contains("\x1b]1337;File="));
}

// --- TestDisplayPilImage -----------------------------------------------------

#[test]
fn decoded_image_returns_false_when_unsupported() {
    let mut out = Vec::new();
    let shown = display_dynamic_image(
        Protocol::None,
        &solid([0, 0, 0]),
        Placement::default(),
        &mut out,
    );
    assert!(!shown.unwrap());
}

#[test]
fn kitty_decoded_image_output() {
    let mut out = Vec::new();
    let shown = display_dynamic_image(
        Protocol::Kitty,
        &solid([0, 255, 0]),
        Placement::default(),
        &mut out,
    );
    assert!(shown.unwrap());
    assert!(String::from_utf8(out).unwrap().contains("\x1b_G"));
}

// --- TestGetTerminalSize -----------------------------------------------------

#[test]
fn terminal_size_is_never_empty() {
    // Without a terminal it is 80 by 24, as in Python.
    let (cols, rows) = terminal_size();
    assert!(cols > 0 && rows > 0);
}

// --- the sequences themselves ------------------------------------------------

#[test]
fn kitty_chunks_are_4096_bytes_of_base64_with_the_parameters_on_the_first() {
    let data = vec![7u8; 6000];
    let mut out = Vec::new();
    write_kitty(
        &data,
        Placement {
            width: Some(40),
            height: Some(12),
            preserve_aspect: true,
        },
        &mut out,
    )
    .unwrap();
    let out = String::from_utf8(out).unwrap();
    let encoded = STANDARD.encode(&data);
    assert_eq!(
        out,
        format!(
            "\x1b_Ga=T,f=100,t=d,c=40,r=12,m=1;{}\x1b\\\x1b_Gm=0;{}\x1b\\\n",
            &encoded[..4096],
            &encoded[4096..]
        )
    );
}

#[test]
fn iterm2_parameters_follow_the_placement() {
    let mut out = Vec::new();
    write_iterm2(
        b"x",
        Placement {
            width: Some(40),
            height: Some(12),
            preserve_aspect: true,
        },
        &mut out,
    )
    .unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "\x1b]1337;File=inline=1;width=40;height=12;preserveAspectRatio=1:eA==\x07\n"
    );
}

// --- against Python ----------------------------------------------------------

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tui-fixtures")
}

fn images_json() -> Value {
    let path = fixtures().join("images.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{}: {e}; run `uv run python scripts/tui_fixtures.py`",
            path.display()
        )
    });
    serde_json::from_str(&text).unwrap()
}

fn protocol(name: &str) -> Protocol {
    match name {
        "kitty" => Protocol::Kitty,
        "iterm2" => Protocol::Iterm2,
        "none" => Protocol::None,
        other => panic!("protocol {other}"),
    }
}

fn placement(case: &Value) -> Placement {
    let size = |key: &str| case[key].as_u64().map(|n| u32::try_from(n).unwrap());
    Placement {
        width: size("width"),
        height: size("height"),
        preserve_aspect: case["preserve_aspect"].as_bool().unwrap(),
    }
}

#[test]
fn detection_matches_python() {
    let fixture = images_json();
    let cases = fixture["detect"].as_array().unwrap();
    for case in cases {
        let var = |k: &str| case["env"][k].as_str().unwrap_or_default();
        let env = env(
            var("TERM"),
            var("TERM_PROGRAM"),
            var("KITTY_WINDOW_ID"),
            var("WEZTERM_PANE"),
        );
        assert_eq!(
            env.detect_protocol(),
            protocol(case["protocol"].as_str().unwrap()),
            "{}",
            case["env"]
        );
    }
    println!("{} detections identical to Python", cases.len());
}

#[test]
fn escape_bytes_for_image_data_match_python() {
    let fixture = images_json();
    let cases = fixture["data"].as_array().unwrap();
    for case in cases {
        let data = STANDARD.decode(case["data"].as_str().unwrap()).unwrap();
        let mut out = Vec::new();
        match case["protocol"].as_str().unwrap() {
            "kitty" => write_kitty(&data, placement(case), &mut out).unwrap(),
            _ => write_iterm2(&data, placement(case), &mut out).unwrap(),
        }
        assert_eq!(
            String::from_utf8(out).unwrap(),
            case["output"].as_str().unwrap(),
            "{} of {} bytes, {}x{} aspect {}",
            case["protocol"],
            data.len(),
            case["width"],
            case["height"],
            case["preserve_aspect"]
        );
    }
    println!(
        "{} escape outputs for image data identical to Python",
        cases.len()
    );
}

/// The PNG inside a kitty output: the chunks' base64, joined and decoded.
fn kitty_payload(output: &str) -> (String, Vec<u8>) {
    let mut control = String::new();
    let mut encoded = String::new();
    for (i, chunk) in output.trim_end_matches('\n').split("\x1b\\").enumerate() {
        if chunk.is_empty() {
            continue;
        }
        let (head, body) = chunk
            .strip_prefix("\x1b_G")
            .unwrap()
            .split_once(';')
            .unwrap();
        if i == 0 {
            control = head.to_owned();
        }
        encoded.push_str(body);
    }
    (control, STANDARD.decode(encoded).unwrap())
}

#[test]
fn escape_bytes_for_files_match_python() {
    let fixture = images_json();
    let cases = fixture["files"].as_array().unwrap();
    for case in cases {
        let path = fixtures().join(case["path"].as_str().unwrap());
        let mut out = Vec::new();
        let shown = display_image(
            protocol(case["protocol"].as_str().unwrap()),
            &path,
            placement(case),
            &mut out,
        )
        .unwrap();
        assert_eq!(shown, case["shown"].as_bool().unwrap());
        let ours = String::from_utf8(out).unwrap();
        let python = case["output"].as_str().unwrap();
        if case["protocol"] == "iterm2" {
            // iTerm2 is sent the file as it is: identical bytes.
            assert_eq!(ours, python, "{}", case["path"]);
        } else {
            // kitty is sent a PNG. Python re-encodes through PIL, so the
            // PNG bytes differ; the control data and the picture do not.
            let (our_control, our_png) = kitty_payload(&ours);
            let (py_control, py_png) = kitty_payload(python);
            // (`m=` says whether more chunks follow, which depends on the
            // size of the PNG.)
            let params = |c: &str| c.rsplit_once(",m=").unwrap().0.to_owned();
            assert_eq!(
                params(&our_control),
                params(&py_control),
                "{}",
                case["path"]
            );
            let ours = image::load_from_memory_with_format(&our_png, ImageFormat::Png).unwrap();
            let python = image::load_from_memory_with_format(&py_png, ImageFormat::Png).unwrap();
            assert_eq!(
                (ours.width(), ours.height()),
                (python.width(), python.height())
            );
            if case["path"].as_str().unwrap().ends_with(".png") {
                assert_eq!(ours.to_rgb8(), python.to_rgb8(), "{}", case["path"]);
            }
        }
    }
    println!("{} escape outputs for files match Python", cases.len());
}
