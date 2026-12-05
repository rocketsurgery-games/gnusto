//! Ports of `src/gnusto/test_knowledge.py`: observing turns, the queries, and
//! persistence.

use gnusto::{
    ContentBlock, ExitInfo, GameState, Intent, KnowledgeGraph, NodeKind, ObjectInfo,
    extract_entity_ids,
};

fn state(room: &str, name: &str, description: &str) -> GameState {
    GameState {
        room: room.to_owned(),
        room_name: name.to_owned(),
        room_description: description.to_owned(),
        ..GameState::default()
    }
}

fn office() -> GameState {
    state("@office", "The Office", "A cluttered office.")
}

fn to_hallway() -> Vec<ExitInfo> {
    vec![ExitInfo::new("north", "@hallway", "Hallway")]
}

fn observe(kg: &mut KnowledgeGraph, state: &GameState, command: Option<&str>) {
    kg.observe_turn(state, command, &[], &[], &[]);
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn focus(text: &str, entity: &str) -> ContentBlock {
    ContentBlock::Focus {
        text: text.into(),
        entity: Some(entity.into()),
        deploy: None,
        intent: Intent::default(),
    }
}

// --- observe_turn --------------------------------------------------------------------

#[test]
fn initial_state_creates_room_node() {
    let mut kg = KnowledgeGraph::new();
    observe(&mut kg, &office(), None);
    let node = &kg.nodes["@office"];
    assert_eq!(node.kind, NodeKind::Room);
    assert_eq!(node.name, "The Office");
    assert_eq!(node.visit_count, 1);
    assert_eq!(kg.turn_count, 1);
}

#[test]
fn same_room_does_not_increment_visit() {
    let mut kg = KnowledgeGraph::new();
    observe(&mut kg, &office(), None);
    observe(&mut kg, &office(), Some("look"));
    assert_eq!(kg.nodes["@office"].visit_count, 1);
    assert_eq!(kg.turn_count, 2);
}

#[test]
fn room_reentry_increments_visit() {
    let mut kg = KnowledgeGraph::new();
    let hallway = state("@hallway", "Hallway", "");
    observe(&mut kg, &office(), None);
    observe(&mut kg, &hallway, Some("go north"));
    observe(&mut kg, &office(), Some("go south"));
    assert_eq!(kg.nodes["@office"].visit_count, 2);
    assert_eq!(kg.nodes["@hallway"].visit_count, 1);
}

#[test]
fn exit_edges_are_created_once() {
    let mut kg = KnowledgeGraph::new();
    let s = GameState {
        exits: to_hallway(),
        ..office()
    };
    observe(&mut kg, &s, None);
    observe(&mut kg, &s, Some("look"));
    let exits: Vec<_> = kg.edges.iter().filter(|e| e.relation == "exit").collect();
    assert_eq!(exits.len(), 1, "not duplicated");
    assert_eq!(exits[0].source, "@office");
    assert_eq!(exits[0].target, "@hallway");
    assert_eq!(exits[0].detail, "north");
}

#[test]
fn unseen_destination_gets_stub_node() {
    let mut kg = KnowledgeGraph::new();
    let s = GameState {
        exits: to_hallway(),
        ..office()
    };
    observe(&mut kg, &s, None);
    let stub = &kg.nodes["@hallway"];
    assert_eq!(stub.kind, NodeKind::Room);
    assert_eq!(stub.visit_count, 0);
    assert_eq!(stub.description, "");
}

#[test]
fn visible_objects_and_inventory_are_observed() {
    let mut kg = KnowledgeGraph::new();
    let s = GameState {
        visible_objects: vec![ObjectInfo::new("@lantern", "a brass lantern")],
        inventory: vec![ObjectInfo::new("@key", "a brass key")],
        ..office()
    };
    observe(&mut kg, &s, None);
    assert_eq!(kg.nodes["@lantern"].kind, NodeKind::Entity);
    assert_eq!(
        kg.nodes["@lantern"].last_known_location.as_deref(),
        Some("@office")
    );
    assert_eq!(
        kg.nodes["@key"].last_known_location.as_deref(),
        Some("@player")
    );
}

#[test]
fn contents_are_located_in_their_container() {
    let mut kg = KnowledgeGraph::new();
    let sack = ObjectInfo {
        contents: vec![ObjectInfo::new("@coin", "a coin")],
        ..ObjectInfo::new("@sack", "a sack")
    };
    observe(
        &mut kg,
        &GameState {
            visible_objects: vec![sack],
            ..office()
        },
        None,
    );
    assert_eq!(
        kg.nodes["@coin"].last_known_location.as_deref(),
        Some("@sack")
    );
}

#[test]
fn command_creates_event() {
    let mut kg = KnowledgeGraph::new();
    kg.observe_turn(&office(), Some("look around"), &[], &[], &[]);
    assert_eq!(kg.events.len(), 1);
    assert_eq!(kg.events[0].text, "look around");
    assert_eq!(kg.events[0].room, "@office");
}

#[test]
fn action_results_create_events() {
    let mut kg = KnowledgeGraph::new();
    kg.observe_turn(
        &office(),
        Some("take the key"),
        &strings(&["take @key"]),
        &strings(&["Taken."]),
        &[],
    );
    // The command event and the result event.
    let result_events: Vec<_> = kg
        .events
        .iter()
        .filter(|e| e.text.contains("take @key"))
        .collect();
    assert_eq!(result_events.len(), 1);
    assert_eq!(result_events[0].text, "take @key: Taken.");
    assert!(result_events[0].entities.contains(&"@key".to_owned()));
    // The command's entities include the actions' (the command names none).
    assert_eq!(kg.events[0].entities, ["@key"]);
}

#[test]
fn done_and_empty_results_make_no_event() {
    let mut kg = KnowledgeGraph::new();
    kg.observe_turn(
        &office(),
        None,
        &strings(&["wait", "look"]),
        &strings(&["Done.", ""]),
        &[],
    );
    assert!(kg.events.is_empty());
}

#[test]
fn speak_blocks_add_observations() {
    let mut kg = KnowledgeGraph::new();
    let s = GameState {
        visible_objects: vec![ObjectInfo::new("@hacker", "a scruffy hacker")],
        ..office()
    };
    let blocks = [ContentBlock::Speak {
        text: "The password is swordfish.".into(),
        speaker: "@hacker".into(),
        manner: Some("whispering".into()),
        intent: Intent::default(),
    }];
    kg.observe_turn(&s, Some("talk to hacker"), &[], &[], &blocks);
    let obs = &kg.nodes["@hacker"].observations;
    assert_eq!(
        obs,
        &["Turn 0: said (whispering) \"The password is swordfish.\""]
    );
}

#[test]
fn an_unmet_speaker_gets_a_stub_node() {
    let mut kg = KnowledgeGraph::new();
    let blocks = [ContentBlock::Speak {
        text: "Boo".into(),
        speaker: "@ghost".into(),
        manner: Some("moaning".into()),
        intent: Intent::default(),
    }];
    kg.observe_turn(&office(), None, &[], &[], &blocks);
    let ghost = &kg.nodes["@ghost"];
    assert_eq!(ghost.kind, NodeKind::Entity);
    assert_eq!(ghost.name, "@ghost");
    assert_eq!(ghost.observations, ["Turn 0: said \"Boo\""]);
}

#[test]
fn reveal_blocks_create_events() {
    let mut kg = KnowledgeGraph::new();
    let s = GameState {
        visible_objects: vec![ObjectInfo::new("@safe", "a wall safe")],
        ..office()
    };
    let blocks = [ContentBlock::Reveal {
        text: "Behind the painting, you notice a wall safe.".into(),
        entity: Some("@safe".into()),
        deploy: None,
        intent: Intent::default(),
    }];
    kg.observe_turn(&s, Some("look behind painting"), &[], &[], &blocks);
    let events: Vec<_> = kg
        .events
        .iter()
        .filter(|e| e.text.contains("[reveal]"))
        .collect();
    assert_eq!(events.len(), 1);
    assert!(events[0].entities.contains(&"@safe".to_owned()));
    assert_eq!(kg.nodes["@safe"].observations.len(), 1);
}

#[test]
fn focus_blocks_add_observations_and_events() {
    let mut kg = KnowledgeGraph::new();
    let s = GameState {
        visible_objects: vec![ObjectInfo::new("@lantern", "a brass lantern")],
        ..office()
    };
    let blocks = [focus(
        "The lantern has an inscription: FIAT LUX. See @lens and @lens.",
        "@lantern",
    )];
    kg.observe_turn(&s, Some("examine lantern"), &[], &[], &blocks);
    assert!(kg.nodes["@lantern"].observations[0].contains("FIAT LUX"));
    let events: Vec<_> = kg
        .events
        .iter()
        .filter(|e| e.text.contains("[focus]"))
        .collect();
    assert_eq!(events.len(), 1);
    // The block's entity first, then those its text names, without repeats.
    assert_eq!(events[0].entities, ["@lantern", "@lens"]);
}

// --- queries -------------------------------------------------------------------------------

/// A small graph: an office with a lantern, picked up and carried to a hallway.
fn explored() -> KnowledgeGraph {
    let mut kg = KnowledgeGraph::new();
    let lantern = || ObjectInfo::new("@lantern", "a brass lantern");

    observe(
        &mut kg,
        &GameState {
            exits: to_hallway(),
            visible_objects: vec![lantern()],
            ..office()
        },
        None,
    );
    kg.observe_turn(
        &GameState {
            exits: to_hallway(),
            inventory: vec![lantern()],
            ..office()
        },
        Some("take the lantern"),
        &strings(&["take @lantern"]),
        &strings(&["Taken."]),
        &[ContentBlock::narrate("You pick up the brass lantern.")],
    );
    kg.observe_turn(
        &GameState {
            exits: vec![
                ExitInfo::new("south", "@office", "The Office"),
                ExitInfo::new("east", "@lab", "The Lab"),
            ],
            inventory: vec![lantern()],
            ..state("@hallway", "Hallway", "A long dark hallway.")
        },
        Some("go north"),
        &strings(&["go north"]),
        &strings(&["Done."]),
        &[],
    );
    kg
}

#[test]
fn recall_room() {
    let result = explored().recall("@office");
    assert!(result.contains("The Office"));
    assert!(result.to_lowercase().contains("visited"));
    assert!(result.contains("north"));
    assert_eq!(
        result,
        "## The Office (@office)\nA cluttered office.\n\nVisited 1 time(s).\n\
         First seen: turn 0. Last seen: turn 1.\nKnown exits: north -> Hallway"
    );
}

#[test]
fn recall_entity() {
    let result = explored().recall("@lantern");
    assert!(result.contains("brass lantern"));
    assert!(result.to_lowercase().contains("inventory"));
    assert!(result.contains("Last seen: in your inventory (turn 2)."));
    assert!(result.contains("First seen: turn 0."));
    assert!(result.contains("### Related events"));
}

#[test]
fn recall_unknown() {
    let result = explored().recall("@unknown");
    assert_eq!(result, "You don't recall anything about @unknown.");
}

#[test]
fn recall_shows_only_the_last_ten_related_events() {
    let mut kg = KnowledgeGraph::new();
    for i in 0..15 {
        kg.observe_turn(&office(), Some(&format!("poke @thing {i}")), &[], &[], &[]);
    }
    kg.observe_turn(
        &GameState {
            visible_objects: vec![ObjectInfo::new("@thing", "a thing")],
            ..office()
        },
        None,
        &[],
        &[],
        &[],
    );
    let result = kg.recall("@thing");
    assert_eq!(result.matches("- Turn ").count(), 10);
    assert!(result.contains("poke @thing 14"));
    assert!(!result.contains("poke @thing 4"), "only the last ten");
}

#[test]
fn entities_summary() {
    let result = explored().entities_summary();
    assert_eq!(
        result,
        "## Known Entities\n- **a brass lantern** (@lantern) — in your inventory (turn 2)"
    );
    assert_eq!(
        KnowledgeGraph::new().entities_summary(),
        "No entities encountered yet."
    );
}

#[test]
fn entities_are_listed_most_recently_seen_first() {
    let mut kg = KnowledgeGraph::new();
    let s = |ids: &[&str]| GameState {
        visible_objects: ids.iter().map(|i| ObjectInfo::new(i, i)).collect(),
        ..office()
    };
    observe(&mut kg, &s(&["@a", "@b"]), None);
    observe(&mut kg, &s(&["@b"]), Some("look"));
    let summary = kg.entities_summary();
    let b = summary.find("(@b)").unwrap();
    let a = summary.find("(@a)").unwrap();
    assert!(b < a, "{summary}");
}

#[test]
fn map_summary() {
    let result = explored().map_summary();
    assert!(result.contains("The Office"));
    assert!(result.contains("Hallway"));
    assert!(result.contains("The Lab"));
    assert!(result.contains("not yet visited"));
    assert_eq!(
        result,
        "## Explored Map\n\
         - **The Office** (visited 1x) — north -> Hallway\n\
         - **Hallway** (visited 1x) — south -> The Office, east -> The Lab\n\
         - **The Lab** (not yet visited)"
    );
    assert_eq!(
        KnowledgeGraph::new().map_summary(),
        "You haven't explored anywhere yet."
    );
}

#[test]
fn history_all() {
    let result = explored().history(None, None, 20);
    assert!(result.contains("Recent History"));
    assert!(result.to_lowercase().contains("lantern"));
    assert_eq!(
        result,
        "## Recent History\n\
         - Turn 1 (The Office): take the lantern\n\
         - Turn 1 (The Office): take @lantern: Taken.\n\
         - Turn 2 (Hallway): go north"
    );
}

#[test]
fn history_is_limited_to_the_last_n() {
    let result = explored().history(None, None, 1);
    assert_eq!(result, "## Recent History\n- Turn 2 (Hallway): go north");
}

#[test]
fn history_by_room_and_entity() {
    let kg = explored();
    let by_room = kg.history(None, Some("@office"), 20);
    assert!(by_room.starts_with("## History: The Office"));
    assert!(!by_room.contains("go north"));
    let by_entity = kg.history(Some("@lantern"), None, 20);
    assert!(by_entity.starts_with("## History: a brass lantern"));
    assert!(by_entity.contains("take @lantern: Taken."));
    assert_eq!(
        kg.history(None, Some("@lab"), 20),
        "No events recorded for @lab."
    );
    assert_eq!(
        KnowledgeGraph::new().history(None, None, 20),
        "No events recorded for this game."
    );
}

#[test]
fn history_falls_back_to_recall() {
    // When no event mentions an entity, history returns its recall data.
    let mut kg = KnowledgeGraph::new();
    let s = GameState {
        visible_objects: vec![ObjectInfo::new("@gem", "a glowing gem")],
        ..office()
    };
    observe(&mut kg, &s, None);
    kg.nodes
        .get_mut("@gem")
        .unwrap()
        .observations
        .push("Turn 0: It pulses with inner light.".to_owned());
    let result = kg.history(Some("@gem"), None, 20);
    assert!(result.contains("glowing gem"));
    assert!(result.contains("pulses with inner light"));
}

#[test]
fn search() {
    let kg = explored();
    let result = kg.search("lantern");
    assert!(result.contains("brass lantern"));
    assert_eq!(
        result,
        "## Search: lantern\n\
         - **a brass lantern** (@lantern) (last at your inventory)\n\
         - Turn 1 (The Office): take the lantern\n\
         - Turn 1 (The Office): take @lantern: Taken."
    );
    assert!(kg.search("xyzzy").contains("No matches"));
    assert_eq!(kg.search("xyzzy"), "No matches for 'xyzzy'.");
    // Rooms say whether they were visited; matching is case-insensitive.
    let rooms = kg.search("LAB");
    assert!(
        rooms.contains("- **The Lab** (@lab) (not visited)"),
        "{rooms}"
    );
}

// --- persistence ---------------------------------------------------------------------------------

#[test]
fn json_roundtrip() {
    let mut kg = KnowledgeGraph::new();
    let s = GameState {
        exits: to_hallway(),
        visible_objects: vec![ObjectInfo::new("@lantern", "a brass lantern")],
        inventory: vec![ObjectInfo::new("@key", "a brass key")],
        ..office()
    };
    let blocks = [ContentBlock::speak("@lantern", "I glow!")];
    kg.observe_turn(&s, Some("talk to lantern"), &[], &[], &blocks);

    let back = KnowledgeGraph::from_json(&kg.to_json()).unwrap();
    assert_eq!(back, kg);
    assert_eq!(back.turn_count, kg.turn_count);
    assert_eq!(
        back.nodes["@lantern"].observations,
        kg.nodes["@lantern"].observations
    );
    assert_eq!(
        back.nodes["@key"].last_known_location.as_deref(),
        Some("@player")
    );
    assert_eq!(back.edges[0].source, "@office");
    assert_eq!(back.edges[0].detail, "north");
    // Node order survives (it decides tie order in the summaries).
    assert_eq!(
        back.nodes.keys().collect::<Vec<_>>(),
        kg.nodes.keys().collect::<Vec<_>>()
    );
    // A restored graph knows where the player is: no spurious re-entry.
    let mut back = back;
    observe(&mut back, &s, Some("look"));
    assert_eq!(back.nodes["@office"].visit_count, 1);
}

#[test]
fn save_and_load_beside_the_game_save() {
    let root = tempfile::tempdir().unwrap();
    let kg = explored();
    let path = kg.save(root.path(), "Mini", "my slot!").unwrap();
    assert_eq!(path, root.path().join("Mini/myslot.knowledge.json"));
    assert_eq!(
        KnowledgeGraph::load(root.path(), "Mini", "my slot!").unwrap(),
        kg
    );
    // No file: an empty graph.
    assert_eq!(
        KnowledgeGraph::load(root.path(), "Mini", "other").unwrap(),
        KnowledgeGraph::new()
    );
    // A file that is not a graph is an error, not an empty graph.
    std::fs::write(root.path().join("Mini/bad.knowledge.json"), "[]").unwrap();
    assert!(KnowledgeGraph::load(root.path(), "Mini", "bad").is_err());
    // An unnamed slot is `default`, as for saves.
    assert!(
        KnowledgeGraph::path(root.path(), "Mini", "!!")
            .unwrap()
            .ends_with("default.knowledge.json")
    );
}

// --- utility -------------------------------------------------------------------------------------------

#[test]
fn extract_entity_ids_cases() {
    assert_eq!(extract_entity_ids("take @key"), ["@key"]);
    assert_eq!(
        extract_entity_ids("give @key to @hacker"),
        ["@key", "@hacker"]
    );
    assert!(extract_entity_ids("look around").is_empty());
    assert_eq!(
        extract_entity_ids("examine @brass-lantern"),
        ["@brass-lantern"]
    );
    assert_eq!(
        extract_entity_ids("mail me@home and @ alone @_x1,@y"),
        ["@home", "@_x1", "@y"]
    );
    assert!(extract_entity_ids("@").is_empty());
}
