//! The terminal renderer: plain-text renders of every block type, with the
//! styles stripped, and a separate check of the style mapping.

use std::path::PathBuf;

use gnusto::tui::render::{
    Color, Line, Printed, RenderEnv, Style, StyledText, layout, render_block, style_narrative,
    write_lines,
};
use gnusto::{
    ContentBlock, EntityInfo, ExitDetail, ImageLayout, ImageSize, Intent, Level, RoomEnter,
};

fn env(width: usize) -> RenderEnv {
    RenderEnv {
        game_dir: PathBuf::from("games/testgame"),
        images: false,
        width,
    }
}

/// The lines a block prints at `width`.
fn lines(block: &ContentBlock, width: usize) -> Vec<Line> {
    render_block(block, &env(width))
        .iter()
        .flat_map(|item| layout(item, width))
        .collect()
}

/// The text a block prints, styles stripped.
fn plain(block: &ContentBlock, width: usize) -> String {
    lines(block, width)
        .iter()
        .map(|l| format!("{}\n", l.plain()))
        .collect()
}

fn entity(id: &str, name: &str) -> EntityInfo {
    EntityInfo {
        id: id.to_owned(),
        name: name.to_owned(),
        behaviors: Vec::new(),
        nodesc: false,
    }
}

fn room(name: &str, description: &str) -> RoomEnter {
    RoomEnter {
        room_id: "@lab".to_owned(),
        name: name.to_owned(),
        description: description.to_owned(),
        exits: Vec::new(),
        objects: Vec::new(),
        inventory: Vec::new(),
        image: None,
    }
}

fn dash(n: usize) -> String {
    "─".repeat(n)
}

// --- rendering ----------------------------------------------------------------

#[test]
fn room_enter_projects_structured_exits_and_entities() {
    let block = ContentBlock::RoomEnter(RoomEnter {
        description: "A dim lab.".to_owned(),
        exits: vec![
            ExitDetail {
                direction: "south".to_owned(),
                destination: "Hall".to_owned(),
            },
            ExitDetail {
                direction: "north".to_owned(),
                destination: "Vault".to_owned(),
            },
        ],
        objects: vec![entity("@chair", "chair"), entity("@pc", "PC")],
        inventory: vec![entity("@key", "brass key")],
        ..room("Lab", "A dim lab.")
    });
    let out = plain(&block, 200);
    // The exits are the directions (the destinations are the web UI's).
    assert!(out.contains("Exits: south, north"), "{out}");
    assert!(out.contains("You see: chair, PC"), "{out}");
    assert!(out.contains("Carrying: brass key"), "{out}");
    assert_eq!(
        out,
        format!(
            "\n{}\nLab\nA dim lab.\nExits: south, north\nCarrying: brass key\nYou see: chair, PC\n\n",
            dash(200)
        )
    );
}

#[test]
fn room_enter_without_exits_or_objects() {
    let out = plain(&ContentBlock::RoomEnter(room("Void", "Nothing here.")), 40);
    assert_eq!(out, format!("\n{}\nVoid\nNothing here.\n\n", dash(40)));
}

#[test]
fn room_enter_image_is_a_placeholder_where_images_are_off() {
    let mut block = room("Lab", "A dim lab.");
    block.image = Some("/assets/rooms/lab-2.png".to_owned());
    let out = plain(&ContentBlock::RoomEnter(block), 40);
    assert!(out.contains("\n[Image: lab-2.png]\n"), "{out}");
}

/// One block of every type.
fn every_type() -> Vec<ContentBlock> {
    let intent = Intent::default;
    vec![
        ContentBlock::RoomEnter(room("Lab", "A dim lab.")),
        ContentBlock::ActionResult {
            text: "You take the key.".to_owned(),
        },
        ContentBlock::narrate("prose"),
        ContentBlock::speak("@hacker", "hi"),
        ContentBlock::Think {
            text: "hmm".to_owned(),
            intent: intent(),
        },
        ContentBlock::Ambient {
            text: "a hum".to_owned(),
            intent: intent(),
        },
        ContentBlock::Reveal {
            text: "a key!".to_owned(),
            entity: Some("@key".to_owned()),
            deploy: None,
            intent: intent(),
        },
        ContentBlock::Focus {
            text: "a close look".to_owned(),
            entity: Some("@idol".to_owned()),
            deploy: None,
            intent: intent(),
        },
        ContentBlock::Caption {
            text: "Meanwhile...".to_owned(),
            intent: intent(),
        },
        ContentBlock::Splash {
            text: "THE END".to_owned(),
            entity: None,
            intent: intent(),
        },
        ContentBlock::Sfx {
            text: "kaboom".to_owned(),
            intent: intent(),
        },
        ContentBlock::Image {
            src: "/assets/pic.png".to_owned(),
            alt: "a pic".to_owned(),
            layout: ImageLayout::Inline,
            size: ImageSize::Medium,
        },
        ContentBlock::system("saved", Level::Info),
        ContentBlock::Debug {
            label: "(look ...)".to_owned(),
            content: "description: ok".to_owned(),
        },
    ]
}

/// Every block type prints something (the Python test: Caption, Splash and Sfx
/// used to fall through with no output). A new `ContentBlock` variant is a
/// compile error in `render_block`; this checks the list above names them all.
#[test]
fn every_block_type_renders() {
    let blocks = every_type();
    let mut types: Vec<&str> = blocks.iter().map(ContentBlock::type_name).collect();
    types.sort_unstable();
    assert_eq!(
        types,
        [
            "action_result",
            "ambient",
            "caption",
            "debug",
            "focus",
            "image",
            "narrate",
            "reveal",
            "room_enter",
            "sfx",
            "speak",
            "splash",
            "system",
            "think"
        ]
    );
    for block in &blocks {
        assert!(
            !plain(block, 80).trim().is_empty(),
            "no output for {}",
            block.type_name()
        );
    }
}

// --- golden plain text ---------------------------------------------------------

#[test]
fn golden_plain_text_of_every_block_type() {
    // The room block's golden text is in the tests above.
    let golden: [(&str, String); 13] = [
        ("action_result", "You take the key.\n".to_owned()),
        ("narrate", "prose\n\n".to_owned()),
        ("speak", "Hacker: \"hi\"\n\n".to_owned()),
        ("think", "hmm\n\n".to_owned()),
        ("ambient", "a hum\n\n".to_owned()),
        ("reveal", "a key!\n\n".to_owned()),
        ("focus", "a close look\n\n".to_owned()),
        ("caption", "Meanwhile...\n\n".to_owned()),
        (
            "splash",
            format!("{}\n{}THE END\n{}\n\n", dash(40), " ".repeat(16), dash(40)),
        ),
        ("sfx", "KABOOM\n\n".to_owned()),
        ("image", "[Image: pic.png]\n".to_owned()),
        ("system", "saved\n".to_owned()),
        ("debug", "(look ...)\n  description: ok\n".to_owned()),
    ];
    let blocks = every_type();
    for (name, expected) in &golden {
        let block = blocks.iter().find(|b| b.type_name() == *name).unwrap();
        assert_eq!(&plain(block, 40), expected, "{name}");
    }
}

#[test]
fn speak_lines_title_case_the_speaker_and_append_the_manner() {
    let block = ContentBlock::Speak {
        text: "Careful.".to_owned(),
        speaker: "@old-man".to_owned(),
        manner: Some("whispering".to_owned()),
        intent: Intent::default(),
    };
    assert_eq!(plain(&block, 80), "Old Man: \"Careful.\" (whispering)\n\n");
}

#[test]
fn narrative_breaks_before_speakers_and_wraps_at_the_width() {
    let block = ContentBlock::narrate("He turns. @old-man: \"Careful now.\" She nods.");
    assert_eq!(
        plain(&block, 20),
        "He turns.\n\n@old-man: \"Careful \nnow.\" She nods.\n\n"
    );
}

#[test]
fn debug_skips_blank_content_lines_and_indents_the_rest() {
    let block = ContentBlock::Debug {
        label: "(do @door :open)".to_owned(),
        content: "a\n\nb\n".to_owned(),
    };
    assert_eq!(plain(&block, 80), "(do @door :open)\n  a\n  b\n");
}

// --- the style mapping -----------------------------------------------------------

fn style(spec: &str) -> Style {
    Style::parse(spec)
}

/// The runs of the first non-blank line of a block.
fn first_runs(block: &ContentBlock) -> Vec<(String, Style)> {
    lines(block, 80)
        .into_iter()
        .find(|l| !l.runs.is_empty() && !l.plain().starts_with('─'))
        .map(|l| l.runs.into_iter().map(|r| (r.text, r.style)).collect())
        .unwrap_or_default()
}

#[test]
fn the_style_table() {
    let text = |s: &str| s.to_owned();
    let blocks = every_type();
    let of = |name: &str| blocks.iter().find(|b| b.type_name() == name).unwrap();
    let table = [
        (
            "action_result",
            vec![(text("You take the key."), style("dim"))],
        ),
        ("narrate", vec![(text("prose"), style("italic"))]),
        ("think", vec![(text("hmm"), style("italic magenta"))]),
        ("ambient", vec![(text("a hum"), style("dim italic"))]),
        ("reveal", vec![(text("a key!"), style("italic"))]),
        ("focus", vec![(text("a close look"), style("italic"))]),
        (
            "caption",
            vec![(text("Meanwhile..."), style("dim italic cyan"))],
        ),
        ("sfx", vec![(text("KABOOM"), style("bold yellow"))]),
        ("image", vec![(text("[Image: pic.png]"), style("dim"))]),
        ("system", vec![(text("saved"), style("dim"))]),
        ("debug", vec![(text("(look ...)"), style("dim cyan"))]),
        (
            "speak",
            vec![
                (text("Hacker: "), style("bold")),
                // `Text + Text` keeps the first text's base style, bold, under
                // the whole line (as in Rich).
                (text("\"hi\""), style("bold italic yellow")),
            ],
        ),
        ("room_enter", vec![(text("Lab"), style("bold cyan"))]),
    ];
    for (name, expected) in table {
        assert_eq!(first_runs(of(name)), expected, "{name}");
    }

    // The splash is bold red between red rules.
    let splash = lines(of("splash"), 40);
    assert_eq!(splash[0].runs[0].style, style("red"));
    assert_eq!(splash[1].runs.last().unwrap().style, style("bold red"));

    // The system levels.
    for (level, spec) in [
        (Level::Info, "dim"),
        (Level::Warning, "yellow"),
        (Level::Error, "bold red"),
    ] {
        let block = ContentBlock::system("m", level);
        assert_eq!(first_runs(&block), vec![("m".to_owned(), style(spec))]);
    }

    // Room lines.
    let block = ContentBlock::RoomEnter(RoomEnter {
        exits: vec![ExitDetail {
            direction: "north".to_owned(),
            destination: "Hall".to_owned(),
        }],
        objects: vec![entity("@a", "a")],
        inventory: vec![entity("@b", "b")],
        ..room("Lab", "A dim lab.")
    });
    let styles: Vec<Style> = lines(&block, 80)
        .iter()
        .filter_map(|l| l.runs.first().map(|r| r.style))
        .collect();
    assert_eq!(
        styles,
        [
            style("dim"),
            style("bold cyan"),
            style(""),
            style("dim yellow"),
            style("dim green"),
            style("dim"),
        ]
    );
}

#[test]
fn narrative_styles_speech_and_references() {
    let styled = style_narrative("Take @key, \"now @idol\".");
    assert_eq!(styled.base, style("italic"));
    let lines = layout(&Printed::Text(styled), 80);
    let runs: Vec<(String, Style)> = lines[0]
        .runs
        .iter()
        .map(|r| (r.text.clone(), r.style))
        .collect();
    assert_eq!(
        runs,
        [
            ("Take ".to_owned(), style("italic")),
            ("@key".to_owned(), style("italic magenta")),
            (", ".to_owned(), style("italic")),
            ("\"now ".to_owned(), style("italic yellow")),
            ("@idol".to_owned(), style("italic magenta")),
            ("\"".to_owned(), style("italic yellow")),
            (".".to_owned(), style("italic")),
        ]
    );
}

#[test]
fn styles_are_escape_sequences_only_when_color_is_on() {
    let line = Line {
        runs: vec![gnusto::tui::render::Run {
            text: "hi".to_owned(),
            style: style("bold red"),
        }],
    };
    let mut plain_out = Vec::new();
    write_lines(&mut plain_out, std::slice::from_ref(&line), false).unwrap();
    assert_eq!(plain_out, b"hi\n");

    let mut styled = Vec::new();
    write_lines(&mut styled, &[line], true).unwrap();
    let styled = String::from_utf8(styled).unwrap();
    // Bold, then red (ANSI palette entry 1), the text, then a reset.
    assert_eq!(styled, "\x1b[1m\x1b[38;5;1mhi\x1b[0m\n");
    assert_eq!(style("bright_green").color, Some(Color::BrightGreen));
}

#[test]
fn text_style_can_be_laid_over_another() {
    let both = style("italic yellow").over(style("magenta"));
    assert_eq!(both, style("italic magenta"));
    let text = StyledText::new("ab", "dim").then(&StyledText::new("cd", "bold"));
    assert_eq!(text.plain, "abcd");
    assert_eq!(text.spans, vec![(2, 4, style("bold"))]);
}
