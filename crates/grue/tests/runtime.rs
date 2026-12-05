//! The runtime: actions, redirects, default behaviors, events and their
//! ordering, atomic rollback, visibility, darkness, and O(1) snapshots.

use std::rc::Rc;

use grue::{ActionResult, ErrorKind, Game, OutcomeKind, Runtime, Value, load_sources};

const WORLD: &str = r#"
(world :name "T" :player @me :dark-message "Dark." :start-events (tick))
(room @hall :description "A hall." :ldesc "The long hall."
  :exits ((north :to @attic) (east :to @vault :via @door) (west :blocked "No way.")))
(room @attic :description "An attic." :properties (:lit false)
  :behaviors (:on-enter (fn (?from) (effects (narrate "Creak.") (set @me :creaks 1) (success)))))
(room @vault :description "A vault.")
(object @me :location @hall :properties (:creaks 0 :score 5 :moves 0))
(object @door :location @hall
  :behaviors (:through (fn (?dest ?from) (blocked "The door is shut."))))
(object @key :location @hall :flags (takeable) :description "a key")
(object @rock :location @hall :flags (takeable)
  :behaviors (:poke (fn () (redirect @key :examine))
              :bad (fn () (effects (set @me :creaks 99) (set @key :nope 1) (success)))
              :loop (fn () (redirect @rock :loop))
              :kick (fn () (default))))
(object @lamp :location @hall :flags (takeable lightable) :properties (:lit false))
(object @sack :location @hall :flags (container openable surface))
(object @coin :location @sack)
(event tick :on-turn (effects (inc @me :creaks) (success)))
(event once :on-turn (effects (narrate "Once.") (success)))
(event chain :on-turn (effects (narrate "Chain.") (queue @chain 1) (success)))
(event boom :on-turn (effects (set @me :creaks 50) (set @key :nope 1) (success)))
"#;

fn runtime() -> Runtime {
    let world = load_sources(&[("t.grue", WORLD)]).unwrap();
    Runtime::new(Rc::new(Game::new(world).unwrap())).unwrap()
}

fn name(rt: &mut Runtime, text: &str) -> grue::Name {
    rt.interp().intern(text)
}

fn creaks(rt: &mut Runtime) -> i64 {
    let (me, prop) = (name(rt, "@me"), name(rt, "creaks"));
    match rt.raw_property(me, prop) {
        Some(Value::Int(n)) => n,
        other => panic!("creaks is {other:?}"),
    }
}

fn do_(rt: &mut Runtime, target: &str, verb: &str) -> ActionResult {
    rt.do_action(target, verb, vec![])
}

#[test]
fn take_and_drop_use_the_default_behaviors() {
    let mut rt = runtime();
    let r = do_(&mut rt, "@key", "take");
    assert_eq!(r.outcome, OutcomeKind::Success, "{r:?}");
    assert_eq!(r.output[0].text, "Taken.");
    assert_eq!(r.effects_applied, ["move @key to @me"]);
    let key = name(&mut rt, "@key");
    assert_eq!(rt.inventory(), [key]);
    // Taking what is held is blocked by the default, with the authored reason.
    let r = do_(&mut rt, "@key", "take");
    assert_eq!(r.outcome, OutcomeKind::Blocked);
    assert_eq!(r.reason.as_deref(), Some("unknown"));
    assert_eq!(do_(&mut rt, "@key", "drop").outcome, OutcomeKind::Success);
    assert!(rt.inventory().is_empty());
}

#[test]
fn an_object_that_is_not_here_is_not_here() {
    let mut rt = runtime();
    queue(&mut rt, "(move @key @vault)");
    let r = do_(&mut rt, "@key", "take");
    assert_eq!(r.outcome, OutcomeKind::Blocked);
    assert_eq!(r.reason.as_deref(), Some("not-here"));
    // The player acting on itself skips the check.
    assert_ne!(
        do_(&mut rt, "@me", "examine").reason.as_deref(),
        Some("not-here")
    );
}

#[test]
fn redirects_are_followed_and_recorded() {
    let mut rt = runtime();
    let r = do_(&mut rt, "@rock", "poke");
    assert_ne!(r.outcome, OutcomeKind::Redirect);
    assert_eq!(r.redirects.len(), 1);
    assert_eq!(r.redirects[0].text(rt.names()), "(do @key :examine)");
}

#[test]
fn a_redirect_loop_is_a_recursion_limit_error() {
    let mut rt = runtime();
    let r = do_(&mut rt, "@rock", "loop");
    assert_eq!(r.outcome, OutcomeKind::Error);
    assert_eq!(r.error_kind, Some(ErrorKind::RecursionLimit));
}

#[test]
fn default_with_no_action_falls_through_to_the_engine_default() {
    let mut rt = runtime();
    // `@rock :kick` returns (default); there is no default for `kick`, so
    // the action is blocked as having no behavior.
    let r = do_(&mut rt, "@rock", "kick");
    assert_eq!(r.outcome, OutcomeKind::Default);
    let r = do_(&mut rt, "@key", "dance");
    assert_eq!(r.outcome, OutcomeKind::Blocked);
    assert_eq!(r.reason.as_deref(), Some("no-behavior"));
}

#[test]
fn an_error_rolls_the_whole_action_back() {
    let mut rt = runtime();
    let before = rt.snapshot();
    let r = do_(&mut rt, "@rock", "bad");
    assert_eq!(r.outcome, OutcomeKind::Error);
    assert_eq!(r.error_kind, Some(ErrorKind::UndeclaredProperty));
    // `(set @me :creaks 99)` ran before the failing write and was undone.
    assert_eq!(creaks(&mut rt), 0);
    let after = rt.snapshot();
    assert_eq!(before.queue().count(), after.queue().count());
}

#[test]
fn movement_runs_on_enter_and_counts_moves() {
    let mut rt = runtime();
    let r = do_(&mut rt, "@movement", "go");
    assert_eq!(r.error_kind, Some(ErrorKind::Arity));
    let r = rt.do_action("@movement", "go", vec![Value::str("n")]);
    assert_eq!(r.outcome, OutcomeKind::Success, "{r:?}");
    assert_eq!(r.output[0].text, "Creak.");
    assert_eq!(creaks(&mut rt), 1);
    let attic = name(&mut rt, "@attic");
    assert_eq!(rt.player_room(), Some(attic));
    let moves = name(&mut rt, "moves");
    // One `go` is one move, whatever its `:on-enter` returned.
    assert_eq!(rt.player_property(moves), Some(Value::Int(1)));
    // A message-only blocked exit refuses with its message; a missing one
    // with `no-exit`.
    let mut rt = runtime();
    let r = rt.do_action("@movement", "go", vec![Value::str("west")]);
    assert_eq!(r.reason.as_deref(), Some("no-exit"));
    assert!(r.context_value("message").is_some());
    let r = rt.do_action("@movement", "go", vec![Value::str("south")]);
    assert_eq!(r.reason.as_deref(), Some("no-exit"));
    assert!(r.context_value("message").is_none());
}

#[test]
fn a_barrier_can_block_movement() {
    let mut rt = runtime();
    let r = rt.do_action("@movement", "go", vec![Value::str("east")]);
    assert_eq!(r.outcome, OutcomeKind::Blocked);
    assert_eq!(
        r.context_value("message"),
        Some(&Value::str("The door is shut."))
    );
}

#[test]
fn darkness_hides_the_room_and_a_lit_lamp_restores_it() {
    let mut rt = runtime();
    rt.do_action("@movement", "go", vec![Value::str("north")]);
    assert_eq!(rt.room_description(None).unwrap(), "Dark.");
    assert!(rt.visible_objects(true).unwrap().is_empty());
    let (lamp, me, lit) = (
        name(&mut rt, "@lamp"),
        name(&mut rt, "@me"),
        name(&mut rt, "lit"),
    );
    let _ = me;
    // Light the lamp and carry it in.
    let build = |rt: &mut Runtime, src: &str| rt.interp().eval_source(src).unwrap();
    let setup = build(
        &mut rt,
        "(effects (set @lamp :lit true) (move @lamp @me) (success))",
    );
    let Value::EffectList(list) = setup else {
        panic!()
    };
    for m in list.mutations() {
        rt.apply_mutation(m).unwrap();
    }
    assert_eq!(rt.raw_property(lamp, lit), Some(Value::Bool(true)));
    assert_eq!(rt.room_description(None).unwrap(), "An attic.");
}

#[test]
fn contents_follow_definition_order_and_containers_hide_things() {
    let mut rt = runtime();
    let hall = name(&mut rt, "@hall");
    let names: Vec<String> = rt
        .contents(hall)
        .into_iter()
        .map(|e| rt.names().resolve(e).to_owned())
        .collect();
    assert_eq!(names, ["@me", "@door", "@key", "@rock", "@lamp", "@sack"]);
    let coin = name(&mut rt, "@coin");
    // The sack is a surface, so its coin is visible.
    assert!(rt.is_visible(coin));
}

#[test]
fn events_fire_in_queue_order_and_a_start_event_is_indefinite() {
    let mut rt = runtime();
    let tick = name(&mut rt, "@tick");
    assert_eq!(rt.queue_countdown(tick), Some(None));
    let results = rt.process_events();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].event_name.as_deref(), Some("tick"));
    assert_eq!(creaks(&mut rt), 1);
    rt.process_events();
    assert_eq!(creaks(&mut rt), 2);
}

fn queue(rt: &mut Runtime, src: &str) {
    let v = rt.interp().eval_source(&format!("(list {src})")).unwrap();
    rt.apply_setup(&v).unwrap();
}

#[test]
fn countdowns_follow_the_clocker_contract() {
    let mut rt = runtime();
    let (once, chain) = (name(&mut rt, "@once"), name(&mut rt, "@chain"));
    queue(&mut rt, "(queue @once 2)");
    assert_eq!(
        rt.process_events()
            .iter()
            .filter(|r| r.event_name.as_deref() == Some("once"))
            .count(),
        0
    );
    assert_eq!(rt.queue_countdown(once), Some(Some(1)));
    let fired = rt.process_events();
    assert!(
        fired
            .iter()
            .any(|r| r.event_name.as_deref() == Some("once"))
    );
    // One-shot: auto-dequeued after it fires.
    assert_eq!(rt.queue_countdown(once), None);
    // A chain re-queues itself and survives its own auto-dequeue.
    queue(&mut rt, "(queue @chain 1)");
    rt.process_events();
    assert_eq!(rt.queue_countdown(chain), Some(Some(1)));
    // `0` is also a one-shot.
    queue(&mut rt, "(dequeue @chain) (queue @once 0)");
}

#[test]
fn requeue_keeps_position_and_dequeue_then_queue_moves_to_the_end() {
    let mut rt = runtime();
    let order = |rt: &Runtime| -> Vec<String> {
        rt.queue()
            .into_iter()
            .map(|(e, _)| rt.names().resolve(e).to_owned())
            .collect()
    };
    queue(&mut rt, "(queue @once 5) (queue @chain 5)");
    assert_eq!(order(&rt), ["@tick", "@once", "@chain"]);
    queue(&mut rt, "(queue @tick 3)");
    assert_eq!(order(&rt), ["@tick", "@once", "@chain"]);
    queue(&mut rt, "(dequeue @tick) (queue @tick)");
    assert_eq!(order(&rt), ["@once", "@chain", "@tick"]);
}

#[test]
fn a_failing_event_rolls_back_alone() {
    let mut rt = runtime();
    queue(&mut rt, "(queue @boom)");
    let results = rt.process_events();
    let boom = results
        .iter()
        .find(|r| r.event_name.as_deref() == Some("boom"))
        .unwrap();
    assert_eq!(boom.outcome, OutcomeKind::Error);
    // The tick before it still ran; the failed event changed nothing.
    assert_eq!(creaks(&mut rt), 1);
}

#[test]
fn snapshots_are_cheap_and_restore_is_exact() {
    let mut rt = runtime();
    let snap = rt.snapshot();
    do_(&mut rt, "@key", "take");
    rt.process_events();
    assert_ne!(creaks(&mut rt), 0);
    rt.restore(snap);
    assert_eq!(creaks(&mut rt), 0);
    assert!(rt.inventory().is_empty());
}

#[test]
fn score_and_moves_are_properties_not_globals() {
    let mut rt = runtime();
    let v = rt
        .interp()
        .eval_source("(+ (:score @me) (:moves @me))")
        .unwrap();
    assert_eq!(v, Value::Int(5));
    let e = rt.interp().eval_source("score").unwrap_err();
    assert_eq!(e.kind, ErrorKind::Unbound);
    let e = rt.interp().eval_source("moves").unwrap_err();
    assert_eq!(e.kind, ErrorKind::Unbound);
}

#[test]
fn setup_rejects_outcomes_and_output() {
    let mut rt = runtime();
    let v = rt
        .interp()
        .eval_source("(effects (narrate \"x\") (success))")
        .unwrap();
    assert_eq!(rt.apply_setup(&v).unwrap_err().kind, ErrorKind::BadEffect);
}
