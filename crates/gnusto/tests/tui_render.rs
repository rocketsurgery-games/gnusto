//! The terminal renderer: `tests/gnusto/test_tui_render.py` ported, and
//! checked against Python's output.
//!
//! * Golden plain-text renders of every block type, with the styles stripped,
//!   and a separate check of the style mapping (`tui.py`'s style table).
//! * `render.json` from `scripts/tui_fixtures.py`: Python's `render_block` on
//!   a Rich console of each width, as lines of styled runs, compared with
//!   ours run for run. One masked difference: `Splash` is centered here (see
//!   the script).

use std::path::{Path, PathBuf};

use gnusto::tui::render::{
    Color, Line, Printed, RenderEnv, Style, StyledText, layout, render_block, style_narrative,
    write_lines,
};
use gnusto::{
    ContentBlock, EntityInfo, ExitDetail, ImageLayout, ImageSize, Intent, Level, RoomEnter,
};
use serde_json::Value;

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

// --- test_tui_render.py -------------------------------------------------------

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
fn the_style_table_of_tui_py() {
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

// --- against Python -------------------------------------------------------------

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/tui-fixtures")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{}: {e}; run `uv run python scripts/tui_fixtures.py`",
            path.display()
        )
    });
    serde_json::from_str(&text).unwrap()
}

fn text_of(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_owned()
}

fn opt(v: &Value, key: &str) -> Option<String> {
    v[key].as_str().map(str::to_owned)
}

fn entities(v: &Value) -> Vec<EntityInfo> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|e| entity(e["id"].as_str().unwrap(), e["name"].as_str().unwrap()))
        .collect()
}

/// The block of a fixture case (the JSON is the serde shape).
fn block_from(v: &Value) -> ContentBlock {
    let text = text_of(v, "text");
    let intent = Intent::default();
    match v["type"].as_str().unwrap() {
        "room_enter" => ContentBlock::RoomEnter(RoomEnter {
            room_id: text_of(v, "room_id"),
            name: text_of(v, "name"),
            description: text_of(v, "description"),
            exits: v["exits"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| ExitDetail {
                    direction: text_of(e, "direction"),
                    destination: text_of(e, "destination"),
                })
                .collect(),
            objects: entities(&v["objects"]),
            inventory: entities(&v["inventory"]),
            image: opt(v, "image"),
        }),
        "action_result" => ContentBlock::ActionResult { text },
        "narrate" => ContentBlock::Narrate { text, intent },
        "speak" => ContentBlock::Speak {
            text,
            speaker: text_of(v, "speaker"),
            manner: opt(v, "manner"),
            intent,
        },
        "think" => ContentBlock::Think { text, intent },
        "ambient" => ContentBlock::Ambient { text, intent },
        "reveal" => ContentBlock::Reveal {
            text,
            entity: opt(v, "entity"),
            deploy: None,
            intent,
        },
        "focus" => ContentBlock::Focus {
            text,
            entity: opt(v, "entity"),
            deploy: None,
            intent,
        },
        "caption" => ContentBlock::Caption { text, intent },
        "splash" => ContentBlock::Splash {
            text,
            entity: None,
            intent,
        },
        "sfx" => ContentBlock::Sfx { text, intent },
        "image" => ContentBlock::Image {
            src: text_of(v, "src"),
            alt: text_of(v, "alt"),
            layout: ImageLayout::Inline,
            size: ImageSize::Medium,
        },
        "system" => ContentBlock::System {
            text,
            level: match v["level"].as_str().unwrap() {
                "warning" => Level::Warning,
                "error" => Level::Error,
                _ => Level::Info,
            },
        },
        "debug" => ContentBlock::Debug {
            label: text_of(v, "label"),
            content: text_of(v, "content"),
        },
        other => panic!("no block of type {other}"),
    }
}

fn style_json(style: Style) -> Value {
    serde_json::json!({
        "bold": style.bold,
        "dim": style.dim,
        "italic": style.italic,
        "color": style.color.map(|c| match c {
            Color::Red => "red",
            Color::Green => "green",
            Color::Yellow => "yellow",
            Color::Magenta => "magenta",
            Color::Cyan => "cyan",
            Color::BrightGreen => "bright_green",
        }),
    })
}

fn lines_json(lines: &[Line]) -> Value {
    Value::Array(
        lines
            .iter()
            .map(|l| {
                Value::Array(
                    l.runs
                        .iter()
                        .map(|r| serde_json::json!([r.text, style_json(r.style)]))
                        .collect(),
                )
            })
            .collect(),
    )
}

/// A splash line without its padding: no leading blank run, no trailing space.
fn unpad(lines: &mut Value) {
    for line in lines.as_array_mut().unwrap() {
        let runs = line.as_array_mut().unwrap();
        if runs.len() > 1 && runs[0][0].as_str().unwrap().trim().is_empty() {
            runs.remove(0);
        }
        if runs.len() == 1 && runs[0][0].as_str().unwrap().trim().is_empty() {
            runs.clear();
        }
        if let Some(last) = runs.last_mut() {
            let trimmed = last[0].as_str().unwrap().trim_end().to_owned();
            last[0] = Value::from(trimmed);
        }
    }
}

#[test]
fn renders_match_python_run_for_run() {
    let cases = fixture("render.json");
    let cases = cases.as_array().unwrap();
    let (mut blocks, mut rules, mut failures) = (0, 0, Vec::new());
    for case in cases {
        let width = usize::try_from(case["width"].as_u64().unwrap()).unwrap();
        let name = case["name"].as_str().unwrap();
        let ours: Vec<Line> = if let Some(rule) = case.get("rule") {
            rules += 1;
            let item = Printed::Rule {
                title: opt(rule, "title"),
                style: Style::parse(rule["style"].as_str().unwrap()),
            };
            layout(&item, width)
        } else {
            blocks += 1;
            lines(&block_from(&case["block"]), width)
        };
        let mut ours = lines_json(&ours);
        let mut python = case["lines"].clone();
        // The one masked difference: our splash is centered, and a centered
        // line has no trailing space. Compare both without the padding.
        if name.starts_with("splash_") {
            unpad(&mut ours);
            unpad(&mut python);
        }
        if ours != python {
            failures.push(format!(
                "{name} at {width}:\n  python {python}\n  rust   {ours}"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} renders differ:\n{}",
        failures.len(),
        cases.len(),
        failures[..failures.len().min(8)].join("\n")
    );
    println!("{blocks} block renders and {rules} rules identical to Python");
}
