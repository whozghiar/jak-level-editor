//! Ramparts: walls built of a zone's modular kit (the custom prefabs prefab-<zone>-kit-corner,
//! -wall, -gate and -tower, made in Blender by tools/level_prefabs/recipes_kits.py, their module in
//! their asset extras: corners every U m, a corner T m wide, walls L = U - T m long, H m high),
//! along a line or around an enclosure. A structure like the others (kind "rampart", og_structure
//! on its anchor): its length and depth (whole modules), the bays that are gates, the corners that
//! are watchtowers. Grown with the scale gizmo or the inspector, it is made again of the same
//! prefabs, never stretched: the pieces meet exactly (each prefab's origin is its module's).

use serde_json::{Value, json};

use super::Editor;
use super::groups::{group_tag, new_group_id, set_group_tag};
use super::structures::{K_STRUCTURE, StructureParams};
use crate::history::NodeChange;
use crate::io::asset_library::{load_model_asset, merge_mesh};
use crate::io::catalog::make_catalog_actor;
use crate::math::{Mat4, Quat, Transform, Vec3};
use crate::scene::{Node, NodeKind};

/// on each placed piece's roots: {piece: corner|wall|gate|tower, index} (its bay or its corner),
/// and on the anchor its place in the rampart (anchor: its matrix in the rampart's frame, the
/// prefab's own turn and scale of that node included)
pub const K_RAMPART: &str = "og_rampart";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RampartPiece {
  Corner,
  Wall,
  Gate,
  Tower,
}

impl RampartPiece {
  pub fn key(self) -> &'static str {
    match self {
      RampartPiece::Corner => "corner",
      RampartPiece::Wall => "wall",
      RampartPiece::Gate => "gate",
      RampartPiece::Tower => "tower",
    }
  }
}

/// A zone's kit: its four prefabs and its module (meters)
#[derive(Clone, Debug, Default)]
pub struct RampartKit {
  pub zone: String,
  /// the prefabs of the corner, the wall, the gate and the watchtower
  pub paths: [String; 4],
  /// its floor tile (U x U, its top at its origin), its ceiling tile, its stairs (one storey high,
  /// its foot at its origin, going up along +z): "" when the kit has none
  pub floor: String,
  pub ceiling: String,
  pub stairs: String,
  /// a floor tile's side (its module's first number: U cut in whole tiles), else U
  pub tile: f32,
  pub u: f32,
  pub t: f32,
  pub l: f32,
  pub h: f32,
  /// its corners set on the bisector where the rampart turns (the corner prefab's "turn")
  pub bisect: bool,
  /// the objects of the game its gate comes with (an airlock's doors): type, place in the gate
  pub gate_objects: Vec<(String, Mat4)>,
}

impl RampartKit {
  pub(crate) fn path(&self, piece: RampartPiece) -> &str {
    &self.paths[piece as usize]
  }
}

/// The rampart planned: each piece in the structure's frame (its base's middle at the origin, its
/// front along +z), with its bay (a wall, a gate) or its corner; its size; how many bays and corners
#[derive(Clone, Debug)]
pub struct RampartPlan {
  pub pieces: Vec<(RampartPiece, Mat4, i32)>,
  pub size: Vec3,
  pub bays: i32,
  pub corners: i32,
  /// every corner's place (a bare one's too), by its index
  pub points: Vec<Vec3>,
  /// an enclosure: its path ends on its first corner
  pub closed: bool,
  /// the corners where it turns or ends (its path's), by index
  pub turns: Vec<i32>,
}

/// The rampart's bays along x and along z (0: a straight wall) for its size in meters: whole
/// modules, at least one, at most 60 a side (3 by default)
pub fn rampart_bays(u: f32, size: Vec3) -> (i32, i32) {
  let nx = if size.x > 0.0 {
    (size.x / u).round().max(1.0) as i32
  } else {
    3
  };
  let nz = if size.z > u * 0.5 {
    (size.z / u).round().max(1.0) as i32
  } else {
    0
  };
  (nx.min(60), nz.min(60))
}

fn yaw(deg: f32) -> Mat4 {
  Mat4::rotate(Quat::axis_angle(Vec3::new(0.0, 1.0, 0.0), deg.to_radians()))
}

/// The corners where a rampart turns, in its frame: the corners drawn (its path), else a line
/// along x or (a depth) an enclosure walked round from its front left corner: front, right side,
/// back, left side, back to its first corner
pub fn rampart_path(kit: &RampartKit, p: &StructureParams) -> Vec<Vec3> {
  if p.path.len() >= 2 {
    return p.path.iter().map(|q| Vec3::new(q[0], 0.0, q[1])).collect();
  }
  let (nx, nz) = rampart_bays(kit.u, p.size);
  let (hx, hz) = (nx as f32 * kit.u / 2.0, nz as f32 * kit.u / 2.0);
  if nz == 0 {
    return vec![Vec3::new(-hx, 0.0, 0.0), Vec3::new(hx, 0.0, 0.0)];
  }
  [(-hx, hz), (hx, hz), (hx, -hz), (-hx, -hz), (-hx, hz)]
    .iter()
    .map(|&(x, z)| Vec3::new(x, 0.0, z))
    .collect()
}

/// a path that ends on its first corner: an enclosure
pub fn path_closed(path: &[Vec3]) -> bool {
  path.len() >= 3 && {
    let (a, b) = (path[0], path[path.len() - 1]);
    (a.x - b.x).hypot(a.z - b.z) < 0.05
  }
}

/// The turn halfway from `a` to `b` (degrees), the short way round: a corner on a turn's bisector
pub fn mid_yaw(a: f32, b: f32) -> f32 {
  a + ((b - a + 540.0).rem_euclid(360.0) - 180.0) / 2.0
}

/// The turn (degrees) that lays a piece's x along `way` (on the ground)
pub fn yaw_along(way: Vec3) -> f32 {
  (-way.z).atan2(way.x).to_degrees()
}

/// Where each piece goes: along each side of the path a corner every U m and a wall (or a gate:
/// `p.gates`) between two, the corners of `p.towers` watchtowers, those of `p.bare` left to the
/// rampart they join; bays and corners counted along the path from its first corner; where it turns,
/// a kit's corner on the turn's bisector when the kit says so (`bisect`). A side whose
/// length is not whole modules (its end joined to another corner) has its bays a little shorter:
/// its walls overlap the corners rather than leave a gap.
pub fn plan_rampart(kit: &RampartKit, p: &StructureParams) -> RampartPlan {
  let path = rampart_path(kit, p);
  let closed = path_closed(&path);
  let u = kit.u;
  let corner_of = |i: i32| {
    if p.towers.contains(&i) {
      RampartPiece::Tower
    } else {
      RampartPiece::Corner
    }
  };
  let (mut pieces, mut points, mut bay, mut turn) = (Vec::new(), Vec::new(), 0, 0.0);
  let (mut first_turn, mut before): (Option<f32>, Option<f32>) = (None, None);
  let mut turns = Vec::new();
  // a corner (its index)
  let mut corner = |at: Vec3, turn: f32, pieces: &mut Vec<(RampartPiece, Mat4, i32)>| {
    let i = points.len() as i32;
    if !p.bare.contains(&i) {
      pieces.push((corner_of(i), Mat4::translate(at) * yaw(turn), i));
    }
    points.push(at);
    i
  };
  for w in path.windows(2) {
    let (a, b) = (w[0], w[1]);
    let len = (b.x - a.x).hypot(b.z - a.z);
    if len < 0.05 {
      continue;
    }
    let way = Vec3::new((b.x - a.x) / len, 0.0, (b.z - a.z) / len);
    turn = yaw_along(way);
    first_turn.get_or_insert(turn);
    // the corner where it turns: on the bisector of the side before and this one
    let at_turn = match before {
      Some(b) if kit.bisect => mid_yaw(b, turn),
      _ => turn,
    };
    before = Some(turn);
    let mut n = (len / u).round().max(1.0);
    let mut step = u;
    if (len - n * u).abs() > 0.05 {
      n = (len / u).ceil().max(1.0);
      step = len / n;
    }
    for k in 0..n as i32 {
      let i = corner(
        a + way * (k as f32 * step),
        if k == 0 { at_turn } else { turn },
        &mut pieces,
      );
      if k == 0 {
        turns.push(i);
      }
      let kind = if p.gates.contains(&bay) {
        RampartPiece::Gate
      } else {
        RampartPiece::Wall
      };
      let at = a + way * ((k as f32 + 0.5) * step);
      pieces.push((kind, Mat4::translate(at) * yaw(turn), bay));
      bay += 1;
    }
  }
  if !closed && let Some(&end) = path.last() {
    turns.push(corner(end, turn, &mut pieces));
  }
  // an enclosure turns at its first corner too: between its last side and its first
  if closed
    && kit.bisect
    && let (Some(first), Some(&at)) = (first_turn, points.first())
    && let Some(q) = pieces
      .iter_mut()
      .find(|q| q.2 == 0 && matches!(q.0, RampartPiece::Corner | RampartPiece::Tower))
  {
    q.1 = Mat4::translate(at) * yaw(mid_yaw(turn, first));
  }
  let (mut lo, mut hi) = (
    Vec3::new(f32::MAX, 0.0, f32::MAX),
    Vec3::new(f32::MIN, 0.0, f32::MIN),
  );
  for q in &path {
    lo = Vec3::new(lo.x.min(q.x), 0.0, lo.z.min(q.z));
    hi = Vec3::new(hi.x.max(q.x), 0.0, hi.z.max(q.z));
  }
  RampartPlan {
    pieces,
    size: Vec3::new(hi.x - lo.x + kit.t, kit.h, hi.z - lo.z + kit.t),
    bays: bay,
    corners: points.len() as i32,
    points,
    closed,
    turns,
  }
}

impl Editor {
  /// The zones whose kit is complete (its four prefabs, its module): {zone, u, t, l, h}
  pub fn rampart_kits(&mut self) -> Vec<RampartKit> {
    self.refresh_prefabs();
    let mut zones: Vec<String> = self
      .catalog
      .custom_prefabs
      .iter()
      .filter_map(|p| {
        p.name
          .strip_suffix("-kit-corner")
          .and_then(|z| z.strip_prefix("prefab-"))
      })
      .map(str::to_string)
      .collect();
    zones.sort();
    zones
      .into_iter()
      .filter_map(|z| self.rampart_kit(&z).ok())
      .collect()
  }

  /// A zone's kit ("j3-ctyind"): its four prefabs and the module its pieces say
  pub fn rampart_kit(&mut self, zone: &str) -> Result<RampartKit, String> {
    if self.catalog.custom_prefabs.is_empty() {
      self.refresh_prefabs();
    }
    let mut kit = RampartKit {
      zone: zone.to_string(),
      ..Default::default()
    };
    for (i, piece) in ["corner", "wall", "gate", "tower"].iter().enumerate() {
      let name = format!("prefab-{zone}-kit-{piece}");
      let Some(p) = self.catalog.custom_prefabs.iter().find(|p| p.name == name) else {
        return Err(format!(
          "no {name} in the custom prefabs (tools/level_prefabs/recipes_kits.py)"
        ));
      };
      kit.paths[i] = p.path.clone();
      if *piece == "corner" {
        kit.bisect = p.bisect;
      }
      if *piece == "gate" {
        kit.gate_objects = p
          .objects
          .iter()
          .map(|(ty, v)| (ty.clone(), Mat4::translate(Vec3::new(v[0], v[1], v[2])) * yaw(v[3])))
          .collect();
      }
      if *piece == "wall" {
        let m = &p.module;
        if m.len() < 4 || m[0] <= 0.0 {
          return Err(format!("{name} gives no module"));
        }
        (kit.u, kit.t, kit.l, kit.h) = (m[0], m[1], m[2], m[3]);
      }
    }
    let find = |piece: &str| {
      let name = format!("prefab-{zone}-kit-{piece}");
      self.catalog.custom_prefabs.iter().find(|p| p.name == name)
    };
    let path = |piece: &str| find(piece).map(|p| p.path.clone()).unwrap_or_default();
    (kit.floor, kit.ceiling, kit.stairs) = (path("floor"), path("ceiling"), path("stairs"));
    kit.tile = find("floor")
      .and_then(|p| p.module.first().copied())
      .filter(|&t| t > 0.5 && t <= kit.u)
      .unwrap_or(kit.u);
    Ok(kit)
  }

  /// The rampart of `p` at `frame` (its middle, turned; never scaled), in group `gid`; one undo
  /// step (`change`: what it replaces). Its roots, selected.
  pub(crate) fn place_rampart(
    &mut self,
    p: &StructureParams,
    frame: &Mat4,
    gid: u32,
    change: Option<NodeChange>,
  ) -> Result<Vec<u32>, String> {
    let kit = self.rampart_kit(&p.kit)?;
    let plan = plan_rampart(&kit, p);
    let saved = (self.tool, self.placing.placement.clone());
    match change {
      Some(c) => self.begin_place_batch_with(c),
      None => self.begin_place_batch(),
    }
    let name = format!("rampart-{}", p.kit);
    let (mut roots, mut anchor) = (Vec::new(), 0);
    for (k, (piece, local, index)) in plan.pieces.iter().enumerate() {
      let path = kit.path(*piece).to_string();
      self.start_placement(&path, &format!("{name}-{}", piece.key()), false);
      let placed = self.place_at(&(*frame * *local));
      for &id in &placed {
        if let Some(n) = self.scene.find_mut(id) {
          set_group_tag(n, gid, &name, false);
          n.extras[K_RAMPART] = json!({"piece": piece.key(), "index": index});
        }
      }
      if k == 0 {
        anchor = placed.first().copied().unwrap_or(0);
      }
      roots.extend(placed);
      // a gate's objects of the game (an airlock's doors), in the rampart's group
      if *piece == RampartPiece::Gate {
        for (ty, at) in &kit.gate_objects {
          let Some(id) = self.place_kit_object(ty, &(*frame * *local * *at)) else {
            continue;
          };
          if let Some(n) = self.scene.find_mut(id) {
            set_group_tag(n, gid, &name, false);
            n.extras[K_RAMPART] = json!({"piece": piece.key(), "index": index});
          }
          roots.push(id);
        }
      }
    }
    // the anchor (a node of the first corner) keeps how the rampart is made, and where it stands
    // in it: the rampart's middle is found again from it, whatever the prefab made of that node
    let local = frame.inverse() * self.scene.world_of(anchor);
    if let Some(n) = self.scene.find_mut(anchor) {
      n.extras[K_STRUCTURE] = p.to_json();
      n.extras[K_RAMPART]["anchor"] = json!(local.m);
    }
    self.finish_place_batch(None, Some(super::structures::structure_label(p)));
    (self.tool, self.placing.placement) = saved;
    self.selection = roots.iter().copied().collect();
    if let Some(&r) = roots.first() {
      self.primary = r;
    }
    Ok(roots)
  }

  /// An object of the game (its type, as the catalog has it) at `m`, drawn with its model: its id
  fn place_kit_object(&mut self, etype: &str, m: &Mat4) -> Option<u32> {
    let objects = &self.catalog.objects;
    let Some(o) = objects
      .iter()
      .find(|o| o.etype == etype && o.name == etype)
      .or_else(|| objects.iter().find(|o| o.etype == etype))
      .cloned()
    else {
      crate::log_warn!("no %s in the catalog", etype);
      return None;
    };
    // named like the game names them: <type>-<number>
    let name = {
      let names: std::collections::HashSet<&str> =
        self.scene.nodes.iter().map(|n| n.name.as_str()).collect();
      (1..)
        .map(|i| format!("{etype}-{i}"))
        .find(|n| !names.contains(n.as_str()))?
    };
    let mut actor = make_catalog_actor(&o, &name);
    actor.local = Transform::from_matrix(m);
    let id = self.scene.add(actor);
    if !o.model_path.is_empty() {
      match load_model_asset(&o.model_path, false) {
        Ok(lm) => {
          let mesh = merge_mesh(&mut self.scene, &lm.mesh, &lm.textures, &lm.materials);
          self.scene.add(Node {
            parent: id,
            name: o.model.clone(),
            kind: NodeKind::Render,
            mesh: Some(mesh),
            extras: json!({"og_actor_visual": o.model}),
            ..Default::default()
          });
        }
        Err(e) => crate::log_warn!("%s: %s", &o.model_path, e),
      }
    }
    Some(id)
  }

  /// A new rampart at `m`: one undo step, one group, selected
  pub fn build_rampart(
    &mut self,
    p: &StructureParams,
    m: &Mat4,
  ) -> Result<(Vec<u32>, RampartPlan), String> {
    let kit = self.rampart_kit(&p.kit)?;
    let gid = new_group_id(&self.scene);
    let roots = self.place_rampart(p, m, gid, None)?;
    Ok((roots, plan_rampart(&kit, p)))
  }

  /// Rampart `gid` made again with `p` at `frame` (more or fewer bays, gates, towers): one undo step
  pub(crate) fn rebuild_rampart(
    &mut self,
    gid: u32,
    p: &StructureParams,
    frame: &Mat4,
  ) -> Result<Vec<u32>, String> {
    self.rampart_kit(&p.kit)?;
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
    self.place_rampart(p, frame, gid, Some(change))
  }

  /// Rampart `gid` (`p` at `frame`) longer: `points` (in the world) added at its end, or at its
  /// start (`at_start`: its path turned round, its gates and towers kept where they are); its new
  /// last corner bare when it ends on another rampart's (`join_end`). One undo step.
  pub(crate) fn extend_rampart(
    &mut self,
    gid: u32,
    p: &StructureParams,
    frame: &Mat4,
    at_start: bool,
    points: &[Vec3],
    join_end: bool,
  ) -> Result<Vec<u32>, String> {
    let kit = self.rampart_kit(&p.kit)?;
    let before = plan_rampart(&kit, p);
    let mut q = p.clone();
    let mut path = rampart_path(&kit, p);
    if at_start {
      path.reverse();
      let (b, c) = (before.bays - 1, before.corners - 1);
      q.gates = p.gates.iter().map(|&i| b - i).collect();
      q.towers = p.towers.iter().map(|&i| c - i).collect();
      q.bare = p.bare.iter().map(|&i| c - i).collect();
    }
    let inv = frame.inverse();
    path.extend(points.iter().map(|w| inv.point(*w)));
    q.path = path.iter().map(|v| [v.x, v.z]).collect();
    if join_end {
      let after = plan_rampart(&kit, &q);
      if !after.closed {
        q.bare.push(after.corners - 1);
      }
    }
    for list in [&mut q.gates, &mut q.towers, &mut q.bare] {
      list.sort_unstable();
      list.dedup();
    }
    self.rebuild_rampart(gid, &q, frame)
  }

  /// What a rampart's element is: {piece, index} of the placed piece it belongs to (Null: none)
  pub(crate) fn rampart_piece_of(&self, id: u32) -> Value {
    let mut at = self.scene.find(id);
    while let Some(n) = at {
      if let Some(r) = n.extras.get(K_RAMPART) {
        return json!({"piece": r["piece"], "index": r["index"]});
      }
      at = self.scene.find(n.parent);
    }
    Value::Null
  }
}

/// The frame of a rampart (its middle, turned) from its anchor's world matrix and what it keeps
pub(crate) fn rampart_frame(anchor_world: &Mat4, extras: &Value) -> Option<Mat4> {
  let a = extras.get(K_RAMPART)?.get("anchor")?.as_array()?;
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
pub(crate) mod tests {
  use super::*;

  fn kit() -> RampartKit {
    RampartKit {
      zone: "j3-test".into(),
      u: 13.0,
      t: 5.0,
      l: 8.0,
      h: 14.0,
      ..Default::default()
    }
  }

  fn rampart(length: f32, depth: f32, gates: &[i32], towers: &[i32]) -> StructureParams {
    StructureParams {
      kind: "rampart".into(),
      kit: "j3-test".into(),
      size: Vec3::new(length, 0.0, depth),
      gates: gates.to_vec(),
      towers: towers.to_vec(),
      ..Default::default()
    }
  }

  #[test]
  fn a_straight_rampart_grows_by_whole_modules() {
    let k = kit();
    let p = plan_rampart(&k, &rampart(40.0, 0.0, &[], &[]));
    // 40 m: 3 bays of 13 m, 4 corners; the corners every 13 m, the walls between, centred
    assert_eq!((p.bays, p.corners), (3, 4));
    let xs = |what: RampartPiece| -> Vec<f32> {
      p.pieces
        .iter()
        .filter(|q| q.0 == what)
        .map(|q| q.1.col3(3).x)
        .collect()
    };
    assert_eq!(xs(RampartPiece::Corner), [-19.5, -6.5, 6.5, 19.5]);
    assert_eq!(xs(RampartPiece::Wall), [-13.0, 0.0, 13.0]);
    assert_eq!(p.size, Vec3::new(44.0, 14.0, 5.0));
    // grown to 70 m: 5 bays, the same pieces where they were around its middle
    assert_eq!(plan_rampart(&k, &rampart(70.0, 0.0, &[], &[])).bays, 5);
    // a gate and two watchtowers take the places asked
    let g = plan_rampart(&k, &rampart(40.0, 0.0, &[1], &[0, 3]));
    let kinds: Vec<RampartPiece> = g.pieces.iter().map(|q| q.0).collect();
    use RampartPiece::*;
    assert_eq!(kinds, [Tower, Wall, Corner, Gate, Corner, Wall, Tower]);
  }

  /// a kit of boxes in `folder`/custom/ (corner, wall, gate, tower, floor, ceiling, stairs), saying
  /// the module (as Blender's say it)
  pub(crate) fn write_kit(folder: &std::path::Path) {
    use crate::io::prefabs::save_prefab;
    use crate::io::test_library::make_box;
    use crate::scene::{Node, NodeKind, Scene};
    let custom = folder.join("custom");
    std::fs::create_dir_all(&custom).unwrap();
    for piece in [
      "corner", "wall", "gate", "tower", "floor", "ceiling", "stairs",
    ] {
      // two boxes, the second turned and away from the first: the prefab's nodes are not at its
      // origin (as Blender's are not), its first one the anchor
      let mut s = Scene::new();
      let mut ids = Vec::new();
      for (k, (x, deg)) in [(0.0f32, 0.0f32), (3.0, 30.0)].into_iter().enumerate() {
        let mut n = Node {
          name: format!("{piece}-{k}"),
          kind: NodeKind::Render,
          mesh: Some(make_box(piece, -1)),
          ..Default::default()
        };
        n.local.t = Vec3::new(x, 0.0, 1.0);
        n.local.r = Quat::axis_angle(Vec3::new(0.0, 1.0, 0.0), deg.to_radians());
        ids.push(s.add(n));
      }
      let name = format!("prefab-j3-test-kit-{piece}");
      let path = custom.join(format!("{name}.glb"));
      save_prefab(&s, &ids, path.to_str().unwrap()).unwrap();
      // its asset extras: what it is, its module
      let data = std::fs::read(&path).unwrap();
      let jl = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
      let mut j: Value = serde_json::from_slice(&data[20..20 + jl]).unwrap();
      j["asset"]["extras"] = json!({"jle_prefab": {"kind": "custom", "name": name, "zone": "j3-test",
        "game": "jak3", "module": [13.0, 5.0, 8.0, 14.0]}});
      let mut js = serde_json::to_vec(&j).unwrap();
      while js.len() % 4 != 0 {
        js.push(b' ');
      }
      let rest = &data[20 + jl..];
      let mut out = data[0..8].to_vec();
      out.extend(((20 + js.len() + rest.len()) as u32).to_le_bytes());
      out.extend((js.len() as u32).to_le_bytes());
      out.extend(b"JSON");
      out.extend(&js);
      out.extend(rest);
      std::fs::write(&path, out).unwrap();
    }
  }

  #[test]
  fn a_rampart_built_grown_given_a_gate_and_towers() {
    let tmp = crate::io::test_library::temp_dir("editor-rampart");
    write_kit(&tmp);
    let mut ed = Editor::new();
    ed.placing.prefab_dir_override = tmp.to_string_lossy().into();
    assert_eq!(ed.rampart_kits().len(), 1);
    let frame = Mat4::translate(Vec3::new(100.0, 0.0, 50.0));
    let p = StructureParams::from_json(&json!({"kind": "rampart", "kit": "j3-test", "length": 40}));
    let (roots, plan) = ed.build_rampart(&p, &frame).unwrap();
    // two roots a piece
    assert_eq!((plan.bays, plan.corners, roots.len()), (3, 4, 14));
    // its middle found again from its anchor, the first corner
    let (_, q, f) = ed.structure_of(roots[3]).unwrap();
    assert_eq!(
      (q.kind.as_str(), f.col3(3)),
      ("rampart", Vec3::new(100.0, 0.0, 50.0))
    );
    // grown to 70 m with a gate in its middle bay and watchtowers at both ends
    let grown = StructureParams::from_json(&json!({"length": 70, "gates": [2], "towers": [0, 5]}));
    let roots = ed.set_structure(roots[0], &grown).unwrap();
    assert_eq!(roots.len(), 22);
    let info = ed.structure_info(roots[0]);
    assert_eq!(
      (info["bays"].as_i64(), info["corners"].as_i64()),
      (Some(5), Some(6))
    );
    assert_eq!(info["picked"]["piece"], "tower");
    // the rampart stayed where it was: its middle, and its gate there (the gate's first box)
    let (_, _, f) = ed.structure_of(roots[0]).unwrap();
    assert!(
      (f.col3(3) - Vec3::new(100.0, 0.0, 50.0)).x.abs() < 1e-3,
      "{:?}",
      f.col3(3)
    );
    assert!(
      (f.col3(3) - Vec3::new(100.0, 0.0, 50.0)).z.abs() < 1e-3,
      "{:?}",
      f.col3(3)
    );
    let gx = roots
      .iter()
      .filter(|&&id| ed.rampart_piece_of(id)["piece"] == "gate")
      .map(|&id| ed.scene.world_of(id).col3(3).x)
      .fold(f32::MAX, f32::min);
    assert!((gx - 100.0).abs() < 3.0, "gate at {gx}");
    // grown twice: still there
    let again = StructureParams::from_json(&json!({"length": 100}));
    let roots = ed.set_structure(roots[0], &again).unwrap();
    let (_, _, f) = ed.structure_of(roots[0]).unwrap();
    assert!(
      (f.col3(3) - Vec3::new(100.0, 0.0, 50.0)).x.abs() < 1e-3,
      "{:?}",
      f.col3(3)
    );
    // one undo step a change: back to 5 bays, then to 3
    let bays = |ed: &mut Editor| {
      let any = ed
        .scene
        .nodes
        .iter()
        .find(|n| n.extras.get(K_STRUCTURE).is_some())
        .unwrap()
        .id;
      ed.structure_info(any)["bays"].as_i64()
    };
    ed.undo_redo(true);
    assert_eq!(bays(&mut ed), Some(5));
    ed.undo_redo(true);
    assert_eq!(bays(&mut ed), Some(3));
    let _ = std::fs::remove_dir_all(&tmp);
  }

  #[test]
  fn a_kit_corner_on_the_bisector_where_it_turns() {
    // an L: along x 26 m, then along z 26 m; a kit whose corners go on the bisector
    let mut k = kit();
    let mut p = rampart(0.0, 0.0, &[], &[]);
    p.path = vec![[0.0, 0.0], [26.0, 0.0], [26.0, 26.0]];
    let yaws = |k: &RampartKit| -> Vec<f32> {
      plan_rampart(k, &p)
        .pieces
        .iter()
        .filter(|q| q.0 == RampartPiece::Corner)
        .map(|q| (q.1.col3(0).z).atan2(q.1.col3(0).x).to_degrees().round())
        .collect()
    };
    // along its sides each corner turned like its side; at the turn like the side it starts
    assert_eq!(yaws(&k), [0.0, 0.0, 90.0, 90.0, 90.0]);
    k.bisect = true;
    assert_eq!(yaws(&k), [0.0, 0.0, 45.0, 90.0, 90.0]);
    assert_eq!(mid_yaw(170.0, -170.0), 180.0);
    assert_eq!(mid_yaw(-90.0, 0.0), -45.0);
  }

  #[test]
  fn an_enclosure_closes_on_itself() {
    let k = kit();
    let p = plan_rampart(&k, &rampart(26.0, 13.0, &[], &[]));
    // 2 by 1 bays: 6 walls, 6 corners, the last wall ending on the first corner
    assert_eq!((p.bays, p.corners), (6, 6));
    let walls: Vec<Vec3> = p
      .pieces
      .iter()
      .filter(|q| q.0 == RampartPiece::Wall)
      .map(|q| q.1.col3(3))
      .collect();
    let corners: Vec<Vec3> = p
      .pieces
      .iter()
      .filter(|q| q.0 == RampartPiece::Corner)
      .map(|q| q.1.col3(3))
      .collect();
    // every wall between two corners U/2 away on either side
    for w in &walls {
      let near = corners
        .iter()
        .filter(|c| ((**c - *w).x.hypot((**c - *w).z) - 6.5).abs() < 1e-3)
        .count();
      assert_eq!(near, 2, "wall at {w:?}");
    }
    assert_eq!(p.size, Vec3::new(31.0, 14.0, 18.0));
  }
}
