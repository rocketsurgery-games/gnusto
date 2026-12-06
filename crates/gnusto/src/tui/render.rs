//! Blocks to terminal lines: what the TUI prints for each block type.
//!
//! A port of `SimpleTUI.render_block` and `style_narrative` in
//! `src/gnusto/tui.py`, which printed `rich.Text` objects to a `rich.Console`.
//! The port has two steps, so that each can be tested alone:
//!
//! 1. [`render_block`] turns a block into [`Printed`] items: styled text (not
//!    yet wrapped), rules, blank lines, images. This is the style table of
//!    `tui.py`, as data.
//! 2. [`layout`] wraps and aligns the items to a width and gives [`Line`]s of
//!    [`Run`]s: text in one [`Style`]. [`Line::plain`] is the text with the
//!    styles stripped; [`write_lines`] prints the runs with `crossterm`.
//!
//! The wrapping is Rich's (`divide_line`, `rstrip_end`, cell widths), so the
//! lines match Python's at any width; `scripts/tui_fixtures.py` records
//! Python's output to check it.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crossterm::queue;
use crossterm::style::{Attribute, Color as Term, Print, SetAttribute, SetForegroundColor};
use unicode_width::UnicodeWidthChar;

use crate::blocks::{ContentBlock, Level, RoomEnter};

/// A foreground color: the ones `tui.py` uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    /// ANSI 31.
    Red,
    /// ANSI 32.
    Green,
    /// ANSI 33.
    Yellow,
    /// ANSI 35.
    Magenta,
    /// ANSI 36.
    Cyan,
    /// ANSI 92: Rich's default for a rule's line.
    BrightGreen,
}

/// A text style: Rich's `bold`, `dim`, `italic` and a color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    /// Bold.
    pub bold: bool,
    /// Dim.
    pub dim: bool,
    /// Italic.
    pub italic: bool,
    /// The foreground color.
    pub color: Option<Color>,
}

impl Style {
    /// Reads a Rich style such as `"dim italic cyan"`, so that the table
    /// below reads like `tui.py`'s.
    ///
    /// # Panics
    /// On a word this port does not know: the styles are constants.
    #[must_use]
    pub fn parse(spec: &str) -> Style {
        let mut style = Style::default();
        for word in spec.split_whitespace() {
            match word {
                "bold" => style.bold = true,
                "dim" => style.dim = true,
                "italic" => style.italic = true,
                "red" => style.color = Some(Color::Red),
                "green" => style.color = Some(Color::Green),
                "yellow" => style.color = Some(Color::Yellow),
                "magenta" => style.color = Some(Color::Magenta),
                "cyan" => style.color = Some(Color::Cyan),
                "bright_green" => style.color = Some(Color::BrightGreen),
                other => panic!("unknown style word `{other}`"),
            }
        }
        style
    }

    /// `self` with `other` laid over it: attributes add up, and the color of
    /// `other` wins (Rich's `Style.__add__`).
    #[must_use]
    pub fn over(self, other: Style) -> Style {
        Style {
            bold: self.bold || other.bold,
            dim: self.dim || other.dim,
            italic: self.italic || other.italic,
            color: other.color.or(self.color),
        }
    }

    fn term_color(color: Color) -> Term {
        match color {
            Color::Red => Term::DarkRed,
            Color::Green => Term::DarkGreen,
            Color::Yellow => Term::DarkYellow,
            Color::Magenta => Term::DarkMagenta,
            Color::Cyan => Term::DarkCyan,
            Color::BrightGreen => Term::Green,
        }
    }
}

/// Text with a base style and styled stretches over it, as `rich.Text`.
/// Offsets are in characters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StyledText {
    /// The text; may hold newlines.
    pub plain: String,
    /// The style of all of it.
    pub base: Style,
    /// Stretches `(start, end, style)`, laid over `base` in order.
    pub spans: Vec<(usize, usize, Style)>,
    /// Centered in the line.
    pub center: bool,
}

impl StyledText {
    /// Text in one style.
    #[must_use]
    pub fn new(plain: impl Into<String>, style: &str) -> StyledText {
        StyledText {
            plain: plain.into(),
            base: Style::parse(style),
            ..StyledText::default()
        }
    }

    /// `self` followed by `other` (Rich's `Text.__add__`): the base style of
    /// `other` becomes a span.
    #[must_use]
    pub fn then(mut self, other: &StyledText) -> StyledText {
        let offset = self.plain.chars().count();
        let length = other.plain.chars().count();
        if other.base != Style::default() {
            self.spans.push((offset, offset + length, other.base));
        }
        self.plain.push_str(&other.plain);
        self.spans.extend(
            other
                .spans
                .iter()
                .map(|&(start, end, style)| (start + offset, end + offset, style)),
        );
        self
    }

    fn styles(&self) -> Vec<Style> {
        let mut styles = vec![self.base; self.plain.chars().count()];
        for &(start, end, style) in &self.spans {
            for slot in &mut styles[start..end] {
                *slot = slot.over(style);
            }
        }
        styles
    }
}

/// One thing the TUI prints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Printed {
    /// An empty line (`console.print()`).
    Blank,
    /// A horizontal rule, with a title centered in it, or not.
    Rule {
        /// Words in the middle of the line.
        title: Option<String>,
        /// The style of the line.
        style: Style,
    },
    /// Text, wrapped to the width.
    Text(StyledText),
    /// An image file, `columns` wide.
    Image {
        /// The file.
        path: PathBuf,
        /// Width in terminal columns.
        columns: u32,
    },
}

/// What block rendering needs to know about the terminal and the game.
#[derive(Clone, Debug)]
pub struct RenderEnv {
    /// The game's directory, where `/assets/...` paths resolve.
    pub game_dir: PathBuf,
    /// Whether images are shown (a supporting terminal, not `--plain`).
    pub images: bool,
    /// The terminal width in columns, for the size of images.
    pub width: usize,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The end of `@[\w-]+` starting at `chars[at]` (an `@`), if there is one.
fn ref_end(chars: &[char], at: usize) -> Option<usize> {
    let mut end = at + 1;
    while end < chars.len() && (is_word_char(chars[end]) || chars[end] == '-') {
        end += 1;
    }
    (end > at + 1).then_some(end)
}

/// Puts a blank line before each `@speaker: "` that follows other text: the
/// substitution `(?<=\S)(\s*)(@[\w-]+:\s*")` -> `\n\n\2`, whitespace before it
/// dropped.
fn break_before_speakers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut copied = 0;
    let mut at = 0;
    while at < chars.len() {
        if chars[at] != '@' {
            at += 1;
            continue;
        }
        let mut start = at;
        while start > copied && chars[start - 1].is_whitespace() {
            start -= 1;
        }
        // The text before it must end in a non-space.
        let after_text = start > 0 && !chars[start - 1].is_whitespace();
        let mut end = ref_end(&chars, at).filter(|&e| chars.get(e) == Some(&':'));
        if let Some(colon) = end {
            let mut quote = colon + 1;
            while quote < chars.len() && chars[quote].is_whitespace() {
                quote += 1;
            }
            end = (chars.get(quote) == Some(&'"')).then_some(quote + 1);
        }
        match end {
            Some(end) if after_text => {
                out.extend(&chars[copied..start]);
                out.push_str("\n\n");
                out.extend(&chars[at..end]);
                copied = end;
                at = end;
            }
            _ => at += 1,
        }
    }
    out.extend(&chars[copied..]);
    out
}

/// Narrative text: italic, quoted speech in yellow, `@references` in magenta,
/// a new paragraph before each speaker (`style_narrative`).
#[must_use]
pub fn style_narrative(text: &str) -> StyledText {
    let text = break_before_speakers(text);
    let chars: Vec<char> = text.chars().collect();
    let mut styled = StyledText::new(text.as_str(), "italic");

    // `"[^"]*"`: a quote to the next quote.
    let dialogue = Style::parse("italic yellow");
    let mut at = 0;
    while let Some(open) = chars[at..].iter().position(|&c| c == '"').map(|i| i + at) {
        let Some(close) = chars[open + 1..].iter().position(|&c| c == '"') else {
            break;
        };
        let end = open + 1 + close + 1;
        styled.spans.push((open, end, dialogue));
        at = end;
    }

    let reference = Style::parse("magenta");
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == '@'
            && let Some(end) = ref_end(&chars, at)
        {
            styled.spans.push((at, end, reference));
            at = end;
        } else {
            at += 1;
        }
    }
    styled
}

/// Python's `str.title()` on an entity id read as words: `@old-man` is `Old
/// Man`.
fn speaker_name(speaker: &str) -> String {
    let mut name = String::new();
    let mut in_word = false;
    for c in speaker.replace('@', "").replace('-', " ").chars() {
        if c.is_alphabetic() {
            if in_word {
                name.extend(c.to_lowercase());
            } else {
                name.extend(c.to_uppercase());
            }
            in_word = true;
        } else {
            name.push(c);
            in_word = false;
        }
    }
    name
}

/// The file name of an image path, for the placeholder.
fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// Either the image, or `[Image: name]` where it cannot be shown.
fn image(path: PathBuf, name: &str, env: &RenderEnv) -> Printed {
    if env.images && path.exists() {
        // 60% of the terminal, at most 80 columns.
        let columns = (env.width * 6 / 10).min(80);
        Printed::Image {
            path,
            columns: u32::try_from(columns).unwrap_or(80),
        }
    } else {
        Printed::Text(StyledText::new(format!("[Image: {name}]"), "dim"))
    }
}

fn text(text: impl Into<String>, style: &str) -> Printed {
    Printed::Text(StyledText::new(text, style))
}

fn room_enter(room: &RoomEnter, env: &RenderEnv, out: &mut Vec<Printed>) {
    out.push(Printed::Blank);
    out.push(Printed::Rule {
        title: None,
        style: Style::parse("dim"),
    });
    out.push(text(room.name.as_str(), "bold cyan"));
    if !room.description.is_empty() {
        out.push(text(room.description.as_str(), ""));
    }
    if !room.exits.is_empty() {
        let exits: Vec<&str> = room.exits.iter().map(|e| e.direction.as_str()).collect();
        out.push(text(format!("Exits: {}", exits.join(", ")), "dim yellow"));
    }
    if !room.inventory.is_empty() {
        let items: Vec<&str> = room.inventory.iter().map(|o| o.name.as_str()).collect();
        out.push(text(format!("Carrying: {}", items.join(", ")), "dim green"));
    }
    if !room.objects.is_empty() {
        let items: Vec<&str> = room.objects.iter().map(|o| o.name.as_str()).collect();
        out.push(text(format!("You see: {}", items.join(", ")), "dim"));
    }
    if let Some(src) = room.image.as_deref().filter(|s| !s.is_empty()) {
        let mut path = PathBuf::from(src);
        if !path.exists() {
            path = env.game_dir.join(src.trim_start_matches('/'));
        }
        out.push(image(path, &file_name(src), env));
    }
    out.push(Printed::Blank);
}

/// What the TUI prints for `block`: `tui.py`'s style table.
///
/// The match has no `_` arm: a new block type is a compile error here.
#[must_use]
pub fn render_block(block: &ContentBlock, env: &RenderEnv) -> Vec<Printed> {
    let mut out = Vec::new();
    match block {
        ContentBlock::RoomEnter(room) => room_enter(room, env, &mut out),
        ContentBlock::ActionResult { text: t } => out.push(text(t.as_str(), "dim")),
        ContentBlock::Narrate { text: t, .. }
        | ContentBlock::Reveal { text: t, .. }
        | ContentBlock::Focus { text: t, .. } => {
            out.push(Printed::Text(style_narrative(t)));
            out.push(Printed::Blank);
        }
        ContentBlock::Speak {
            text: t,
            speaker,
            manner,
            ..
        } => {
            let mut line = StyledText::new(format!("{}: ", speaker_name(speaker)), "bold")
                .then(&StyledText::new(format!("\"{t}\""), "italic yellow"));
            if let Some(manner) = manner.as_deref().filter(|m| !m.is_empty()) {
                line.plain.push_str(&format!(" ({manner})"));
                let end = line.plain.chars().count();
                let start = end - manner.chars().count() - 3;
                line.spans.push((start, end, Style::parse("dim italic")));
            }
            out.push(Printed::Text(line));
            out.push(Printed::Blank);
        }
        ContentBlock::Think { text: t, .. } => {
            out.push(text(t.as_str(), "italic magenta"));
            out.push(Printed::Blank);
        }
        ContentBlock::Ambient { text: t, .. } => {
            out.push(text(t.as_str(), "dim italic"));
            out.push(Printed::Blank);
        }
        // The narrator's out-of-world voice: a set-apart caption line.
        ContentBlock::Caption { text: t, .. } => {
            out.push(text(t.as_str(), "dim italic cyan"));
            out.push(Printed::Blank);
        }
        // A dramatic beat: ruled off, centered, bold red.
        ContentBlock::Splash { text: t, .. } => {
            let rule = Printed::Rule {
                title: None,
                style: Style::parse("red"),
            };
            out.push(rule.clone());
            out.push(Printed::Text(StyledText {
                center: true,
                ..StyledText::new(t.as_str(), "bold red")
            }));
            out.push(rule);
            out.push(Printed::Blank);
        }
        // Onomatopoeia lettering.
        ContentBlock::Sfx { text: t, .. } => {
            out.push(text(t.to_uppercase(), "bold yellow"));
            out.push(Printed::Blank);
        }
        ContentBlock::Image { src, .. } => {
            let mut path = PathBuf::from(src.trim_start_matches('/'));
            if !path.is_absolute() {
                path = env.game_dir.join(path);
            }
            out.push(image(path, &file_name(src), env));
        }
        ContentBlock::System { text: t, level } => {
            let style = match level {
                Level::Info => "dim",
                Level::Warning => "yellow",
                Level::Error => "bold red",
            };
            out.push(text(t.as_str(), style));
        }
        ContentBlock::Debug { label, content } => {
            out.push(text(label.as_str(), "dim cyan"));
            for line in content.split('\n').filter(|l| !l.is_empty()) {
                out.push(text(format!("  {line}"), "dim"));
            }
        }
    }
    out
}

// --- layout ------------------------------------------------------------------

/// A stretch of a line in one style.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// The text.
    pub text: String,
    /// Its style.
    pub style: Style,
}

/// A line of output.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    /// Its runs, adjacent runs in different styles.
    pub runs: Vec<Run>,
}

impl Line {
    /// The line's text, the styles stripped.
    #[must_use]
    pub fn plain(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }

    fn push(&mut self, text: &str, style: Style) {
        if text.is_empty() {
            return;
        }
        match self.runs.last_mut() {
            Some(last) if last.style == style => last.text.push_str(text),
            _ => self.runs.push(Run {
                text: text.to_owned(),
                style,
            }),
        }
    }
}

fn cell_width(c: char) -> usize {
    c.width().unwrap_or(0)
}

fn cells(chars: &[char]) -> usize {
    chars.iter().map(|&c| cell_width(c)).sum()
}

/// Where Rich breaks a line (`rich._wrap.divide_line` with folding): the
/// offsets at which a new line starts. Words are `\s*\S+\s*`; a word that
/// does not fit goes to the next line, and one longer than the width is
/// chopped into cells.
fn break_positions(chars: &[char], width: usize) -> Vec<usize> {
    let mut breaks = Vec::new();
    let mut offset = 0;
    let mut at = 0;
    while at < chars.len() {
        // The next word, with the space around it.
        let start = at;
        let mut end = at;
        while end < chars.len() && chars[end].is_whitespace() {
            end += 1;
        }
        let body = end;
        while end < chars.len() && !chars[end].is_whitespace() {
            end += 1;
        }
        if end == body {
            break; // only space is left: not a word
        }
        let trimmed_end = end;
        while end < chars.len() && chars[end].is_whitespace() {
            end += 1;
        }
        at = end;
        let word = &chars[start..end];
        let word_length = cells(&chars[start..trimmed_end]);
        if width.saturating_sub(offset) >= word_length {
            offset += cells(word);
        } else if word_length > width {
            // Chop it into lines of at most `width` cells.
            let mut pieces: Vec<usize> = vec![0];
            let mut used = 0;
            for (i, &c) in word.iter().enumerate() {
                let w = cell_width(c);
                if used + w > width {
                    pieces.push(i);
                    used = w;
                } else {
                    used += w;
                }
            }
            for (n, &piece) in pieces.iter().enumerate() {
                if start + piece > 0 {
                    breaks.push(start + piece);
                }
                if n + 1 == pieces.len() {
                    offset = cells(&word[piece..]);
                }
            }
        } else {
            if start > 0 {
                breaks.push(start);
            }
            offset = cells(word);
        }
    }
    breaks
}

/// A line of `chars` cut at `breaks` (offsets into the line), trailing space
/// beyond `width` removed (`Text.rstrip_end`), and cut to `width` cells.
fn wrap_line(chars: &[char], styles: &[Style], width: usize) -> Vec<Line> {
    let mut bounds = vec![0];
    bounds.extend(break_positions(chars, width));
    bounds.push(chars.len());
    let mut lines = Vec::new();
    for pair in bounds.windows(2) {
        let (start, mut end) = (pair[0], pair[1]);
        let length = end - start;
        if length > width {
            let spaces = chars[start..end]
                .iter()
                .rev()
                .take_while(|c| c.is_whitespace())
                .count();
            end -= spaces.min(length - width);
        }
        let mut line = Line::default();
        let mut used = 0;
        for i in start..end {
            used += cell_width(chars[i]);
            if used > width {
                break;
            }
            line.push(&chars[i].to_string(), styles[i]);
        }
        lines.push(line);
    }
    lines
}

/// Tabs to spaces, to the next multiple of 8 columns in each line.
fn expand_tabs(chars: Vec<char>, styles: Vec<Style>) -> (Vec<char>, Vec<Style>) {
    let mut out = Vec::with_capacity(chars.len());
    let mut out_styles = Vec::with_capacity(chars.len());
    let mut column = 0;
    for (c, style) in chars.into_iter().zip(styles) {
        match c {
            '\t' => {
                let n = 8 - column % 8;
                out.extend(std::iter::repeat_n(' ', n));
                out_styles.extend(std::iter::repeat_n(style, n));
                column += n;
            }
            '\n' => {
                out.push(c);
                out_styles.push(style);
                column = 0;
            }
            _ => {
                out.push(c);
                out_styles.push(style);
                column += cell_width(c);
            }
        }
    }
    (out, out_styles)
}

fn text_lines(text: &StyledText, width: usize) -> Vec<Line> {
    let chars: Vec<char> = text.plain.chars().collect();
    let (chars, styles) = expand_tabs(chars, text.styles());
    let mut lines = Vec::new();
    let mut start = 0;
    loop {
        let end = chars[start..]
            .iter()
            .position(|&c| c == '\n')
            .map_or(chars.len(), |i| i + start);
        lines.extend(wrap_line(&chars[start..end], &styles[start..end], width));
        if end == chars.len() {
            break;
        }
        start = end + 1;
    }
    if text.center {
        for line in &mut lines {
            let plain = line.plain();
            let trimmed = plain.trim_end().chars().count();
            let used: usize = plain.trim_end().chars().map(cell_width).sum();
            let mut centered = Line::default();
            centered.push(
                &" ".repeat(width.saturating_sub(used) / 2),
                Style::default(),
            );
            let mut left = trimmed;
            for run in &line.runs {
                let keep: String = run.text.chars().take(left).collect();
                left -= keep.chars().count();
                centered.push(&keep, run.style);
            }
            *line = centered;
        }
    }
    lines
}

/// A rule (`rich.rule.Rule`): `─` across the width, with the title in the
/// middle between two spaces.
fn rule_line(title: Option<&str>, style: Style, width: usize) -> Line {
    let mut line = Line::default();
    let dashes = |n: usize| "─".repeat(n);
    let title = title.map(|t| t.replace('\n', " "));
    let room = width.saturating_sub(4);
    match title {
        Some(title) if room > 0 => {
            let mut title: Vec<char> = title.chars().collect();
            if cells(&title) > room {
                let mut used = 0;
                let mut kept = Vec::new();
                for c in title {
                    if used + cell_width(c) > room.saturating_sub(1) {
                        break;
                    }
                    used += cell_width(c);
                    kept.push(c);
                }
                kept.push('…');
                title = kept;
            }
            let title_width = cells(&title);
            let side = (width - title_width) / 2;
            let left = side.saturating_sub(1);
            let right = width.saturating_sub(left + title_width + 2);
            line.push(&format!("{} ", dashes(left)), style);
            line.push(&title.iter().collect::<String>(), Style::default());
            line.push(&format!(" {}", dashes(right)), style);
        }
        _ => line.push(&dashes(width), style),
    }
    line
}

/// What a [`Printed`] item looks like at `width` columns; an image has no
/// lines (the caller draws it).
#[must_use]
pub fn layout(item: &Printed, width: usize) -> Vec<Line> {
    match item {
        Printed::Blank => vec![Line::default()],
        Printed::Rule { title, style } => vec![rule_line(title.as_deref(), *style, width)],
        Printed::Text(text) => text_lines(text, width),
        Printed::Image { .. } => Vec::new(),
    }
}

/// Writes lines, with styles as `crossterm` escape sequences if `color`.
///
/// # Errors
/// A write failure.
pub fn write_lines<W: Write>(out: &mut W, lines: &[Line], color: bool) -> io::Result<()> {
    for line in lines {
        for run in &line.runs {
            if !color || run.style == Style::default() {
                queue!(out, Print(&run.text))?;
                continue;
            }
            let style = run.style;
            if style.bold {
                queue!(out, SetAttribute(Attribute::Bold))?;
            }
            if style.dim {
                queue!(out, SetAttribute(Attribute::Dim))?;
            }
            if style.italic {
                queue!(out, SetAttribute(Attribute::Italic))?;
            }
            if let Some(color) = style.color {
                queue!(out, SetForegroundColor(Style::term_color(color)))?;
            }
            queue!(out, Print(&run.text), SetAttribute(Attribute::Reset))?;
        }
        writeln!(out)?;
    }
    Ok(())
}
