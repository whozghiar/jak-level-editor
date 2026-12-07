//! Putting the selection in order and repeating it (Edit > Arrange, Edit > Repeat the
//! selection...), the undo history listed (Edit > History...), and what makes a level playable
//! placed in the view (the Game tab: where Jak starts, the checkpoints he continues
//! from, the zones he falls to his death in; the export writes them: io/game_export).

use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::Arc;

use serde_json::{Value, json};

use super::Editor;
use super::levels::{copy_nodes, paste_nodes};
use super::placement::{Placement, PlacementKind};
use crate::history::NodeChange;
use crate::i18n::tr;
use crate::io::asset_library::game_folder;
use crate::io::texture_palette::read_level_textures;
use crate::io::zones::{WaterLook, Zone, water_look, water_look_for, zone_json};
use crate::math::{AABB, Mat4, Quat, Ray, Transform, Vec3, Vec4};
use crate::scene::pick::{PickFilter, pick};
use crate::scene::shapes::add_texture_once;
use crate::scene::shapes::{ShapeParams, make_shape};
use crate::scene::{AlphaMode, Material, Mesh, NodeKind, Scene};
use crate::strf;

/// the actor types of the gameplay markers (not the game's: the export makes them what they do)
pub const K_CHECKPOINT: &str = "checkpoint";
pub const K_START: &str = "jak-start";
/// the Place tool adding points to the route of an actor (its id in the placement's path)
pub const K_ROUTE_POINT: &str = "route-point";
/// a creature's spawn point: the Place tool's marker (the creature's type in the placement's path);
/// its actor is the creature's type, with og_spawn: the editor shows its flag, never the creature
pub const K_CREATURE: &str = "creature-spawn";
pub const K_SPAWN: &str = "og_spawn";
/// A creature a spawn point offers in a level of its game: the `spawn` of a creature of
/// data/creatures.json, an enemy or animal born in the game as an entity of a level of its own.
/// Jak 3's (each checked in the game, 2026-11-25, with F5: born, walking its nav mesh, attacking
/// Jak; dogat wanders and never attacks): left out, a spydroid is never born so, only by the city's
/// squads; a marauder born so runs out of stack (the game dies); mh-bat and gekko need a path;
/// spyder, mantis, the mine spiders, dp-bipedal, egg-spider and rapid-gunner do not build in a
/// level of their own (their code needs the vehicles' or another level's). Jak II's (each checked
/// in the game, 2026-12-02, with F5, in groups of 4 or 5: born, attacking Jak): left out, the yakow
/// (OpenGOAL's level builder fails reading its model), the bosses, those needing a path network,
/// actor groups, a manager, a mission or city traffic (wasp, hover guards, jellyfish, predator,
/// bombbot, hosehead, centipede, mammoth, pegasus, fort-robotank, the citizens). Jak 1's (built
/// with the official compiler, never played: no Jak 1 installed): left out, the bosses, those
/// living along paths or tasks (muse, pelican, robber, gnawer, swamp bat, flying lurker...), in
/// water (shark, jungle fish), the flut flut and the spawners (yeti, mother spider).
/// tools/gen_creature_spawns.py writes their code and art groups (Jak 3's are in its game data).
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Spawn {
  /// the actor type placed
  #[serde(rename = "type")]
  pub etype: String,
  /// Jak 1 and Jak II: the code files (.o stems) the level's DGO brings for it, in their order
  #[serde(default)]
  pub code: Vec<String>,
  /// Jak 1 and Jak II: its art groups ("<name>-ag")
  #[serde(default)]
  pub art: Vec<String>,
  /// it walks a nav mesh: placed on one, else the export leaves it out
  #[serde(default = "yes")]
  pub nav: bool,
  /// res lumps it gets (as the level builder reads them)
  #[serde(default)]
  pub lump: serde_json::Map<String, Value>,
}

fn yes() -> bool {
  true
}

/// The creatures a level of `game` can place, in the order of data/creatures.json
pub fn spawns(game: &str) -> &'static [Spawn] {
  static ALL: std::sync::LazyLock<HashMap<String, Vec<Spawn>>> = std::sync::LazyLock::new(|| {
    let j: Value =
      serde_json::from_str(include_str!("../../../../data/creatures.json")).unwrap_or_default();
    ["jak1", "jak2", "jak3"]
      .iter()
      .map(|g| {
        let list = j[g].as_array().into_iter().flatten();
        let spawns = list
          .filter_map(|c| serde_json::from_value(c.get("spawn")?.clone()).ok())
          .collect();
        (g.to_string(), spawns)
      })
      .collect()
  });
  ALL.get(game).map_or(&[], Vec::as_slice)
}

/// The creature of `game` placed as `etype`
pub fn spawn_of(game: &str, etype: &str) -> Option<&'static Spawn> {
  spawns(game).iter().find(|s| s.etype == etype)
}

/// How the selection is repeated (Edit > Repeat the selection)
#[derive(Clone, Debug, PartialEq)]
pub struct RepeatOptions {
  /// "row", "circle" or "scatter"
  pub mode: String,
  /// copies (not counting the selection)
  pub count: i32,
  /// row: "x" or "z", the way it goes
  pub axis: String,
  /// row: meters from one to the next (0: as wide as the selection, touching)
  pub spacing: f32,
  /// circle: meters from its middle; scatter: how far around
  pub radius: f32,
  /// scatter: how much their size varies (0 to 0.5) and other draws
  pub vary: f32,
  pub seed: u32,
}

impl RepeatOptions {
  pub fn from_json(j: &Value) -> Self {
    let num = |k: &str, d: f32| j.get(k).and_then(Value::as_f64).map_or(d, |v| v as f32);
    let s = |k: &str, d: &str| j.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
    Self {
      mode: s("mode", "row"),
      count: (num("count", 4.0) as i32).clamp(1, 200),
      axis: s("axis", "x"),
      spacing: num("spacing", 0.0).clamp(0.0, 1000.0),
      radius: num("radius", 10.0).clamp(0.5, 1000.0),
      vary: num("vary", 0.2).clamp(0.0, 0.5),
      seed: j.get("seed").and_then(Value::as_u64).unwrap_or(1) as u32,
    }
  }
}

/// A repeat being shown: what is repeated, the document before it, its copies so far
pub(crate) struct Repeating {
  source: Vec<u32>,
  change: NodeChange,
  copies: Vec<u32>,
}

/// game units per meter
const K_UNITS: f32 = 4096.0;

/// the same numbers for a seed: 0..1
fn draw(seed: u32, k: u32) -> f32 {
  let mut x = seed
    .wrapping_mul(0x9E37_79B9)
    .wrapping_add(k.wrapping_mul(0x85EB_CA6B));
  x ^= x >> 15;
  x = x.wrapping_mul(0x2C1B_3C6D);
  x ^= x >> 12;
  (x >> 8) as f32 / (1u32 << 24) as f32
}

/// the box of these roots and all under them, in the world
fn roots_box(scene: &Scene, roots: &[u32]) -> AABB {
  let cache = scene.cache();
  let mut b = AABB::default();
  let below = scene.descendants_of(roots);
  for (r, &root) in roots.iter().enumerate() {
    for id in std::iter::once(root).chain(below[r].iter().copied()) {
      if let Some(i) = scene.index_of(id)
        && i < cache.bounds.len()
        && cache.bounds[i].valid()
      {
        b.add_box(&cache.bounds[i]);
      } else if let Some(i) = scene.index_of(id) {
        b.add(cache.worlds[i].col3(3));
      }
    }
  }
  b
}

/// The ground under a point (the first surface below it, but `skip` and what is under them)
pub(crate) fn ground_below(scene: &Scene, p: Vec3, skip: &[u32]) -> Option<f32> {
  let f = PickFilter {
    actors: false,
    include_locked: true,
    exclude_list: skip.to_vec(),
    ..Default::default()
  };
  let hit = pick(scene, &Ray::new(p, Vec3::new(0.0, -1.0, 0.0)), &f);
  hit.hit().then_some(hit.point.y)
}

/// The material of the zones (`name`: zone, water-zone): `color` seen through, made once
fn zone_material(scene: &mut Scene, name: &str, color: Vec4) -> i32 {
  let name = format!("jle-{name}");
  if let Some(i) = scene.materials.iter().position(|m| m.name == name) {
    return i as i32;
  }
  scene.add_material(Material {
    name,
    base_color: color,
    alpha: AlphaMode::Blend,
    // under the alpha cut, the view leaves a surface out
    cutoff: 0.0,
    ..Default::default()
  })
}

impl Editor {
  /// The level whose water a new water looks like: the document's, else the level style's
  pub(crate) fn water_level(&self) -> String {
    if !self.scene.settings.level.is_empty() {
      self.scene.settings.level.clone()
    } else {
      self.placing.style_level.clone()
    }
  }

  /// The material of a water look: the game's texture of its level (read from the library), as
  /// see-through as the look, still as the game draws it (zones::zone_water_surface); made once
  /// (-1: the library lacks it)
  pub(crate) fn water_material(&mut self, look: &WaterLook) -> i32 {
    let name = format!("jle-water-{}", look.id);
    if let Some(i) = self.scene.materials.iter().position(|m| m.name == name) {
      return i as i32;
    }
    let folder = game_folder(&self.library_root);
    if folder.is_empty() {
      return -1;
    }
    let path = std::path::Path::new(&folder).join(look.file);
    let Some(mut t) = read_level_textures(&path.to_string_lossy(), &[look.texture.to_string()])
      .ok()
      .and_then(|v| v.into_iter().next())
    else {
      return -1;
    };
    // the look's color and alpha in the texture itself (the game's water textures hold what their
    // animation writes over them; the game lights the vertex colors of the level, not ours)
    let a = (look.alpha * 255.0).round() as u8;
    for px in t.rgba.chunks_mut(4) {
      for (c, tint) in px.iter_mut().zip(look.tint) {
        *c = (*c as f32 * tint * 1.25).round().min(255.0) as u8;
      }
      px[3] = a;
    }
    t.name = name.clone();
    let texture = add_texture_once(&mut self.scene, t);
    self.scene.add_material(Material {
      name,
      texture,
      alpha: AlphaMode::Blend,
      cutoff: 0.0,
      ..Default::default()
    })
  }

  /// How a zone is drawn in the editor: its material, its color (the vertex colors), meters per
  /// repeat of its texture. A water its look's texture and tint (blue when the library lacks it), the
  /// others seen through, in the color chosen for them (purple by default)
  pub(crate) fn zone_look(&mut self, z: &Zone) -> (i32, Vec4, f32) {
    if !z.water.is_empty() {
      let look = if z.look.is_empty() {
        water_look_for(&self.water_level())
      } else {
        water_look(&z.look)
      };
      let m = self.water_material(look);
      if m >= 0 {
        // its color in its texture
        return (m, Vec4::new(1.0, 1.0, 1.0, 1.0), look.tile);
      }
      let blue = Vec4::new(0.15, 0.5, 1.0, 0.35);
      let tint = Vec4::new(look.tint[0], look.tint[1], look.tint[2], 1.0);
      return (
        zone_material(&mut self.scene, "water-zone", blue),
        tint,
        look.tile,
      );
    }
    if let Some([r, g, b]) = crate::io::zones::zone_color(&z.color) {
      let white = Vec4::new(1.0, 1.0, 1.0, 0.18);
      return (
        zone_material(&mut self.scene, "zone-tint", white),
        Vec4::new(r, g, b, 1.0),
        2.0,
      );
    }
    let purple = Vec4::new(0.6, 0.3, 1.0, 0.12);
    (
      zone_material(&mut self.scene, "zone", purple),
      Vec4::new(purple.x, purple.y, purple.z, 1.0),
      2.0,
    )
  }
}

/// A light source's marker: a circle of its color, the light at its middle, and a short stroke
/// toward where it faces (its -y; light_bake); `lift` meters up (the placement's preview, on the
/// ground, shows it where it goes)
pub fn lamp_mesh(rgb: [f32; 3], lift: f32) -> Arc<Mesh> {
  let mut mesh = Mesh::new();
  mesh.name = "marker-light".into();
  let mut add = |size: Vec3, at: Vec3, color: Vec4| {
    let shape = make_shape(
      &ShapeParams {
        kind: "cylinder".into(),
        size,
        sides: 10,
        ..Default::default()
      },
      -1,
    );
    let mut p = shape.prims[0].clone();
    for v in &mut p.pos {
      *v += at + Vec3::new(0.0, lift, 0.0);
    }
    p.col = vec![color; p.pos.len()];
    mesh.prims.push(p);
  };
  add(
    Vec3::new(1.2, 0.05, 1.2),
    Vec3::new(0.0, -0.025, 0.0),
    Vec4::new(rgb[0], rgb[1], rgb[2], 1.0),
  );
  add(
    Vec3::new(0.08, 0.9, 0.08),
    Vec3::new(0.0, -0.9, 0.0),
    Vec4::new(0.85, 0.85, 0.85, 1.0),
  );
  Arc::new(mesh)
}

/// A flag on a pole, the color of what it marks: in the editor only (the export never draws it)
pub fn marker_mesh(kind: &str) -> Arc<Mesh> {
  if kind == crate::scene::light_bake::K_LAMP {
    use crate::scene::light_bake::{K_LAMP_HEIGHT, LampSettings};
    return lamp_mesh(LampSettings::default().rgb(), K_LAMP_HEIGHT);
  }
  let color = if kind == K_START {
    Vec4::new(0.15, 0.45, 1.0, 1.0)
  } else if kind == K_ROUTE_POINT {
    Vec4::new(1.0, 0.85, 0.15, 1.0)
  } else if kind == K_CREATURE {
    Vec4::new(1.0, 0.35, 0.1, 1.0)
  } else {
    Vec4::new(0.2, 0.9, 0.3, 1.0)
  };
  let mut mesh = Mesh::new();
  mesh.name = format!("marker-{kind}");
  let mut add = |params: ShapeParams, at: Vec3, color: Vec4| {
    let shape = make_shape(&params, -1);
    let mut p = shape.prims[0].clone();
    for v in &mut p.pos {
      *v += at;
    }
    p.col = vec![color; p.pos.len()];
    mesh.prims.push(p);
  };
  let grey = Vec4::new(0.35, 0.35, 0.35, 1.0);
  add(
    ShapeParams {
      kind: "cylinder".into(),
      size: Vec3::new(0.12, 2.4, 0.12),
      sides: 8,
      ..Default::default()
    },
    Vec3::default(),
    grey,
  );
  add(
    ShapeParams {
      kind: "box".into(),
      size: Vec3::new(1.0, 0.6, 0.05),
      ..Default::default()
    },
    Vec3::new(0.56, 1.75, 0.0),
    color,
  );
  // its base: a disc on the ground
  add(
    ShapeParams {
      kind: "cylinder".into(),
      size: Vec3::new(1.6, 0.05, 1.6),
      sides: 16,
      ..Default::default()
    },
    Vec3::default(),
    Vec4::new(color.x * 0.6, color.y * 0.6, color.z * 0.6, 1.0),
  );
  Arc::new(mesh)
}

impl Editor {
  // ----------------------------------------------------------------------------------------------
  // arrange
  // ----------------------------------------------------------------------------------------------

  /// The selection put in order, one undo step: "ground" each dropped onto what is under it,
  /// "height" all as high as the first selected, "line" in a straight line from the first to the
  /// farthest, evenly spaced, "face" all turned the way the first is. How many moved.
  pub fn arrange_selection(&mut self, how: &str) -> usize {
    let mut roots = self.selection_roots();
    if roots.is_empty() {
      return 0;
    }
    // the first selected first
    if let Some(i) = roots.iter().position(|&r| r == self.primary) {
      roots.swap(0, i);
    }
    self.scene.begin_frame();
    let worlds: Vec<Mat4> = roots.iter().map(|&r| self.scene.world_of(r)).collect();
    let boxes: Vec<AABB> = roots
      .iter()
      .map(|&r| roots_box(&self.scene, &[r]))
      .collect();
    let mut out = worlds.clone();
    match how {
      "ground" => {
        for (k, &r) in roots.iter().enumerate() {
          let b = boxes[k];
          if !b.valid() {
            continue;
          }
          let c = b.center();
          let top = Vec3::new(c.x, b.lo.y + 0.05, c.z);
          if let Some(y) = ground_below(&self.scene, top, &[r]) {
            out[k] = Mat4::translate(Vec3::new(0.0, y - b.lo.y, 0.0)) * worlds[k];
          }
        }
      }
      "height" => {
        let y0 = boxes[0].lo.y;
        for k in 1..roots.len() {
          if boxes[k].valid() {
            out[k] = Mat4::translate(Vec3::new(0.0, y0 - boxes[k].lo.y, 0.0)) * worlds[k];
          }
        }
      }
      "line" => {
        if roots.len() < 3 {
          return 0;
        }
        // from the first to the one farthest from it, the others in their order along the way
        let at = |k: usize| worlds[k].col3(3);
        let a = at(0);
        let far = (1..roots.len())
          .max_by(|&i, &j| {
            crate::math::length2(at(i) - a).total_cmp(&crate::math::length2(at(j) - a))
          })
          .unwrap_or(1);
        let d = at(far) - a;
        let mut order: Vec<usize> = (1..roots.len()).collect();
        order.sort_by(|&i, &j| {
          crate::math::dot(at(i) - a, d).total_cmp(&crate::math::dot(at(j) - a, d))
        });
        let n = order.len() as f32;
        for (step, &k) in order.iter().enumerate() {
          let want = a + d * ((step + 1) as f32 / n);
          out[k] = Mat4::translate(want - at(k)) * worlds[k];
        }
      }
      "face" => {
        let r0 = crate::math::Transform::from_matrix(&worlds[0]).r;
        for k in 1..roots.len() {
          let t = crate::math::Transform::from_matrix(&worlds[k]);
          out[k] = Mat4::translate(t.t) * Mat4::rotate(r0) * Mat4::scale(t.s);
        }
      }
      _ => return 0,
    }
    let moved: Vec<(u32, Mat4)> = roots
      .iter()
      .zip(&out)
      .zip(&worlds)
      .filter(|((_, a), b)| *a != *b)
      .map(|((&r, a), _)| (r, *a))
      .collect();
    if moved.is_empty() {
      return 0;
    }
    let (ids, ws): (Vec<u32>, Vec<Mat4>) = moved.into_iter().unzip();
    self.transform_nodes(&ids, &ws, "undo.arrange");
    ids.len()
  }

  // ----------------------------------------------------------------------------------------------
  // repeat: the copies shown as they change, one undo step when kept
  // ----------------------------------------------------------------------------------------------

  /// The copies of the selection made again for `o` (the ones shown before taken away): how many
  pub fn repeat_preview(&mut self, o: &RepeatOptions) -> usize {
    if self.repeating.is_none() {
      let source = self.selection_roots();
      if source.is_empty() {
        return 0;
      }
      self.repeating = Some(Repeating {
        source,
        change: NodeChange::new(&self.scene),
        copies: Vec::new(),
      });
    }
    let r = self.repeating.as_mut().unwrap();
    let old = std::mem::take(&mut r.copies);
    let source: Vec<u32> = r
      .source
      .iter()
      .copied()
      .filter(|&id| self.scene.find(id).is_some())
      .collect();
    self.scene.remove(&old);
    if source.is_empty() {
      self.repeating = None;
      self.scene_changed();
      return 0;
    }
    self.scene.begin_frame();
    let b = roots_box(&self.scene, &source);
    if !b.valid() {
      return 0;
    }
    let c = b.center();
    let size = b.hi - b.lo;
    let clip = copy_nodes(&self.scene, &source);
    let mut copies = Vec::new();
    for k in 1..=o.count {
      let kf = k as f32;
      // the copy's move in the world, around the selection's middle
      let m = match o.mode.as_str() {
        "circle" => {
          // the selection on the circle, its middle `radius` meters towards -x
          let mid = c - Vec3::new(o.radius, 0.0, 0.0);
          let a = 2.0 * PI * kf / (o.count + 1) as f32;
          Mat4::translate(mid)
            * Mat4::rotate(Quat::axis_angle(Vec3::new(0.0, 1.0, 0.0), a))
            * Mat4::translate(-mid)
        }
        "scatter" => {
          let a = 2.0 * PI * draw(o.seed, k as u32 * 4);
          let d = o.radius * draw(o.seed, k as u32 * 4 + 1).sqrt().max(0.25);
          let turn = 2.0 * PI * draw(o.seed, k as u32 * 4 + 2);
          let s = 1.0 + o.vary * (2.0 * draw(o.seed, k as u32 * 4 + 3) - 1.0);
          let at = c + Vec3::new(a.cos() * d, 0.0, a.sin() * d);
          // on the ground there (the selection itself left out)
          let ground = ground_below(
            &self.scene,
            at + Vec3::new(0.0, size.y + 20.0, 0.0),
            &source,
          );
          let dy = ground.map_or(0.0, |y| y - b.lo.y);
          let base = Vec3::new(c.x, b.lo.y, c.z);
          Mat4::translate(at - c + Vec3::new(0.0, dy, 0.0))
            * Mat4::translate(base)
            * Mat4::rotate(Quat::axis_angle(Vec3::new(0.0, 1.0, 0.0), turn))
            * Mat4::scale(Vec3::new(s, s, s))
            * Mat4::translate(-base)
        }
        _ => {
          let x = o.axis != "z";
          let step = if o.spacing > 0.0 {
            o.spacing
          } else if x {
            size.x.max(0.1)
          } else {
            size.z.max(0.1)
          };
          Mat4::translate(if x {
            Vec3::new(step * kf, 0.0, 0.0)
          } else {
            Vec3::new(0.0, 0.0, step * kf)
          })
        }
      };
      let new = paste_nodes(&mut self.scene, &clip);
      for &id in &new {
        let w = self.scene.world_of(id);
        self.scene.set_world(id, &(m * w));
      }
      copies.extend(new);
    }
    self.scene.begin_frame();
    // not a step of the history yet: the view told of it
    self.scene_changed();
    let n = copies.len();
    self.repeating.as_mut().unwrap().copies = copies;
    n
  }

  /// The repeat ended: its copies kept (lit where they are, one undo step, selected with the
  /// selection) or taken away
  pub fn repeat_finish(&mut self, keep: bool) {
    let Some(r) = self.repeating.take() else {
      return;
    };
    if !keep || r.copies.is_empty() {
      self.scene.remove(&r.copies);
      self.scene.begin_frame();
      self.scene_changed();
      return;
    }
    let mut change = r.change;
    self.relight_moved(&mut change, &r.copies);
    self.scene.begin_frame();
    self
      .history
      .push(change.commit(&self.scene, strf!(tr("undo.repeat"), r.copies.len()), None));
    self.selection.extend(r.copies.iter().copied());
  }

  // ----------------------------------------------------------------------------------------------
  // the undo history
  // ----------------------------------------------------------------------------------------------

  /// {steps: [labels, the oldest first], at: how many are done}
  fn history_list(&self) -> Value {
    json!({"steps": self.history.labels(), "at": self.history.cursor()})
  }

  /// Undoes or redoes until `at` steps are done
  pub fn history_goto(&mut self, at: usize) {
    let at = at.min(self.history.labels().len());
    while self.history.cursor() > at && self.history.can_undo() {
      self.undo_redo(true);
    }
    while self.history.cursor() < at && self.history.can_redo() {
      self.undo_redo(false);
    }
  }

  // ----------------------------------------------------------------------------------------------
  // gameplay: where Jak starts, the checkpoints, the death zones, the zones
  // ----------------------------------------------------------------------------------------------

  /// The Place tool with a gameplay marker: "start" (where Jak starts), "checkpoint" (where he
  /// continues from once he passed it), "death_zone" (a fall to his death: an invisible box),
  /// "zone" (a box changing the game while Jak is in it: io/zones), "water" (a zone he swims in)
  pub fn start_gameplay_placement(&mut self, what: &str, once: bool) -> bool {
    let mut pl = Placement {
      once,
      ..Default::default()
    };
    match what {
      "start" | "checkpoint" => {
        pl.kind = PlacementKind::Marker;
        pl.name = if what == "start" {
          K_START
        } else {
          K_CHECKPOINT
        }
        .into();
      }
      "creature" => {
        // which creature: one of those the level's game lets a level place (Jak 3's, which its
        // game data has)
        let creature = self.placing.creature.clone();
        let game = self.scene.settings.game().to_string();
        if spawn_of(&game, &creature).is_none()
          || (game == "jak3" && !self.game_data().is_some_and(|d| d.has_type(&creature)))
        {
          return false;
        }
        pl.kind = PlacementKind::Marker;
        pl.name = K_CREATURE.into();
        pl.path = creature;
      }
      "zone" | "water" => {
        // a box seen through, in the editor only: what it does is set in the inspector (io/zones);
        // a water the look of the level's water, its surface drawn in the game too
        let water = what == "water";
        let zone = Zone {
          water: if water { "swim".into() } else { String::new() },
          look: if water {
            water_look_for(&self.water_level()).id.into()
          } else {
            String::new()
          },
          ..Default::default()
        };
        let (material, color, tile) = self.zone_look(&zone);
        pl.kind = PlacementKind::Shape;
        pl.name = if water { "water-zone" } else { "zone" }.into();
        pl.material = material;
        pl.shape = ShapeParams {
          kind: "box".into(),
          size: if water {
            Vec3::new(12.0, 3.0, 12.0)
          } else {
            Vec3::new(12.0, 6.0, 12.0)
          },
          color,
          tile,
          ..Default::default()
        };
        pl.extras = json!({ "og_zone": zone_json(&zone) });
      }
      "lamp" => {
        // a light of the level (scene/light_bake): its settings those chosen, lit around it at once
        use crate::scene::light_bake::{K_LAMP, K_LAMP_KEY, LampSettings};
        let lamp = serde_json::from_value::<LampSettings>(self.placing.lamp.clone())
          .unwrap_or_default()
          .clamped();
        pl.kind = PlacementKind::Marker;
        pl.name = K_LAMP.into();
        pl.extras = json!({ K_LAMP_KEY: lamp });
      }
      "death_zone" => {
        pl.kind = PlacementKind::Shape;
        pl.name = "death-zone".into();
        pl.shape = ShapeParams {
          kind: "box".into(),
          size: Vec3::new(16.0, 2.0, 16.0),
          color: Vec4::new(1.0, 0.15, 0.1, 1.0),
          ..Default::default()
        };
        pl.extras =
          json!({"og_decor": {"collision": {"kind": "invisible", "event": "endlessfall"}}});
      }
      _ => return false,
    }
    self.begin_placement(pl);
    true
  }

  // ----------------------------------------------------------------------------------------------
  // routes: where a moving object goes (a platform, an elevator: its "path", points in the world)
  // ----------------------------------------------------------------------------------------------

  /// The parameter of an actor's type that is its route (a path), if it has one
  fn route_tag(&mut self, id: u32) -> Option<String> {
    let etype = self
      .scene
      .find(id)
      .filter(|n| n.kind == NodeKind::Actor)?
      .extras["etype"]
      .as_str()?
      .to_string();
    let data = self.game_data()?;
    data
      .params(&etype)?
      .iter()
      .find(|p| p.kind == "path")
      .map(|p| p.tag.clone())
  }

  /// How far the actor moved since its route was drawn (its og_origin, as the export moves it)
  fn route_moved(&self, id: u32) -> Mat4 {
    let Some(n) = self.scene.find(id) else {
      return Mat4::identity();
    };
    let Some(og) = n
      .extras
      .get("og_origin")
      .and_then(Value::as_array)
      .filter(|a| a.len() == 7)
    else {
      return Mat4::identity();
    };
    let f = |k: usize| og[k].as_f64().unwrap_or(0.0) as f32;
    let t0 = Transform {
      t: Vec3::new(f(0), f(1), f(2)),
      r: Quat::new(f(3), f(4), f(5), f(6)),
      ..Default::default()
    };
    let mut t1 = Transform::from_matrix(&self.scene.world_of(id));
    t1.s = Vec3::new(1.0, 1.0, 1.0);
    t1.matrix() * t0.matrix().inverse()
  }

  /// `actor_route {id}`: {tag, points: [[x, y, z]] in meters, in the world}, null when its type
  /// has no route
  pub fn actor_route(&mut self, id: u32) -> Value {
    let Some(tag) = self.route_tag(id) else {
      return Value::Null;
    };
    let moved = self.route_moved(id);
    let n = self.scene.find(id).unwrap();
    let points: Vec<Value> = n.extras["lump"][&tag]
      .as_array()
      .into_iter()
      .flatten()
      .filter_map(|p| {
        let a = p.as_array()?;
        let c = |k: usize| a.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let w = moved.point(Vec3::new(c(0), c(1), c(2)) / K_UNITS);
        Some(json!([w.x, w.y, w.z]))
      })
      .collect();
    json!({"tag": tag, "points": points})
  }

  /// The route of actor `id` made `points` (in the world, meters; none: the game's own back),
  /// one undo step
  pub fn set_route(&mut self, id: u32, points: &[Vec3], label: &str) -> Result<(), String> {
    let Some(tag) = self.route_tag(id) else {
      return Err(format!("{id}: no route (its type has no path)"));
    };
    let Some(before) = self.scene.find(id).cloned() else {
      return Err(format!("no actor {id}"));
    };
    // where it is now is where its route is drawn from: it follows it when it moves (og_origin)
    if before.extras.get("og_origin").is_none() {
      let w = Transform::from_matrix(&self.scene.world_of(id));
      let n = self.scene.find_mut(id).unwrap();
      n.extras["og_origin"] = json!([w.t.x, w.t.y, w.t.z, w.r.x, w.r.y, w.r.z, w.r.w]);
    }
    let back = self.route_moved(id).inverse();
    let n = self.scene.find_mut(id).unwrap();
    for key in ["lump", "lump_types"] {
      if !n.extras[key].is_object() {
        n.extras[key] = json!({});
      }
    }
    if points.is_empty() {
      n.extras["lump"].as_object_mut().unwrap().remove(&tag);
      n.extras["lump_types"].as_object_mut().unwrap().remove(&tag);
    } else {
      let stored: Vec<Value> = points
        .iter()
        .map(|&p| {
          let q = back.point(p) * K_UNITS;
          json!([q.x, q.y, q.z, 1.0])
        })
        .collect();
      n.extras["lump"][&tag] = Value::Array(stored);
      n.extras["lump_types"][&tag] = "vector".into();
    }
    self.commit_node_edit(before, label);
    Ok(())
  }

  /// A point at the end of actor `id`'s route (a route starts where the actor is)
  pub fn route_add_point(&mut self, id: u32, p: Vec3) -> Result<usize, String> {
    let mut points: Vec<Vec3> = self.actor_route(id)["points"]
      .as_array()
      .into_iter()
      .flatten()
      .filter_map(|v| serde_json::from_value(v.clone()).ok())
      .collect();
    if points.is_empty() {
      points.push(self.scene.world_of(id).col3(3));
    }
    points.push(p);
    self.set_route(id, &points, "undo.route")?;
    Ok(points.len())
  }

  /// What makes the level playable, to find it again (the Game tab's list): where Jak starts,
  /// the checkpoints, the creatures' spawn points, the death zones, the moving objects with a route;
  /// [{id, kind, name, etype?, position, points?}]
  pub fn gameplay_list(&mut self) -> Value {
    // a creature with no walkable ground under it: the export leaves it out
    let meshes = crate::navmesh::world_navmeshes(&self.scene).0;
    let cache = self.scene.cache();
    let mut out = Vec::new();
    let mut routed = Vec::new();
    for (i, n) in self.scene.nodes.iter().enumerate() {
      let etype = n.extras["etype"].as_str().unwrap_or_default();
      let Some(kind) = crate::io::zones::gameplay_kind(n.kind, &n.extras) else {
        if n.kind == NodeKind::Actor && n.extras["lump"].get("path").is_some() {
          routed.push(n.id);
        }
        continue;
      };
      if cache.reference.get(i) == Some(&true) {
        continue; // a level shown to compare with
      }
      let p = cache.worlds[i].col3(3);
      let walks = spawn_of(self.scene.settings.game(), etype).is_none_or(|s| s.nav);
      let stranded =
        kind == "creature" && walks && crate::navmesh::navmesh_under(&meshes, p).is_none();
      // the zone's description and color, to know it in a list and in the view
      let (what, color) = crate::io::zones::zone_of(&n.extras)
        .map_or((String::new(), String::new()), |z| (z.description, z.color));
      let mut item = json!({"id": n.id, "kind": kind, "name": n.name, "etype": etype,
        "position": [p.x, p.y, p.z], "stranded": stranded, "level": self.level_of(n.id),
        "description": what, "color": color});
      if let Some(l) = crate::scene::light_bake::lamp_of(&n.extras) {
        item["color"] = json!(l.color);
        item["lamp"] = json!(l);
        // a light source of the game's level: changed since read?
        if let Some(changed) = crate::scene::light_bake::game_lamp_changed(n) {
          item["game"] = json!(true);
          item["changed"] = json!(changed);
        }
      }
      out.push(item);
    }
    for id in routed {
      if let Some(n) = self.scene.find(id) {
        let (name, etype) = (n.name.clone(), n.extras["etype"].clone());
        let route = self.actor_route(id);
        if route.is_null() {
          continue;
        }
        let p = self.scene.world_of(id).col3(3);
        out.push(
          json!({"id": id, "kind": "route", "name": name, "etype": etype,
          "position": [p.x, p.y, p.z], "points": route["points"].as_array().map_or(0, Vec::len),
          "level": self.level_of(id)}),
        );
      }
    }
    Value::Array(out)
  }

  /// The Place tool adding points to the route of the actor selected (each click one, Esc stops)
  pub fn start_route_placement(&mut self) -> Result<(), String> {
    let id = self.primary;
    if self.route_tag(id).is_none() {
      return Err(tr("route.none").to_string());
    }
    self.begin_placement(Placement {
      kind: PlacementKind::Marker,
      name: K_ROUTE_POINT.into(),
      path: id.to_string(),
      ..Default::default()
    });
    Ok(())
  }

  /// The calls of the arranging, the repeat, the history and the gameplay markers (api.rs)
  pub(crate) fn arrange_call(&mut self, name: &str, a: &Value) -> Option<Result<Value, String>> {
    let s = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or_default();
    Some(match name {
      "arrange_selection" => Ok(json!({"moved": self.arrange_selection(s("how"))})),
      "repeat_preview" => Ok(json!({"copies": self.repeat_preview(&RepeatOptions::from_json(a))})),
      "repeat_finish" => {
        self.repeat_finish(a.get("keep").and_then(Value::as_bool).unwrap_or(false));
        Ok(Value::Null)
      }
      "history_list" => Ok(self.history_list()),
      "history_goto" => {
        let at = a.get("at").and_then(Value::as_u64).unwrap_or(0) as usize;
        self.history_goto(at);
        Ok(Value::Null)
      }
      "actor_route" => {
        let id = a.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
        Ok(self.actor_route(id))
      }
      "start_route_placement" => self.start_route_placement().map(|_| {
        self.placement_mesh();
        Value::Null
      }),
      "set_route" => {
        let id = a.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
        let points: Vec<Vec3> = a
          .get("points")
          .and_then(|p| serde_json::from_value(p.clone()).ok())
          .unwrap_or_default();
        self
          .set_route(id, &points, "undo.route")
          .map(|_| Value::Null)
      }
      "gameplay_list" => Ok(self.gameplay_list()),
      "start_gameplay_placement" => {
        let once = a.get("once").and_then(Value::as_bool).unwrap_or(false);
        if let Some(c) = a.get("creature").and_then(Value::as_str) {
          self.placing.creature = c.into();
        }
        if let Some(l) = a.get("lamp").filter(|l| l.is_object()) {
          self.placing.lamp = l.clone();
        }
        if self.start_gameplay_placement(s("what"), once) {
          self.placement_mesh();
          Ok(Value::Null)
        } else {
          Err(format!("no gameplay element '{}'", s("what")))
        }
      }
      _ => return None,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::editor::Editor;
  use crate::scene::{Node, NodeKind};

  fn editor_with_boxes(n: usize) -> (Editor, Vec<u32>) {
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.new_document();
    // a ground, then boxes above it
    let ground = make_shape(
      &ShapeParams {
        kind: "box".into(),
        size: Vec3::new(200.0, 1.0, 200.0),
        ..Default::default()
      },
      -1,
    );
    ed.scene.add(Node {
      name: "ground".into(),
      kind: NodeKind::Render,
      mesh: Some(ground),
      ..Default::default()
    });
    let mut ids = Vec::new();
    for i in 0..n {
      let mesh = make_shape(&ShapeParams::default(), -1);
      let mut node = Node {
        name: format!("box{i}"),
        kind: NodeKind::Render,
        mesh: Some(mesh),
        ..Default::default()
      };
      node.local.t = Vec3::new(i as f32 * 7.0, 3.0 + i as f32, (i * i) as f32);
      ids.push(ed.scene.add(node));
    }
    ed.scene.begin_frame();
    ed.selection = ids.iter().copied().collect();
    ed.primary = ids.first().copied().unwrap_or(0);
    (ed, ids)
  }

  #[test]
  fn the_selection_arranged() {
    let (mut ed, ids) = editor_with_boxes(4);
    let at = |ed: &Editor, id: u32| ed.scene.world_of(id).col3(3);
    // dropped onto the ground (its top at y 1)
    assert_eq!(ed.arrange_selection("ground"), 4);
    assert!(ids.iter().all(|&id| (at(&ed, id).y - 1.0).abs() < 0.01));
    ed.undo_redo(true);
    // all as high as the first; then in a line, evenly spaced
    ed.arrange_selection("height");
    assert!(ids.iter().all(|&id| (at(&ed, id).y - 3.0).abs() < 0.01));
    ed.arrange_selection("line");
    let (a, b, c) = (at(&ed, ids[0]), at(&ed, ids[1]), at(&ed, ids[2]));
    let d = at(&ed, ids[3]);
    assert!(
      crate::math::length((b - a) - (c - b)) < 0.01
        && crate::math::length((c - b) - (d - c)) < 0.01
    );
    // undone step by step through the history list
    let steps = ed.history.labels().len();
    ed.history_goto(0);
    assert!(ed.history.cursor() == 0 && (at(&ed, ids[1]).y - 4.0).abs() < 0.01);
    ed.history_goto(steps);
    assert_eq!(ed.history.cursor(), steps);
  }

  #[test]
  fn the_selection_repeated() {
    let (mut ed, ids) = editor_with_boxes(1);
    let count = |ed: &Editor| ed.scene.nodes.len();
    let before = count(&ed);
    let steps = ed.history.labels().len();
    // a row of 3 along x, then 5: the copies made again, not added
    let mut o = RepeatOptions::from_json(&json!({"mode": "row", "count": 3}));
    assert_eq!(ed.repeat_preview(&o), 3);
    o.count = 5;
    assert_eq!(ed.repeat_preview(&o), 5);
    assert_eq!(count(&ed), before + 5);
    // cancelled: gone, nothing to undo
    ed.repeat_finish(false);
    assert!(count(&ed) == before && ed.history.labels().len() == steps);
    // in a circle, kept: one undo step takes them all away
    ed.selection = [ids[0]].into_iter().collect();
    let o = RepeatOptions::from_json(&json!({"mode": "circle", "count": 7, "radius": 10}));
    ed.repeat_preview(&o);
    ed.repeat_finish(true);
    assert!(count(&ed) == before + 7 && ed.history.labels().len() == steps + 1);
    ed.undo_redo(true);
    assert_eq!(count(&ed), before);
    // scattered: on the ground around it
    let o = RepeatOptions::from_json(&json!({"mode": "scatter", "count": 6, "radius": 20}));
    ed.repeat_preview(&o);
    ed.repeat_finish(true);
    let r = &ed.scene.nodes[ed.scene.nodes.len() - 1];
    let w = ed.scene.world(r);
    assert!((w.col3(3).y - 1.0).abs() < 0.6, "{:?}", w.col3(3));
  }

  #[test]
  fn gameplay_markers_placed() {
    let (mut ed, _) = editor_with_boxes(0);
    assert!(ed.start_gameplay_placement("checkpoint", true));
    let roots = ed.place_at(&Mat4::translate(Vec3::new(5.0, 1.0, 5.0)));
    let n = ed.scene.find(roots[0]).unwrap();
    assert!(n.kind == NodeKind::Actor && n.extras["etype"] == K_CHECKPOINT);
    assert!(ed.scene.children(roots[0]).len() == 1);
    assert!(ed.start_gameplay_placement("death_zone", true));
    let zone = ed.place_at(&Mat4::translate(Vec3::new(0.0, -5.0, 0.0)));
    let z = ed.scene.find(zone[0]).unwrap();
    assert_eq!(z.extras["og_decor"]["collision"]["event"], "endlessfall");
    // a zone and a water: boxes seen through, listed, what they do read by the export
    assert!(ed.start_gameplay_placement("water", true));
    let water = ed.place_at(&Mat4::translate(Vec3::new(20.0, 0.0, 0.0)));
    assert!(ed.start_gameplay_placement("zone", true));
    let zone = ed.place_at(&Mat4::translate(Vec3::new(40.0, 0.0, 0.0)));
    let w = ed.scene.find(water[0]).unwrap();
    let z = ed.scene.find(zone[0]).unwrap();
    let w_mat = w.mesh.as_ref().unwrap().prims[0].material;
    assert_eq!(ed.scene.materials[w_mat as usize].alpha, AlphaMode::Blend);
    assert_eq!(crate::io::zones::zone_of(&w.extras).unwrap().water, "swim");
    assert_eq!(
      crate::io::zones::zone_of(&z.extras),
      Some(Default::default())
    );
    let kinds: Vec<Value> = ed
      .gameplay_list()
      .as_array()
      .unwrap()
      .iter()
      .map(|e| e["kind"].clone())
      .collect();
    assert!(kinds.contains(&json!("water")) && kinds.contains(&json!("zone")));
    // what it does set in the inspector, the game's names only, one undo step
    let steps = ed.history.labels().len();
    ed.set_zone(&json!({"id": zone[0], "music": "city1", "camera_distance": 14.0}))
      .unwrap();
    assert!(
      ed.set_zone(&json!({"id": zone[0], "music": "no-such-music"}))
        .is_err()
    );
    assert!(
      ed.set_zone(&json!({"id": roots[0], "music": "city1"}))
        .is_err()
    );
    let info = ed.zone_info(zone[0]).unwrap();
    assert!(info["music"] == "city1" && info["camera_distance"] == 14.0);
    assert_eq!(ed.history.labels().len(), steps + 1);
    ed.set_zone(&json!({"id": zone[0], "music": ""})).unwrap();
    assert_eq!(ed.zone_info(zone[0]).unwrap()["music"], "");
    // the levels it loads and lets go: a list or names separated by spaces
    ed.set_zone(
      &json!({"id": zone[0], "loads": ["ctywide-ff", "mydist"], "unloads": "ctysluma ctyindb"}),
    )
    .unwrap();
    let info = ed.zone_info(zone[0]).unwrap();
    assert!(info["loads"] == "ctywide-ff mydist" && info["unloads"] == "ctysluma ctyindb");
    // a few words saying what it is for: kept, shown by its name, the game never reads them
    ed.set_zone(&json!({"id": zone[0], "description": " Loads the beach
 "}))
      .unwrap();
    assert_eq!(
      ed.zone_info(zone[0]).unwrap()["description"],
      "Loads the beach"
    );
    ed.selection = [zone[0]].into();
    assert!(
      ed.labels_call()
        .to_string()
        .contains("zone: Loads the beach")
    );
    // a zone: no assembly of its own (itself)
    ed.select_assembly(zone[0]);
    assert!(ed.selection.len() == 1 && ed.selection.contains(&zone[0]));
    // View > Zones off: neither drawn nor clicked (still in the scene, exported)
    let ray = crate::math::Ray::new(Vec3::new(40.0, 50.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
    let hit =
      |ed: &Editor| crate::scene::pick::pick(&ed.scene, &ray, &ed.pick_filter(&json!({}))).node;
    let drawn = |ed: &Editor| {
      let r = ed
        .scene_snapshot()
        .records
        .into_iter()
        .find(|r| r.id == zone[0])
        .unwrap();
      r.flags & crate::editor::protocol::FLAG_VISIBLE != 0
    };
    // View > Zones on (off at the start: the check boxes over the view show only the game's look)
    ed.call("set_view", &json!({"zones": true})).unwrap();
    assert!(hit(&ed) == zone[0] && drawn(&ed));
    ed.call("set_view", &json!({"zones": false})).unwrap();
    assert!(hit(&ed) != zone[0] && !drawn(&ed) && ed.scene.find(zone[0]).is_some());
    ed.call("set_view", &json!({"zones": true})).unwrap();
    assert!(!ed.start_gameplay_placement("dragon", true));
  }

  #[test]
  fn the_creatures_of_each_game() {
    // data/creatures.json: Jak 3's 13 (their code from its game data), Jak 1's and Jak II's with
    // their code and models
    assert_eq!(spawns("jak3").len(), 13);
    assert!(spawn_of("jak3", "dogat").is_some_and(|s| s.code.is_empty()));
    let juicer = spawn_of("jak2", "juicer").unwrap();
    assert!(juicer.nav && juicer.code.last().unwrap() == "juicer" && juicer.art == ["juicer-ag"]);
    assert!(spawn_of("jak1", "junglesnake").is_some_and(|s| !s.nav));
    assert!(spawn_of("jak1", "juicer").is_none() && spawn_of("jak2", "babak").is_none());
    // a level for Jak II places its creatures, not Jak 3's, without any game data
    let (mut ed, _) = editor_with_boxes(0);
    ed.scene.settings.game = "jak2".into();
    for (c, ok) in [("juicer", true), ("kg-grunt", false), ("babak", false)] {
      ed.placing.creature = c.into();
      assert_eq!(ed.start_gameplay_placement("creature", true), ok, "{c}");
    }
    ed.scene.settings.game = "jak1".into();
    ed.placing.creature = "babak".into();
    assert!(ed.start_gameplay_placement("creature", true));
  }

  #[test]
  fn a_creature_spawn_point() {
    let (mut ed, _) = editor_with_boxes(0);
    if ed.game_data().is_none() {
      eprintln!("skipped: no game data");
      return;
    }
    // a type the game lacks, or one that kills the game placed by a level: no placing
    for bad in ["dragon", "marauder", "spydroid"] {
      ed.placing.creature = bad.into();
      assert!(!ed.start_gameplay_placement("creature", true), "{bad}");
    }
    // a guard: an actor of its type, shown by its flag, named after it
    ed.placing.creature = "kg-grunt".into();
    assert!(ed.start_gameplay_placement("creature", true));
    let roots = ed.place_at(&Mat4::translate(Vec3::new(3.0, 0.0, 2.0)));
    let n = ed.scene.find(roots[0]).unwrap();
    assert!(n.kind == NodeKind::Actor && n.extras["etype"] == "kg-grunt" && n.name == "kg-grunt-1");
    assert!(n.extras.get(K_SPAWN).is_some() && ed.scene.children(roots[0]).len() == 1);
    // nothing to preview on its flag
    assert_eq!(ed.preview_options_json(roots[0])["section"], false);
    // listed with the level's playable things, stranded while no ground it can walk is under it
    let listed = |ed: &mut Editor| {
      ed.gameplay_list()
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "creature" && e["id"] == roots[0])
        .cloned()
        .unwrap()
    };
    assert_eq!(listed(&mut ed)["stranded"], true);
    let ground = crate::navmesh::NavMeshData {
      origin: Vec3::new(3.0, 0.0, 2.0),
      verts: vec![
        Vec3::new(-5.0, 0.0, -5.0),
        Vec3::new(5.0, 0.0, -5.0),
        Vec3::new(5.0, 0.0, 5.0),
        Vec3::new(-5.0, 0.0, 5.0),
      ],
      polys: vec![crate::navmesh::NavPoly {
        count: 4,
        v: [0, 3, 2, 1],
        ..Default::default()
      }],
    };
    let region = AABB {
      lo: Vec3::new(-2.0, -1.0, -3.0),
      hi: Vec3::new(8.0, 1.0, 7.0),
    };
    crate::navmesh::replace_navmeshes(&mut ed.scene, &region, &[ground]);
    assert_eq!(listed(&mut ed)["stranded"], false);
  }
}

#[cfg(test)]
mod route_tests {
  use super::*;
  use crate::editor::Editor;
  use crate::scene::Node;

  #[test]
  fn a_platform_given_a_route() {
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.new_document();
    if ed.game_data().is_none() {
      eprintln!("skipped: no game data");
      return;
    }
    let mut plat = Node {
      name: "plat-1".into(),
      kind: NodeKind::Actor,
      extras: json!({"etype": "plat"}),
      ..Default::default()
    };
    plat.local.t = Vec3::new(10.0, 2.0, 0.0);
    let id = ed.scene.add(plat);
    ed.scene.begin_frame();
    // two clicks: the route goes from where it is to them
    ed.route_add_point(id, Vec3::new(20.0, 2.0, 0.0)).unwrap();
    assert_eq!(
      ed.route_add_point(id, Vec3::new(20.0, 8.0, 5.0)).unwrap(),
      3
    );
    let route = ed.actor_route(id);
    assert_eq!(route["points"][0], json!([10.0, 2.0, 0.0]));
    assert_eq!(route["points"][2], json!([20.0, 8.0, 5.0]));
    // stored in game units, as the game's paths
    let n = ed.scene.find(id).unwrap();
    assert_eq!(
      n.extras["lump"]["path"][1],
      json!([81920.0, 8192.0, 0.0, 1.0])
    );
    assert_eq!(n.extras["lump_types"]["path"], "vector");
    // the platform moved 5 m along z: its route with it
    let w = Mat4::translate(Vec3::new(10.0, 2.0, 5.0));
    ed.transform_nodes(&[id], &[w], "undo.move");
    assert_eq!(ed.actor_route(id)["points"][1], json!([20.0, 2.0, 5.0]));
    // an object without a route has none
    let crate_id = ed.scene.add(Node {
      kind: NodeKind::Actor,
      extras: json!({"etype": "crate"}),
      ..Default::default()
    });
    assert!(ed.actor_route(crate_id).is_null());
    assert!(ed.route_add_point(crate_id, Vec3::default()).is_err());
  }
}
