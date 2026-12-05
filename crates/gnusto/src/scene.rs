//! The scene as pictures: the room block, and which visible entities have art.
//!
//! A port of `build_room_block`, `build_scene_context` and
//! `_resolve_image_url` in `src/gnusto/render.py`.

use std::path::Path;

use grue::{Interp, Runtime};
use grue_analysis::{Renderable, resolve_asset_key};
use grue_syntax::Expr;
use indexmap::IndexMap;
use serde::Serialize;

use crate::blocks::{EntityInfo, ExitDetail, RoomEnter};
use crate::state::{GameState, ObjectInfo};

/// Image formats tried, in order, for an extension-less asset key.
const IMAGE_EXTENSIONS: [&str; 4] = [".jpg", ".jpeg", ".png", ".webp"];

/// One entity of the current scene that has art.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SceneEntity {
    /// Its display name.
    pub name: String,
    /// Its current image as an `/assets/` URL, if the file exists.
    pub image: Option<String>,
}

/// The renderable entities of the current scene, by id, in the order the web
/// UI's `scene_context` lists them: the room, then the visible objects and the
/// inventory, each followed by what it holds.
pub type SceneContext = IndexMap<String, SceneEntity>;

/// Resolves an entity's `:render` selector to an `/assets/` URL, or `None`.
///
/// Keys are extension-less; the file is found by trying the supported image
/// formats. With no `game_dir` the URL is not checked against the disk. Any
/// failure (a selector that raises, a missing file) is `None`.
fn resolve_image_url(
    spec: Option<&Expr>,
    entity: &str,
    interp: &mut Interp,
    game_dir: Option<&Path>,
) -> Option<String> {
    let key = resolve_asset_key(entity, spec, interp).ok()?;
    if key.is_empty() {
        return None;
    }
    let Some(dir) = game_dir else {
        return Some(format!("/assets/{key}"));
    };
    let assets = dir.join("assets");
    if assets.join(&key).is_file() {
        return Some(format!("/assets/{key}"));
    }
    IMAGE_EXTENSIONS
        .iter()
        .find(|ext| assets.join(format!("{key}{ext}")).is_file())
        .map(|ext| format!("/assets/{key}{ext}"))
}

/// Builds the room block for `state`: the current room's image, one exit per
/// destination name (the first direction wins), the listed objects (`:nodesc`
/// scenery left out, but a hidden container's contents kept) and the
/// inventory.
pub fn build_room_block(
    state: &GameState,
    runtime: &mut Runtime,
    game_dir: Option<&Path>,
) -> RoomEnter {
    let game = std::rc::Rc::clone(runtime.game());
    let image = game
        .world()
        .rooms
        .get(&state.room)
        .filter(|room| Renderable::from(*room).is_renderable())
        .and_then(|room| {
            resolve_image_url(
                room.render.as_ref(),
                &state.room,
                runtime.interp(),
                game_dir,
            )
        });

    let mut exits: Vec<ExitDetail> = Vec::new();
    for e in &state.exits {
        if !exits.iter().any(|x| x.destination == e.destination_name) {
            exits.push(ExitDetail {
                direction: e.direction.clone(),
                destination: e.destination_name.clone(),
            });
        }
    }

    let mut objects = flatten(&state.visible_objects);
    objects.retain(|o| !o.nodesc);

    RoomEnter {
        room_id: state.room.clone(),
        name: state.room_name.clone(),
        description: state.room_description.clone(),
        exits,
        objects,
        inventory: flatten(&state.inventory),
        image,
    }
}

/// Objects and what they hold, each object followed by its contents.
fn flatten(objects: &[ObjectInfo]) -> Vec<EntityInfo> {
    let mut out = Vec::new();
    for obj in objects {
        out.push(EntityInfo {
            id: obj.id.clone(),
            name: if obj.description.is_empty() {
                obj.id.clone()
            } else {
                obj.description.clone()
            },
            behaviors: obj.behaviors.clone(),
            nodesc: obj.nodesc,
        });
        out.extend(flatten(&obj.contents));
    }
    out
}

/// Builds the entity-to-image map for the current scene: the room, then every
/// visible object and inventory item that declares art, recursing into
/// containers.
pub fn build_scene_context(
    state: &GameState,
    runtime: &mut Runtime,
    game_dir: Option<&Path>,
) -> SceneContext {
    let game = std::rc::Rc::clone(runtime.game());
    let world = game.world();
    let mut scene = SceneContext::new();

    if let Some(room) = world.rooms.get(&state.room)
        && Renderable::from(room).is_renderable()
    {
        let image = resolve_image_url(
            room.render.as_ref(),
            &state.room,
            runtime.interp(),
            game_dir,
        );
        scene.insert(
            state.room.clone(),
            SceneEntity {
                name: literal_name(room.description.as_ref()),
                image,
            },
        );
    }

    add_objects(&state.visible_objects, world, runtime, game_dir, &mut scene);
    add_objects(&state.inventory, world, runtime, game_dir, &mut scene);
    scene
}

/// Adds each object that declares art, then what it holds.
fn add_objects(
    objects: &[ObjectInfo],
    world: &grue::GrueWorld,
    runtime: &mut Runtime,
    game_dir: Option<&Path>,
    scene: &mut SceneContext,
) {
    for info in objects {
        if let Some(def) = world.objects.get(&info.id)
            && Renderable::from(def).is_renderable()
        {
            let image =
                resolve_image_url(def.render.as_ref(), &info.id, runtime.interp(), game_dir);
            scene.insert(
                info.id.clone(),
                SceneEntity {
                    name: literal_name(def.description.as_ref()),
                    image,
                },
            );
        }
        add_objects(&info.contents, world, runtime, game_dir, scene);
    }
}

fn literal_name(description: Option<&Expr>) -> String {
    crate::state::literal(description).unwrap_or_default()
}
