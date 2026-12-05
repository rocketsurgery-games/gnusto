//! Ports of `tests/gnusto/test_state.py` and `src/gnusto/test_state.py`: the
//! context string, behavior formatting, and what the state extraction shows.

use std::rc::Rc;

use gnusto::{ExitInfo, GameState, ObjectInfo, RoomInfo, format_behavior, game_state};
use grue::{Game, Param, ParamType, Runtime};

fn basic(room: &str, name: &str, description: &str) -> GameState {
    GameState {
        room: room.to_owned(),
        room_name: name.to_owned(),
        room_description: description.to_owned(),
        ..GameState::default()
    }
}

fn runtime_of(sources: &[(&str, &str)]) -> Runtime {
    let world = grue::load_sources(sources).expect("world loads");
    Runtime::new(Rc::new(Game::new(world).expect("game compiles"))).expect("runtime")
}

/// Applies a setup effect, such as `(move @player @cs-2nd)`.
fn exec(rt: &mut Runtime, source: &str) {
    let built = rt.interp().eval_source(source).expect("evaluates");
    rt.apply_setup(&built).expect("applies");
}

fn ids(objects: &[ObjectInfo]) -> Vec<String> {
    objects
        .iter()
        .flat_map(|o| std::iter::once(o.id.clone()).chain(ids(&o.contents)))
        .collect()
}

// --- the dataclasses ------------------------------------------------------------

#[test]
fn basic_object_has_empty_defaults() {
    let obj = ObjectInfo::new("@lantern", "A brass lantern");
    assert_eq!(obj.id, "@lantern");
    assert_eq!(obj.description, "A brass lantern");
    assert_eq!(obj.ldesc, "");
    assert!(obj.behaviors.is_empty());
    assert!(obj.contents.is_empty());
    assert!(!obj.nodesc);
}

#[test]
fn nested_contents() {
    let key = ObjectInfo::new("@key", "A small key");
    let boxed = ObjectInfo {
        contents: vec![key],
        ..ObjectInfo::new("@box", "A wooden box")
    };
    let chest = ObjectInfo {
        contents: vec![boxed],
        ..ObjectInfo::new("@chest", "A chest")
    };
    assert_eq!(chest.contents[0].id, "@box");
    assert_eq!(chest.contents[0].contents[0].id, "@key");
}

#[test]
fn exit_via_is_optional() {
    let exit = ExitInfo::new("north", "@hallway", "Hallway");
    assert_eq!(exit.via, None);
    let door = ExitInfo {
        via: Some("an old wooden staircase".to_owned()),
        ..ExitInfo::new("up", "@second-floor", "Second Floor")
    };
    assert_eq!(door.via.as_deref(), Some("an old wooden staircase"));
}

#[test]
fn nearby_rooms_are_kept() {
    let state = GameState {
        nearby_rooms: vec![
            RoomInfo {
                id: "@north".into(),
                description: "North Room".into(),
            },
            RoomInfo {
                id: "@south".into(),
                description: "South Room".into(),
            },
        ],
        ..basic("@center", "Center", "The center.")
    };
    assert_eq!(state.nearby_rooms.len(), 2);
    assert_eq!(state.nearby_rooms[0].id, "@north");
}

// --- the context string ---------------------------------------------------------

#[test]
fn context_string_basic() {
    let context =
        basic("@kitchen", "Kitchen", "A cozy kitchen with a warm stove.").to_context_string();
    assert!(context.contains("## Current Location: @kitchen"));
    assert!(context.contains("A cozy kitchen with a warm stove."));
    assert!(context.contains("**Exits:** none"));
    assert!(context.contains("**Visible objects:** none"));
    assert!(context.contains("**Inventory:** empty"));
}

#[test]
fn context_string_is_laid_out_exactly() {
    let state = GameState {
        exits: vec![ExitInfo::new("north", "@a", "A")],
        visible_objects: vec![ObjectInfo {
            behaviors: vec!["take".into()],
            ..ObjectInfo::new("@lamp", "a lamp")
        }],
        ..basic("@r", "R", "A room.")
    };
    assert_eq!(
        state.to_context_string(),
        "## Current Location: @r\n\nA room.\n\n**Exits:** north -> A\n\n\
         **Visible objects:**\n- @lamp: a lamp [actions: take]\n\n**Inventory:** empty"
    );
}

#[test]
fn context_string_with_exits() {
    let state = GameState {
        exits: vec![
            ExitInfo::new("north", "@dining-room", "Dining Room"),
            ExitInfo::new("east", "@pantry", "Pantry"),
        ],
        ..basic("@kitchen", "Kitchen", "A kitchen.")
    };
    let context = state.to_context_string();
    assert!(context.contains("north -> Dining Room"));
    assert!(context.contains("east -> Pantry"));
    assert!(context.contains("**Exits:** north -> Dining Room, east -> Pantry"));
}

#[test]
fn context_string_with_via() {
    let state = GameState {
        exits: vec![ExitInfo {
            via: Some("the elevator doors".into()),
            ..ExitInfo::new("up", "@second-floor", "Second Floor")
        }],
        ..basic("@lobby", "Lobby", "A hotel lobby.")
    };
    assert!(
        state
            .to_context_string()
            .contains("up -> Second Floor (via the elevator doors)")
    );
}

#[test]
fn context_string_with_objects_and_inventory() {
    let state = GameState {
        visible_objects: vec![ObjectInfo {
            behaviors: vec!["take".into(), "light".into()],
            ..ObjectInfo::new("@lantern", "A brass lantern")
        }],
        inventory: vec![ObjectInfo {
            behaviors: vec!["drop".into()],
            ..ObjectInfo::new("@key", "A rusty key")
        }],
        ..basic("@cellar", "Cellar", "A dark cellar.")
    };
    let context = state.to_context_string();
    assert!(context.contains("**Visible objects:**"));
    assert!(context.contains("@lantern: A brass lantern [actions: take, light]"));
    assert!(context.contains("**Inventory:**"));
    assert!(context.contains("@key: A rusty key [actions: drop]"));
}

#[test]
fn context_string_nests_contents_and_marks_no_actions() {
    let coin = ObjectInfo {
        behaviors: vec!["take".into()],
        ..ObjectInfo::new("@coin", "A gold coin")
    };
    let bag = ObjectInfo {
        behaviors: vec!["take".into(), "open".into()],
        contents: vec![coin],
        ..ObjectInfo::new("@bag", "A leather bag")
    };
    let state = GameState {
        visible_objects: vec![bag, ObjectInfo::new("@rock", "a rock")],
        ..basic("@room", "Room", "A room.")
    };
    let context = state.to_context_string();
    assert!(context.contains(
        "- @bag: A leather bag [actions: take, open]\n  - @coin: A gold coin [actions: take]"
    ));
    assert!(context.contains("- @rock: a rock [actions: none]"));
}

#[test]
fn context_string_with_vehicle() {
    let state = GameState {
        vehicle: Some(("car".into(), "in".into())),
        ..basic("@highway", "Highway", "A dusty highway.")
    };
    assert!(state.to_context_string().contains("(You are in the car)"));
}

#[test]
fn context_string_with_known_entities() {
    let state = GameState {
        known_entities: vec![
            ObjectInfo::new("@students", "missing students"),
            ObjectInfo::new("@food", "food"),
        ],
        ..basic("@terminal-room", "Terminal Room", "A dark room.")
    };
    let context = state.to_context_string();
    assert!(context.contains("**Known references:**"));
    assert!(context.contains("- @students: missing students"));
    assert!(context.contains("- @food: food"));
}

#[test]
fn context_string_without_known_entities() {
    let context = basic("@kitchen", "Kitchen", "A kitchen.").to_context_string();
    assert!(!context.contains("Known references"));
}

// --- behavior formatting -----------------------------------------------------------

fn param(name: &str, ty: Option<ParamType>) -> Param {
    Param {
        name: name.to_owned(),
        ty,
    }
}

#[test]
fn format_behavior_cases() {
    assert_eq!(format_behavior("take", &[]), "take");
    // Untyped parameters default to entity.
    assert_eq!(
        format_behavior("give", &[param("recipient", None)]),
        "give <@recipient>"
    );
    assert_eq!(
        format_behavior("put", &[param("item", None), param("container", None)]),
        "put <@item> <@container>"
    );
    // Other types do not get the @.
    assert_eq!(
        format_behavior("set-timer", &[param("seconds", Some(ParamType::Number))]),
        "set-timer <seconds>"
    );
    assert_eq!(
        format_behavior(
            "trade",
            &[param("offer", Some(ParamType::Entity)), param("want", None)]
        ),
        "trade <@offer> <@want>"
    );
}

// --- extraction from a runtime ----------------------------------------------------------

fn lurking_horror() -> Runtime {
    let world = grue::load_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../games/lurkinghorror"
    ))
    .expect("the game loads");
    Runtime::new(Rc::new(Game::new(world).expect("compiles"))).expect("runtime")
}

fn visible_ids(rt: &mut Runtime) -> Vec<String> {
    ids(&game_state(rt).unwrap().visible_objects)
}

#[test]
fn room_visible_global_objects_appear() {
    // Objects in a room's :visible list appear even when they are at @global.
    let mut rt = lurking_horror();
    exec(&mut rt, "(move @player @cs-2nd)");
    let shown = visible_ids(&mut rt);
    assert!(shown.contains(&"@up-button".to_owned()));
    assert!(shown.contains(&"@down-button".to_owned()));
}

#[test]
fn room_visible_nodesc_objects_appear() {
    // The buttons are :nodesc and at @global; the room lists them.
    let mut rt = lurking_horror();
    exec(&mut rt, "(move @player @comp-center)");
    let shown = visible_ids(&mut rt);
    assert!(shown.contains(&"@up-button".to_owned()));
    assert!(shown.contains(&"@down-button".to_owned()));
}

#[test]
fn room_visible_varies_by_room() {
    let mut rt = lurking_horror();
    exec(&mut rt, "(move @player @cs-basement)");
    let shown = visible_ids(&mut rt);
    assert!(shown.contains(&"@up-button".to_owned()));
    assert!(!shown.contains(&"@down-button".to_owned()));

    exec(&mut rt, "(move @player @cs-3rd)");
    let shown = visible_ids(&mut rt);
    assert!(shown.contains(&"@down-button".to_owned()));
    assert!(!shown.contains(&"@up-button".to_owned()));
}

#[test]
fn regular_room_objects_still_appear() {
    let mut rt = lurking_horror();
    exec(&mut rt, "(move @player @cs-2nd)");
    assert!(visible_ids(&mut rt).contains(&"@elevator-door-2".to_owned()));
}

#[test]
fn nodesc_is_recorded_but_the_object_is_still_listed() {
    let mut rt = lurking_horror();
    exec(&mut rt, "(move @player @comp-center)");
    let state = game_state(&mut rt).unwrap();
    let button = state
        .visible_objects
        .iter()
        .find(|o| o.id == "@up-button")
        .expect("the up button");
    assert!(button.nodesc);
}

#[test]
fn player_is_not_listed_as_vehicle_contents() {
    // Riding a vehicle must not surface the player as a visible object
    // (gnusto-f16b).
    let mut rt = runtime_of(&[(
        "garage.grue",
        "(world :player @player)
         (room @garage :description \"A garage\" :properties (:lit true))
         (object @player :location @cart :properties (:person true))
         (object @cart :location @garage
           :properties (:vehicle true :container true :open true))
         (object @crate :location @garage :properties (:takeable true))",
    )]);
    let state = game_state(&mut rt).unwrap();
    let shown = ids(&state.visible_objects);
    assert!(!shown.contains(&"@player".to_owned()));
    assert!(shown.contains(&"@cart".to_owned()));
    assert_eq!(state.vehicle, Some(("@cart".to_owned(), "in".to_owned())));
}

#[test]
fn exits_skip_refusals_and_name_doors() {
    let mut rt = runtime_of(&[(
        "house.grue",
        "(world :player @me)
         (room @hall :description \"Hall\" :properties (:lit true)
           :exits ((north :to @attic :via @hatch)
                   (up :blocked \"Only Santa Claus climbs chimneys.\")
                   (east :to @attic)))
         (room @attic :description \"Attic\" :properties (:lit true))
         (object @me :location @hall)
         (object @hatch :description \"a trap hatch\" :location @hall)",
    )]);
    let state = game_state(&mut rt).unwrap();
    assert_eq!(state.exits.len(), 2, "the message-only exit is not listed");
    assert_eq!(state.exits[0].via.as_deref(), Some("a trap hatch"));
    assert_eq!(state.exits[1].via, None);
    // One nearby room for the two exits to the same place.
    assert_eq!(state.nearby_rooms.len(), 1);
    assert_eq!(state.nearby_rooms[0].description, "Attic");
    assert!(
        state
            .to_context_string()
            .contains("**Exits:** north -> Attic (via a trap hatch), east -> Attic")
    );
}

#[test]
fn known_entities_are_those_marked_known_and_not_in_sight() {
    let mut rt = runtime_of(&[(
        "known.grue",
        "(world :player @me)
         (room @lab :description \"Lab\" :properties (:lit true))
         (room @void :description \"Void\")
         (object @me :location @lab)
         (object @students :description \"missing students\" :location @void
           :properties (:known true))
         (object @here :description \"a thing\" :location @lab :properties (:known true))
         (object @unknown :description \"stranger\" :location @void)",
    )]);
    let state = game_state(&mut rt).unwrap();
    let known: Vec<&str> = state.known_entities.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(known, ["@students"]);
    assert!(
        state
            .to_context_string()
            .ends_with("**Known references:**\n- @students: missing students")
    );
}

#[test]
fn behaviors_list_the_object_and_default_verbs_sorted() {
    let mut rt = runtime_of(&[(
        "verbs.grue",
        "(world :player @me)
         (room @lab :description \"Lab\" :properties (:lit true))
         (object @me :location @lab)
         (default savor (fn () (success)))
         (object @gem :description \"a gem\" :location @lab
           :behaviors (
             :give (fn (?who) (success))
             :trade (fn (?a :entity ?n :number) (success))
             :on-enter (fn () (success))
             :describe (fn () (success))))",
    )]);
    let state = game_state(&mut rt).unwrap();
    let behaviors = &state.visible_objects[0].behaviors;
    for want in ["savor", "give <@?who>", "trade <@?a> <?n>"] {
        assert!(
            behaviors.iter().any(|b| b == want),
            "{want} in {behaviors:?}"
        );
    }
    // Internal behaviors are not actions, and the list is sorted.
    assert!(
        !behaviors
            .iter()
            .any(|b| b.starts_with("on-") || b.starts_with("describe"))
    );
    let mut sorted = behaviors.clone();
    sorted.sort();
    assert_eq!(&sorted, behaviors);
}
