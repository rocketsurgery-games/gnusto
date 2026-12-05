//! The unit tests of `tests/grue/test_render.py` that assert behavior (not the
//! shape of Python objects), against the same sources. The golden table in
//! `render.rs` pins the exact output; these state the intent.

use std::collections::BTreeSet;

use grue::{GrueWorld, Interp, MemoryWorld};
use grue_analysis::{
    EntityKind, ReadKind, RenderError, RenderRead, Renderable, assemble_brief, assemble_style,
    asset_base, build_render_manifest, event_render_tags, lint_render, render_aspect,
    render_codomain, render_reads, resolve_asset_key,
};
use grue_syntax::{Expr, parse};

fn world(source: &str) -> GrueWorld {
    grue::parse_sources(&[("t.grue", source)]).unwrap()
}

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// A selector or other expression, read with the world's names.
fn read(world: &mut GrueWorld, text: &str) -> Expr {
    parse(text, &mut world.names).unwrap()
}

/// `resolve_asset_key(entity, spec)` in a world that holds `@microwave`,
/// `@door`, `@chair`, `@thing` and `@x`, with `spec` read from `text`.
fn resolve(entity: &str, text: &str) -> Result<String, RenderError> {
    let mut w = world(
        "(world :player @player)
         (object @player)
         (object @microwave :properties (:open true))
         (object @door) (object @chair) (object @thing) (object @x)
         (object @elevator-door)",
    );
    let spec = read(&mut w, text);
    let mut names = w.names.clone();
    let state = MemoryWorld::new(&w, &mut names);
    let mut interp = Interp::load(&w, &state, names).unwrap();
    resolve_asset_key(entity, Some(&spec), &mut interp)
}

fn resolve_none(entity: &str) -> String {
    let w = world("(world :player @player) (object @player) (object @chair)");
    let mut names = w.names.clone();
    let state = MemoryWorld::new(&w, &mut names);
    let mut interp = Interp::load(&w, &state, names).unwrap();
    resolve_asset_key(entity, None, &mut interp).unwrap()
}

// --- parsing and renderability -----------------------------------------------

#[test]
fn renderable_means_a_selector_or_an_rdesc() {
    let w = world(
        r#"
        (object @lantern :description "A brass lantern" :render "lantern.png")
        (object @chair :description "a chair" :rdesc "A molded blue plastic chair.")
        (room @lab :description "Terminal Room" :rdesc "A dingy lab.")
        (object @key :description "a brass key")
        "#,
    );
    assert!(Renderable::from(&w.objects["@lantern"]).is_renderable());
    assert!(
        Renderable::from(&w.objects["@lantern"])
            .render_spec()
            .is_some()
    );
    let chair = Renderable::from(&w.objects["@chair"]);
    assert!(chair.is_renderable());
    assert!(chair.render_spec().is_none()); // no selector needed for one variant
    assert!(Renderable::from(&w.rooms["@lab"]).is_renderable());
    let key = Renderable::from(&w.objects["@key"]);
    assert!(!key.is_renderable());
    assert!(key.render_spec().is_none());
}

#[test]
fn a_bad_rdesc_does_not_load() {
    assert!(grue::parse_sources(&[("t.grue", "(object @x :rdesc 123)")]).is_err());
}

#[test]
fn asset_base_strips_the_at_sign() {
    assert_eq!(asset_base("@microwave"), "microwave");
    assert_eq!(asset_base("@cs-elevator-room"), "cs-elevator-room");
}

// --- resolve_asset_key ----------------------------------------------------------

#[test]
fn no_render_is_the_base_name() {
    assert_eq!(resolve_none("@chair"), "chair");
}

#[test]
fn a_literal_string_is_used_verbatim() {
    assert_eq!(
        resolve("@elevator-door", "\"cs-elevator-room\"").unwrap(),
        "cs-elevator-room"
    );
}

#[test]
fn a_fn_selector_derives_the_key() {
    assert_eq!(
        resolve("@microwave", "(fn () (if true :open :closed))").unwrap(),
        "microwave-open"
    );
    assert_eq!(
        resolve("@microwave", "(fn () (if false :open :closed))").unwrap(),
        "microwave-closed"
    );
}

#[test]
fn a_literal_keyword_is_a_tag() {
    assert_eq!(resolve("@microwave", ":open").unwrap(), "microwave-open");
}

#[test]
fn a_string_from_a_selector_is_a_verbatim_key() {
    assert_eq!(
        resolve("@door", "(fn () \"shared-image\")").unwrap(),
        "shared-image"
    );
}

#[test]
fn nil_falls_back_to_the_base() {
    assert_eq!(
        resolve("@thing", "(fn () (when false :never))").unwrap(),
        "thing"
    );
}

#[test]
fn selectors_see_self() {
    assert_eq!(
        resolve("@microwave", "(fn () (if (:open ?self) :open :closed))").unwrap(),
        "microwave-open"
    );
}

#[test]
fn a_bad_selector_is_an_error() {
    assert!(matches!(resolve("@x", "123"), Err(RenderError::Invalid(_))));
    assert!(matches!(
        resolve("@x", "(fn () 5)"),
        Err(RenderError::Invalid(_))
    ));
    assert!(matches!(
        resolve("@x", "(fn)"),
        Err(RenderError::Invalid(_))
    ));
    // A selector that fails to run reports the Grue error.
    match resolve("@x", "(fn () (undefined-function))") {
        Err(RenderError::Eval(e)) => assert_eq!(e.kind, grue::ErrorKind::Unbound),
        other => panic!("{other:?}"),
    }
}

// --- keysets, variants and briefs -----------------------------------------------

#[test]
fn variants_come_from_the_rdesc_map() {
    let w = world(
        r#"(object @microwave
             :render (fn () (cond ((:open self) "open") (true "closed")))
             :rdesc (:open "open brief" :closed "closed brief" :running "running brief"))"#,
    );
    let microwave = Renderable::from(&w.objects["@microwave"]);
    assert_eq!(microwave.variants().unwrap(), ["open", "closed", "running"]);
    assert_eq!(
        microwave.keyset("@microwave", &w.names),
        set(&["microwave-open", "microwave-closed", "microwave-running"])
    );
}

#[test]
fn keysets_for_single_literal_and_unrenderable_entities() {
    let w = world(
        r#"(object @chair :rdesc "A chair.")
           (object @door :render "cs-elevator-room")
           (object @gate :render :open)
           (object @key :description "a key")"#,
    );
    let keyset = |n: &str| Renderable::from(&w.objects[n]).keyset(n, &w.names);
    assert!(Renderable::from(&w.objects["@chair"]).variants().is_none());
    assert_eq!(keyset("@chair"), set(&["chair"]));
    assert_eq!(keyset("@door"), set(&["cs-elevator-room"]));
    assert_eq!(keyset("@gate"), set(&["gate-open"]));
    assert!(keyset("@key").is_empty());
}

#[test]
fn briefs_by_variant() {
    let w = world(
        r#"(object @microwave :rdesc (:open "open brief" :closed "closed brief"))
           (object @chair :rdesc "A chair brief.")
           (object @key :description "a brass key" :render "key.png")
           (object @dyn :description (fn () "dynamic") :render "key.png")"#,
    );
    let microwave = Renderable::from(&w.objects["@microwave"]);
    assert_eq!(
        microwave.brief_for_variant(Some("open")).unwrap(),
        "open brief"
    );
    assert_eq!(
        microwave.brief_for_variant(Some("closed")).unwrap(),
        "closed brief"
    );
    assert!(microwave.brief_for_variant(Some("missing")).is_none());
    assert_eq!(
        Renderable::from(&w.objects["@chair"])
            .brief_for_variant(None)
            .unwrap(),
        "A chair brief."
    );
    // No :rdesc: a plain string :description stands in; a function does not.
    assert_eq!(
        Renderable::from(&w.objects["@key"])
            .brief_for_variant(None)
            .unwrap(),
        "a brass key"
    );
    assert!(
        Renderable::from(&w.objects["@dyn"])
            .brief_for_variant(None)
            .is_none()
    );
}

// --- visual style ---------------------------------------------------------------------

#[test]
fn visual_style_hooks_are_loaded() {
    let w = world(
        r##"(world :name "Test" :player @player
             :visual-style (:prompt "Inked." :aspect-ratio "16:9"
                            :swatches (:bg "#080d10" :accent-glow "#c4ff8a")
                            :ui-font "comic-neue"))"##,
    );
    let style = &w.visual_style;
    assert_eq!(style.properties.len(), 3); // prompt, aspect-ratio, ui-font
    assert_eq!(style.swatches.as_ref().unwrap().len(), 2);
    assert!(
        world(r#"(world :name "Test" :player @player)"#)
            .visual_style
            .properties
            .is_empty()
    );
}

fn styled(visual_style: &str) -> GrueWorld {
    world(&format!(
        r#"(world :name "Test" :player @player :visual-style {visual_style})"#
    ))
}

#[test]
fn style_is_prompt_and_palette() {
    let w = styled(r#"(:prompt "Inked." :palette "dark blues")"#);
    assert_eq!(
        assemble_style(&w.visual_style, &w.names, None),
        "Inked. Palette: dark blues."
    );
    let w = styled(r#"(:prompt "Inked.")"#);
    assert_eq!(assemble_style(&w.visual_style, &w.names, None), "Inked.");
    let w = world(r#"(world :name "Test" :player @player)"#);
    assert_eq!(assemble_style(&w.visual_style, &w.names, None), "");
}

#[test]
fn swatches_do_not_leak_into_the_preamble() {
    let w = styled(
        r##"(:prompt "Inked." :palette "dark blues"
              :swatches (:bg "#080d10" :accent "#8fe06a"))"##,
    );
    let out = assemble_style(&w.visual_style, &w.names, None);
    assert_eq!(out, "Inked. Palette: dark blues.");
    assert!(!out.contains("#080d10") && !out.contains("#8fe06a"));
}

#[test]
fn a_kind_prompt_is_additive() {
    let w = styled(r#"(:prompt "Inked." :kinds (:object (:prompt "On black.")))"#);
    let style = |kind| assemble_style(&w.visual_style, &w.names, kind);
    assert_eq!(style(Some("object")), "Inked. On black.");
    // A kind with no override gets just the base.
    assert_eq!(style(Some("room")), "Inked.");
    assert_eq!(style(None), "Inked.");
}

#[test]
fn the_kind_overrides_the_default_aspect() {
    let w = styled(r#"(:aspect-ratio "1:1" :kinds (:room (:aspect-ratio "2:1")))"#);
    let aspect = |kind| render_aspect(&w.visual_style, &w.names, kind);
    assert_eq!(aspect(Some("room")), "2:1");
    assert_eq!(aspect(Some("object")), "1:1"); // inherits the default
    assert_eq!(aspect(None), "1:1");
    let none = world(r#"(world :name "Test" :player @player)"#);
    assert_eq!(render_aspect(&none.visual_style, &none.names, None), "1:1");
}

#[test]
fn a_brief_follows_the_style() {
    let w = styled(r#"(:prompt "Color graphic-novel horror.")"#);
    let brief = |text| assemble_brief(&w.visual_style, &w.names, text, None);
    assert_eq!(
        brief(Some("A brass lantern.")),
        "Color graphic-novel horror. A brass lantern."
    );
    assert_eq!(brief(None), "Color graphic-novel horror.");
    let w = styled(r#"(:prompt "Inked." :palette "dark blues")"#);
    assert_eq!(
        assemble_brief(&w.visual_style, &w.names, Some("A lantern."), None),
        "Inked. Palette: dark blues. A lantern."
    );
    let none = world(r#"(world :name "Test" :player @player)"#);
    assert_eq!(
        assemble_brief(
            &none.visual_style,
            &none.names,
            Some("Just the brief."),
            None
        ),
        "Just the brief."
    );
}

#[test]
fn the_microwave_pipeline() {
    let w = world(
        r#"(world :name "Test" :player @player
             :visual-style (:prompt "Color graphic-novel horror."))
           (object @microwave
             :description "microwave oven"
             :render (fn () (cond ((:open self) "open") (true "closed")))
             :rdesc (:open "A microwave, door open, above a counter."
                     :closed "A microwave, door closed, above a counter."))"#,
    );
    let microwave = Renderable::from(&w.objects["@microwave"]);
    assert_eq!(
        microwave.keyset("@microwave", &w.names),
        set(&["microwave-open", "microwave-closed"])
    );
    let brief = microwave.brief_for_variant(Some("open"));
    assert_eq!(
        assemble_brief(&w.visual_style, &w.names, brief.as_deref(), None),
        "Color graphic-novel horror. A microwave, door open, above a counter."
    );
    // The manifest carries the per-entity brief without the shared style.
    let manifest = build_render_manifest(&w);
    let entry = manifest.iter().find(|e| e.key == "microwave-open").unwrap();
    assert_eq!(
        entry.brief.as_deref(),
        Some("A microwave, door open, above a counter.")
    );
}

// --- static analysis of selectors -------------------------------------------------------

fn reads(source: &str) -> Vec<RenderRead> {
    let mut w = world("");
    let spec = read(&mut w, source);
    render_reads(Some(&spec), &w.names)
}

fn read_of(kind: ReadKind, owner: Option<&str>, detail: Option<&str>) -> RenderRead {
    RenderRead {
        kind,
        owner: owner.map(str::to_owned),
        detail: detail.map(str::to_owned),
    }
}

#[test]
fn reads_of_properties_locations_and_queues() {
    assert!(
        reads(r#"(fn () (if (:open self) "open" "closed"))"#).contains(&read_of(
            ReadKind::Prop,
            Some("self"),
            Some("open")
        ))
    );
    assert!(
        reads(r#"(fn () (if (:open @microwave) "a" "b"))"#).contains(&read_of(
            ReadKind::Prop,
            Some("@microwave"),
            Some("open")
        ))
    );
    assert!(
        reads(r#"(fn () (if (queued? microwave-running) "running" "idle"))"#).contains(&read_of(
            ReadKind::Queue,
            None,
            Some("microwave-running")
        ))
    );
    assert!(
        reads(r#"(fn () (cond ((held? @lamp) "held") ((loc @lamp) "loose")))"#).contains(&read_of(
            ReadKind::Loc,
            Some("@lamp"),
            None
        ))
    );
}

#[test]
fn a_literal_selector_reads_nothing() {
    let mut w = world("");
    let spec = read(&mut w, "\"cs-elevator-room\"");
    assert!(render_reads(Some(&spec), &w.names).is_empty());
    assert!(render_reads(None, &w.names).is_empty());
}

fn codomain(source: &str) -> Option<BTreeSet<String>> {
    let mut w = world("");
    let spec = read(&mut w, source);
    render_codomain(Some(&spec), &w.names)
}

#[test]
fn codomains() {
    assert_eq!(
        codomain("(fn () (if (:open self) :open :closed))"),
        Some(set(&["open", "closed"]))
    );
    assert_eq!(
        codomain("(fn () (cond ((:open self) :open) ((queued? e) :running) (true :closed)))"),
        Some(set(&["open", "running", "closed"]))
    );
    assert_eq!(
        codomain("(fn () (if a :x (if b :y :z)))"),
        Some(set(&["x", "y", "z"]))
    );
    // A verbatim string key is not a tag.
    assert_eq!(
        codomain(r#"(fn () (if a "verbatim" :tag))"#),
        Some(set(&["tag"]))
    );
    // A computed value is not statically bounded, and neither is a literal selector.
    assert_eq!(codomain(r#"(fn () (str "variant-" (:n self)))"#), None);
    assert_eq!(codomain("\"cs-elevator-room\""), None);
}

#[test]
fn event_beat_tags() {
    let mut w = world("");
    let body = read(
        &mut w,
        r#"(cond ((= a 0) (success "m" :context {:render :stage1}))
                 (true (blocked :context {:render :stage2})))"#,
    );
    assert_eq!(
        event_render_tags(&body, &w.names),
        (set(&["stage1", "stage2"]), true)
    );
    let body = read(&mut w, "(success :context {:render some-var})");
    assert!(!event_render_tags(&body, &w.names).1);
    let body = read(&mut w, "(effects (dequeue @e) (success))");
    assert_eq!(event_render_tags(&body, &w.names), (BTreeSet::new(), true));
}

// --- the manifest ---------------------------------------------------------------------------

#[test]
fn manifest_keys_kinds_and_briefs() {
    let w = world(
        r#"(world :name "Test" :player @player
             :visual-style (:prompt "Color graphic-novel horror."))
           (room @lab :description "Lab" :rdesc "A dingy lab.")
           (object @player :description "you")
           (object @microwave
             :description "microwave"
             :render (fn () (if (:open self) "open" "closed"))
             :rdesc (:open "Microwave open." :closed "Microwave closed."))"#,
    );
    let manifest = build_render_manifest(&w);
    let keys: Vec<&str> = manifest.iter().map(|e| e.key.as_str()).collect();
    assert_eq!(keys, ["lab", "microwave-closed", "microwave-open"]); // sorted
    let by = |key: &str| manifest.iter().find(|e| e.key == key).unwrap();
    assert_eq!(by("lab").kind, EntityKind::Room);
    assert_eq!(by("microwave-open").kind, EntityKind::Object);
    assert_eq!(by("microwave-open").variant.as_deref(), Some("open"));
    assert_eq!(
        by("microwave-open").brief.as_deref(),
        Some("Microwave open.")
    );
}

#[test]
fn a_shared_alias_key_appears_once() {
    let w = world(
        r#"(world :name "Test" :player @player)
           (object @player :description "you")
           (room @elevator :description "Elevator" :rdesc "An elevator interior.")
           (object @elevator-door :render "elevator")"#,
    );
    let keys: Vec<_> = build_render_manifest(&w)
        .into_iter()
        .map(|e| e.key)
        .collect();
    assert_eq!(keys.iter().filter(|k| *k == "elevator").count(), 1);
}

// --- the lint ------------------------------------------------------------------------------------

fn lint(objects: &str) -> Vec<(String, String, bool)> {
    let w = world(&format!(
        r#"(world :name "Test" :player @player)
           (object @player :description "you")
           {objects}"#
    ));
    lint_render(&w)
        .into_iter()
        .map(|f| {
            (
                f.entity,
                f.message,
                f.severity == grue_analysis::Severity::Error,
            )
        })
        .collect()
}

#[test]
fn a_clean_object_selector() {
    assert!(
        lint(
            r#"(object @microwave
             :render (fn () (cond ((:open self) "open")
                                  ((queued? microwave-running) "running")
                                  (true "closed")))
             :rdesc (:open "o" :running "r" :closed "c"))"#
        )
        .is_empty()
    );
}

#[test]
fn a_codomain_outside_the_variants_is_an_error() {
    let findings = lint(
        r#"(object @microwave
             :render (fn () (if (:open self) :open :shut))
             :rdesc (:open "o" :closed "c"))"#,
    );
    assert_eq!(findings.len(), 1);
    assert!(findings[0].1.contains("shut"));
    assert!(findings[0].2);
}

#[test]
fn a_room_reading_object_state_is_an_error() {
    let findings = lint(
        r#"(object @microwave :description "microwave")
           (room @kitchen
             :description "Kitchen"
             :render (fn () (if (:open @microwave) "open" "closed"))
             :rdesc (:open "k open" :closed "k closed"))"#,
    );
    assert!(
        findings
            .iter()
            .any(|f| f.1.contains("foreign object state"))
    );
    assert!(findings.iter().any(|f| f.0 == "@kitchen"));
}

#[test]
fn an_object_reading_foreign_state_is_an_error() {
    let findings = lint(
        r#"(object @fridge :description "fridge")
           (object @magnet
             :render (fn () (if (:open @fridge) "on" "off"))
             :rdesc (:on "on" :off "off"))"#,
    );
    assert!(findings.iter().any(|f| f.1.contains("foreign state")));
}

#[test]
fn reading_your_own_at_name_is_own_state() {
    assert!(
        lint(
            r#"(object @microwave
             :render (fn () (if (:open @microwave) "open" "closed"))
             :rdesc (:open "o" :closed "c"))"#
        )
        .is_empty()
    );
}

fn event_world(body: &str, rdesc: &str) -> GrueWorld {
    world(&format!(
        r#"(world :name "T" :player @player)
           (object @player :description "you")
           (event ritual :on-turn {body} :rdesc {rdesc})"#
    ))
}

#[test]
fn event_beats_flow_through_manifest_and_lint() {
    let w = event_world(
        r#"(cond ((= a 0) (success "m" :context {:render :a}))
                 (true (success :context {:render :b})))"#,
        r#"(:a "beat a" :b "beat b")"#,
    );
    let manifest = build_render_manifest(&w);
    let a = manifest.iter().find(|e| e.key == "ritual-a").unwrap();
    assert_eq!(a.kind, EntityKind::Event);
    assert_eq!(a.variant.as_deref(), Some("a"));
    assert_eq!(a.brief.as_deref(), Some("beat a"));
    assert!(manifest.iter().any(|e| e.key == "ritual-b"));
    assert!(lint_render(&w).is_empty());
}

#[test]
fn an_emitted_beat_without_a_catalog_entry_is_an_error() {
    let w = event_world(
        "(success :context {:render :c})",
        r#"(:a "beat a" :b "beat b")"#,
    );
    assert!(lint_render(&w).iter().any(|f| {
        f.severity == grue_analysis::Severity::Error
            && f.message.contains('c')
            && f.entity == "ritual"
    }));
}

#[test]
fn an_unused_catalog_entry_is_a_warning() {
    let w = event_world(
        "(success :context {:render :a})",
        r#"(:a "beat a" :b "beat b")"#,
    );
    assert!(
        lint_render(&w)
            .iter()
            .any(|f| { f.severity == grue_analysis::Severity::Warning && f.message.contains('b') })
    );
}
