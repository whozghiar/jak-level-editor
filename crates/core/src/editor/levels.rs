//! The levels of a document (src/app/actions.cpp): a level of the library opened, made ready for
//! editing; the levels added next to it (its neighbors in the game), the levels the game shows with
//! each (companions) and the layers of their missions; a project's file; the clipboard; the story
//! view of all of them.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde_json::{Value, json};

use super::groups::{group_tag, new_group_id};
use super::{Editor, tr_err};
use crate::history::NodeChange;
use crate::i18n::tr;
use crate::io::asset_library::{AssetLibrary, LevelEntry, load_model_asset, merge_mesh};
use crate::io::catalog::resolve_actor_model;
use crate::io::game_data::{GameData, actor_kept};
use crate::io::gltf::{ExportMode, ExportOptions, ImportOptions, export_glb, import_gltf};
use crate::math::{AABB, Mat4, Quat, Transform, Vec3, Vec4, dot, length, radians};
use crate::scene::assemblies::{K_ASSEMBLY_MAX_SIZE, assembly_of, find_assemblies};
use crate::scene::pick::covered_below;
use crate::scene::relight::K_LIT_HERE;
use crate::scene::story::{StoryView, apply_story, story_changes};
use crate::scene::{
  Mesh, Node, NodeKind, Scene, TodColors, focus_box, ground_piece, instance_tree, natural_ground,
  piece_floor, split_ground_piece, structure_texture,
};
use crate::{log_error, log_info, log_warn, strf};

fn etype_of(n: &Node) -> String {
  n.extras
    .get("etype")
    .and_then(Value::as_str)
    .unwrap_or_default()
    .to_string()
}

// The game draws water and dark eco as a see-through layer lit by a reflection map, which is not
// drawn here: water becomes a bluish translucent surface, dark eco (a black layer) a dark purple
// one. Lava keeps its own look.
pub(crate) fn style_water_mesh(scene: &mut Scene, mesh: &Mesh, model: &str) {
  if model.contains("lava") {
    return;
  }
  let dark_eco = model.contains("dark-eco");
  let mut done = BTreeSet::new();
  for prim in &mesh.prims {
    let Some(m) = usize::try_from(prim.material)
      .ok()
      .filter(|&i| done.insert(i))
      .and_then(|i| scene.materials.get_mut(i))
    else {
      continue;
    };
    m.alpha = crate::scene::AlphaMode::Blend;
    m.water = true;
    if dark_eco {
      m.texture = -1;
      m.base_color = Vec4::new(0.2, 0.07, 0.3, 0.88);
    } else {
      let c = m.base_color;
      m.base_color = Vec4::new(c.x * 0.55, c.y * 0.8, c.z, c.w.min(0.75));
    }
  }
}

/// Jak 1's water looks (water-anim.gc's water-look), by number: the model each draws
const JAK1_WATER_LOOKS: [&str; 48] = [
  "water-anim-sunken-big-room",
  "water-anim-sunken-first-room-from-entrance",
  "water-anim-sunken-qbert-room",
  "water-anim-sunken-first-right-branch",
  "water-anim-sunken-circular-with-bullys",
  "water-anim-sunken-hall-with-one-whirlpool",
  "water-anim-sunken-hall-with-three-whirlpools",
  "water-anim-sunken-start-of-helix-slide",
  "water-anim-sunken-room-above-exit-chamber",
  "water-anim-sunken-hall-before-big-room",
  "water-anim-sunken-dark-eco-qbert",
  "water-anim-sunken-short-piece",
  "water-anim-sunken-big-room-upper-water",
  "water-anim-sunken-dark-eco-platform-room",
  "water-anim-maincave-water-with-crystal",
  "water-anim-maincave-center-pool",
  "water-anim-maincave-lower-right-pool",
  "water-anim-maincave-mid-right-pool",
  "water-anim-maincave-lower-left-pool",
  "water-anim-maincave-mid-left-pool",
  "water-anim-robocave-main-pool",
  "water-anim-misty-mud-by-arena",
  "water-anim-misty-mud-above-skeleton",
  "water-anim-misty-mud-behind-skeleton",
  "water-anim-misty-mud-above-skull-back",
  "water-anim-misty-mud-above-skull-front",
  "water-anim-misty-mud-other-near-skull",
  "water-anim-misty-mud-near-skull",
  "water-anim-misty-mud-under-spine",
  "water-anim-misty-mud-by-dock",
  "water-anim-misty-mud-island-near-dock",
  "water-anim-misty-mud-lonely-island",
  "water-anim-misty-dark-eco-pool",
  "water-anim-ogre-lava",
  "water-anim-jungle-river",
  "water-anim-village3-lava",
  "water-anim-training-lake",
  "water-anim-darkcave-water-with-crystal",
  "water-anim-rolling-water-back",
  "water-anim-rolling-water-front",
  "water-anim-sunken-dark-eco-helix-room",
  "water-anim-finalboss-dark-eco-pool",
  "water-anim-lavatube-energy-lava",
  "water-anim-village1-rice-paddy",
  "water-anim-village1-fountain",
  "water-anim-village1-rice-paddy-mid",
  "water-anim-village1-rice-paddy-top",
  "water-anim-village2-bucket",
];

/// Jak 1's actors left out when its levels become decor: what Jak picks up (power cells, scout
/// flies, orbs and their caches, eco), what lives (creatures, villagers, animals, plants that
/// bite), and what draws nothing of its own (cameras, particles, volumes, the far views of the
/// levels around). Its crates are kept: the game breaks them (io/prop_actors.rs)
const JAK1_NOT_DECOR: [&str; 51] = [
  "money",
  "fuel-cell",
  "buzzer",
  "eco",
  "eco-yellow",
  "eco-red",
  "eco-blue",
  "eco-green",
  "orb-cache-top",
  "camera-start",
  "target-start",
  "village-cam",
  "beachcam",
  "junglecam",
  "med-res-level",
  "water-vol",
  "explorer",
  "farmer",
  "yakow",
  "sage",
  "assistant",
  "mayor",
  "sculptor",
  "bird-lady",
  "bird-lady-beach",
  "sharkey",
  "evilplant",
  "babak",
  "babak-with-cannon",
  "lurkerworm",
  "lurkerpuppy",
  "lurkercrab",
  "pelican",
  "seagullflock",
  "seagull",
  "junglesnake",
  "hopper",
  "junglefish",
  "fisher",
  "darkvine",
  "plant-boss",
  "villa-starfish",
  "aphid-lurker",
  "flutflut",
  "muse",
  "sculptor-muse",
  "oracle-eyes",
  "kermit",
  "puffer",
  "bully",
  "spider",
];

/// How a prop of Jak 1 collides as decor: by its shape where Jak walks on it (bridges, platforms,
/// pads, the elevator), by its box where it stands solid (barrels, rocks, cannons), not at all
/// otherwise (windmills, sails, lamps, gears, boats, doors Jak 1 opens): the game's own collision of
/// an actor is no shape of its model, and theirs would fill the 461 triangles Jak gathers
fn jak1_prop_collision(etype: &str) -> &'static str {
  const WALKED: [&str; 10] = [
    "ropebridge",
    "precurbridge",
    "plat-eco",
    "plat",
    "plat-flip",
    "jungle-elevator",
    "lurkerm-piston",
    "launcher",
    "accordian",
    "logtrap",
  ];
  const SOLID: [&str; 13] = [
    "crate",
    "bucket",
    "springbox",
    "barrel",
    "periscope",
    "harvester",
    "lrocklrg",
    "ecoventrock",
    "mistycannon",
    "grottopole",
    "eggtop",
    "ecovent",
    "ventblue",
  ];
  if WALKED.contains(&etype) {
    "shape"
  } else if SOLID.contains(&etype) {
    "box"
  } else {
    "none"
  }
}

/// What the game does with a prop of Jak 1 kept as decor (`lump`: its actor's data): how it
/// collides; the jungle's spring pads throw Jak up 11 m as Jak 1's do (bouncer.gc: spring-height
/// 45056 units); a crate breaks as its crate-type allows, holding what its eco-info says
/// (io/prop_actors.rs); the motions of the others are their types' (prop_actors::jak1_motion)
fn jak1_prop_decor(etype: &str, lump: &Value) -> Value {
  let mut d = json!({"collision": {"kind": jak1_prop_collision(etype)}});
  if etype == "springbox" {
    d["bounce"] = json!({"height": 11.0});
  }
  if etype == "crate" {
    let b = crate::io::prop_actors::jak1_crate_break(lump);
    d["break"] = json!({"strength": b.strength, "contents": b.contents, "count": b.count});
  }
  d
}

/// The models of Jak 1's types not named after them (their skeleton group's, levels/*/*.gc): the
/// beach's buckets, the jungle's spring pads, the tower's elevator, the periscopes (a base and its
/// mirror)
const JAK1_PROP_MODELS: [(&str, &[&str]); 4] = [
  ("bucket", &["crate-bucket"]),
  ("springbox", &["bounceytarp"]),
  ("jungle-elevator", &["plat-button"]),
  ("periscope", &["periscope-base", "periscope-mirror"]),
];

/// The props of a level of Jak 1 drawn by its actors (windmills, rope bridges, boats, doors, the
/// sage's machines, the jungle's tower and mirrors...), each the model its type draws (its
/// `art-name`, else JAK1_PROP_MODELS', else the level's model of its type) at the actor's place and
/// scale, as decor: the editor keeps no actor of another game's, and its levels would lack them.
/// Answers how many.
fn props_as_decor(scene: &mut Scene, library: &AssetLibrary, first: usize, group: &str) -> usize {
  let props: Vec<(u32, crate::math::Transform, String, String, Value)> = scene.nodes[first..]
    .iter()
    .filter(|n| n.kind == NodeKind::Actor)
    .filter_map(|n| {
      let etype = etype_of(n);
      if etype.is_empty()
        || etype.ends_with("-part")
        || JAK1_NOT_DECOR.contains(&etype.as_str())
        || etype.contains("water")
      {
        return None;
      }
      let lump = &n.extras["lump"];
      let art = lump["art-name"].as_str().unwrap_or_default().to_string();
      let mut t = n.local;
      if let Some(sc) = lump["scale"].as_array().filter(|a| a.len() >= 3) {
        let f = |k: usize| sc[k].as_f64().unwrap_or(1.0) as f32;
        t.s = Vec3::new(t.s.x * f(0), t.s.y * f(1), t.s.z * f(2));
      }
      Some((n.parent, t, etype, art, lump.clone()))
    })
    .collect();
  let mut done = 0;
  let mut meshes: HashMap<String, Option<(String, Arc<Mesh>)>> = HashMap::new();
  for (parent, local, etype, art, lump) in props {
    let parts: Vec<String> = match JAK1_PROP_MODELS.iter().find(|(t, _)| *t == etype) {
      Some((_, models)) if art.is_empty() => models.iter().map(|m| m.to_string()).collect(),
      // a crate wears its look's model (crates.gc: crate-wood, -iron, -steel, -darkeco)
      _ if etype == "crate" => vec![format!(
        "crate-{}",
        crate::io::prop_actors::jak1_crate_look(&lump)
      )],
      _ => vec![format!("{etype}/{art}")],
    };
    let mut placed = false;
    for key in parts {
      let found = meshes
        .entry(key.clone())
        .or_insert_with(|| {
          let model = match key.split_once('/') {
            Some((etype, art)) => (!art.is_empty())
              .then(|| library.model_named(art, group))
              .flatten()
              .or_else(|| library.model_for_etype(etype, group)),
            None => library.model_for_etype(&key, group),
          }?;
          let lm = load_model_asset(&model.path, false).ok()?;
          let m = merge_mesh(scene, &lm.mesh, &lm.textures, &lm.materials);
          Some((model.name.clone(), m))
        })
        .clone();
      let Some((name, mesh)) = found else { continue };
      scene.add(Node {
        parent,
        name,
        kind: NodeKind::Render,
        local,
        mesh: Some(mesh),
        extras: json!({
          "og_prop_of": etype,
          "og_decor": jak1_prop_decor(&etype, &lump),
        }),
        ..Default::default()
      });
      placed = true;
    }
    done += placed as usize;
  }
  done
}

/// The crates of the document's levels of Jak 1 that their conversion left out before they were
/// kept (2026-11-12): read from the library's level, converted as props_as_decor does, added under
/// the document's group of the level's actors (jak1-<level>-actors, where the level is now). A
/// level whose group holds a crate already is left as it is. Answers how many.
pub fn add_jak1_crates(scene: &mut Scene, library: &AssetLibrary) -> usize {
  let groups: Vec<(u32, String)> = scene
    .nodes
    .iter()
    .filter_map(|n| {
      let level = n.name.strip_prefix("jak1-")?.strip_suffix("-actors")?;
      Some((n.id, level.to_string()))
    })
    .collect();
  let mut added = 0;
  for (group, level) in groups {
    if scene
      .nodes
      .iter()
      .any(|n| n.parent == group && n.extras["og_prop_of"] == "crate")
    {
      continue;
    }
    let Some(entry) = library.level(&level) else {
      continue;
    };
    let mut src =
      match crate::io::game_export::read_original(std::path::Path::new(&entry.background)) {
        Ok(s) => s,
        Err(e) => {
          log_warn!("%s: %s", &entry.background, e);
          continue;
        }
      };
    // its crates alone, made props as a conversion makes them
    let doomed = src
      .nodes
      .iter()
      .filter(|n| n.kind == NodeKind::Actor && etype_of(n) != "crate")
      .map(|n| n.id)
      .collect();
    remove_subtrees(&mut src, doomed);
    props_as_decor(&mut src, library, 0, &level);
    for t in &mut src.textures {
      t.name = format!("jak1-{}", t.name);
    }
    for m in &mut src.materials {
      m.name = format!("jak1-{}", m.name);
    }
    let crates: Vec<Node> = src
      .nodes
      .iter()
      .filter(|n| n.kind == NodeKind::Render && n.extras["og_prop_of"] == "crate")
      .cloned()
      .collect();
    for c in crates {
      let Some(mesh) = &c.mesh else { continue };
      let mesh = merge_mesh(scene, mesh, &src.textures, &src.materials);
      let mut extras = c.extras.clone();
      extras["og_import"] = json!({"game": "jak1", "level": level});
      scene.add(Node {
        parent: group,
        name: c.name.clone(),
        kind: NodeKind::Render,
        local: c.local,
        mesh: Some(mesh),
        extras,
        ..Default::default()
      });
      added += 1;
    }
  }
  added
}

/// The waters of a level of Jak 1 (its actors of the water-anim kind: the jungle's river, the
/// village's fountain, the sunken city's pools), the model each draws (its `look`) kept as decor
/// where the actor is, see-through as the editor draws water (style_water_mesh): the editor keeps no
/// actor of another game's. Answers how many.
fn waters_as_decor(scene: &mut Scene, library: &AssetLibrary, first: usize, group: &str) -> usize {
  let waters: Vec<(u32, crate::math::Transform, &'static str)> = scene.nodes[first..]
    .iter()
    .filter(|n| n.kind == NodeKind::Actor && etype_of(n).contains("water"))
    .filter_map(|n| {
      let look = n.extras["lump"]["look"].as_f64()?;
      let name = *JAK1_WATER_LOOKS.get(look as usize)?;
      Some((n.parent, n.local, name))
    })
    .collect();
  let mut done = 0;
  let mut meshes: HashMap<&str, Option<Arc<Mesh>>> = HashMap::new();
  for (parent, local, name) in waters {
    let mesh = meshes
      .entry(name)
      .or_insert_with(|| {
        let model = library
          .model_named(&format!("{name}-lod0"), group)
          .or_else(|| library.model_named(name, group))?;
        let lm = load_model_asset(&model.path, false).ok()?;
        let m = merge_mesh(scene, &lm.mesh, &lm.textures, &lm.materials);
        style_water_mesh(scene, &m, name);
        Some(m)
      })
      .clone();
    let Some(mesh) = mesh else { continue };
    scene.add(Node {
      parent,
      name: name.to_string(),
      kind: NodeKind::Render,
      local,
      mesh: Some(mesh),
      extras: json!({ "og_water_of": name }),
      ..Default::default()
    });
    done += 1;
  }
  done
}

// Draws under each actor of scene.nodes[first..] the model the library has for it (from the
// folder `group` first). Returns the number of actors with one.
fn attach_actor_models(
  scene: &mut Scene,
  library: &AssetLibrary,
  data: Option<&GameData>,
  first: usize,
  group: &str,
) -> usize {
  // model file -> mesh of the document
  let mut meshes: HashMap<String, Option<Arc<Mesh>>> = HashMap::new();
  let actors: Vec<(u32, String, Value)> = scene.nodes[first..]
    .iter()
    .filter(|n| n.kind == NodeKind::Actor)
    .map(|n| {
      let lump = n.extras.get("lump").cloned().unwrap_or(Value::Null);
      (n.id, etype_of(n), lump)
    })
    .collect();
  let mut attached = 0;
  for (id, etype, lump) in actors {
    let Some(model) = resolve_actor_model(library, data, &etype, &lump, group) else {
      continue;
    };
    let (path, name) = (model.path.clone(), model.name.clone());
    let mesh = match meshes.get(&path) {
      Some(m) => m.clone(),
      None => {
        let mesh = match load_model_asset(&path, false) {
          Ok(lm) => Some(merge_mesh(scene, &lm.mesh, &lm.textures, &lm.materials)),
          Err(e) => {
            log_warn!("%s: %s", &path, e);
            None
          }
        };
        if let Some(m) = &mesh
          && data.is_some_and(|d| d.is_water(&etype))
        {
          style_water_mesh(scene, m, &name);
        }
        meshes.insert(path, mesh.clone());
        mesh
      }
    };
    let Some(mesh) = mesh else { continue };
    scene.add(Node {
      parent: id,
      name: name.clone(),
      kind: NodeKind::Render,
      mesh: Some(mesh),
      extras: json!({ "og_actor_visual": name }),
      ..Default::default()
    });
    attached += 1;
  }
  attached
}

// A piece of a level's shell is written in the level's space: its origin goes to the bottom center
// of its geometry, so that it moves, turns and scales around itself (its own mesh only).
fn center_piece_origin(n: &mut Node) {
  if length(n.local.t) != 0.0 {
    return;
  }
  let Some(mesh) = n.mesh.as_mut().and_then(Arc::get_mut) else {
    return;
  };
  let b = mesh.bounds();
  if !b.valid() {
    return;
  }
  let origin = Vec3::new(b.center().x, b.lo.y, b.center().z);
  for prim in &mut mesh.prims {
    for p in &mut prim.pos {
      *p = *p - origin;
    }
  }
  mesh.touch();
  n.local.t = origin;
}

// Removes the nodes of `doomed` and their descendants.
fn remove_subtrees(scene: &mut Scene, mut doomed: HashSet<u32>) {
  if doomed.is_empty() {
    return;
  }
  // parents may come after their children: repeat until nothing is added
  let mut grew = true;
  while grew {
    grew = false;
    for n in &scene.nodes {
      if n.parent != 0 && !doomed.contains(&n.id) && doomed.contains(&n.parent) {
        grew |= doomed.insert(n.id);
      }
    }
  }
  scene.nodes.retain(|n| !doomed.contains(&n.id));
}

// What a level file brings, made ready for editing (scene.nodes[first..]): without its creatures
// and logic actors (without any actor when not `actors`), but with its particle effects (steam,
// sparks, lights: part of its look, exported with it), the terrain locked, a model under each
// actor.
fn prepare_level_nodes(
  scene: &mut Scene,
  library: &AssetLibrary,
  data: Option<&GameData>,
  first: usize,
  group: &str,
  actors: bool,
) {
  // another game's level (no game data for it): its waters, actors drawing a model of the level,
  // kept as decor before its actors go
  if data.is_none() {
    waters_as_decor(scene, library, first, group);
    if library.root().replace('\\', "/").ends_with("/jak1") {
      props_as_decor(scene, library, first, group);
    }
  }
  if data.is_some() || !actors {
    let doomed = scene.nodes[first..]
      .iter()
      .filter(|n| n.kind == NodeKind::Actor && !actor_kept(data, &etype_of(n), actors))
      .map(|n| n.id)
      .collect();
    remove_subtrees(scene, doomed);
  }
  // where each actor is in the game: the positions inside its data (paths) are the game's, and
  // follow it when it moves (the export moves them by as much)
  for i in first..scene.nodes.len() {
    let n = &scene.nodes[i];
    if n.kind != NodeKind::Actor || n.extras.get("og_origin").is_some() {
      continue;
    }
    let w = Transform::from_matrix(&scene.world(n));
    scene.nodes[i].extras["og_origin"] = json!([w.t.x, w.t.y, w.t.z, w.r.x, w.r.y, w.r.z, w.r.w]);
  }
  // the terrain is locked: clicks go to what is on it. The extractor splits the level's shell
  // (tfrag) in pieces and marks the large ones og_terrain; older extractions have one mesh per
  // texture over the whole level, all terrain.
  let index: HashMap<u32, usize> = scene.nodes[first..]
    .iter()
    .enumerate()
    .map(|(i, n)| (n.id, first + i))
    .collect();
  let mut i = first;
  while i < scene.nodes.len() {
    let n = &scene.nodes[i];
    let (kind, parent) = (n.kind, n.parent);
    i += 1;
    if kind != NodeKind::Render {
      continue;
    }
    let i = i - 1;
    let parent_name = index.get(&parent).map(|&p| scene.nodes[p].name.clone());
    // the distant, low-detail backdrop (mountains beyond the playable area): made to be seen
    // through the game's fog, which the editor has none of; hazed at render time instead
    // (og_backdrop persists through save/reopen and export, on the mesh: it round-trips there)
    if parent_name
      .as_deref()
      .is_some_and(|p| p.contains("-tfrag-lowres"))
      && let Some(mesh) = scene.nodes[i].mesh.as_mut()
      && mesh.extras.get("og_backdrop").is_none()
    {
      Arc::make_mut(mesh).extras["og_backdrop"] = json!(true);
    }
    if let Some(terrain) = scene.nodes[i]
      .extras
      .get("og_terrain")
      .and_then(Value::as_bool)
    {
      // the extractor marks every piece 60 m across; only the ground stays locked (a facade or a
      // door of the shell as large is selected like the rest), the walls the game made one with a
      // ground given a piece of their own (selected like a facade)
      if terrain && level_ground(scene, i) {
        if split_ground_piece(scene, i).is_some() {
          scene.nodes[i].extras["og_split"] = json!(true);
        }
        let g = &mut scene.nodes[i];
        g.locked = g.mesh.as_ref().is_some_and(|m| ground_piece(m));
        if !g.locked {
          center_piece_origin(g);
        }
      } else {
        let n = &mut scene.nodes[i];
        n.locked = false;
        center_piece_origin(n);
      }
      continue;
    }
    if parent_name
      .as_deref()
      .is_some_and(|p| p.contains("-tfrag-"))
    {
      scene.nodes[i].locked = true;
    }
  }
  free_raised_strips(scene, first);
  attach_actor_models(scene, library, data, first, group);
}

// Adds a level of the library under a group telling what it is (a layer, a companion, a level
// added: see scene/story), under `parent`. Returns the group, 0 when there is nothing to add.
fn add_extra_level(
  scene: &mut Scene,
  library: &AssetLibrary,
  data: Option<&GameData>,
  level: &LevelEntry,
  key: &str,
  parent: u32,
  actors: bool,
) -> u32 {
  let id = scene.add(Node {
    name: level.name.clone(),
    kind: NodeKind::Group,
    parent,
    extras: json!({ key: level.name }),
    ..Default::default()
  });
  let first = scene.nodes.len();
  let o = ImportOptions {
    parent: id,
    ..Default::default()
  };
  if let Err(e) = import_gltf(scene, &level.background, &o) {
    log_warn!("%s: %s", &level.background, e);
    scene.remove(&[id]);
    return 0;
  }
  prepare_level_nodes(scene, library, data, first, &level.name, actors);
  // a layer of creatures only brings nothing
  let content = scene.nodes[first..]
    .iter()
    .any(|n| n.kind == NodeKind::Actor || n.kind == NodeKind::Render);
  if !content {
    scene.remove(&[id]);
    return 0;
  }
  id
}

/// The game an engine call names: "game": "jak1" | "jak2" | "jak3", or the older "jak2": true; ""
/// for Jak 3
pub fn game_of(a: &Value) -> &'static str {
  match a.get("game").and_then(Value::as_str) {
    Some("jak1") => "jak1",
    Some("jak2") => "jak2",
    Some(_) => "",
    None if a.get("jak2").and_then(Value::as_bool) == Some(true) => "jak2",
    None => "",
  }
}

/// A level of `game` as the document names it: "jak1-<name>", "jak2-<name>", Jak 3's as it is
pub fn document_level_name(game: &str, name: &str) -> String {
  match game {
    "jak1" | "jak2" => format!("{game}-{name}"),
    _ => name.to_string(),
  }
}

/// A level the document names (document_level_name): its game ("" Jak 3) and its name in it
pub fn split_document_level(level: &str) -> (&'static str, &str) {
  for game in ["jak1", "jak2"] {
    if let Some(name) = level.strip_prefix(game).and_then(|l| l.strip_prefix('-')) {
      return (game, name);
    }
  }
  ("", level)
}

/// A surface of Jak 1 (pat-surface: goal_src/jak1/engine/collide/pat-h.gc) as Jak 3 has it
/// (goal_src/jak3/...): noentity, nocamera, noedge stay at bits 0-2, the mode moves from bit 3 to
/// 7, the material from 6 to 10 (the same numbers but stone: 0 in Jak 1, 23 in Jak 3; Jak 3's 0 is
/// unknown), nolineofsight from 12 to 16, the event from 14 to 18 (the same numbers). Jak 1's
/// second camera bit (13) has no place in Jak 3.
pub fn jak1_pat_to_jak3(pat: u32) -> u32 {
  let bits = |at: u32, size: u32| (pat >> at) & ((1 << size) - 1);
  let material = match bits(6, 6) {
    0 => 23,
    m => m,
  };
  bits(0, 3) | bits(3, 3) << 7 | material << 10 | bits(12, 1) << 16 | bits(14, 6) << 18
}

/// A level of Jak II or Jak 1 (`game`) made decor of Jak 3 (its nodes from `first`): without its
/// actors (their code is their game's), with its collision (Jak II's surfaces are written as Jak
/// 3's: the same bits, the same materials and events, Jak 3 has more; Jak 1's are converted,
/// jak1_pat_to_jak3), its textures and materials renamed apart from Jak 3's (<game>-...), its
/// pieces marked as its game's, and its groups named <game>-<level>-...: nothing takes it for a
/// level of Jak 3 of the same name (Jak II has a ctyport, a stadium...).
pub fn make_game_level(scene: &mut Scene, first: usize, level: &str, game: &str) {
  let doomed = scene.nodes[first..]
    .iter()
    .filter(|n| n.kind == NodeKind::Actor)
    .map(|n| n.id)
    .collect();
  remove_subtrees(scene, doomed);
  let prefix = format!("{game}-");
  for t in &mut scene.textures {
    if !t.name.starts_with(&prefix) {
      t.name = format!("{prefix}{}", t.name);
    }
  }
  for m in &mut scene.materials {
    if !m.name.starts_with(&prefix) {
      m.name = format!("{prefix}{}", m.name);
    }
  }
  let group = format!("{level}-");
  for n in &mut scene.nodes[first..] {
    if n.name.starts_with(&group)
      && (instance_tree(&n.name)
        || n.name.contains("-tfrag-")
        || n.name == format!("{group}collision")
        || n.name == format!("{group}actors"))
    {
      n.name = format!("{prefix}{}", n.name);
    }
    if n.kind == NodeKind::Render && n.mesh.is_some() {
      n.extras["og_import"] = json!({"game": game, "level": level});
    }
    if game == "jak1"
      && n.kind == NodeKind::Collision
      && let Some(mesh) = n.mesh.as_mut()
    {
      for p in &mut Arc::make_mut(mesh).prims {
        p.tri_pat
          .iter_mut()
          .for_each(|pat| *pat = jak1_pat_to_jak3(*pat));
      }
    }
  }
  // its lighting made again for Jak 3's moods (the game view, the export)
  if game == "jak1" {
    crate::scene::jak1_light::convert_jak1_lighting(scene);
  }
}

pub(crate) fn unique_name(base: &str, used: &mut HashSet<String>) -> String {
  let mut name = base.to_string();
  let mut i = 2;
  while used.contains(&name) {
    name = format!("{base}-{i}");
    i += 1;
  }
  used.insert(name.clone());
  name
}

// ------------------------------------------------------------------------------------------------
// document operations (no editor needed)
// ------------------------------------------------------------------------------------------------

/// ... and not a long narrow piece standing more than 10 m over the level's ground (under a quarter
/// of the ground's area): a wall's top, a walkway (the farms' walls). Unlocks those of the nodes
/// from `first`.
pub fn free_raised_strips(scene: &mut Scene, first: usize) {
  // the ground's floors, the level's ground under a quarter of their area (the lowest first)
  struct G {
    i: usize,
    floor: f32,
    area: f32,
  }
  let mut grounds = Vec::new();
  for (i, n) in scene.nodes.iter().enumerate().skip(first) {
    let Some(mesh) = &n.mesh else { continue };
    if !n.locked || n.kind != NodeKind::Render || n.extras.get("og_terrain").is_none() {
      continue;
    }
    let (floor, area) = piece_floor(mesh, &scene.world(n));
    grounds.push(G { i, floor, area });
  }
  if grounds.len() < 2 {
    return;
  }
  grounds.sort_by(|a, b| a.floor.total_cmp(&b.floor));
  let total: f64 = grounds.iter().map(|g| g.area as f64).sum();
  let mut acc = 0f64;
  let mut level = grounds[0].floor;
  for g in &grounds {
    level = g.floor;
    acc += g.area as f64;
    if acc >= 0.25 * total {
      break;
    }
  }
  let strips: Vec<usize> = grounds
    .iter()
    .filter(|g| {
      let s = scene.world_bounds(&scene.nodes[g.i]).size();
      let (w, l) = (s.x.min(s.z), s.x.max(s.z));
      w < 12.0 && l >= 8.0 * w && g.floor > level + 10.0
    })
    .map(|g| g.i)
    .collect();
  for i in strips {
    scene.nodes[i].locked = false;
    center_piece_origin(&mut scene.nodes[i]);
  }
}

/// Whether a large piece of a level's shell is its ground (locked): large and flat (ground_piece),
/// not named after a structure's texture (a roof, a bridge, a pillar...), and natural ground (sand,
/// grass, rock...) or with nothing under it (not a roof, a ceiling, debris lying on the ground, a
/// water surface)
pub fn level_ground(scene: &Scene, i: usize) -> bool {
  let n = &scene.nodes[i];
  let Some(mesh) = &n.mesh else { return false };
  if !ground_piece(mesh) || structure_texture(&n.name) {
    return false;
  }
  natural_ground(&n.name) || covered_below(scene, i, 1.0) < 0.5
}

/// A project (.glb saved by the editor) into `scene`.
pub fn open_project(scene: &mut Scene, path: &str) -> Result<(), String> {
  let ext = std::path::Path::new(path)
    .extension()
    .map(|e| e.to_string_lossy().to_lowercase())
    .unwrap_or_default();
  if ext != "glb" && ext != "gltf" {
    return Err("not a .glb file".into());
  }
  let o = ImportOptions {
    read_settings: true,
    ..Default::default()
  };
  import_gltf(scene, path, &o)?;
  // projects saved before the ground alone was locked: their large walls and doors are freed; and
  // before the walls standing on a ground had a piece of their own: given one, as a level opened
  let mut i = 0;
  while i < scene.nodes.len() {
    let n = &scene.nodes[i];
    i += 1;
    let Some(mesh) = &n.mesh else { continue };
    if !n.locked || n.kind != NodeKind::Render || n.extras.get("og_terrain").is_none() {
      continue;
    }
    let i = i - 1;
    let split = n.extras.get("og_split").is_some();
    if !ground_piece(mesh) || (!split && !level_ground(scene, i)) {
      let n = &mut scene.nodes[i];
      n.locked = false;
      center_piece_origin(n);
      continue;
    }
    if split || split_ground_piece(scene, i).is_none() {
      continue;
    }
    let g = &mut scene.nodes[i];
    g.extras["og_split"] = json!(true);
    g.locked = g.mesh.as_ref().is_some_and(|m| ground_piece(m));
  }
  free_raised_strips(scene, 0);
  // projects saved before Jak 1's lighting was made again for Jak 3's moods
  crate::scene::jak1_light::convert_jak1_lighting(scene);
  Ok(())
}

/// Writes the document as a project .glb; `bare`: groups written without what they hold (the
/// levels linked into it, saved in their own projects: editor/assembly.rs)
pub fn save_project(scene: &Scene, path: &str, bare: &[u32]) -> Result<(), String> {
  let o = ExportOptions {
    mode: ExportMode::Project,
    bare: bare.to_vec(),
    ..Default::default()
  };
  // write to a temporary file first: a crash while saving must not destroy the project
  let tmp = format!("{path}.tmp");
  export_glb(scene, &tmp, &o)?;
  if std::fs::rename(&tmp, path).is_err() {
    let _ = std::fs::remove_file(path);
    std::fs::rename(&tmp, path).map_err(|_| format!("cannot replace {path}"))?;
  }
  Ok(())
}

/// A level of the library: its decor, its actors with the model the library has for each, and its
/// collision (kept, not shown). The terrain is locked: clicks go to the objects on it. With the
/// game's data: without the creatures and logic actors, the water actors with the model of their
/// look, and the levels the game shows with it (companions, the layers the story lends it: see
/// scene/story). Without `actors`, the level comes without any actor (its objects too): its decor
/// alone.
pub fn open_level(
  scene: &mut Scene,
  library: &AssetLibrary,
  data: Option<&GameData>,
  level: &LevelEntry,
  actors: bool,
) -> Result<(), String> {
  import_gltf(scene, &level.background, &ImportOptions::default())?;
  // the game's name of the level (a copy found in another DGO has its folder named after both)
  scene.settings.level = if level.level.is_empty() {
    level.name.clone()
  } else {
    level.level.clone()
  };
  scene.settings.source_group = level.name.clone();
  prepare_level_nodes(scene, library, data, 0, &level.name, actors);
  let Some(data) = data else { return Ok(()) };
  // the levels the game shows with it, and the layers the story lends it
  let name = scene.settings.level.clone();
  for c in data
    .level(&name)
    .map(|i| i.companions.clone())
    .unwrap_or_default()
  {
    if let Some(c) = library.level(&c) {
      add_extra_level(scene, library, Some(data), c, "og_companion", 0, actors);
    }
  }
  for l in data.layers_of(&name) {
    if let Some(l) = library.level(&l) {
      add_extra_level(scene, library, Some(data), l, "og_layer", 0, actors);
    }
  }
  Ok(())
}

/// Adds a level of the library to a document, at its place in the game's world (the levels' files
/// share the game's coordinates, so levels side by side in the game meet here too): under a group
/// (extras.og_level), with the levels the game shows with it and the layers of its missions under
/// that group. Returns the group.
pub fn add_level(
  scene: &mut Scene,
  library: &AssetLibrary,
  data: Option<&GameData>,
  level: &LevelEntry,
  actors: bool,
) -> Result<u32, String> {
  let name = if level.level.is_empty() {
    &level.name
  } else {
    &level.level
  };
  let group = add_extra_level(scene, library, data, level, "og_level", 0, actors);
  if group == 0 {
    return Err(format!("cannot read {}", level.background));
  }
  let Some(data) = data else { return Ok(group) };
  for c in data
    .level(name)
    .map(|i| i.companions.clone())
    .unwrap_or_default()
  {
    if let Some(l) = library.level(&c) {
      add_extra_level(scene, library, Some(data), l, "og_companion", group, actors);
    }
  }
  for layer in data.layers_of(name) {
    if let Some(l) = library.level(&layer) {
      add_extra_level(scene, library, Some(data), l, "og_layer", group, actors);
    }
  }
  Ok(group)
}

/// Nodes copied with Copy, pasted with Paste: the copied roots with their descendants.
#[derive(Clone, Debug, Default)]
pub struct Clipboard {
  pub nodes: Vec<Node>,
  pub roots: Vec<u32>,
  /// world matrix of each root when it was copied
  pub root_worlds: BTreeMap<u32, Mat4>,
}

impl Clipboard {
  pub fn is_empty(&self) -> bool {
    self.roots.is_empty()
  }
}

pub fn copy_nodes(scene: &Scene, roots: &[u32]) -> Clipboard {
  let mut clip = Clipboard::default();
  let below = scene.descendants_of(roots);
  for (r, &root) in roots.iter().enumerate() {
    let Some(n) = scene.find(root) else { continue };
    clip.roots.push(root);
    clip.root_worlds.insert(root, scene.world(n));
    clip.nodes.push(n.clone());
    clip
      .nodes
      .extend(below[r].iter().filter_map(|&d| scene.find(d).cloned()));
  }
  clip
}

/// Adds copies of the clipboard's nodes (under their old parent when it is still there, at the
/// same place). Returns the new roots.
pub fn paste_nodes(scene: &mut Scene, clip: &Clipboard) -> Vec<u32> {
  let mut ids = HashMap::new();
  for n in &clip.nodes {
    ids.insert(n.id, scene.next_id);
    scene.next_id += 1;
  }
  let mut names: HashSet<String> = scene.nodes.iter().map(|n| n.name.clone()).collect();
  // a copy of a group is a group of its own
  let mut groups: HashMap<u32, u32> = HashMap::new();
  let mut next_group = new_group_id(scene);
  let mut roots = Vec::new();
  for src in &clip.nodes {
    let mut n = src.clone();
    n.id = ids[&src.id];
    let g = group_tag(src);
    if g != 0 {
      let id = *groups.entry(g).or_insert_with(|| {
        next_group += 1;
        next_group - 1
      });
      n.extras["og_group"]["id"] = json!(id);
    }
    let root_world = clip.root_worlds.get(&src.id);
    if let Some(w) = root_world {
      // under its old parent when it is still in the document
      n.parent = if scene.find(src.parent).is_some() {
        src.parent
      } else {
        0
      };
      n.name = unique_name(&src.name, &mut names);
      let parent = if n.parent != 0 {
        scene.world_of(n.parent)
      } else {
        Mat4::identity()
      };
      n.local = Transform::from_matrix(&(parent.inverse() * *w));
    } else {
      n.parent = ids.get(&src.parent).copied().unwrap_or(0);
    }
    if n.kind == NodeKind::Render && n.mesh.is_some() {
      n.extras[K_LIT_HERE] = json!(true);
    }
    if n.kind == NodeKind::Actor {
      // a copied actor is a new one: the game gives it its id, and names it like the others of
      // its type (<type>-<number>)
      if let Some(o) = n.extras.as_object_mut() {
        o.remove("aid");
      }
      let etype = etype_of(&n);
      if root_world.is_some() && !etype.is_empty() {
        names.remove(&n.name);
        let mut i = 1;
        while names.contains(&format!("{etype}-{i}")) {
          i += 1;
        }
        n.name = format!("{etype}-{i}");
        names.insert(n.name.clone());
      }
      let name = n.name.clone();
      if let Some(lump) = n.extras.get_mut("lump").and_then(Value::as_object_mut) {
        lump.insert("name".into(), json!(name));
      }
    }
    let id = scene.add(n);
    if root_world.is_some() {
      roots.push(id);
    }
  }
  roots
}

// ------------------------------------------------------------------------------------------------
// several levels in a document
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LevelRole {
  #[default]
  Main,
  Added,
  Companion,
  Layer,
}

/// A level of the document: the level opened, the levels added (neighbors), the companions and
/// layers of each
#[derive(Clone, Debug, Default, Serialize)]
pub struct DocumentLevel {
  pub name: String,
  pub role: LevelRole,
  /// its group; 0 for the level opened
  pub group: u32,
  /// companions and layers: the group of the level they come with, 0 the one opened
  pub host: u32,
  /// Added: shown to compare with (the game's level a new one replaces)
  pub reference: bool,
  /// shown in the view (the level opened: one of its elements at least)
  pub shown: bool,
  /// a level of the user's (a project): its name, "" for a level of the game
  pub project: String,
  /// the level of the game it replaces (ctyrenew in place of ctysluma), ""
  pub replaces: String,
  /// a level of the game's library (the one opened or added, not a reference): Reset the level
  /// makes it as the game has it again (reset_level)
  pub game: bool,
}

/// The levels read on a worker thread, and what the document's levels were last found to be.
#[derive(Default)]
pub(crate) struct LevelJobs {
  /// the level being opened
  pub opening: Option<String>,
  /// the level being added, and whether as a reference
  pub adding: Option<(String, bool)>,
  /// why the last level could not be added, "" when it was
  pub add_error: String,
  /// counts the additions finished (the remote waits on it)
  pub levels_added: u64,
  cache: Mutex<Option<((u64, u64, usize), Arc<Vec<DocumentLevel>>)>>,
}

impl Editor {
  /// `add_jak1_crates`: the crates of the document's levels of Jak 1 that their conversion left out
  /// (add_jak1_crates), one undo step. Answers how many.
  pub fn add_missing_jak1_crates(&mut self) -> usize {
    let c = NodeChange::new(&self.scene);
    let library = self.game_library("jak1").clone();
    let n = add_jak1_crates(&mut self.scene, &library);
    if n > 0 {
      self
        .history
        .push(c.commit(&self.scene, strf!(tr("undo.jak1_crates"), n), None));
    }
    n
  }

  /// Opens a level of the library of `game` ("" Jak 3; "jak1", "jak2": its decor made Jak 3's) on
  /// a worker thread; the document is replaced when it is read.
  pub fn load_level(&mut self, name: &str, game: &str) -> Result<(), String> {
    if self.levels.opening.is_some() {
      log_warn!("%s", tr("log.level_busy"));
      return Err(tr("log.level_busy").to_string());
    }
    let lib = self.game_library(game).clone();
    let Some(entry) = lib.level(name).cloned() else {
      return Err(format!("no level '{name}' in the library"));
    };
    let (game, other) = (game.to_string(), matches!(game, "jak1" | "jak2"));
    self.stop_placement();
    let shown = document_level_name(&game, name);
    self.levels.opening = Some(shown.clone());
    // a level of the game: seen as the game draws it
    self.view.game_view = self.view.game_view_ready;
    let data = if other { None } else { self.game_data() };
    let actors = self.load_actors && !other;
    log_info!(tr("log.level_opening"), name);
    let label = strf!(tr("log.level_opening"), name);
    self.run_job(
      "open_level",
      label,
      move || {
        let mut s = Scene::new();
        if let Err(e) = open_level(&mut s, &lib, data.as_deref(), &entry, actors) {
          log_error!("%s: %s", &entry.background, e);
          return None;
        }
        if other {
          // Jak II's, Jak 1's: its decor, made Jak 3's, a level of its own
          make_game_level(&mut s, 0, &entry.name, &game);
          s.settings.level = document_level_name(&game, &entry.name);
          s.settings.source_group = s.settings.level.clone();
        }
        Some(s)
      },
      |ed, s| ed.level_opened(s),
    );
    Ok(())
  }

  // poll_level_opening
  fn level_opened(&mut self, loaded: Option<Scene>) {
    let name = self.levels.opening.take().unwrap_or_default();
    let Some(loaded) = loaded else {
      log_error!(tr("log.level_failed"), &name);
      return;
    };
    self.new_document();
    self.scene = loaded;
    // a level made from it is for the game chosen last (Prefs::game)
    self.scene.settings.game = crate::scene::level_game(&crate::prefs::Prefs::get().game);
    self.history.clear();
    // the game's light sources and nav meshes of it, as it was opened (nothing to save)
    self.load_game_extras();
    self.saved_revision = self.history.revision();
    self.story_document_changed();
    self.frame_all();
    let actors = self
      .scene
      .nodes
      .iter()
      .filter(|n| n.kind == NodeKind::Actor)
      .count();
    log_info!(tr("log.level_opened"), &name, actors);
  }

  /// The document's levels (found again when the document changes)
  pub fn document_levels(&self) -> Arc<Vec<DocumentLevel>> {
    let key = (
      self.history.revision(),
      self.scene_epoch,
      self.scene.nodes.len(),
    );
    let mut cache = self.levels.cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((k, levels)) = cache.as_ref()
      && *k == key
    {
      return levels.clone();
    }
    let levels = Arc::new(self.find_document_levels());
    *cache = Some((key, levels.clone()));
    levels
  }

  fn find_document_levels(&self) -> Vec<DocumentLevel> {
    let mut out = Vec::new();
    if !self.document_open() {
      return out;
    }
    out.push(DocumentLevel {
      name: self.scene.settings.level.clone(),
      shown: self.level_shown(0),
      project: if !self.scene.settings.project.is_empty() {
        self.scene.settings.project.clone()
      } else if self.project_path.is_empty() {
        String::new()
      } else {
        self.project_name()
      },
      replaces: self.scene.settings.replaces.clone(),
      game: self.library_level(&self.scene.settings.level).is_some(),
      ..Default::default()
    });
    let by_id: HashMap<u32, &Node> = self.scene.nodes.iter().map(|n| (n.id, n)).collect();
    let host_of = |n: &Node| -> u32 {
      let mut p = by_id.get(&n.parent);
      let mut guard = 0;
      while let Some(node) = p {
        if node.extras.get("og_level").is_some() {
          return node.id;
        }
        guard += 1;
        if guard > 1000 {
          break;
        }
        p = by_id.get(&node.parent);
      }
      0
    };
    for n in &self.scene.nodes {
      if n.kind != NodeKind::Group {
        continue;
      }
      for (key, role) in [
        ("og_level", LevelRole::Added),
        ("og_companion", LevelRole::Companion),
        ("og_layer", LevelRole::Layer),
      ] {
        let Some(name) = n.extras.get(key).and_then(Value::as_str) else {
          continue;
        };
        let host = host_of(n);
        // the levels a linked level holds: a part of it
        if role == LevelRole::Added && host != 0 {
          continue;
        }
        let link = n.extras[super::assembly::K_LINK].is_string();
        let reference = role == LevelRole::Added
          && n
            .extras
            .get("og_reference")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        out.push(DocumentLevel {
          name: name.to_string(),
          role,
          group: n.id,
          host: if role == LevelRole::Added { 0 } else { host },
          project: if link {
            name.to_string()
          } else {
            String::new()
          },
          replaces: if role == LevelRole::Added {
            self.level_replaces(n.id)
          } else {
            String::new()
          },
          reference,
          shown: n.visible,
          game: role == LevelRole::Added
            && !link
            && !reference
            && self.library_level(name).is_some(),
        });
      }
    }
    out
  }

  pub fn level_in_document(&self, name: &str) -> bool {
    self
      .document_levels()
      .iter()
      .any(|l| l.name == name && l.role != LevelRole::Layer && !l.reference)
  }

  /// A level of the library added on a worker thread, then to the document (undoable) when ready;
  /// `reference`: shown to compare with, washed in blue, not selected nor exported (the level the
  /// document replaces, as the game has it)
  pub fn add_level_to_document(
    &mut self,
    level: &str,
    reference: bool,
    game: &str,
  ) -> Result<(), String> {
    let fail = |key: &str| Err(tr_err(key, level));
    if !self.document_open() {
      return fail("levels.add.no_document");
    }
    if self.levels.adding.is_some() || self.levels.opening.is_some() {
      return fail("levels.add.busy");
    }
    let lib = self.game_library(game).clone();
    let Some(entry) = lib.level(level).cloned() else {
      return Err(format!("no level '{level}' in the library"));
    };
    let (game, other) = (game.to_string(), matches!(game, "jak1" | "jak2"));
    // a level is in the document once; the reference of the level replaced may join a document
    // made from that very level
    let name = document_level_name(&game, level);
    let taken = self.document_levels().iter().any(|l| {
      l.name == name
        && l.role != LevelRole::Layer
        && if reference { l.reference } else { !l.reference }
    });
    if taken || (!reference && self.level_in_document(&name)) {
      return fail("levels.add.already");
    }
    self.stop_placement();
    self.levels.adding = Some((name.clone(), reference));
    let data = if other { None } else { self.game_data() };
    let actors = self.load_actors && !other;
    log_info!(tr("log.level_adding"), level);
    let label = strf!(tr("log.level_adding"), level);
    self.run_job(
      "add_level",
      label,
      move || {
        let mut s = Scene::new();
        let group = match add_level(&mut s, &lib, data.as_deref(), &entry, actors) {
          Ok(g) => g,
          Err(e) => {
            log_error!("%s", e);
            return None;
          }
        };
        if other {
          make_game_level(&mut s, 0, &entry.name, &game);
          let g = s.find_mut(group).unwrap();
          g.name = name.clone();
          g.extras["og_level"] = json!(name);
        }
        if reference {
          s.find_mut(group).unwrap().extras["og_reference"] = json!(true);
        }
        Some(s)
      },
      |ed, s| ed.level_added(s),
    );
    Ok(())
  }

  /// `list_projects`: the projects of <library>/projects as the Levels tab lists the game's
  /// levels: `{levels: [{name, dgo, background, mtime, listed, in_document, project}]}`, `dgo` the
  /// folder grouping some of them (projects/<group>/<name>/<name>.glb), `background` the project's
  /// file, `project` the name of a project of levels (the Projects menu), "" for a level
  pub fn list_projects(&self) -> Value {
    let root = std::path::PathBuf::from(self.projects_root());
    let mut found = Vec::new();
    let dirs = |d: &std::path::Path| -> Vec<std::path::PathBuf> {
      let mut v: Vec<_> = std::fs::read_dir(d)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
      v.sort();
      v
    };
    let name_of = |p: &std::path::Path| {
      p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
    };
    for d in dirs(&root) {
      // a project; a folder of projects (the levels of one world), the project linking them too
      let glb = d.join(format!("{}.glb", name_of(&d)));
      if glb.is_file() {
        found.push((String::new(), glb));
      }
      for sub in dirs(&d) {
        let glb = sub.join(format!("{}.glb", name_of(&sub)));
        if glb.is_file() {
          found.push((name_of(&d), glb));
        }
      }
    }
    let doc = self.document_levels();
    let open = std::fs::canonicalize(&self.project_path).ok();
    let levels: Vec<Value> = found
      .into_iter()
      .map(|(group, glb)| {
        let name = glb
          .file_stem()
          .unwrap_or_default()
          .to_string_lossy()
          .into_owned();
        let state = if open.as_ref() == std::fs::canonicalize(&glb).ok().as_ref() {
          "open"
        } else if doc
          .iter()
          .any(|d| d.name == name && d.role == LevelRole::Added)
        {
          "added"
        } else {
          ""
        };
        json!({
          "name": name, "dgo": group, "listed": true, "in_document": state,
          "project": super::assembly::project_title(&glb),
          "background": glb.to_string_lossy().replace('\\', "/"),
          "mtime": crate::io::asset_library::file_mtime(&glb),
        })
      })
      .collect();
    json!({ "levels": levels })
  }

  /// A project of the library linked into the document (`add_project {path}`), as a level of the
  /// game is added: under a group of its name (og_level, og_project: editor/assembly.rs), never
  /// exported with the document; saving the document writes it back into its own project. On a
  /// worker thread, undoable.
  pub fn add_project_to_document(&mut self, path: &str) -> Result<(), String> {
    let name = std::path::Path::new(path)
      .file_stem()
      .unwrap_or_default()
      .to_string_lossy()
      .into_owned();
    let fail = |key: &str| Err(tr_err(key, &name));
    if !self.document_open() {
      return fail("levels.add.no_document");
    }
    if self.levels.adding.is_some() || self.levels.opening.is_some() {
      return fail("levels.add.busy");
    }
    let same = |a: &str| std::fs::canonicalize(a).ok() == std::fs::canonicalize(path).ok();
    if same(&self.project_path) || self.level_in_document(&name) {
      return fail("levels.add.already");
    }
    self.stop_placement();
    self.levels.adding = Some((name.clone(), false));
    log_info!(tr("log.level_adding"), &name);
    let label = strf!(tr("log.level_adding"), &name);
    let library = self.library_dir();
    let link = super::assembly::link_to(&library, path);
    self.run_job(
      "add_level",
      label,
      move || {
        let mut s = Scene::new();
        let group = s.add(Node {
          name: name.clone(),
          kind: NodeKind::Group,
          extras: json!({ "og_level": name, "og_project": link }),
          ..Default::default()
        });
        if let Err(e) = super::assembly::read_linked_level(&mut s, group, &library) {
          log_error!("%s: %s", &link, &e);
          return None;
        }
        Some(s)
      },
      |ed, s| ed.level_added(s),
    );
    Ok(())
  }

  // poll_level_adding
  fn level_added(&mut self, loaded: Option<Scene>) {
    let name = self.levels.adding.take().map(|a| a.0).unwrap_or_default();
    self.levels.levels_added += 1;
    let Some(loaded) = loaded else {
      self.levels.add_error = strf!(tr("log.level_add_failed"), &name);
      log_error!("%s", &self.levels.add_error);
      return;
    };
    self.levels.add_error.clear();
    let elements = loaded
      .nodes
      .iter()
      .filter(|n| n.kind == NodeKind::Render || n.kind == NodeKind::Actor)
      .count();
    let change = NodeChange::new(&self.scene);
    self.scene.append(loaded);
    // its light sources and nav meshes from the game, added with it
    self.load_game_extras();
    self
      .history
      .push(change.commit(&self.scene, strf!(tr("undo.add_level"), &name), None));
    self.story_document_changed();
    self.frame_all();
    log_info!(tr("log.level_added"), &name, elements);
  }

  pub fn remove_document_level(&mut self, group: u32) -> Result<(), String> {
    let Some(g) = self
      .scene
      .find(group)
      .filter(|g| g.extras.get("og_level").is_some())
    else {
      return Err(tr("levels.remove.not_added").to_string());
    };
    let name = g.name.clone();
    let mut change = NodeChange::new(&self.scene);
    change.save_subtree(&self.scene, group);
    let gone = self.scene.descendants(group);
    self.scene.remove(&[group]);
    self
      .history
      .push(change.commit(&self.scene, strf!(tr("undo.remove_level"), &name), None));
    for id in gone {
      self.selection.remove(&id);
    }
    self.selection.remove(&group);
    self.fix_primary();
    self.story_document_changed();
    log_info!(tr("log.level_removed"), &name);
    Ok(())
  }

  /// A level the document names (document_level_name) in its game's library: its game, its entry
  fn library_level(&self, name: &str) -> Option<(&'static str, LevelEntry)> {
    let (game, level) = split_document_level(name);
    self
      .game_library(game)
      .level(level)
      .cloned()
      .map(|e| (game, e))
  }

  /// `reset_level {group}`: a level of the game in the document (`group`, 0 the one opened) as
  /// the game has it: read again from the library on a worker thread, then in place of the
  /// document's (its changes and what was placed in it gone), one undo step
  pub fn reset_level(&mut self, group: u32) -> Result<(), String> {
    let name = self
      .document_levels()
      .iter()
      .find(|l| l.game && l.group == group)
      .map(|l| l.name.clone())
      .ok_or_else(|| tr("levels.reset.not_game").to_string())?;
    if self.levels.adding.is_some() || self.levels.opening.is_some() {
      return Err(tr_err("levels.add.busy", &name));
    }
    let (game, entry) = self
      .library_level(&name)
      .ok_or_else(|| tr("levels.reset.not_game").to_string())?;
    let other = matches!(game, "jak1" | "jak2");
    let lib = self.game_library(game).clone();
    let data = if other { None } else { self.game_data() };
    let actors = self.load_actors && !other;
    self.stop_placement();
    self.levels.adding = Some((name.clone(), false));
    let label = strf!(tr("log.level_resetting"), &name);
    log_info!("%s", &label);
    self.run_job(
      "add_level",
      label,
      move || {
        let mut s = Scene::new();
        let read = if group == 0 {
          open_level(&mut s, &lib, data.as_deref(), &entry, actors).map(|_| 0)
        } else {
          add_level(&mut s, &lib, data.as_deref(), &entry, actors)
        };
        let g = match read {
          Ok(g) => g,
          Err(e) => {
            log_error!("%s", e);
            return None;
          }
        };
        if other {
          make_game_level(&mut s, 0, &entry.name, game);
          if g != 0
            && let Some(n) = s.find_mut(g)
          {
            n.name = name.clone();
            n.extras["og_level"] = json!(name);
          }
        }
        Some(s)
      },
      move |ed, s| ed.level_reset(group, s),
    );
    Ok(())
  }

  // the level read again in place of the document's
  fn level_reset(&mut self, group: u32, loaded: Option<Scene>) {
    let name = self.levels.adding.take().map(|a| a.0).unwrap_or_default();
    let Some(loaded) = loaded else {
      log_error!(tr("log.level_add_failed"), &name);
      return;
    };
    // what the document has of it: its group, or the level opened's root elements (its nav meshes
    // too), the levels added left
    let old: Vec<u32> = if group != 0 {
      vec![group]
    } else {
      self
        .scene
        .nodes
        .iter()
        .filter(|n| n.parent == 0 && n.extras.get("og_level").is_none())
        .map(|n| n.id)
        .collect()
    };
    let mut change = NodeChange::new(&self.scene);
    change.save_subtrees(&self.scene, &old);
    let mut gone: HashSet<u32> = old.iter().copied().collect();
    for below in self.scene.descendants_of(&old) {
      gone.extend(below);
    }
    self.scene.remove(&old);
    self.selection.retain(|id| !gone.contains(id));
    self.fix_primary();
    self.scene.append(loaded);
    // its light sources and nav meshes from the game, as when it was opened
    self.load_game_extras();
    self
      .history
      .push(change.commit(&self.scene, strf!(tr("undo.reset_level"), &name), None));
    self.story_document_changed();
    log_info!(tr("log.level_reset"), &name);
  }

  /// Where most of a level of the document is (0: the level opened, its collision left out)
  pub fn document_level_bounds(&self, group: u32) -> AABB {
    let cache = self.scene.cache();
    let nodes = &self.scene.nodes;
    let index: HashMap<u32, usize> = nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
    // the level each node belongs to: the first level group above it (companions and layers go
    // with their own group), else the level opened
    let level_of = |i: usize| -> u32 {
      let mut cur = i;
      for _ in 0..1000 {
        let n = &nodes[cur];
        if n.kind == NodeKind::Group
          && ["og_level", "og_companion", "og_layer"]
            .iter()
            .any(|k| n.extras.get(*k).is_some())
        {
          return n.id;
        }
        match index.get(&n.parent) {
          Some(&p) if n.parent != 0 => cur = p,
          _ => return 0,
        }
      }
      0
    };
    let boxes: Vec<AABB> = (0..nodes.len().min(cache.count))
      .filter(|&i| nodes[i].kind == NodeKind::Render && cache.bounds[i].valid())
      .filter(|&i| level_of(i) == group)
      .map(|i| cache.bounds[i])
      .collect();
    // where most of the level is: some levels hold a piece far away from the rest
    focus_box(&boxes)
  }

  /// A whole level, to move it: an added level's group, or the root elements of the level opened
  /// (with its companions and layers, without the levels added nor the nav meshes)
  pub fn document_level_roots(&self, group: u32) -> Vec<u32> {
    if group != 0 {
      return self
        .scene
        .find(group)
        .map(|_| vec![group])
        .unwrap_or_default();
    }
    self
      .scene
      .nodes
      .iter()
      .filter(|n| {
        n.parent == 0 && n.kind != NodeKind::NavMesh && n.extras.get("og_level").is_none()
      })
      .map(|n| n.id)
      .collect()
  }

  /// A level of the document shown in the view or not (`group` 0: the level opened, all its
  pub fn level_shown(&self, group: u32) -> bool {
    self
      .document_level_roots(group)
      .iter()
      .any(|&id| self.scene.find(id).is_some_and(|n| n.visible))
  }

  /// `set_level_shown {group, visible}`: a level of the document shown or hidden in the view, the
  /// level opened too (`group` 0: its elements), one undo step (undo.visibility)
  pub fn set_level_shown(&mut self, group: u32, visible: bool) {
    let roots = self.document_level_roots(group);
    if roots.is_empty() {
      return;
    }
    let mut c = NodeChange::new(&self.scene);
    for &id in &roots {
      c.save(&self.scene, id);
    }
    for &id in &roots {
      if let Some(n) = self.scene.find_mut(id) {
        n.visible = visible;
      }
    }
    self.scene.begin_frame();
    self
      .history
      .push(c.commit(&self.scene, tr("undo.visibility"), None));
  }

  /// the root elements of the document's own level
  pub fn own_level_roots(&self) -> Vec<u32> {
    self.document_level_roots(0)
  }

  pub fn own_level_bounds(&self) -> AABB {
    self.document_level_bounds(0)
  }

  /// Replacing a level of the game (scene.settings.replaces): the document's own level moved so
  /// that its middle and its bottom are where the replaced level's are (the reference shown)
  pub fn align_to_replaced(&mut self) -> Result<(), String> {
    let level = self.scene.settings.replaces.clone();
    let fail = |key: &str| Err(tr_err(key, &level));
    if level.is_empty() {
      return fail("replace.none");
    }
    // where the level replaced is: the reference shown (the game's level as it is)
    let mut target = AABB::default();
    for l in self.document_levels().iter() {
      if l.reference && l.name == level {
        target = self.document_level_bounds(l.group);
      }
    }
    if !target.valid() {
      return fail("replace.show_first");
    }
    let own = self.own_level_bounds();
    let roots = self.own_level_roots();
    if !own.valid() || roots.is_empty() {
      return fail("replace.empty");
    }
    let offset = Vec3::new(
      target.center().x - own.center().x,
      target.lo.y - own.lo.y,
      target.center().z - own.center().z,
    );
    self.move_roots(
      &roots,
      Mat4::translate(offset),
      strf!(tr("undo.align_replaced"), &level),
    );
    log_info!(
      tr("log.aligned_replaced"),
      &level,
      offset.x,
      offset.y,
      offset.z
    );
    Ok(())
  }

  /// The document's own level turned around its middle
  pub fn turn_own_level(&mut self, degrees: f32) {
    let own = self.own_level_bounds();
    let roots = self.own_level_roots();
    if !own.valid() || roots.is_empty() {
      return;
    }
    let c = own.center();
    let turn = Mat4::translate(c)
      * Mat4::rotate(Quat::axis_angle(Vec3::new(0.0, 1.0, 0.0), radians(degrees)))
      * Mat4::translate(-c);
    self.move_roots(&roots, turn, tr("undo.turn_level").to_string());
  }

  // each of `roots` moved by `m` in the world, one undo step
  fn move_roots(&mut self, roots: &[u32], m: Mat4, label: String) {
    let mut change = NodeChange::new(&self.scene);
    for &id in roots {
      change.save(&self.scene, id);
      let w = self.scene.world_of(id);
      self.scene.set_world(id, &(m * w));
    }
    self.history.push(change.commit(&self.scene, label, None));
  }

  /// the added level's group the node is in, 0 for the one opened
  pub fn level_of_node(&self, id: u32) -> u32 {
    let mut n = self.scene.find(id);
    let mut guard = 0;
    while let Some(node) = n {
      if node.kind == NodeKind::Group && node.extras.get("og_level").is_some() {
        return node.id;
      }
      guard += 1;
      if node.parent == 0 || guard > 1000 {
        break;
      }
      n = self.scene.find(node.parent);
    }
    0
  }

  /// roughly: within the camera's field of view and not past its far plane (a cone, not the exact
  /// frustum: good enough to decide whether a point needs framing to be seen)
  pub fn camera_sees(&self, p: Vec3) -> bool {
    let to = p - self.camera.pos;
    let dist = length(to);
    if dist < 1e-3 {
      return true;
    }
    if dist > super::CameraState::ZFAR {
      return false;
    }
    // a bit tighter than the actual field of view: near the edge, "visible" is not "easy to grab"
    let cos_fov = (radians(self.camera.fov) * 0.5 * 0.85).cos();
    dot(to * (1.0 / dist), self.camera.forward()) > cos_fov
  }

  /// The camera frames a box, keeping its orientation: computed here (the MCP tools answer it at
  /// once, as the C++ did), then given to the viewport (jle:request; the box for its speed).
  pub(crate) fn frame_box(&mut self, b: AABB) {
    if b.valid() {
      self.camera.frame(b);
      let c = self.camera;
      self.request(
        json!({"kind": "camera", "pos": c.pos, "yaw": c.yaw, "pitch": c.pitch,
        "frame": {"lo": b.lo, "hi": b.hi}}),
      );
    }
  }

  /// Everything framed, from above at an angle (app.cpp frame_all): a level opened or added, a
  /// project opened, Home
  pub fn frame_all(&mut self) {
    self.camera.yaw = 0.6;
    self.camera.pitch = -0.45;
    let b = self.scene.focus_bounds();
    self.frame_box(b);
  }

  /// A whole level selected (Ctrl+L): its group, or the roots of the level opened
  pub fn select_level(&mut self, group: u32) {
    let roots = self.document_level_roots(group);
    self.selection = roots.iter().copied().collect();
    self.primary = roots.first().copied().unwrap_or(0);
    if roots.is_empty() {
      return;
    }
    let name = match self.scene.find(group).filter(|_| group != 0) {
      Some(g) => g.name.clone(),
      None => self.scene.settings.level.clone(),
    };
    log_info!(tr("log.level_selected"), &name, roots.len());
    // its gizmo stands in the middle of the level: without this, it can land off-screen (a level
    // is large, and the camera was looking at only part of it, or away from it)
    let b = self.document_level_bounds(group);
    if b.valid() && !self.camera_sees(b.center()) {
      self.frame_box(b);
    }
  }

  /// the assembly the element is part of, all of it (scene/assemblies): a house with its facades,
  /// roof and windows
  pub fn select_assembly(&mut self, id: u32) {
    let mut members = assembly_of(&find_assemblies(&mut self.scene, K_ASSEMBLY_MAX_SIZE), id);
    if members.is_empty() {
      members = vec![id]; // the ground, a detail of it, an actor: itself
    }
    self.selection = members.iter().copied().collect();
    self.primary = id;
    log_info!(tr("log.assembly_selected"), members.len());
    let cache = self.scene.cache();
    let mut b = AABB::default();
    for &m in &members {
      if let Some(i) = self.scene.index_of(m) {
        b.add_box(&cache.bounds[i]);
      }
    }
    if b.valid() && !self.camera_sees(b.center()) {
      self.frame_box(b);
    }
  }

  /// where two levels of the document meet: the overlap of their boxes (a few meters around the
  /// seam), invalid when they do not touch
  pub fn document_junction(&self, group_a: u32, group_b: u32) -> AABB {
    let a = self.document_level_bounds(group_a).expanded(8.0);
    let b = self.document_level_bounds(group_b).expanded(8.0);
    let mut out = AABB::default();
    if !a.valid() || !b.valid() {
      return out;
    }
    let lo = crate::math::vmax(a.lo, b.lo);
    let hi = crate::math::vmin(a.hi, b.hi);
    if lo.x > hi.x || lo.y > hi.y || lo.z > hi.z {
      return out;
    }
    out.add(lo);
    out.add(hi);
    out
  }

  /// the levels the game displays with those of the document (its data), in the library and not
  /// in the document yet
  pub fn document_neighbors(&mut self) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Some(data) = self.document_game_data() else {
      return out;
    };
    let levels = self.document_levels();
    for l in levels.iter().filter(|l| l.role != LevelRole::Layer) {
      let Some(info) = data.level(&l.name) else {
        continue;
      };
      for n in &info.neighbors {
        if !self.library.level(n).is_some_and(|e| e.listed) || out.contains(n) {
          continue;
        }
        if !levels
          .iter()
          .any(|d| &d.name == n && d.role != LevelRole::Layer)
        {
          out.push(n.clone());
        }
      }
    }
    out
  }

  /// The game's lighting (the 8 palettes of each vertex) of the levels' decor that misses it (a
  /// document made before the extraction kept it): from the levels as extracted, piece by piece
  /// where its mesh is the same. How many pieces got it back.
  pub fn restore_level_lighting(&mut self) -> usize {
    // a piece's place in its level: the names from its draw group (<level>-tfrag-*, -tie-*,
    // -shrub-*) down to it, and that level
    fn place(s: &Scene, n: &Node) -> Option<(String, String)> {
      let mut path = n.name.clone();
      let mut p = s.find(n.parent).filter(|_| n.parent != 0);
      while let Some(node) = p {
        path = format!("{}/{path}", node.name);
        for group in ["-tfrag-", "-tie-", "-shrub-"] {
          if let Some(at) = node.name.rfind(group)
            && at > 0
            && (group == "-tfrag-" || instance_tree(&node.name))
          {
            return Some((path, node.name[..at].to_string()));
          }
        }
        p = s.find(node.parent).filter(|_| node.parent != 0);
      }
      None
    }
    // level -> the pieces without their lighting
    let mut missing: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, n) in self.scene.nodes.iter().enumerate() {
      let Some(mesh) = &n.mesh else { continue };
      if n.kind != NodeKind::Render || n.tod.as_ref().is_some_and(|t| t.fits(mesh)) {
        continue;
      }
      if let Some((_, level)) = place(&self.scene, n) {
        missing.entry(level).or_default().push(i);
      }
    }
    let mut restored = 0;
    for (level, pieces) in missing {
      let Some(entry) = self.library.level(&level) else {
        continue;
      };
      let mut original = Scene::new();
      if let Err(e) = import_gltf(&mut original, &entry.background, &ImportOptions::default()) {
        log_warn!("%s: %s", &entry.background, e);
        continue;
      }
      let mut by_place: HashMap<String, (Arc<TodColors>, usize)> = HashMap::new();
      for (i, n) in original.nodes.iter().enumerate() {
        if let Some(tod) = &n.tod
          && let Some((path, _)) = place(&original, n)
        {
          by_place.entry(path).or_insert((tod.clone(), i));
        }
      }
      let mut materials_done = BTreeSet::new();
      for i in pieces {
        let Some((path, _)) = place(&self.scene, &self.scene.nodes[i]) else {
          continue;
        };
        let Some((tod, o)) = by_place.get(&path) else {
          continue;
        };
        let n = &self.scene.nodes[i];
        let mesh = n.mesh.clone().unwrap();
        if !tod.fits(&mesh) {
          continue;
        }
        self.scene.nodes[i].tod = Some(tod.clone());
        restored += 1;
        // and how the game draws its materials, as extracted now (a wall blended with its depth
        // written, a see-through surface), each material once
        let Some(omesh) = original.nodes[*o].mesh.clone() else {
          continue;
        };
        for (p, op) in mesh.prims.iter().zip(&omesh.prims) {
          let (dm, om) = (p.material, op.material);
          if dm < 0
            || dm as usize >= self.scene.materials.len()
            || om < 0
            || om as usize >= original.materials.len()
            || !materials_done.insert(dm)
          {
            continue;
          }
          let was = &original.materials[om as usize];
          let d = &mut self.scene.materials[dm as usize];
          if d.name != was.name || d.blend != was.blend {
            continue;
          }
          d.translucent = was.translucent;
          if d.alpha == crate::scene::AlphaMode::Blend && was.alpha == crate::scene::AlphaMode::Mask
          {
            d.alpha = crate::scene::AlphaMode::Mask;
          }
        }
      }
    }
    if restored > 0 {
      self.scene_changed();
    }
    restored
  }

  /// The particle effects of the document's levels as the game has them (steam, sparks, lights)
  /// added back where the document has none (a project made before the editor kept them, effects
  /// deleted); not those whose decor was taken out of the level. Undoable. How many were added,
  /// and how many were left out.
  pub fn restore_level_effects(&mut self) -> (usize, usize) {
    let mut left_out = 0;
    let Some(data) = self.document_game_data() else {
      return (0, 0);
    };
    // the draw groups of an extracted level: <level>-tfrag-*, -tie-*, -shrub-*
    fn in_decor(s: &Scene, n: &Node) -> bool {
      let mut p = s.find(n.parent).filter(|_| n.parent != 0);
      while let Some(node) = p {
        if ["-tfrag-", "-tie-", "-shrub-"]
          .iter()
          .any(|g| node.name.contains(g))
        {
          return true;
        }
        p = s.find(node.parent).filter(|_| node.parent != 0);
      }
      false
    }
    let change = NodeChange::new(&self.scene);
    let mut added = 0;
    let levels = self.document_levels();
    for level in levels.iter() {
      if level.reference || !matches!(level.role, LevelRole::Main | LevelRole::Added) {
        continue;
      }
      let Some(entry) = self.library.level(&level.name) else {
        continue;
      };
      let mut original = Scene::new();
      if let Err(e) = import_gltf(&mut original, &entry.background, &ImportOptions::default()) {
        log_warn!("%s: %s", &entry.background, e);
        continue;
      }
      // what the document has of that level: its actors by name, its decor where it is
      let mut actors = HashSet::new();
      let mut decor: HashMap<String, AABB> = HashMap::new();
      let mut actors_group = 0;
      for n in &self.scene.nodes {
        if self.level_of_node(n.id) != level.group {
          continue;
        }
        if n.kind == NodeKind::Actor {
          actors.insert(n.name.clone());
        } else if n.kind == NodeKind::Render && n.mesh.is_some() && in_decor(&self.scene, n) {
          decor.insert(n.name.clone(), self.scene.world_bounds(n));
        } else if n.kind == NodeKind::Group && n.name == format!("{}-actors", level.name) {
          actors_group = n.id;
        }
      }
      if actors_group == 0 {
        actors_group = level.group;
      }
      // the decor of the level as the game has it, and whether the document still has each piece
      let mut pieces: Vec<(AABB, bool)> = Vec::new();
      for n in &original.nodes {
        if n.kind != NodeKind::Render || n.mesh.is_none() || !in_decor(&original, n) {
          continue;
        }
        let was = original.world_bounds(n);
        let kept = decor
          .get(&n.name)
          .is_some_and(|b| length(b.lo - was.lo) < 0.05 && length(b.hi - was.hi) < 0.05);
        pieces.push((was, kept));
      }
      let into = if actors_group != 0 {
        self.scene.world_of(actors_group).inverse()
      } else {
        Mat4::identity()
      };
      for n in &original.nodes {
        if n.kind != NodeKind::Actor || actors.contains(&n.name) || !data.is_effect(&etype_of(n)) {
          continue;
        }
        let world = original.world(n);
        let at = world.point(Vec3::default());
        // the decor it comes out of (within 1.5 m): taken out of the level, the effect goes with it
        let near: Vec<bool> = pieces
          .iter()
          .filter(|p| p.0.expanded(1.5).contains(at))
          .map(|p| p.1)
          .collect();
        if !near.is_empty() && !near.contains(&true) {
          left_out += 1;
          continue;
        }
        let mut a = n.clone();
        a.id = 0;
        a.parent = actors_group;
        a.local = Transform::from_matrix(&(into * world));
        let w = Transform::from_matrix(&world);
        a.extras["og_origin"] = json!([w.t.x, w.t.y, w.t.z, w.r.x, w.r.y, w.r.z, w.r.w]);
        self.scene.add(a);
        added += 1;
      }
    }
    if added > 0 {
      self
        .history
        .push(change.commit(&self.scene, strf!(tr("undo.restore_effects"), added), None));
      self.story_document_changed();
    }
    (added, left_out)
  }

  // ----------------------------------------------------------------------------------------------
  // the story view
  // ----------------------------------------------------------------------------------------------

  /// the states of a level: 1, then each step where it changes ("" the level opened)
  pub fn story_states(&self, level: &str) -> Vec<i32> {
    let mut out = vec![1];
    let changes = if level.is_empty() {
      Some(&self.story_steps)
    } else {
      self.level_story_steps.get(level)
    };
    if let Some(c) = changes {
      out.extend(c);
    }
    out
  }

  /// the story view: after a new document, after the view or the document's levels changed
  pub fn story_document_changed(&mut self) {
    let data = self.document_game_data();
    self.story_steps = data
      .as_ref()
      .map(|d| story_changes(&self.scene, d, ""))
      .unwrap_or_default();
    // each level added changes at its own steps
    self.level_story_steps.clear();
    if let Some(d) = &data {
      for l in self.document_levels().iter() {
        if l.role == LevelRole::Added {
          let steps = story_changes(&self.scene, d, &l.name);
          self.level_story_steps.insert(l.name.clone(), steps);
        }
      }
    }
    if !self.story_level.is_empty() && !self.level_story_steps.contains_key(&self.story_level) {
      self.story_level.clear();
    }
    if let Some(d) = data.filter(|d| d.has_story()) {
      self.story.step = self.story.step.clamp(1, d.step_count());
    }
    self.apply_story_view();
    self.update_ocean();
  }

  pub fn set_story_view(&mut self, view: StoryView) {
    self.story = view;
    if let Some(d) = self.document_game_data().filter(|d| d.has_story()) {
      self.story.step = self.story.step.clamp(1, d.step_count());
    }
    self.apply_story_view();
    self.update_ocean();
  }

  pub fn apply_story_view(&mut self) {
    let data = self.document_game_data();
    apply_story(&mut self.scene, data.as_deref(), &self.story);
    self.story_revision = self.history.revision();
    self.scene_changed();
    // what the story hides cannot stay selected
    let hidden: Vec<u32> = self
      .selection
      .iter()
      .copied()
      .filter(|&id| {
        !self
          .scene
          .find(id)
          .is_some_and(|n| self.scene.effectively_visible(n))
      })
      .collect();
    for id in hidden {
      self.selection.remove(&id);
    }
    self.fix_primary();
  }

  /// the story bar's level ("" the level opened)
  pub fn story_level(&self) -> &str {
    &self.story_level
  }

  pub fn set_story_level(&mut self, level: &str) {
    if level.is_empty() || self.level_story_steps.contains_key(level) {
      self.story_level = level.to_string();
    }
  }

  /// The story view the story bar's state `state` (1: the start) of the level it shows gives.
  pub fn story_view_at_state(&self, state: i32) -> StoryView {
    let states = self.story_states(&self.story_level);
    let to = states[(state.clamp(1, states.len() as i32) - 1) as usize];
    let mut v = self.story.clone();
    if self.story_level.is_empty() {
      v.step = to;
    } else {
      v.level_steps.insert(self.story_level.clone(), to);
    }
    v
  }

  pub fn story_view(&self) -> &StoryView {
    &self.story
  }
}

/// A StoryView from the call's arguments over `base`
pub(crate) fn story_view_from(base: &StoryView, args: &Value) -> StoryView {
  let mut v = base.clone();
  if let Some(e) = args.get("enabled").and_then(Value::as_bool) {
    v.enabled = e;
  }
  if let Some(s) = args.get("step").and_then(Value::as_i64) {
    v.step = s as i32;
  }
  if let Some(steps) = args.get("level_steps").and_then(Value::as_object) {
    for (k, s) in steps {
      match s.as_i64() {
        Some(s) => v.level_steps.insert(k.clone(), s as i32),
        None => v.level_steps.remove(k),
      };
    }
  }
  v
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::scene::{Material, Primitive, Texture};

  #[test]
  fn jak1_surfaces_become_jak3s() {
    // stone, Jak 1's material 0, is Jak 3's 23; ground
    assert_eq!(jak1_pat_to_jak3(0), 23 << 10);
    // a wooden wall, noedge, no line of sight, deadly
    let jak1 = 1 << 2 | 1 << 3 | 6 << 6 | 1 << 12 | 1 << 14;
    assert_eq!(
      jak1_pat_to_jak3(jak1),
      1 << 2 | 1 << 7 | 6 << 10 | 1 << 16 | 1 << 18
    );
  }

  #[test]
  fn jak1_props_as_their_game_draws_them() {
    // the spring pads: solid, throwing Jak 11 m up; the elevator walked on
    let pad = jak1_prop_decor("springbox", &Value::Null);
    assert_eq!(pad["collision"]["kind"], "box");
    assert_eq!(pad["bounce"]["height"], 11.0);
    assert_eq!(
      jak1_prop_decor("jungle-elevator", &Value::Null)["collision"]["kind"],
      "shape"
    );
    // the beach's buckets (a crate of Jak 1's code): kept, solid
    assert!(!JAK1_NOT_DECOR.contains(&"bucket"));
    assert_eq!(
      jak1_prop_decor("bucket", &Value::Null)["collision"]["kind"],
      "box"
    );
    // the crates kept, breaking as their crate-type allows, a scout fly an orb
    assert!(!JAK1_NOT_DECOR.contains(&"crate"));
    let iron = jak1_prop_decor(
      "crate",
      &json!({"crate-type": "'iron", "eco-info": [8, 65611]}),
    );
    assert_eq!(iron["collision"]["kind"], "box");
    assert_eq!(iron["break"]["strength"], "iron");
    assert_eq!(iron["break"]["contents"], "orbs");
    // a periscope is its base and its mirror
    let parts = JAK1_PROP_MODELS
      .iter()
      .find(|(t, _)| *t == "periscope")
      .unwrap()
      .1;
    assert_eq!(parts, ["periscope-base", "periscope-mirror"]);
  }

  #[test]
  fn games_named_in_calls_and_documents() {
    assert_eq!(game_of(&json!({"game": "jak1"})), "jak1");
    assert_eq!(game_of(&json!({"jak2": true})), "jak2");
    assert_eq!(game_of(&json!({"game": "jak3", "jak2": true})), "");
    assert_eq!(document_level_name("jak1", "jungle"), "jak1-jungle");
    assert_eq!(document_level_name("", "ctyport"), "ctyport");
    assert_eq!(split_document_level("jak1-jungle"), ("jak1", "jungle"));
    assert_eq!(split_document_level("jak2-ctyport"), ("jak2", "ctyport"));
    assert_eq!(split_document_level("ctyport"), ("", "ctyport"));
  }

  #[test]
  fn a_jak1_level_is_made_jak3_decor() {
    let mut s = Scene::new();
    s.textures.push(Texture {
      name: "jng-grass".into(),
      ..Default::default()
    });
    s.materials.push(Material {
      name: "jng-grass".into(),
      ..Default::default()
    });
    let group = |s: &mut Scene, name: &str| {
      s.add(Node {
        name: name.into(),
        kind: NodeKind::Group,
        ..Default::default()
      })
    };
    let tfrag = group(&mut s, "jungle-tfrag-0");
    let piece = s.add(Node {
      name: "piece".into(),
      kind: NodeKind::Render,
      parent: tfrag,
      mesh: Some(Arc::new(Mesh::new())),
      ..Default::default()
    });
    let collision = group(&mut s, "jungle-collision");
    let mut m = Mesh::new();
    m.prims.push(Primitive {
      pos: vec![Vec3::new(0.0, 0.0, 0.0); 3],
      idx: vec![0, 1, 2],
      tri_pat: vec![7 << 6], // grass ground
      ..Default::default()
    });
    let surface = s.add(Node {
      name: "jungle-collision-000001c0".into(),
      kind: NodeKind::Collision,
      parent: collision,
      mesh: Some(Arc::new(m)),
      ..Default::default()
    });
    let actors = group(&mut s, "jungle-actors");
    let babak = s.add(Node {
      name: "babak-1".into(),
      kind: NodeKind::Actor,
      parent: actors,
      ..Default::default()
    });

    make_game_level(&mut s, 0, "jungle", "jak1");
    assert_eq!(s.textures[0].name, "jak1-jng-grass");
    assert_eq!(s.materials[0].name, "jak1-jng-grass");
    assert!(s.find(babak).is_none());
    let name = |id: u32, s: &Scene| s.find(id).unwrap().name.clone();
    assert_eq!(name(tfrag, &s), "jak1-jungle-tfrag-0");
    assert_eq!(name(collision, &s), "jak1-jungle-collision");
    assert_eq!(name(actors, &s), "jak1-jungle-actors");
    assert_eq!(
      s.find(piece).unwrap().extras["og_import"],
      json!({"game": "jak1", "level": "jungle"})
    );
    let pats = &s.find(surface).unwrap().mesh.as_ref().unwrap().prims[0].tri_pat;
    assert_eq!(pats, &vec![7 << 10]);
  }

  /// Jak 1's jungle from the user's library (library/jak1, extracted), opened as open_level with
  /// game "jak1" does, then exported for Jak 3 with its collision
  #[test]
  #[ignore]
  fn real_jak1_jungle() {
    use crate::io::game_export::{LevelExportOptions, read_original};
    use crate::math::{cross, normalize};
    let root = crate::io::test_library::real_library()
      .unwrap_or_default()
      .join("jak1");
    let mut lib = AssetLibrary::default();
    if lib.scan(root.to_str().unwrap()).is_err() {
      eprintln!("skipped: no library/jak1");
      return;
    }
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.library_jak1 = Arc::new(lib);
    eprintln!("jak 1: {} levels", ed.library_jak1.levels().len());
    assert_eq!(
      ed.list_levels("jak1")["levels"].as_array().unwrap().len(),
      ed.library_jak1.levels().len()
    );
    ed.call("open_level", &json!({"name": "jungle", "game": "jak1"}))
      .unwrap();
    let s = &ed.scene;
    assert_eq!(s.settings.level, "jak1-jungle");
    let count = |k: NodeKind| s.nodes.iter().filter(|n| n.kind == k).count();
    let collision: Vec<&Node> = s
      .nodes
      .iter()
      .filter(|n| n.kind == NodeKind::Collision)
      .collect();
    let mut pats: BTreeMap<u32, usize> = BTreeMap::new();
    for n in &collision {
      for p in &n.mesh.as_ref().unwrap().prims {
        for &pat in &p.tri_pat {
          *pats.entry(pat).or_default() += 1;
        }
      }
    }
    eprintln!(
      "jak1-jungle: {} nodes ({} render, {} collision, {} actors), {} textures, {} materials, \
       {} collision triangles in {} surfaces",
      s.nodes.len(),
      count(NodeKind::Render),
      collision.len(),
      count(NodeKind::Actor),
      s.textures.len(),
      s.materials.len(),
      pats.values().sum::<usize>(),
      pats.len()
    );
    assert_eq!(count(NodeKind::Actor), 0);
    assert!(s.textures.iter().all(|t| t.name.starts_with("jak1-")));
    assert!(s.materials.iter().all(|m| m.name.starts_with("jak1-")));
    assert!(s.nodes.iter().any(|n| n.name == "jak1-jungle-collision"));
    // the surfaces as the extraction has them (Jak 1's bits), as the document has them (Jak 3's)
    let original = read_original(std::path::Path::new(
      &ed.library_jak1.level("jungle").unwrap().background,
    ))
    .unwrap();
    let mut raw = BTreeSet::new();
    for n in original
      .nodes
      .iter()
      .filter(|n| n.kind == NodeKind::Collision)
    {
      raw.extend(
        n.mesh
          .as_ref()
          .unwrap()
          .prims
          .iter()
          .flat_map(|p| p.tri_pat.clone()),
      );
    }
    let converted: BTreeSet<u32> = raw.iter().map(|&p| jak1_pat_to_jak3(p)).collect();
    assert_eq!(converted, pats.keys().copied().collect());
    for &p in raw.iter().take(12) {
      let q = jak1_pat_to_jak3(p);
      eprintln!(
        "  jak1 {p:#07x} (mode {} material {} event {}) -> jak3 {q:#08x} (mode {} material {} \
         event {}): {} triangles",
        (p >> 3) & 7,
        (p >> 6) & 63,
        (p >> 14) & 63,
        (q >> 7) & 7,
        (q >> 10) & 63,
        (q >> 18) & 63,
        pats[&q]
      );
    }
    let ground = pats
      .iter()
      .filter(|(p, _)| (*p >> 7) & 7 == 0)
      .map(|(_, n)| n)
      .sum::<usize>();
    eprintln!("  ground triangles: {ground}");
    assert!(ground > 0);
    // by mode: how many of its triangles face up (normal y > 0.7, a floor Jak stands on)
    let mut by_mode = [(0usize, 0usize); 8];
    for n in &collision {
      for p in &n.mesh.as_ref().unwrap().prims {
        for (t, tri) in p.idx.chunks_exact(3).enumerate() {
          let [a, b, c] = [0, 1, 2].map(|k| p.pos[tri[k] as usize]);
          let up = normalize(cross(b - a, c - a)).y.abs() > 0.7;
          let m = &mut by_mode[((p.tri_pat[t] >> 7) & 7) as usize];
          m.0 += 1;
          m.1 += up as usize;
        }
      }
    }
    for (mode, (all, up)) in by_mode.iter().enumerate().filter(|(_, m)| m.0 > 0) {
      eprintln!("  mode {mode}: {all} triangles, {up} facing up");
    }

    // exported for Jak 3: its collision kept, the original read from Jak 1's library
    let out = crate::io::test_library::temp_dir("jak1-jungle-export");
    let o = LevelExportOptions {
      name: "my-jungle".into(),
      nickname: "myj".into(),
      iso_name: "MYJUNGLE".into(),
      folder: out.to_string_lossy().replace('\\', "/"),
      ..Default::default()
    };
    let work = ed.export_work(o).unwrap();
    let (r, _, read) = work();
    assert!(read.iter().any(|(l, _)| l == "jak1-jungle"));
    let r = r.unwrap();
    eprintln!(
      "  exported: {} meshes, {} triangles, {} collision triangles, {} notes",
      r.meshes,
      r.triangles,
      r.collision_triangles,
      r.notes.len()
    );
    for n in r.notes.iter().take(10) {
      eprintln!("    {n:?}");
    }
    assert!(r.collision_triangles > 0);

    // added to a new level of Jak 3, under its group named as the document has it
    ed.new_level();
    ed.call("add_level", &json!({"name": "jungle", "game": "jak1"}))
      .unwrap();
    assert!(ed.level_in_document("jak1-jungle"));
    let listed = ed.list_levels("jak1");
    let jungle = listed["levels"]
      .as_array()
      .unwrap()
      .iter()
      .find(|l| l["name"] == "jungle")
      .unwrap();
    assert_eq!(jungle["in_document"], "added");
  }
}
