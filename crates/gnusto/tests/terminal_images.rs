//! Terminal image display: protocol detection and the escape sequences.

use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use gnusto::terminal_images::{
    Placement, Protocol, TermEnv, display_dynamic_image, display_image, terminal_size,
    write_iterm2, write_kitty,
};
use image::{DynamicImage, Rgb, RgbImage};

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
    // Without a terminal it is 80 by 24.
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
