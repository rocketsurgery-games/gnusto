//! Ports of `tests/gnusto/test_blocks.py` (the wire shape of each block) and
//! `tests/gnusto/test_parse_only_blocks.py` (results to blocks), plus the
//! text flattening.

use std::rc::Rc;

use gnusto::{
    Beat, ContentBlock, Deploy, ExitInfo, GameState, ImageLayout, ImageSize, Intent, Level,
    ObjectInfo, RoomEnter, Step, blocks_from_results, blocks_to_text, build_room_block,
    focus_entity_for, game_state, result_text,
};
use grue::{ActionResult, ErrorKind, Game, OutcomeKind, OutputLine, Runtime, Value};
use serde_json::{Value as Json, json};

fn wire(block: &ContentBlock) -> Json {
    serde_json::to_value(block).unwrap()
}

// --- the wire shape (block_to_dict) -----------------------------------------------

#[test]
fn every_block_serializes_to_its_wire_shape() {
    let none = Intent::default();
    let cases: Vec<(ContentBlock, Json)> = vec![
        (
            ContentBlock::Narrate {
                text: "You step forward.".into(),
                intent: none.clone(),
            },
            json!({"type": "narrate", "text": "You step forward.", "beat": null, "group": null}),
        ),
        (
            ContentBlock::Sfx {
                text: "thoom".into(),
                intent: none.clone(),
            },
            json!({"type": "sfx", "text": "thoom", "beat": null, "group": null}),
        ),
        (
            ContentBlock::Caption {
                text: "hi".into(),
                intent: none.clone(),
            },
            json!({"type": "caption", "text": "hi", "beat": null, "group": null}),
        ),
        (
            ContentBlock::Splash {
                text: "IT RISES".into(),
                entity: Some("@vat".into()),
                intent: none.clone(),
            },
            json!({"type": "splash", "text": "IT RISES", "entity": "@vat", "beat": null, "group": null}),
        ),
        (
            ContentBlock::Focus {
                text: "x".into(),
                entity: Some("@hacker".into()),
                deploy: Some(Deploy::Feature),
                intent: none.clone(),
            },
            json!({"type": "focus", "text": "x", "entity": "@hacker", "deploy": "feature",
                   "beat": null, "group": null}),
        ),
        (
            ContentBlock::Reveal {
                text: "a knife".into(),
                entity: Some("@knife".into()),
                deploy: Some(Deploy::Inset),
                intent: none.clone(),
            },
            json!({"type": "reveal", "text": "a knife", "entity": "@knife", "deploy": "inset",
                   "beat": null, "group": null}),
        ),
        (
            ContentBlock::Speak {
                text: "hi".into(),
                speaker: "@a".into(),
                manner: Some("whispering".into()),
                intent: none.clone(),
            },
            json!({"type": "speak", "text": "hi", "speaker": "@a", "manner": "whispering",
                   "beat": null, "group": null}),
        ),
        (
            ContentBlock::Think {
                text: "hm".into(),
                intent: none.clone(),
            },
            json!({"type": "think", "text": "hm", "beat": null, "group": null}),
        ),
        (
            ContentBlock::Ambient {
                text: "drip".into(),
                intent: none,
            },
            json!({"type": "ambient", "text": "drip", "beat": null, "group": null}),
        ),
        (
            ContentBlock::ActionResult { text: "ok".into() },
            json!({"type": "action_result", "text": "ok"}),
        ),
        (
            ContentBlock::Image {
                src: "a.png".into(),
                alt: String::new(),
                layout: ImageLayout::FloatLeft,
                size: ImageSize::Medium,
            },
            json!({"type": "image", "src": "a.png", "alt": "", "layout": "float-left", "size": "medium"}),
        ),
        (
            ContentBlock::system("saved", Level::Warning),
            json!({"type": "system", "text": "saved", "level": "warning"}),
        ),
        (
            ContentBlock::Debug {
                label: "l".into(),
                content: "c".into(),
            },
            json!({"type": "debug", "label": "l", "content": "c"}),
        ),
        (
            ContentBlock::RoomEnter(RoomEnter {
                room_id: "@r".into(),
                name: "R".into(),
                description: "d".into(),
                exits: vec![],
                objects: vec![gnusto::EntityInfo {
                    id: "@o".into(),
                    name: "o".into(),
                    behaviors: vec!["take".into()],
                    nodesc: true,
                }],
                inventory: vec![],
                image: None,
            }),
            // `nodesc` is not on the wire.
            json!({"type": "room_enter", "room_id": "@r", "name": "R", "description": "d",
                   "exits": [], "objects": [{"id": "@o", "name": "o", "behaviors": ["take"]}],
                   "inventory": [], "image": null}),
        ),
    ];
    for (block, expected) in &cases {
        assert_eq!(&wire(block), expected);
        // The type tag is the registry's name for the variant.
        assert_eq!(wire(block)["type"], block.type_name());
    }
    assert_eq!(cases.len(), 14, "one case per block type");
}

#[test]
fn beat_and_group_are_on_every_narrative_block() {
    let intent = Intent {
        beat: Some(Beat::Aside),
        group: Some("loot".into()),
    };
    let narrative = [
        ContentBlock::Narrate {
            text: "x".into(),
            intent: intent.clone(),
        },
        ContentBlock::Speak {
            text: "x".into(),
            speaker: "@a".into(),
            manner: None,
            intent: intent.clone(),
        },
        ContentBlock::Think {
            text: "x".into(),
            intent: intent.clone(),
        },
        ContentBlock::Ambient {
            text: "x".into(),
            intent: intent.clone(),
        },
        ContentBlock::Reveal {
            text: "x".into(),
            entity: None,
            deploy: None,
            intent: intent.clone(),
        },
        ContentBlock::Focus {
            text: "x".into(),
            entity: None,
            deploy: None,
            intent: intent.clone(),
        },
        ContentBlock::Caption {
            text: "x".into(),
            intent: intent.clone(),
        },
        ContentBlock::Splash {
            text: "x".into(),
            entity: None,
            intent: intent.clone(),
        },
        ContentBlock::Sfx {
            text: "x".into(),
            intent: intent.clone(),
        },
    ];
    for block in &narrative {
        assert!(block.is_narrative());
        assert_eq!(block.intent(), Some(&intent));
        let json = wire(block);
        assert_eq!(json["beat"], "aside", "{}", block.type_name());
        assert_eq!(json["group"], "loot", "{}", block.type_name());
    }
    let emphasis = ContentBlock::Narrate {
        text: "hi".into(),
        intent: Intent::beat(Beat::Emphasis),
    };
    assert_eq!(wire(&emphasis)["beat"], "emphasis");
    assert_eq!(wire(&ContentBlock::narrate("plain"))["beat"], Json::Null);
}

#[test]
fn system_blocks_are_not_narrative() {
    let room = ContentBlock::RoomEnter(RoomEnter {
        room_id: "@r".into(),
        name: "R".into(),
        description: "d".into(),
        exits: vec![],
        objects: vec![],
        inventory: vec![],
        image: None,
    });
    assert!(!room.is_narrative());
    assert!(!ContentBlock::system("x", Level::Info).is_narrative());
    assert!(!ContentBlock::ActionResult { text: "x".into() }.is_narrative());
}

#[test]
fn beat_and_deploy_values_are_the_wire_words() {
    assert_eq!(json!(Beat::Aside), "aside");
    assert_eq!(json!(Beat::Normal), "normal");
    assert_eq!(json!(Beat::Emphasis), "emphasis");
    assert_eq!(json!(Deploy::Feature), "feature");
    assert_eq!(json!(Deploy::Inset), "inset");
    assert_eq!(json!(Deploy::Background), "background");
    assert_eq!(json!(ImageLayout::Inline), "inline");
    assert_eq!(json!(ImageLayout::FloatRight), "float-right");
    assert_eq!(json!(ImageLayout::Background), "background");
    assert_eq!(json!(ImageSize::Full), "full");
    assert_eq!(json!(Level::Error), "error");
}

// --- flattening to text -------------------------------------------------------------

#[test]
fn blocks_to_text_flattens_stream() {
    let blocks = [
        ContentBlock::narrate("The door creaks open."),
        ContentBlock::speak("@hacker", "Losing, huh?"),
    ];
    assert_eq!(
        blocks_to_text(&blocks),
        "The door creaks open. @hacker: \"Losing, huh?\""
    );
}

#[test]
fn blocks_to_text_skips_blocks_without_text() {
    let blocks = [
        ContentBlock::narrate(""),
        ContentBlock::Debug {
            label: "l".into(),
            content: "c".into(),
        },
        ContentBlock::system("Saved.", Level::Info),
        ContentBlock::Sfx {
            text: "KRA-KOOM".into(),
            intent: Intent::default(),
        },
    ];
    assert_eq!(blocks_to_text(&blocks), "Saved. KRA-KOOM");
}

// --- the room block --------------------------------------------------------------------

#[test]
fn room_block_dedupes_exits_flattens_objects_and_hides_nodesc() {
    let table = ObjectInfo {
        nodesc: true,
        contents: vec![ObjectInfo::new("@sack", "a sack")],
        ..ObjectInfo::new("@table", "a table")
    };
    let state = GameState {
        room: "@kitchen".into(),
        room_name: "Kitchen".into(),
        room_description: "A kitchen.".into(),
        exits: vec![
            ExitInfo::new("east", "@hall", "Hall"),
            ExitInfo::new("north", "@hall2", "Hall"),
            ExitInfo::new("up", "@attic", "Attic"),
        ],
        visible_objects: vec![table, ObjectInfo::new("@nameless", "")],
        inventory: vec![ObjectInfo::new("@key", "a key")],
        ..GameState::default()
    };
    let mut rt = tiny_runtime();
    let room = build_room_block(&state, &mut rt, None);
    let directions: Vec<&str> = room.exits.iter().map(|e| e.direction.as_str()).collect();
    assert_eq!(directions, ["east", "up"], "one exit per destination name");
    // The hidden container is left out; its contents and the nameless
    // object (listed by id) stay.
    let objects: Vec<(&str, &str)> = room
        .objects
        .iter()
        .map(|o| (o.id.as_str(), o.name.as_str()))
        .collect();
    assert_eq!(objects, [("@sack", "a sack"), ("@nameless", "@nameless")]);
    assert_eq!(room.inventory.len(), 1);
    assert_eq!(room.image, None, "the kitchen is not in this world");
}

// --- results to blocks (parse-only) ----------------------------------------------------------

/// A lab with a character that has art and one that does not.
fn tiny_runtime() -> Runtime {
    let world = grue::load_sources(&[(
        "lab.grue",
        "(world :name \"Lab\" :player @me)
         (room @room :description \"Lab\" :rdesc \"A dim lab.\" :properties (:lit true))
         (object @me :location @room)
         (object @hacker :description \"hacker\" :location @room :rdesc \"A wiry hacker.\")
         (object @idol :description \"idol\" :location @room :rdesc \"A jade idol.\")
         (object @guy :description \"guy\" :location @room)",
    )])
    .unwrap();
    Runtime::new(Rc::new(Game::new(world).unwrap())).unwrap()
}

fn success() -> ActionResult {
    ActionResult::new(OutcomeKind::Success)
}

fn with_reason(reason: &str) -> ActionResult {
    ActionResult {
        reason: Some(reason.to_owned()),
        ..success()
    }
}

fn line(kind: &'static str, entity: Option<&str>, text: &str) -> OutputLine {
    OutputLine {
        kind,
        entity: entity.map(str::to_owned),
        text: text.to_owned(),
    }
}

fn with_context(pairs: &[(&str, &str)]) -> ActionResult {
    ActionResult {
        context: pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), Value::str(v)))
            .collect(),
        ..success()
    }
}

fn texts(blocks: &[ContentBlock]) -> Vec<&str> {
    blocks.iter().filter_map(ContentBlock::text).collect()
}

fn blocks(rt: &Runtime, steps: &[Step<'_>], focus: Option<&str>) -> Vec<ContentBlock> {
    blocks_from_results(steps, rt.names(), focus)
}

/// The focus entity of `(do TARGET :verb)` in the tiny lab, with art files
/// found in `game_dir` (`None`: assumed present).
fn focus_of(verb: &str, target: &str, game_dir: Option<&std::path::Path>) -> Option<String> {
    let mut rt = tiny_runtime();
    let state = game_state(&mut rt).unwrap();
    focus_entity_for(verb, Some(target), &state, &mut rt, game_dir)
}

#[test]
fn examine_renderable_entity_becomes_focus() {
    let rt = tiny_runtime();
    let focus = focus_of("examine", "@hacker", None);
    assert_eq!(focus.as_deref(), Some("@hacker"));
    let result = with_reason("A wiry figure hunched over a terminal.");
    let out = blocks(&rt, &[Step::from_do(&result)], focus.as_deref());
    assert_eq!(
        out,
        [ContentBlock::Focus {
            text: "A wiry figure hunched over a terminal.".into(),
            entity: Some("@hacker".into()),
            deploy: Some(Deploy::Feature),
            intent: Intent::default(),
        }]
    );
}

#[test]
fn examine_entity_without_art_on_disk_stays_narrate() {
    // Declares art, but no image file exists in the game directory.
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(focus_of("examine", "@hacker", Some(dir.path())), None);
    // With the file there, it is art.
    std::fs::create_dir(dir.path().join("assets")).unwrap();
    std::fs::write(dir.path().join("assets/hacker.png"), b"").unwrap();
    assert_eq!(
        focus_of("examine", "@hacker", Some(dir.path())).as_deref(),
        Some("@hacker")
    );
    // A thing with no :render or :rdesc has none either way.
    assert_eq!(focus_of("examine", "@guy", None), None);
    let rt = tiny_runtime();
    let result = with_reason("Just a guy.");
    let out = blocks(&rt, &[Step::from_do(&result)], None);
    assert_eq!(out, [ContentBlock::narrate("Just a guy.")]);
}

#[test]
fn non_examine_verb_stays_narrate() {
    assert_eq!(focus_of("take", "@hacker", None), None);
    // Examine verbs are matched in any case.
    assert_eq!(focus_of("X", "@hacker", None).as_deref(), Some("@hacker"));
}

#[test]
fn room_and_non_entity_targets_are_not_focused() {
    assert_eq!(focus_of("look", "@room", None), None);
    assert_eq!(focus_of("examine", "hacker", None), None);
}

#[test]
fn say_output_becomes_speak() {
    let rt = tiny_runtime();
    let result = ActionResult {
        output: vec![line("say", Some("@hacker"), "It opens every door.")],
        ..success()
    };
    let out = blocks(&rt, &[Step::from_do(&result)], None);
    assert_eq!(
        out,
        [ContentBlock::speak("@hacker", "It opens every door.")]
    );
    // A speaker the game did not name is `unknown`.
    let anon = ActionResult {
        output: vec![line("say", None, "Hm.")],
        ..success()
    };
    let out = blocks(&rt, &[Step::from_do(&anon)], None);
    assert_eq!(out, [ContentBlock::speak("unknown", "Hm.")]);
}

#[test]
fn blocked_message_is_relayed_not_fabricated() {
    let rt = tiny_runtime();
    let result = ActionResult::blocked(
        "unknown",
        vec![(
            "message".to_owned(),
            Value::str("It would help if you turned on the computer first."),
        )],
    );
    let out = blocks(&rt, &[Step::from_do(&result)], None);
    assert_eq!(
        out,
        [ContentBlock::narrate(
            "It would help if you turned on the computer first."
        )]
    );
}

#[test]
fn blocked_without_a_message_gets_the_reason_default() {
    let rt = tiny_runtime();
    let cases = [
        ("not-here", "You can't see any such thing."),
        ("no-exit", "You can't go that way."),
        ("locked", "It's locked."),
        ("odd-reason", "Blocked: odd-reason"),
    ];
    for (reason, message) in cases {
        let result = ActionResult::blocked(reason, vec![]);
        assert_eq!(
            blocks(&rt, &[Step::from_go(&result)], None),
            [ContentBlock::narrate(message)]
        );
    }
}

#[test]
fn error_is_surfaced_as_error_block() {
    // Engine errors are loud and unmissable, not relayed as prose
    // (gnusto-160b).
    let rt = tiny_runtime();
    let out = blocks(&rt, &[Step::Failed("boom".into())], None);
    assert_eq!(
        out,
        [ContentBlock::system("[game error] boom", Level::Error)]
    );
    let out = blocks(&rt, &[Step::Failed(String::new())], None);
    assert_eq!(
        out,
        [ContentBlock::system(
            "[game error] internal error",
            Level::Error
        )]
    );
}

#[test]
fn errored_event_is_surfaced() {
    // A fired event that threw surfaces as an error block instead of
    // silently producing nothing (gnusto-160b).
    let rt = tiny_runtime();
    let event = ActionResult::error(ErrorKind::BadEffect, "undeclared property write");
    let out = blocks(&rt, &[Step::event(&event)], None);
    assert_eq!(
        out,
        [ContentBlock::system(
            "[game error] undeclared property write",
            Level::Error
        )]
    );
}

#[test]
fn an_unfollowed_redirect_or_error_action_fails() {
    let rt = tiny_runtime();
    let errored = ActionResult::error(ErrorKind::BadEffect, "bad");
    assert!(matches!(Step::from_do(&errored), Step::Failed(m) if m == "bad"));
    let redirect = ActionResult::new(OutcomeKind::Redirect);
    assert!(matches!(Step::from_do(&redirect), Step::Failed(m) if m == "redirect"));
    // A `go` that is a default fails with its reason.
    let default = ActionResult {
        reason: Some("no-handler".into()),
        ..ActionResult::new(OutcomeKind::Default)
    };
    assert!(matches!(Step::from_go(&default), Step::Failed(m) if m == "no-handler"));
    assert!(matches!(Step::from_do(&default), Step::Result(_)));
    let out = blocks(&rt, &[Step::from_do(&redirect)], None);
    assert_eq!(out[0].type_name(), "system");
}

#[test]
fn focus_applied_once_across_prose() {
    // Only the first descriptive prose block surfaces the art.
    let rt = tiny_runtime();
    let result = ActionResult {
        output: vec![
            line("narrate", None, "A jade idol."),
            line("narrate", None, "It hums."),
        ],
        reason: Some("Its eyes seem to follow you.".into()),
        ..success()
    };
    let out = blocks(&rt, &[Step::from_do(&result)], Some("@idol"));
    assert!(matches!(out[0], ContentBlock::Focus { .. }));
    assert!(
        out[1..]
            .iter()
            .all(|b| matches!(b, ContentBlock::Narrate { .. }))
    );
    assert_eq!(
        out.iter()
            .filter(|b| matches!(b, ContentBlock::Focus { .. }))
            .count(),
        1
    );
}

#[test]
fn no_action_context_all_narrate() {
    // With no action (an event), prose stays plain narrate.
    let rt = tiny_runtime();
    let result = with_reason("Something stirs.");
    let out = blocks(&rt, &[Step::event(&result)], None);
    assert_eq!(out, [ContentBlock::narrate("Something stirs.")]);
}

#[test]
fn multi_result_renders_every_text_in_order() {
    // The compulsion bug: an action message AND a following event's
    // description must both render, in order.
    let rt = tiny_runtime();
    let click = with_context(&[("message", "You touch the MORE box, and a new page appears.")]);
    let page = ActionResult {
        context: vec![
            ("page".to_owned(), Value::Int(1)),
            (
                "description".to_owned(),
                Value::str("Olde English gibberish."),
            ),
        ],
        ..success()
    };
    let out = blocks(&rt, &[Step::from_do(&click), Step::event(&page)], None);
    assert_eq!(
        texts(&out),
        [
            "You touch the MORE box, and a new page appears.",
            "Olde English gibberish."
        ]
    );
}

#[test]
fn blocked_event_reason_sentinel_not_leaked() {
    // A blocked event (the grue death) arrives with the placeholder reason
    // `unknown`; only its context description renders (gnusto-0bf7.8).
    let rt = tiny_runtime();
    let mut grue_death = ActionResult::blocked(
        "unknown",
        vec![
            ("death".to_owned(), Value::Bool(true)),
            (
                "description".to_owned(),
                Value::str("Oh, no! You have walked into the slavering fangs of a lurking grue!"),
            ),
        ],
    );
    grue_death.event_name = Some("grue".into());
    let out = blocks(&rt, &[Step::event(&grue_death)], None);
    assert_eq!(
        texts(&out),
        ["Oh, no! You have walked into the slavering fangs of a lurking grue!"]
    );
}

#[test]
fn context_text_keys_render_in_canonical_order() {
    // `transition` is listed before `message` in the context; `message` renders first.
    let rt = tiny_runtime();
    let result = with_context(&[
        ("transition", "You faint..."),
        ("message", "The photo moves."),
    ]);
    let out = blocks(&rt, &[Step::from_do(&result)], None);
    assert_eq!(texts(&out), ["The photo moves.", "You faint..."]);
}

#[test]
fn hint_context_renders() {
    let rt = tiny_runtime();
    let result = with_context(&[("hint", "I could stand a little snack, though.")]);
    let out = blocks(&rt, &[Step::from_do(&result)], None);
    assert_eq!(texts(&out), ["I could stand a little snack, though."]);
}

#[test]
fn a_repeated_context_key_keeps_its_last_value() {
    let rt = tiny_runtime();
    let result = with_context(&[("message", "first"), ("message", "second")]);
    let out = blocks(&rt, &[Step::from_do(&result)], None);
    assert_eq!(texts(&out), ["second"]);
}

#[test]
fn output_effects_map_to_their_blocks() {
    let rt = tiny_runtime();
    let result = ActionResult {
        output: vec![
            line("say", Some("@hacker"), "Hey."),
            line("focus", Some("@idol"), "A jade idol."),
            line("reveal", Some("@key"), "A key glints."),
            line("splash", Some("@photo"), "A mouth."),
            line("sfx", None, "KRA-KOOM"),
            line("emphasize", None, "The walls close in."),
            line("narrate", None, "Plain prose."),
            line("narrate", None, ""),
        ],
        ..success()
    };
    let out = blocks(&rt, &[Step::from_do(&result)], None);
    let types: Vec<&str> = out.iter().map(ContentBlock::type_name).collect();
    assert_eq!(
        types,
        [
            "speak", "focus", "reveal", "splash", "sfx", "narrate", "narrate"
        ]
    );
    assert!(matches!(&out[1], ContentBlock::Focus { entity, deploy, .. }
        if entity.as_deref() == Some("@idol") && *deploy == Some(Deploy::Feature)));
    assert!(
        matches!(&out[2], ContentBlock::Reveal { entity, deploy, .. }
        if entity.as_deref() == Some("@key") && deploy.is_none())
    );
    assert!(matches!(&out[3], ContentBlock::Splash { entity, .. }
        if entity.as_deref() == Some("@photo")));
    assert_eq!(out[5].intent().unwrap().beat, Some(Beat::Emphasis));
    assert_eq!(out[6].intent().unwrap().beat, None);
}

// --- what the LLM is told ----------------------------------------------------------------

#[test]
fn result_text_marks_blocked_and_error_and_defaults_to_done() {
    let rt = tiny_runtime();
    let names = rt.names();
    assert_eq!(result_text(&[], names), "Done.");

    let ok = with_reason("Taken.");
    assert_eq!(result_text(&[Step::from_do(&ok)], names), "Taken.");

    let blocked = ActionResult::blocked("locked", vec![]);
    assert_eq!(
        result_text(&[Step::from_do(&blocked)], names),
        "It's locked. (blocked)"
    );
    let silent = ActionResult::blocked("locked", vec![("message".into(), Value::str(""))]);
    assert_eq!(
        result_text(&[Step::from_do(&silent)], names),
        "(action blocked)"
    );

    assert_eq!(
        result_text(&[Step::Failed("bad".into())], names),
        "[game error] bad (error)"
    );
    // A blocked action's events still add their text after its message.
    let event = with_context(&[("description", "A bell tolls.")]);
    assert_eq!(
        result_text(&[Step::from_do(&blocked), Step::event(&event)], names),
        "It's locked. A bell tolls. (blocked)"
    );
}
