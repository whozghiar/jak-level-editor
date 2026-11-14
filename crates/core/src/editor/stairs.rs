//! Stairs that grow (structure kind "stairs"): a flight of the game repeated up its own slope and
//! side by side, a block of its own stone under each flight but the first, so that the stairs stand
//! on the ground. The flight is one of the game's stair pieces (K_GAME_STAIRS: the slums' road
//! stairs, Spargus' stadium steps, the temple's steps) or a zone kit's stairs
//! (prefab-<zone>-kit-stairs, one storey high). Resized (the inspector, the scale gizmo, the Build
//! tool's drag) they are made again with more or fewer flights, each scaled a little so that they
//! fit the size asked, never more than a third. Their frame is the middle of their foot, going up
//! along +z: they grow from it.

use serde_json::{Value, json};

use super::Editor;
use super::groups::{group_tag, new_group_id, set_group_tag};
use super::structures::{K_STRUCTURE, StructureParams, box_segments, structure_label};
use crate::history::NodeChange;
use crate::io::asset_library::merge_mesh;
use crate::io::catalog::{CatalogPart, list_parts, part_mesh};
use crate::math::{Mat4, Quat, Vec3, Vec4};
use crate::scene::relight::K_KEEP_LIGHT;
use crate::scene::shapes::{ShapeParams, ShapePreset};
use crate::scene::{Material, Mesh, Primitive};

/// on stairs' anchor (their first flight): its matrix in the stairs' frame
pub const K_STAIRS: &str = "og_stairs";

/// The game's stairs a flight can be: its level, the piece (each goes up one way, in steps)
pub const K_GAME_STAIRS: &[(&str, &str)] = &[
  ("ctyslumc", "ctyslumc-road-stair"),
  ("ctyslumb", "ctyslumc-road-stair2"),
  ("wascitya", "wascity-stadium-entrance-steps-01"),
  ("wasstada", "wstd-stands-stairs-a"),
  ("templea", "tpl-entry-stair-step"),
];

const K_MAX_UP: i32 = 40;
const K_MAX_ACROSS: i32 = 12;

/// A flight of stairs, measured
#[derive(Clone, Debug)]
pub struct Flight {
  /// meters once turned to go up along +z: across it, up to its top step, along it
  pub w: f32,
  pub rise: f32,
  pub run: f32,
  /// the piece's matrix that sets its foot's middle at the origin, going up along +z
  pub base: Mat4,
}

/// How a piece goes up: its top at each end of its horizontal sides (the end slices' highest
/// point), the side whose ends differ most its way up; one low step goes up along its thinner
/// side. None: it does not go up one way (a block as high at both ends).
pub fn flight_of(mesh: &Mesh) -> Option<Flight> {
  let b = mesh.bounds();
  if !b.valid() {
    return None;
  }
  let (lo, hi) = (b.lo, b.hi);
  let height = hi.y - lo.y;
  if height < 0.2 {
    return None;
  }
  let pos: Vec<Vec3> = mesh
    .prims
    .iter()
    .flat_map(|p| p.pos.iter().copied())
    .collect();
  let mut best: Option<(f32, usize, f32)> = None;
  for a in [0usize, 2] {
    let ext = hi[a] - lo[a];
    if ext < 0.3 {
      continue;
    }
    let top = |from: f32, to: f32| {
      pos
        .iter()
        .filter(|p| (from..=to).contains(&((p[a] - lo[a]) / ext)))
        .map(|p| p.y)
        .fold(f32::MIN, f32::max)
    };
    let (low, high) = (top(0.0, 0.15), top(0.85, 1.0));
    let diff = high - low;
    if best.is_none_or(|b| diff.abs() > b.0.abs()) {
      best = Some((diff, a, low.max(high)));
    }
  }
  let (mut diff, mut a, top) = best?;
  if diff.abs() < 0.25 * height {
    // one step (a slab low enough for Jak to step on, the temple's): its steps along its thinner
    // side
    let (dx, dz) = (hi.x - lo.x, hi.z - lo.z);
    if height > 0.8 || height > 0.5 * dx.min(dz) {
      return None;
    }
    (diff, a) = (1.0, if dz <= dx { 2 } else { 0 });
  }
  // the turn that sets the way up along +z
  let deg: f32 = match (a, diff > 0.0) {
    (2, true) => 0.0,
    (2, false) => 180.0,
    (_, true) => -90.0,
    (_, false) => 90.0,
  };
  let (along, across) = if a == 2 {
    (hi.z - lo.z, hi.x - lo.x)
  } else {
    (hi.x - lo.x, hi.z - lo.z)
  };
  let middle = Vec3::new((lo.x + hi.x) / 2.0, lo.y, (lo.z + hi.z) / 2.0);
  Some(Flight {
    w: across,
    rise: top - lo.y,
    run: along,
    base: Mat4::translate(Vec3::new(0.0, 0.0, along / 2.0))
      * Mat4::rotate(Quat::axis_angle(Vec3::new(0.0, 1.0, 0.0), deg.to_radians()))
      * Mat4::translate(-middle),
  })
}

/// The stairs planned, in their frame (their foot's middle at the origin, going up along +z)
#[derive(Clone, Debug, Default)]
pub struct StairsPlan {
  /// each flight's matrix, the first one the anchor
  pub flights: Vec<Mat4>,
  /// the blocks under them: each one's base middle and size
  pub blocks: Vec<(Vec3, Vec3)>,
  /// across, up to the top step, along
  pub size: Vec3,
  /// flights up, side by side
  pub up: i32,
  pub across: i32,
}

/// Stairs `width` wide climbing `height` (0: one flight) of flight `f`: whole flights up and side
/// by side, each a little larger or smaller to fit (a third at most)
pub fn plan_stairs(f: &Flight, width: f32, height: f32) -> StairsPlan {
  let fit = |want: f32, module: f32, max: i32| -> (i32, f32) {
    if want <= 0.0 || module <= 0.0 {
      return (1, 1.0);
    }
    let n = ((want / module).round() as i32).clamp(1, max);
    (n, (want / (n as f32 * module)).clamp(0.67, 1.5))
  };
  let (across, sx) = fit(width, f.w, K_MAX_ACROSS);
  let (up, sy) = fit(height, f.rise, K_MAX_UP);
  let (w, rise, run) = (f.w * sx, f.rise * sy, f.run * sy);
  let total = w * across as f32;
  let mut plan = StairsPlan {
    size: Vec3::new(total, rise * up as f32, run * up as f32),
    up,
    across,
    ..Default::default()
  };
  for k in 0..up {
    let (y, z) = (rise * k as f32, run * k as f32);
    for i in 0..across {
      let x = -total / 2.0 + w * (i as f32 + 0.5);
      plan
        .flights
        .push(Mat4::translate(Vec3::new(x, y, z)) * Mat4::scale(Vec3::new(sx, sy, sy)) * f.base);
    }
    // from the ground up to this flight's foot
    if k > 0 {
      plan
        .blocks
        .push((Vec3::new(0.0, 0.0, z + run / 2.0), Vec3::new(total, y, run)));
    }
  }
  plan
}

/// The material most of a mesh is drawn with (not a collision's) and its mean vertex color (w 0:
/// none)
fn main_material(mesh: &Mesh, materials: &[Material]) -> (i32, Vec4) {
  let mut best = (-1, 0.0f32, Vec4::new(0.0, 0.0, 0.0, 0.0));
  for p in &mesh.prims {
    let name = usize::try_from(p.material)
      .ok()
      .and_then(|m| materials.get(m))
      .map(|m| m.name.to_lowercase())
      .unwrap_or_default();
    if p.material < 0 || name.contains("collision") {
      continue;
    }
    let area: f32 = p
      .idx
      .chunks_exact(3)
      .map(|t| {
        let (a, b, c) = (
          p.pos[t[0] as usize],
          p.pos[t[1] as usize],
          p.pos[t[2] as usize],
        );
        crate::math::length(crate::math::cross(b - a, c - a)) / 2.0
      })
      .sum();
    if area > best.1 {
      let color = if p.col.is_empty() {
        Vec4::new(0.0, 0.0, 0.0, 0.0)
      } else {
        let s = p
          .col
          .iter()
          .fold(Vec4::new(0.0, 0.0, 0.0, 0.0), |s, c| s + *c);
        let n = p.col.len() as f32;
        Vec4::new(s.x / n, s.y / n, s.z / n, 1.0)
      };
      best = (p.material, area, color);
    }
  }
  (best.0, best.2)
}

/// Where a flight comes from
#[derive(Clone, Debug)]
pub(crate) enum StairSource {
  /// a piece of a level's decor (its background file)
  Part {
    background: String,
    part: CatalogPart,
  },
  /// a prefab
  Prefab(String),
}

/// A flight ready to be placed: measured, where it comes from, the block's material in the
/// document and its light
#[derive(Clone, Debug)]
pub(crate) struct StairFlight {
  pub flight: Flight,
  pub source: StairSource,
  pub material: i32,
  pub color: Vec4,
}

impl Editor {
  /// The game's stairs the library has: [{level, piece}]
  pub fn game_stairs(&self) -> Vec<Value> {
    K_GAME_STAIRS
      .iter()
      .filter(|(l, _)| self.library.level(l).is_some())
      .map(|(l, p)| json!({"level": l, "piece": p}))
      .collect()
  }

  /// The flight of stairs `p`: its piece of the game (`piece` of `level`), else its kit's stairs.
  /// Err("reading") while its decor or its prefab is read.
  pub(crate) fn stair_flight(&mut self, p: &StructureParams) -> Result<StairFlight, String> {
    if !p.piece.is_empty() {
      let bg = self
        .kit_background(&p.level)
        .ok_or_else(|| format!("no level '{}' in the library (see list_levels)", p.level))?;
      let decor = match self.decor_scene_of(&bg) {
        Some(d) => d,
        None if self.catalog.store.failed_level(&bg) => {
          return Err(format!("the decor of {} cannot be read", p.level));
        }
        None => return Err("reading".into()),
      };
      let want = p.piece.strip_suffix(".mb").unwrap_or(&p.piece);
      let part = list_parts(&decor)
        .into_iter()
        .find(|c| c.name.strip_suffix(".mb").unwrap_or(&c.name) == want)
        .ok_or_else(|| format!("no stairs '{}' in {}", p.piece, p.level))?;
      let mesh = part_mesh(&decor, &part).ok_or_else(|| format!("{} has no mesh", p.piece))?;
      let flight = flight_of(&mesh).ok_or_else(|| format!("{} does not go up one way", p.piece))?;
      let (m, color) = main_material(&mesh, &decor.materials);
      let material = self.decor_material(&p.level, m);
      return Ok(StairFlight {
        flight,
        source: StairSource::Part {
          background: bg,
          part,
        },
        material,
        color,
      });
    }
    let kit = self.rampart_kit(&p.kit)?;
    if kit.stairs.is_empty() {
      return Err(format!("the kit {} has no stairs", p.kit));
    }
    let prefab = self
      .prefab_scene(&kit.stairs)
      .ok_or_else(|| format!("{} cannot be read", kit.stairs))?;
    // a kit's stairs: their foot at their origin, one storey up along +z; their meshes where the
    // prefab puts them
    let mut all = Mesh::new();
    for n in prefab.nodes.iter().filter(|n| n.mesh.is_some()) {
      let w = prefab.world_of(n.id);
      for p in &n.mesh.as_ref().unwrap().prims {
        let mut q = p.clone();
        for v in &mut q.pos {
          *v = w.point(*v);
        }
        all.prims.push(q);
      }
    }
    let b = all.bounds();
    if !b.valid() {
      return Err(format!("{} has no mesh", kit.stairs));
    }
    let flight = Flight {
      w: (b.hi.x - b.lo.x).max(0.5),
      rise: kit.h,
      run: (b.hi.z - b.lo.z.min(0.0)).max(0.5),
      base: Mat4::identity(),
    };
    let (m, color) = main_material(&all, &prefab.materials);
    let material = if m >= 0 {
      let mut one = Mesh::new();
      one.prims.push(Primitive {
        material: m,
        ..Default::default()
      });
      merge_mesh(&mut self.scene, &one, &prefab.textures, &prefab.materials).prims[0].material
    } else {
      -1
    };
    Ok(StairFlight {
      flight,
      source: StairSource::Prefab(kit.stairs.clone()),
      material,
      color,
    })
  }

  /// The plan of stairs `p` (Err("reading") meanwhile)
  pub fn stairs_plan(&mut self, p: &StructureParams) -> Result<StairsPlan, String> {
    let f = self.stair_flight(p)?;
    Ok(plan_stairs(&f.flight, p.size.x, p.size.y))
  }

  /// Stairs `p` placed with their foot at `frame`, in group `gid`; one undo step (`change`: what
  /// they replace). Their roots, selected.
  pub(crate) fn place_stairs(
    &mut self,
    p: &StructureParams,
    frame: &Mat4,
    gid: u32,
    change: Option<NodeChange>,
  ) -> Result<Vec<u32>, String> {
    let f = self.stair_flight(p)?;
    let plan = plan_stairs(&f.flight, p.size.x, p.size.y);
    let saved = (self.tool, self.placing.placement.clone());
    match change {
      Some(c) => self.begin_place_batch_with(c),
      None => self.begin_place_batch(),
    }
    let name = format!(
      "stairs-{}",
      if p.piece.is_empty() { &p.kit } else { &p.piece }
    );
    let (mut roots, mut anchor) = (Vec::new(), 0);
    for (k, m) in plan.flights.iter().enumerate() {
      match &f.source {
        StairSource::Part { background, part } => {
          self.start_part_placement(background, part, false)
        }
        StairSource::Prefab(path) => self.start_placement(path, &name, false),
      }
      let placed = self.place_at(&(*frame * *m));
      if matches!(f.source, StairSource::Part { .. }) {
        for &id in &placed {
          if let Some(n) = self.scene.find_mut(id) {
            n.extras[K_KEEP_LIGHT] = Value::Bool(true);
          }
        }
      }
      if k == 0 {
        anchor = placed.first().copied().unwrap_or(0);
      }
      roots.extend(placed);
    }
    // the blocks under the flights, of their stone (in segments the game's builder can split)
    for (at, size) in &plan.blocks {
      for (offset, part) in box_segments(*size, false) {
        let params = ShapeParams {
          kind: "box".into(),
          size: part,
          tile: 4.0,
          color: f.color,
          ..Default::default()
        };
        self.start_shape_placement(
          &ShapePreset {
            name: "stairs-block",
            params,
          },
          false,
        );
        self.placement_mut().material = f.material;
        roots.extend(self.place_at(&(*frame * Mat4::translate(*at + offset))));
      }
    }
    for &id in &roots {
      if let Some(n) = self.scene.find_mut(id) {
        set_group_tag(n, gid, &name, false);
      }
    }
    // the anchor keeps how the stairs are made, and where it stands in them: their foot is found
    // again from it
    let local = frame.inverse() * self.scene.world_of(anchor);
    if let Some(n) = self.scene.find_mut(anchor) {
      n.extras[K_STRUCTURE] = p.to_json();
      n.extras[K_STAIRS] = json!({"anchor": local.m});
    }
    self.finish_place_batch(None, Some(structure_label(p)));
    (self.tool, self.placing.placement) = saved;
    self.selection = roots.iter().copied().collect();
    if let Some(&r) = roots.first() {
      self.primary = r;
    }
    Ok(roots)
  }

  /// New stairs, their foot's middle at `foot` (going up along its +z): one undo step, one group
  pub fn build_stairs(
    &mut self,
    p: &StructureParams,
    foot: &Mat4,
  ) -> Result<(Vec<u32>, StairsPlan), String> {
    let plan = self.stairs_plan(p)?;
    let gid = new_group_id(&self.scene);
    let roots = self.place_stairs(p, foot, gid, None)?;
    Ok((roots, plan))
  }

  /// Stairs `gid` made again with `p` at `frame` (their foot): one undo step
  pub(crate) fn rebuild_stairs(
    &mut self,
    gid: u32,
    p: &StructureParams,
    frame: &Mat4,
  ) -> Result<Vec<u32>, String> {
    self.stair_flight(p)?;
    let ids: Vec<u32> = self
      .scene
      .nodes
      .iter()
      .filter(|n| group_tag(n) == gid)
      .map(|n| n.id)
      .collect();
    let mut change = NodeChange::new(&self.scene);
    change.save_subtrees(&self.scene, &ids);
    self.scene.remove(&ids);
    self.place_stairs(p, frame, gid, Some(change))
  }
}

/// The frame of stairs (their foot's middle, turned) from their anchor's world matrix and what it
/// keeps
pub(crate) fn stairs_frame(anchor_world: &Mat4, extras: &Value) -> Option<Mat4> {
  let a = extras.get(K_STAIRS)?.get("anchor")?.as_array()?;
  if a.len() != 16 {
    return None;
  }
  let mut m = [0.0f32; 16];
  for (i, v) in a.iter().enumerate() {
    m[i] = v.as_f64()? as f32;
  }
  Some(*anchor_world * Mat4 { m }.inverse())
}

#[cfg(test)]
mod tests {
  use super::*;

  /// three steps of 0.5 m up along `way` (+x, -z...), 6 m across, each 1.5 m deep: the road
  /// stairs' kind
  fn steps(way: Vec3) -> Mesh {
    let mut p = Primitive::default();
    let across = Vec3::new(way.z.abs(), 0.0, way.x.abs()) * 3.0;
    for k in 0..3 {
      let (a, b) = (
        way * (k as f32 * 1.5 - 2.25),
        way * ((k + 1) as f32 * 1.5 - 2.25),
      );
      let y = (k + 1) as f32 * 0.5;
      let base = p.pos.len() as u32;
      for c in [a - across, a + across, b + across, b - across] {
        p.pos.push(Vec3::new(c.x, y, c.z));
        p.pos.push(Vec3::new(c.x, 0.0, c.z));
      }
      p.idx
        .extend([base, base + 2, base + 4, base, base + 4, base + 6]);
    }
    p.nrm = vec![Vec3::new(0.0, 1.0, 0.0); p.pos.len()];
    let mut m = Mesh::new();
    m.prims.push(p);
    m
  }

  #[test]
  fn a_flight_measured_whichever_way_it_goes_up() {
    for way in [
      Vec3::new(0.0, 0.0, 1.0),
      Vec3::new(0.0, 0.0, -1.0),
      Vec3::new(1.0, 0.0, 0.0),
      Vec3::new(-1.0, 0.0, 0.0),
    ] {
      let f = flight_of(&steps(way)).unwrap();
      assert!(
        (f.w - 6.0).abs() < 1e-3 && (f.run - 4.5).abs() < 1e-3,
        "{way:?}: {f:?}"
      );
      assert!((f.rise - 1.5).abs() < 1e-3, "{way:?}: {f:?}");
      // turned: its foot at z 0, its top step at z 4.5, going up along +z
      let foot = f.base.point(way * -2.0 + Vec3::new(0.0, 0.5, 0.0));
      let top = f.base.point(way * 2.0 + Vec3::new(0.0, 1.5, 0.0));
      assert!(
        foot.z < 1.0 && top.z > 3.5 && foot.x.abs() < 1e-3,
        "{way:?}: {foot:?} {top:?}"
      );
    }
    // a flat block goes nowhere
    let mut flat = steps(Vec3::new(0.0, 0.0, 1.0));
    for p in &mut flat.prims[0].pos {
      if p.y > 0.0 {
        p.y = 1.5;
      }
    }
    assert!(flight_of(&flat).is_none());
  }

  /// the game's stairs measured and built from the extracted game (skipped without it)
  #[test]
  fn the_games_stairs_go_up_and_grow() {
    let Some(root) = crate::io::test_library::real_library() else {
      eprintln!("skipped: no library/jak3/library.json");
      return;
    };
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.set_library(root.to_str().unwrap());
    ed.new_document();
    let listed = ed.game_stairs();
    assert_eq!(listed.len(), K_GAME_STAIRS.len(), "{listed:?}");
    let wait = |ed: &mut Editor, p: &StructureParams| {
      for _ in 0..6000 {
        ed.poll_library_work();
        match ed.stair_flight(p) {
          Err(e) if e == "reading" => std::thread::sleep(std::time::Duration::from_millis(10)),
          r => return r.unwrap(),
        }
      }
      panic!("still reading");
    };
    for (level, piece) in K_GAME_STAIRS {
      let p =
        StructureParams::from_json(&json!({"kind": "stairs", "level": level, "piece": piece}));
      let f = wait(&mut ed, &p).flight;
      // flights of Jak's size: 3 to 30 m wide, 0.3 to 8 m up, never steeper than 45 degrees
      assert!(
        (3.0..30.0).contains(&f.w) && (0.3..8.0).contains(&f.rise),
        "{piece}: {f:?}"
      );
      assert!(f.rise <= f.run * 1.05, "{piece}: {f:?}");
    }
    // the slums' road stairs, 2 flights wide, 4 up: 8 flights, 3 blocks, their foot where asked
    let p = StructureParams::from_json(
      &json!({"kind": "stairs", "level": "ctyslumc", "piece": "ctyslumc-road-stair", "width": 22.0, "height": 6.0}),
    );
    let foot = Mat4::translate(Vec3::new(10.0, 2.0, -5.0));
    // (the library keeps two levels' decor: the slums' read again)
    wait(&mut ed, &p);
    let (roots, plan) = ed.build_stairs(&p, &foot).unwrap();
    assert_eq!(
      (plan.across, plan.up, plan.flights.len(), plan.blocks.len()),
      (2, 4, 8, 3)
    );
    assert_eq!(roots.len(), 8 + 3);
    let (_, q, frame) = ed.structure_of(roots[5]).unwrap();
    assert_eq!(
      (q.kind.as_str(), q.piece.as_str()),
      ("stairs", "ctyslumc-road-stair")
    );
    assert!((frame.col3(3) - Vec3::new(10.0, 2.0, -5.0)).x.abs() < 1e-3);
    // the top flight's top step 6 m above the foot, 4 flights along
    let top = roots[..8]
      .iter()
      .map(|&id| ed.scene.world_bounds(ed.scene.find(id).unwrap()).hi.y)
      .fold(f32::MIN, f32::max);
    assert!((top - 8.0).abs() < 0.3, "top at {top}");
  }

  #[test]
  fn stairs_grow_by_whole_flights_from_their_foot() {
    let f = flight_of(&steps(Vec3::new(0.0, 0.0, 1.0))).unwrap();
    // 6 m up, 12 m wide: 4 flights up, 2 across; 3 blocks under them
    let p = plan_stairs(&f, 12.0, 6.0);
    assert_eq!(
      (p.up, p.across, p.flights.len(), p.blocks.len()),
      (4, 2, 8, 3)
    );
    assert_eq!(p.size, Vec3::new(12.0, 6.0, 18.0));
    // the second flight up starts where the first ends, at its top
    let foot = |m: &Mat4| m.point(f.base.inverse().point(Vec3::new(0.0, 0.0, 0.0)));
    let (a, b) = (foot(&p.flights[0]), foot(&p.flights[2]));
    assert!(
      (b.z - a.z - 4.5).abs() < 1e-3 && (b.y - a.y - 1.5).abs() < 1e-3,
      "{a:?} {b:?}"
    );
    // the last block reaches the last flight's foot
    let (at, size) = p.blocks[2];
    assert!(
      (size.y - 4.5).abs() < 1e-3 && (at.z - 15.75).abs() < 1e-3,
      "{at:?} {size:?}"
    );
    // 7 m up: still 5 flights (a little higher each), never stretched more than a third
    let q = plan_stairs(&f, 0.0, 7.0);
    assert_eq!((q.up, q.across), (5, 1));
    assert!((q.size.y - 7.0).abs() < 1e-3);
    // a size of 0: one flight
    assert_eq!(plan_stairs(&f, 0.0, 0.0).flights.len(), 1);
  }
}
