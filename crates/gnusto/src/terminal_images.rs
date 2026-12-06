//! Inline images in the terminal: the kitty graphics protocol (kitty,
//! `WezTerm`, Ghostty) and iTerm2's `OSC 1337`.
//!
//! A port of `src/gnusto/terminal_images.py`: the same detection from the
//! environment, and the same escape sequences, byte for byte. `scripts/
//! tui_fixtures.py` records Python's output for the cases in
//! `tests/terminal_images.rs`.
//!
//! Python read its four environment variables once, at import. Here
//! [`TermEnv`] holds them, so detection is a pure function of a value and a
//! test never touches the real environment.
//!
//! One difference from Python: kitty needs PNG data. Python always re-encoded
//! the file through PIL; a file that is already a PNG is sent as it is (the
//! protocol takes any PNG), and anything else is decoded and re-encoded.

use std::io::{self, Write};
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use image::{DynamicImage, ImageFormat};

/// How the terminal shows inline images.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    /// The kitty graphics protocol.
    Kitty,
    /// iTerm2's inline images.
    Iterm2,
    /// Not supported.
    None,
}

/// The environment that tells terminals apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TermEnv {
    /// `TERM`.
    pub term: String,
    /// `TERM_PROGRAM`.
    pub term_program: String,
    /// `KITTY_WINDOW_ID`.
    pub kitty_window_id: String,
    /// `WEZTERM_PANE`.
    pub wezterm_pane: String,
}

impl TermEnv {
    /// The process's environment.
    #[must_use]
    pub fn from_env() -> TermEnv {
        let var = |name: &str| std::env::var(name).unwrap_or_default();
        TermEnv {
            term: var("TERM"),
            term_program: var("TERM_PROGRAM"),
            kitty_window_id: var("KITTY_WINDOW_ID"),
            wezterm_pane: var("WEZTERM_PANE"),
        }
    }

    /// Which protocol this terminal speaks.
    #[must_use]
    pub fn detect_protocol(&self) -> Protocol {
        let term = self.term.to_lowercase();
        let program = self.term_program.to_lowercase();
        if !self.kitty_window_id.is_empty() || term.contains("kitty") {
            return Protocol::Kitty;
        }
        // WezTerm and Ghostty speak the kitty protocol.
        if !self.wezterm_pane.is_empty() || program.contains("wezterm") {
            return Protocol::Kitty;
        }
        if term.contains("ghostty") || program.contains("ghostty") {
            return Protocol::Kitty;
        }
        if self.term_program == "iTerm.app" || program.contains("iterm") {
            return Protocol::Iterm2;
        }
        Protocol::None
    }
}

impl Protocol {
    /// Whether images can be shown at all.
    #[must_use]
    pub fn is_supported(self) -> bool {
        self != Protocol::None
    }
}

/// Where an image goes: its size in terminal cells (`None` for automatic;
/// zero counts as `None`, as in Python), and whether iTerm2 keeps the aspect
/// ratio (kitty always does).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    /// Width in columns.
    pub width: Option<u32>,
    /// Height in rows.
    pub height: Option<u32>,
    /// Preserve the aspect ratio.
    pub preserve_aspect: bool,
}

impl Default for Placement {
    fn default() -> Placement {
        Placement {
            width: None,
            height: None,
            preserve_aspect: true,
        }
    }
}

impl Placement {
    /// A width in columns, the rest automatic.
    #[must_use]
    pub fn width(width: u32) -> Placement {
        Placement {
            width: Some(width),
            ..Placement::default()
        }
    }
}

/// The most base64 text one kitty chunk carries.
const KITTY_CHUNK: usize = 4096;

/// Shows the image file at `path`. `Ok(false)` if the protocol is `None` or
/// the file is missing or unreadable as an image; nothing is written then.
///
/// # Errors
/// A write failure.
pub fn display_image(
    protocol: Protocol,
    path: &Path,
    placement: Placement,
    out: &mut dyn Write,
) -> io::Result<bool> {
    if !protocol.is_supported() || !path.exists() {
        return Ok(false);
    }
    let Ok(bytes) = std::fs::read(path) else {
        return Ok(false);
    };
    match protocol {
        Protocol::Kitty => {
            let png = if matches!(image::guess_format(&bytes), Ok(ImageFormat::Png)) {
                bytes
            } else {
                let Ok(img) = image::load_from_memory(&bytes) else {
                    return Ok(false);
                };
                png_bytes(&img)
            };
            write_kitty(&png, placement, out)?;
        }
        Protocol::Iterm2 => write_iterm2(&bytes, placement, out)?,
        Protocol::None => unreachable!("checked above"),
    }
    Ok(true)
}

/// Shows a decoded image (Python's `display_pil_image`): as PNG on both
/// protocols.
///
/// # Errors
/// A write failure.
pub fn display_dynamic_image(
    protocol: Protocol,
    image: &DynamicImage,
    placement: Placement,
    out: &mut dyn Write,
) -> io::Result<bool> {
    let png = png_bytes(image);
    match protocol {
        Protocol::Kitty => write_kitty(&png, placement, out)?,
        Protocol::Iterm2 => write_iterm2(&png, placement, out)?,
        Protocol::None => return Ok(false),
    }
    Ok(true)
}

fn png_bytes(image: &DynamicImage) -> Vec<u8> {
    let mut buffer = io::Cursor::new(Vec::new());
    image
        .write_to(&mut buffer, ImageFormat::Png)
        .expect("encoding to memory cannot fail");
    buffer.into_inner()
}

/// Writes PNG `data` with the kitty graphics protocol: `ESC _ G <params> ;
/// <base64> ESC \\`, in chunks of at most 4096 bytes, then a newline.
///
/// `a=T` transmits and displays, `f=100` is PNG, `t=d` is direct data,
/// `c`/`r` are the size in cells, `m=1` says more chunks follow. See
/// <https://sw.kovidgoyal.net/kitty/graphics-protocol/>.
///
/// # Errors
/// A write failure.
pub fn write_kitty(data: &[u8], placement: Placement, out: &mut dyn Write) -> io::Result<()> {
    let encoded = STANDARD.encode(data);
    let mut params = vec!["a=T".to_owned(), "f=100".to_owned(), "t=d".to_owned()];
    if let Some(width) = placement.width.filter(|w| *w != 0) {
        params.push(format!("c={width}"));
    }
    if let Some(height) = placement.height.filter(|h| *h != 0) {
        params.push(format!("r={height}"));
    }
    // base64 is ASCII, so byte chunks are valid str.
    let chunks: Vec<&[u8]> = encoded.as_bytes().chunks(KITTY_CHUNK).collect();
    let last = chunks.len().saturating_sub(1);
    for (i, chunk) in chunks.iter().enumerate() {
        let more = u8::from(i != last);
        let control = if i == 0 {
            params.push(format!("m={more}"));
            params.join(",")
        } else {
            format!("m={more}")
        };
        write!(out, "\x1b_G{control};")?;
        out.write_all(chunk)?;
        write!(out, "\x1b\\")?;
    }
    writeln!(out)?;
    out.flush()
}

/// Writes image `data` (any format iTerm2 reads) with iTerm2's protocol:
/// `OSC 1337 ; File = <params> : <base64> BEL`, then a newline. See
/// <https://iterm2.com/documentation-images.html>.
///
/// # Errors
/// A write failure.
pub fn write_iterm2(data: &[u8], placement: Placement, out: &mut dyn Write) -> io::Result<()> {
    let mut params = vec!["inline=1".to_owned()];
    if let Some(width) = placement.width.filter(|w| *w != 0) {
        params.push(format!("width={width}"));
    }
    if let Some(height) = placement.height.filter(|h| *h != 0) {
        params.push(format!("height={height}"));
    }
    if placement.preserve_aspect {
        params.push("preserveAspectRatio=1".to_owned());
    }
    writeln!(
        out,
        "\x1b]1337;File={}:{}\x07",
        params.join(";"),
        STANDARD.encode(data)
    )?;
    out.flush()
}

/// The terminal's size in columns and rows; 80 by 24 when it cannot be read
/// (or is zero).
#[must_use]
pub fn terminal_size() -> (u16, u16) {
    // A pty that was never sized reports 0 by 0.
    match crossterm::terminal::size() {
        Ok((cols, rows)) if cols > 0 && rows > 0 => (cols, rows),
        _ => (80, 24),
    }
}
