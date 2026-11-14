//! Stretch handles, as a life simulation or a strategy game's editor has them: a structure selected
//! (a wall, a floor, a house, stairs, a rampart of a kit) shows arrows on its ends, its sides and
//! its top; one dragged makes it longer, wider or higher with more of its pieces (never stretched),
//! the other side staying where it was. A rampart drawn corner by corner has its two ends; a floor
//! or a ceiling of a kit's tiles (the Build tool's) gets or loses rows of tiles; a box made in the
//! editor (a zone, the death zone, water) is made larger or smaller; anything else (a piece of
//! decor, a prefab, a model) is scaled along that side, the other one staying where it was. The view
//! (ui/render/stretch_tool.svelte.ts) draws them in the Scale mode (R), and the new size by the
//! cursor while dragging.

use serde_json::{Value, json};

use std::collections::BTreeSet;

use super::Editor;
use super::build_tool::K_BUILD;
use super::groups::set_group_tag;
use super::ramparts::{RampartKit, RampartPiece, path_closed, plan_rampart, rampart_path};
use super::structures::{StructureParams, plan_structure};
use crate::history::NodeChange;
use crate::i18n::tr;
use crate::math::{Mat4, Transform, Vec3, normalize};
use crate::scene::NodeKind;
use crate::scene::shapes::{node_shape, reshape};
use crate::strf;

/// how a handle changes its structure
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pull {
  /// a side of its box along an axis of its frame (side 1: +, -1: -), the other side kept
  Side { axis: usize, side: f32 },
  /// an end of a rampart drawn corner by corner: its first corner or its last, moved along its wall
  End { at_start: bool },
}

#[derive(Clone, Debug)]
struct Handle {
  /// what it changes: "length", "width", "depth", "height", "floors"
  what: &'static str,
  /// where it is drawn and the way it pulls, in the world
  at: Vec3,
  dir: Vec3,
  /// the size it changes now (floors: their count times `step`), its steps and bounds
  size: f32,
  step: f32,
  min: f32,
  max: f32,
  pull: Pull,
}

/// a floor or a ceiling of a kit's tiles (the Build tool's): its kit, what it is, the tile's prefab,
/// a tile's side, each root's cell on its grid (the first tile's matrix)
#[derive(Clone, Debug)]
struct Tiles {
  kit: String,
  what: String,
  path: String,
  u: f32,
  cells: Vec<(u32, i32, i32)>,
}

/// the most tiles a side
const K_MAX_TILES: f32 = 40.0;

struct Handles {
  gid: u32,
  /// what it is made of (the view stretches them while a handle is dragged)
  roots: Vec<u32>,
  p: StructureParams,
  tiles: Option<Tiles>,
  frame: Mat4,
  /// its box in its frame
  lo: Vec3,
  hi: Vec3,
  list: Vec<Handle>,
}

/// `v` to whole steps, within bounds
fn snapped(v: f32, step: f32, min: f32, max: f32) -> f32 {
  let v = if step > 0.0 {
    (v / step).round() * step
  } else {
    v
  };
  v.clamp(min, max)
}

/// The handles of a box (its base middle at the frame's origin): `sides` (what, axis, size, step,
/// min, max), a handle on both sides of x and z, on top for y
fn box_handles(
  frame: &Mat4,
  lo: Vec3,
  hi: Vec3,
  sides: &[(&'static str, usize, f32, f32, f32, f32)],
) -> Vec<Handle> {
  let mid = (lo + hi) * 0.5;
  let mut out = Vec::new();
  for &(what, axis, size, step, min, max) in sides {
    let signs: &[f32] = if axis == 1 { &[1.0] } else { &[1.0, -1.0] };
    for &side in signs {
      let mut at = mid;
      at[axis] = if side > 0.0 { hi[axis] } else { lo[axis] };
      let mut way = Vec3::default();
      way[axis] = side;
      out.push(Handle {
        what,
        at: frame.point(at),
        dir: normalize(frame.dir(way)),
        size,
        step,
        min,
        max,
        pull: Pull::Side { axis, side },
      });
    }
  }
  out
}

/// the cells a floor's tiles cover: (first and last along x, along z)
fn cells_range(cells: &[(u32, i32, i32)]) -> (i32, i32, i32, i32) {
  cells
    .iter()
    .fold((i32::MAX, i32::MIN, i32::MAX, i32::MIN), |r, c| {
      (r.0.min(c.1), r.1.max(c.1), r.2.min(c.2), r.3.max(c.2))
    })
}

/// The gates, watchtowers and bare corners of rampart `p` at `frame` where they stand in the world
fn rampart_marks(kit: &RampartKit, p: &StructureParams, frame: &Mat4) -> [Vec<Vec3>; 3] {
  let plan = plan_rampart(kit, p);
  let mut marks = [Vec::new(), Vec::new(), Vec::new()];
  for (piece, m, _) in &plan.pieces {
    match piece {
      RampartPiece::Gate => marks[0].push(frame.point(m.col3(3))),
      RampartPiece::Tower => marks[1].push(frame.point(m.col3(3))),
      _ => {}
    }
  }
  for &i in &p.bare {
    if let Some(q) = plan.points.get(i as usize) {
      marks[2].push(frame.point(*q));
    }
  }
  marks
}

/// `q`'s gates, watchtowers and bare corners: its bays and corners standing where `marks` are (a
/// rampart grown keeps its gates and towers where they were, whatever their new numbers)
fn remark_rampart(kit: &RampartKit, q: &mut StructureParams, frame: &Mat4, marks: &[Vec<Vec3>; 3]) {
  q.gates.clear();
  q.towers.clear();
  q.bare.clear();
  let plan = plan_rampart(kit, q);
  let near = |list: &[Vec3], at: Vec3| {
    list
      .iter()
      .any(|m| (m.x - at.x).hypot(m.z - at.z) < kit.u * 0.3)
  };
  for (piece, m, i) in &plan.pieces {
    if *piece == RampartPiece::Wall && near(&marks[0], frame.point(m.col3(3))) {
      q.gates.push(*i);
    }
  }
  for (i, at) in plan.points.iter().enumerate() {
    let w = frame.point(*at);
    if near(&marks[1], w) {
      q.towers.push(i as i32);
    }
    if near(&marks[2], w) {
      q.bare.push(i as i32);
    }
  }
}

impl Editor {
  /// The handles of the structure `id` is part of (None: not one; Err "reading" while its pieces
  /// are read)
  fn handles_of(&mut self, id: u32) -> Result<Option<Handles>, String> {
    let Some((gid, p, frame)) = self.structure_of(id) else {
      return Ok(
        self
          .tiles_handles(id)
          .or_else(|| self.box_handles_of(id))
          .or_else(|| self.scale_handles_of(id)),
      );
    };
    let (lo, hi, list) = match p.kind.as_str() {
      "rampart" => {
        let kit = self.rampart_kit(&p.kit)?;
        let (u, t) = (kit.u, kit.t);
        let path = rampart_path(&kit, &p);
        let (mut lo, mut hi) = (
          Vec3::new(f32::MAX, 0.0, f32::MAX),
          Vec3::new(f32::MIN, kit.h, f32::MIN),
        );
        for q in &path {
          lo = Vec3::new(lo.x.min(q.x - t / 2.0), 0.0, lo.z.min(q.z - t / 2.0));
          hi = Vec3::new(hi.x.max(q.x + t / 2.0), kit.h, hi.z.max(q.z + t / 2.0));
        }
        let list = if p.path.len() >= 2 {
          // drawn: its two ends, along their walls (an enclosure has none)
          if path_closed(&path) {
            Vec::new()
          } else {
            let n = path.len();
            [(true, path[0], path[1]), (false, path[n - 1], path[n - 2])]
              .iter()
              .map(|&(at_start, end, before)| {
                let len = (end.x - before.x).hypot(end.z - before.z);
                Handle {
                  what: "length",
                  at: frame.point(end + Vec3::new(0.0, kit.h / 2.0, 0.0)),
                  dir: normalize(frame.dir(end - before)),
                  size: len,
                  step: u,
                  min: u,
                  max: u * 60.0,
                  pull: Pull::End { at_start },
                }
              })
              .collect()
          }
        } else {
          let (nx, nz) = super::ramparts::rampart_bays(u, p.size);
          let mut sides = vec![("length", 0, nx as f32 * u, u, u, u * 60.0)];
          if nz > 0 {
            sides[0].0 = "width";
            sides.push(("depth", 2, nz as f32 * u, u, u, u * 60.0));
          }
          box_handles(&frame, lo, hi, &sides)
        };
        (lo, hi, list)
      }
      "stairs" => {
        let plan = self.stairs_plan(&p)?;
        let s = plan.size;
        let (lo, hi) = (
          Vec3::new(-s.x / 2.0, 0.0, 0.0),
          Vec3::new(s.x / 2.0, s.y, s.z),
        );
        let across = s.x / plan.across.max(1) as f32;
        let rise = s.y / plan.up.max(1) as f32;
        let mut list = box_handles(
          &frame,
          lo,
          hi,
          &[
            ("width", 0, s.x, across, across, across * 12.0),
            ("height", 1, s.y, rise, rise, rise * 40.0),
          ],
        );
        // the top one at their top step, at the back
        if let Some(h) = list.last_mut() {
          h.at = frame.point(Vec3::new(0.0, s.y, s.z));
        }
        (lo, hi, list)
      }
      _ => {
        let (kit, _) = self.structure_kit(&p.level)?;
        let built = plan_structure(&kit, &p).size;
        let size = |i: usize| if p.size[i] > 0.0 { p.size[i] } else { built[i] };
        let (lo, hi) = (
          Vec3::new(-built.x / 2.0, 0.0, -built.z / 2.0),
          Vec3::new(built.x / 2.0, built.y, built.z / 2.0),
        );
        let sides: Vec<(&'static str, usize, f32, f32, f32, f32)> = match p.kind.as_str() {
          "wall" => vec![
            ("length", 0, size(0), 0.5, 1.0, 400.0),
            ("height", 1, size(1), 0.5, 1.0, 400.0),
          ],
          "floor" => vec![
            ("width", 0, size(0), 0.5, 1.0, 400.0),
            ("depth", 2, size(2), 0.5, 1.0, 400.0),
          ],
          _ => {
            // a house: a storey's height (its roof is the same on every count of floors)
            let height = |floors: i32| {
              let mut q = p.clone();
              q.floors = floors;
              plan_structure(&kit, &q).size.y
            };
            let storey = (height(2) - height(1)).max(1.0);
            vec![
              ("width", 0, size(0), 0.5, 2.0, 400.0),
              ("depth", 2, size(2), 0.5, 2.0, 400.0),
              (
                "floors",
                1,
                p.floors as f32 * storey,
                storey,
                storey,
                storey * 4.0,
              ),
            ]
          }
        };
        (lo, hi, box_handles(&frame, lo, hi, &sides))
      }
    };
    Ok(Some(Handles {
      gid,
      roots: self.group_info(gid).map(|g| g.roots).unwrap_or_default(),
      p,
      tiles: None,
      frame,
      lo,
      hi,
      list,
    }))
  }

  /// The tiles of a kit's floor or ceiling `id` is part of: every root of its group a tile of the
  /// same kit, placed by the Build tool (which kept where); its group and grid
  fn tiles_of(&mut self, id: u32) -> Option<(u32, Mat4, Tiles)> {
    let gid = self.group_of(id);
    let g = self.group_info(gid)?;
    let (mut kit, mut what, mut at) = (String::new(), String::new(), Vec::new());
    for &r in &g.roots {
      let b = self.scene.find(r)?.extras.get(K_BUILD)?;
      let w = b.get("what")?.as_str()?;
      let k = b.get("kit")?.as_str()?;
      let m: Vec<f32> = serde_json::from_value(b.get("at")?.clone()).ok()?;
      if (w != "floor" && w != "ceiling") || m.len() != 16 {
        return None;
      }
      if kit.is_empty() {
        (kit, what) = (k.to_string(), w.to_string());
      } else if kit != k || what != w {
        return None;
      }
      at.push((r, Mat4::from(<[f32; 16]>::try_from(m).ok()?)));
    }
    let k = self.rampart_kit(&kit).ok()?;
    let path = if what == "ceiling" {
      k.ceiling
    } else {
      k.floor
    };
    let frame = at.first()?.1;
    let inv = frame.inverse();
    let u = k.tile;
    let cells = at
      .iter()
      .map(|(r, m)| {
        let l = inv.point(m.col3(3));
        (*r, (l.x / u).round() as i32, (l.z / u).round() as i32)
      })
      .collect();
    Some((
      gid,
      frame,
      Tiles {
        kit,
        what,
        path,
        u,
        cells,
      },
    ))
  }

  /// A kit's floor or ceiling: a handle on each side, whole tiles
  fn tiles_handles(&mut self, id: u32) -> Option<Handles> {
    let (gid, frame, t) = self.tiles_of(id)?;
    let (i0, i1, j0, j1) = cells_range(&t.cells);
    let u = t.u;
    let lo = Vec3::new((i0 as f32 - 0.5) * u, -0.5, (j0 as f32 - 0.5) * u);
    let hi = Vec3::new((i1 as f32 + 0.5) * u, 0.0, (j1 as f32 + 0.5) * u);
    let n = |a: i32, b: i32| (b - a + 1) as f32 * u;
    let list = box_handles(
      &frame,
      lo,
      hi,
      &[
        ("width", 0, n(i0, i1), u, u, u * K_MAX_TILES),
        ("depth", 2, n(j0, j1), u, u, u * K_MAX_TILES),
      ],
    );
    Some(Handles {
      gid,
      roots: self.group_info(gid).map(|g| g.roots).unwrap_or_default(),
      p: StructureParams {
        kind: "tiles".into(),
        kit: t.kit.clone(),
        ..Default::default()
      },
      tiles: Some(t),
      frame,
      lo,
      hi,
      list,
    })
  }

  /// A box made in the editor (a zone, the death zone, water: a shape "box"): its sides and its top
  fn box_handles_of(&self, id: u32) -> Option<Handles> {
    let n = self.scene.find(id).filter(|n| n.kind == NodeKind::Render)?;
    let p = node_shape(n).filter(|p| p.kind == "box")?;
    let t = Transform::from_matrix(&self.scene.world_of(id));
    let frame = Mat4::translate(t.t) * Mat4::rotate(t.r);
    let s = Vec3::new(p.size.x * t.s.x, p.size.y * t.s.y, p.size.z * t.s.z);
    let (lo, hi) = (
      Vec3::new(-s.x / 2.0, 0.0, -s.z / 2.0),
      Vec3::new(s.x / 2.0, s.y, s.z / 2.0),
    );
    let list = box_handles(
      &frame,
      lo,
      hi,
      &[
        ("width", 0, s.x, 0.5, 0.5, 400.0),
        ("depth", 2, s.z, 0.5, 0.5, 400.0),
        ("height", 1, s.y, 0.5, 0.5, 400.0),
      ],
    );
    Some(Handles {
      gid: 0,
      roots: vec![id],
      p: StructureParams {
        kind: "box".into(),
        ..Default::default()
      },
      tiles: None,
      frame,
      lo,
      hi,
      list,
    })
  }

  /// Any other element (a piece of decor, a prefab, a model, an object): its box in its own frame
  /// (turned as it is, not scaled), its width, depth and height scaled by its sides; a prefab or a
  /// group whole
  fn scale_handles_of(&self, id: u32) -> Option<Handles> {
    self.scene.find(id)?;
    let gid = self.group_of(id);
    let roots = self
      .group_info(gid)
      .map(|g| g.roots)
      .filter(|r| !r.is_empty())
      .unwrap_or_else(|| vec![id]);
    let t = Transform::from_matrix(&self.scene.world_of(id));
    let frame = Mat4::translate(t.t) * Mat4::rotate(t.r);
    let to_frame = frame.inverse();
    let cache = self.scene.cache();
    let (mut lo, mut hi) = (
      Vec3::new(f32::MAX, f32::MAX, f32::MAX),
      Vec3::new(f32::MIN, f32::MIN, f32::MIN),
    );
    let mut add = |p: Vec3| {
      let q = to_frame.point(p);
      lo = Vec3::new(lo.x.min(q.x), lo.y.min(q.y), lo.z.min(q.z));
      hi = Vec3::new(hi.x.max(q.x), hi.y.max(q.y), hi.z.max(q.z));
    };
    let all: Vec<u32> = roots
      .iter()
      .copied()
      .chain(self.scene.descendants_of(&roots).into_iter().flatten())
      .collect();
    for i in all {
      let Some(at) = self.scene.index_of(i) else {
        continue;
      };
      let b = cache.bounds.get(at).copied().unwrap_or_default();
      if b.valid() {
        for k in 0..8 {
          add(Vec3::new(
            if k & 1 == 0 { b.lo.x } else { b.hi.x },
            if k & 2 == 0 { b.lo.y } else { b.hi.y },
            if k & 4 == 0 { b.lo.z } else { b.hi.z },
          ));
        }
      } else {
        add(cache.worlds.get(at).map_or(t.t, |w| w.col3(3)));
      }
    }
    let s = hi - lo;
    // a point (an actor without a model): nothing to stretch
    if !(s.x > 0.05 && s.y > 0.05 && s.z > 0.05) {
      return None;
    }
    let list = box_handles(
      &frame,
      lo,
      hi,
      &[
        ("width", 0, s.x, 0.05, 0.05, 4000.0),
        ("depth", 2, s.z, 0.05, 0.05, 4000.0),
        ("height", 1, s.y, 0.05, 0.05, 4000.0),
      ],
    );
    Some(Handles {
      gid,
      roots,
      p: StructureParams {
        kind: "scale".into(),
        ..Default::default()
      },
      tiles: None,
      frame,
      lo,
      hi,
      list,
    })
  }

  /// An element scaled along a side to `size`: the other side where it was (scale_handles_of)
  fn stretch_scaled(&mut self, hs: &Handles, axis: usize, side: f32, size: f32) {
    let was = hs.hi[axis] - hs.lo[axis];
    if was <= 1e-4 {
      return;
    }
    let mut ratio = Vec3::new(1.0, 1.0, 1.0);
    ratio[axis] = size / was;
    let mut fixed = Vec3::default();
    fixed[axis] = if side > 0.0 { hs.lo[axis] } else { hs.hi[axis] };
    let m = hs.frame
      * Mat4::translate(fixed)
      * Mat4::scale(ratio)
      * Mat4::translate(-fixed)
      * hs.frame.inverse();
    let worlds: Vec<Mat4> = hs
      .roots
      .iter()
      .map(|&id| m * self.scene.world_of(id))
      .collect();
    self.transform_nodes(&hs.roots, &worlds, "undo.scale");
  }

  /// A box made in the editor with a side pulled to `size`: its shape that size, the other side
  /// where it was (moved half of it; the top: its base stays). One undo step.
  fn stretch_box(&mut self, id: u32, h: &Handle, axis: usize, size: f32) {
    let Some(n) = self.scene.find(id) else {
      return;
    };
    let scale = Transform::from_matrix(&self.scene.world_of(id)).s[axis].max(1e-4);
    let parent = match n.parent {
      0 => Mat4::default(),
      p => self.scene.world_of(p).inverse(),
    };
    let shift = parent.dir(h.dir * ((size - h.size) / 2.0));
    self.inspector_edit(&[id], false, "undo.shape", |scene| {
      let Some(n) = scene.find_mut(id) else {
        return;
      };
      let Some(mut p) = node_shape(n) else {
        return;
      };
      p.size[axis] = size / scale;
      if axis != 1 {
        n.local.t += shift;
      }
      reshape(scene, id, &p);
    });
  }

  /// A kit's floor or ceiling with a side pulled to `size`: tiles added in the new cells, taken
  /// away from those left; one undo step, its group selected. Its roots.
  fn stretch_tiles(
    &mut self,
    gid: u32,
    frame: &Mat4,
    t: &Tiles,
    axis: usize,
    side: f32,
    size: f32,
  ) -> Vec<u32> {
    let (mut i0, mut i1, mut j0, mut j1) = cells_range(&t.cells);
    let n = (size / t.u).round().max(1.0) as i32;
    match (axis, side > 0.0) {
      (0, true) => i1 = i0 + n - 1,
      (0, false) => i0 = i1 - n + 1,
      (_, true) => j1 = j0 + n - 1,
      (_, false) => j0 = j1 - n + 1,
    }
    let inside = |i: i32, j: i32| i >= i0 && i <= i1 && j >= j0 && j <= j1;
    let gone: Vec<u32> = t
      .cells
      .iter()
      .filter(|c| !inside(c.1, c.2))
      .map(|c| c.0)
      .collect();
    let kept: BTreeSet<(i32, i32)> = t
      .cells
      .iter()
      .filter(|c| inside(c.1, c.2))
      .map(|c| (c.1, c.2))
      .collect();
    let name = self
      .group_info(gid)
      .map_or_else(|| format!("{}-{}", t.what, t.kit), |g| g.name);
    let mut change = NodeChange::new(&self.scene);
    change.save_subtrees(&self.scene, &gone);
    self.scene.remove(&gone);
    self.begin_place_batch_with(change);
    let saved = (self.tool, self.placing.placement.clone());
    let mut added = 0;
    for i in i0..=i1 {
      for j in j0..=j1 {
        if kept.contains(&(i, j)) {
          continue;
        }
        added += 1;
        let m = *frame * Mat4::translate(Vec3::new(i as f32 * t.u, 0.0, j as f32 * t.u));
        self.start_placement(&t.path, &name, false);
        for id in self.place_at(&m) {
          if let Some(n) = self.scene.find_mut(id) {
            set_group_tag(n, gid, &name, false);
            n.extras[K_BUILD] = json!({"what": t.what, "kit": t.kit, "at": m.m});
          }
        }
      }
    }
    let label = strf!(tr(&format!("undo.build.{}", t.what)), &t.kit);
    if added > 0 {
      self.finish_place_batch(None, Some(label));
    } else if let Some(c) = self.take_place_batch() {
      // only taken away: the batch would keep no step
      self.history.push(c.commit(&self.scene, label, None));
    }
    (self.tool, self.placing.placement) = saved;
    self.select_group(gid);
    self.selection.iter().copied().collect()
  }

  /// `stretch_handles {id}`: {group, roots, frame, lo, hi, handles: [{what, at, dir, size, step,
  /// min, max, axis, side}]} (axis -1: an end of a rampart drawn, side -1 its first), {reading:
  /// true} while its pieces are read, null when it is no structure
  pub(crate) fn stretch_handles(&mut self, id: u32) -> Value {
    match self.handles_of(id) {
      Ok(Some(h)) => json!({
        "group": h.gid,
        "roots": h.roots,
        "frame": h.frame.m,
        "lo": h.lo,
        "hi": h.hi,
        "handles": h.list.iter().map(|k| {
          let (axis, side) = match k.pull {
            Pull::Side { axis, side } => (axis as i32, side),
            Pull::End { at_start } => (-1, if at_start { -1.0 } else { 1.0 }),
          };
          json!({"what": k.what, "at": k.at, "dir": k.dir, "size": k.size, "step": k.step,
            "min": k.min, "max": k.max, "axis": axis, "side": side})
        }).collect::<Vec<_>>(),
      }),
      Err(e) if e == "reading" => json!({"reading": true}),
      _ => Value::Null,
    }
  }

  /// The structure `id` is part of made again with handle `index` pulled to `size` (whole steps):
  /// its other side where it was, one undo step, all of it selected. Its new roots.
  pub fn stretch(&mut self, id: u32, index: usize, size: f32) -> Result<Vec<u32>, String> {
    let hs = self.handles_of(id)?.ok_or("not a structure")?;
    let h = hs.list.get(index).ok_or("no such handle")?.clone();
    let size = snapped(size, h.step, h.min, h.max);
    if (size - h.size).abs() < 1e-3 {
      return Ok(Vec::new());
    }
    let (gid, p, frame) = (hs.gid, hs.p.clone(), hs.frame);
    if let (Some(t), Pull::Side { axis, side }) = (&hs.tiles, h.pull) {
      return Ok(self.stretch_tiles(gid, &frame, t, axis, side, size));
    }
    if let ("box", Pull::Side { axis, .. }) = (p.kind.as_str(), h.pull) {
      self.stretch_box(id, &h, axis, size);
      return Ok(hs.roots);
    }
    if let ("scale", Pull::Side { axis, side }) = (p.kind.as_str(), h.pull) {
      self.stretch_scaled(&hs, axis, side, size);
      return Ok(hs.roots);
    }
    let mut q = p.clone();
    // the frame moved by `grown` along `axis` toward `side`, half of it: the other side stays
    let moved = |axis: usize, side: f32, grown: f32| {
      let mut v = Vec3::default();
      v[axis] = side * grown / 2.0;
      frame * Mat4::translate(v)
    };
    let roots = match (p.kind.as_str(), h.pull) {
      ("rampart", pull) => {
        let kit = self.rampart_kit(&p.kit)?;
        let marks = rampart_marks(&kit, &p, &frame);
        let at = match pull {
          Pull::End { at_start } => {
            let mut path = rampart_path(&kit, &p);
            let n = path.len();
            let (e, b) = if at_start { (0, 1) } else { (n - 1, n - 2) };
            let way = normalize(path[e] - path[b]);
            path[e] = path[b] + way * size;
            q.path = path.iter().map(|v| [v.x, v.z]).collect();
            frame
          }
          Pull::Side { axis, side } => {
            q.size[axis] = size;
            if q.size.x <= 0.0 {
              q.size.x = 3.0 * kit.u;
            }
            let before = plan_rampart(&kit, &p).size[axis];
            let after = plan_rampart(&kit, &q).size[axis];
            moved(axis, side, after - before)
          }
        };
        remark_rampart(&kit, &mut q, &at, &marks);
        self.rebuild_rampart(gid, &q, &at)?
      }
      ("stairs", Pull::Side { axis, side }) => {
        q.size[axis] = size;
        let before = self.stairs_plan(&p)?.size;
        for i in 0..2 {
          if q.size[i] <= 0.0 {
            q.size[i] = before[i];
          }
        }
        let after = self.stairs_plan(&q)?.size;
        let at = if axis == 0 {
          moved(0, side, after.x - before.x)
        } else {
          frame
        };
        self.rebuild_stairs(gid, &q, &at)?
      }
      (_, Pull::Side { axis, side }) => {
        let (kit, _) = self.structure_kit(&p.level)?;
        if h.what == "floors" {
          q.floors = ((size / h.step).round() as i32).clamp(1, 4);
        } else {
          q.size[axis] = size;
        }
        let before = plan_structure(&kit, &p).size[axis];
        let after = plan_structure(&kit, &q).size[axis];
        let at = if axis == 1 {
          frame
        } else {
          moved(axis, side, after - before)
        };
        self.rebuild_structure(gid, &q, &at)?
      }
      _ => return Err("no such handle".into()),
    };
    self.select_group(gid);
    Ok(roots)
  }

  /// The calls of the handles (api.rs): None when `name` is not one of them
  pub(crate) fn stretch_call(&mut self, name: &str, a: &Value) -> Option<Result<Value, String>> {
    let id = a.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
    Some(match name {
      // {id} -> its structure's handles (null: none)
      "stretch_handles" => Ok(self.stretch_handles(id)),
      // {id, handle, size} -> made again ({reading: true} meanwhile)
      "stretch" => {
        let index = a.get("handle").and_then(Value::as_u64).unwrap_or(0) as usize;
        let size = a.get("size").and_then(Value::as_f64).unwrap_or(0.0) as f32;
        match self.stretch(id, index, size) {
          Ok(roots) => Ok(json!({"roots": roots})),
          Err(e) if e == "reading" => Ok(json!({"reading": true})),
          Err(e) => Err(e),
        }
      }
      _ => return None,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::editor::ramparts::tests::write_kit;

  fn editor(name: &str) -> (Editor, std::path::PathBuf) {
    let tmp = crate::io::test_library::temp_dir(name);
    write_kit(&tmp);
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.placing.prefab_dir_override = tmp.to_string_lossy().into();
    (ed, tmp)
  }

  /// the handle `what` on `side` (an end: -1 its first, 1 its last)
  fn handle(ed: &mut Editor, id: u32, what: &str, side: f32) -> (usize, Handle) {
    let hs = ed.handles_of(id).unwrap().unwrap();
    hs.list
      .iter()
      .enumerate()
      .find(|(_, h)| {
        h.what == what
          && match h.pull {
            Pull::Side { side: s, .. } => s == side,
            Pull::End { at_start } => at_start == (side < 0.0),
          }
      })
      .map(|(i, h)| (i, h.clone()))
      .unwrap()
  }

  fn ends(ed: &mut Editor, id: u32) -> (f32, f32) {
    (
      handle(ed, id, "length", -1.0).1.at.x,
      handle(ed, id, "length", 1.0).1.at.x,
    )
  }

  fn gates(ed: &mut Editor, id: u32) -> Vec<Vec3> {
    let (_, p, frame) = ed.structure_of(id).unwrap();
    let kit = ed.rampart_kit(&p.kit).unwrap();
    rampart_marks(&kit, &p, &frame)[0].clone()
  }

  // a straight rampart pulled from its right end: whole modules more, its left end where it was,
  // its gate where it stood; then from its left end; each one undo step
  #[test]
  fn a_rampart_pulled_from_one_end() {
    let (mut ed, tmp) = editor("editor-stretch");
    let u = ed.rampart_kit("j3-test").unwrap().u;
    let p = StructureParams {
      kind: "rampart".into(),
      kit: "j3-test".into(),
      size: Vec3::new(3.0 * u, 0.0, 0.0),
      gates: vec![1],
      ..Default::default()
    };
    let frame = Mat4::translate(Vec3::new(100.0, 0.0, 50.0));
    let (roots, _) = ed.build_rampart(&p, &frame).unwrap();
    let id = roots[0];
    let (left, right) = ends(&mut ed, id);
    let gate = gates(&mut ed, id);
    assert_eq!(gate.len(), 1);
    // pulled 1.4 modules: one more
    let (i, h) = handle(&mut ed, id, "length", 1.0);
    let roots = ed.stretch(id, i, h.size + u * 1.4).unwrap();
    let id = roots[0];
    let (l2, r2) = ends(&mut ed, id);
    assert!(
      (l2 - left).abs() < 0.01,
      "its left end stays: {left} -> {l2}"
    );
    assert!(
      (r2 - right - u).abs() < 0.01,
      "a module longer: {right} -> {r2}"
    );
    let g = gates(&mut ed, id);
    assert!(
      g.len() == 1 && crate::math::length(g[0] - gate[0]) < 0.01,
      "{g:?}"
    );
    assert_eq!(ed.selection.len(), roots.len(), "all of it selected");
    // from its left end, two modules more: the gate still where it was
    let (i, h) = handle(&mut ed, id, "length", -1.0);
    let roots = ed.stretch(id, i, h.size + u * 2.0).unwrap();
    let id = roots[0];
    let (l3, r3) = ends(&mut ed, id);
    assert!((r3 - r2).abs() < 0.01 && (l2 - l3 - 2.0 * u).abs() < 0.01);
    let g = gates(&mut ed, id);
    assert!(
      g.len() == 1 && crate::math::length(g[0] - gate[0]) < 0.01,
      "{g:?}"
    );
    // one undo step: its left end back
    ed.undo_redo(true);
    let any = ed
      .scene
      .nodes
      .iter()
      .find(|n| {
        n.extras
          .get(super::super::structures::K_STRUCTURE)
          .is_some()
      })
      .unwrap()
      .id;
    assert!((ends(&mut ed, any).0 - l2).abs() < 0.01);
    let _ = std::fs::remove_dir_all(&tmp);
  }

  // a kit's floor of 2 x 2 tiles: pulled to 3 tiles along x (two more tiles, its first row kept),
  // then from its other side to 1 (one undo step each)
  #[test]
  fn a_floor_of_tiles_pulled() {
    use crate::editor::build_tool::BuildWhat;
    let (mut ed, tmp) = editor("editor-stretch-tiles");
    let kit = ed.rampart_kit("j3-test").unwrap();
    let u = kit.tile;
    ed.start_build(BuildWhat::Floor, "j3-test", false).unwrap();
    let items: Vec<(String, Mat4)> = [(0, 0), (1, 0), (0, 1), (1, 1)]
      .iter()
      .map(|&(i, j)| {
        let m = Mat4::translate(Vec3::new(10.0 + i as f32 * u, 2.0, j as f32 * u));
        (kit.floor.clone(), m)
      })
      .collect();
    let roots = ed.build_place_items(&items);
    let tiles = |ed: &mut Editor, id: u32| ed.tiles_of(id).unwrap().2.cells;
    let per = tiles(&mut ed, roots[0]).len() / 4;
    let (i, h) = handle(&mut ed, roots[0], "width", 1.0);
    assert!((h.size - 2.0 * u).abs() < 0.01);
    let roots = ed.stretch(roots[0], i, 3.0 * u).unwrap();
    let cells = tiles(&mut ed, roots[0]);
    assert_eq!(cells.len(), 6 * per, "two tiles more");
    assert_eq!(cells_range(&cells), (0, 2, 0, 1));
    let (i, _) = handle(&mut ed, roots[0], "width", -1.0);
    let roots = ed.stretch(roots[0], i, u).unwrap();
    let cells = tiles(&mut ed, roots[0]);
    // the last column kept (the grid starts at its first tile now)
    let (_, grid, _) = ed.tiles_of(roots[0]).unwrap();
    assert_eq!((cells.len(), cells_range(&cells)), (2 * per, (0, 0, 0, 1)));
    assert!((grid.col3(3).x - (10.0 + 2.0 * u)).abs() < 0.01);
    ed.undo_redo(true);
    let any = ed
      .scene
      .nodes
      .iter()
      .find(|n| n.extras.get(K_BUILD).is_some())
      .unwrap()
      .id;
    assert_eq!(tiles(&mut ed, any).len(), 6 * per);
    let _ = std::fs::remove_dir_all(&tmp);
  }

  // on the user's extracted game: a wall of the slums pulled from its right end, then made higher,
  // its left end where it was; a house given a floor more
  #[test]
  fn a_wall_and_a_house_of_the_slums_pulled() {
    let Some(root) = crate::io::test_library::real_library() else {
      eprintln!("skipped: no library/jak3/library.json");
      return;
    };
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.set_library(root.to_str().unwrap());
    ed.new_document();
    let build = |ed: &mut Editor, p: &StructureParams, at: Vec3| loop {
      ed.poll_library_work();
      match ed.build_structure(p, &Mat4::translate(at)) {
        Err(e) if e == "reading" => std::thread::sleep(std::time::Duration::from_millis(10)),
        r => break r.unwrap().0,
      }
    };
    let wall = StructureParams {
      kind: "wall".into(),
      level: "ctysluma".into(),
      size: Vec3::new(24.0, 0.0, 0.0),
      ..Default::default()
    };
    let roots = build(&mut ed, &wall, Vec3::new(10.0, 0.0, 5.0));
    let (_, left) = handle(&mut ed, roots[0], "length", -1.0);
    let (i, h) = handle(&mut ed, roots[0], "length", 1.0);
    // pulled 7.8 m: 8 m more (whole half meters)
    let roots = ed.stretch(roots[0], i, h.size + 7.8).unwrap();
    let (_, p, _) = ed.structure_of(roots[0]).unwrap();
    assert!((p.size.x - 32.0).abs() < 0.01, "{:?}", p.size);
    let (_, left2) = handle(&mut ed, roots[0], "length", -1.0);
    assert!(
      crate::math::length(left2.at - left.at) < 0.05,
      "{:?} {:?}",
      left.at,
      left2.at
    );
    let (i, h) = handle(&mut ed, roots[0], "height", 1.0);
    let roots = ed.stretch(roots[0], i, h.size + 4.0).unwrap();
    let (_, p, frame) = ed.structure_of(roots[0]).unwrap();
    assert!((p.size.y - (h.size + 4.0)).abs() < 0.3 && frame.col3(3).y.abs() < 0.01);
    // a house of one floor: two
    let house = StructureParams {
      kind: "house".into(),
      level: "ctysluma".into(),
      floors: 1,
      ..Default::default()
    };
    let roots = build(&mut ed, &house, Vec3::new(80.0, 0.0, 5.0));
    let (i, h) = handle(&mut ed, roots[0], "floors", 1.0);
    let roots = ed.stretch(roots[0], i, h.size + h.step * 0.8).unwrap();
    assert_eq!(ed.structure_of(roots[0]).unwrap().1.floors, 2);
  }

  // a death zone (a box made in the editor) pulled from its right side: wider, its left side where
  // it was; from its top: higher, its base where it was
  #[test]
  fn a_death_zone_pulled() {
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.new_document();
    assert!(ed.start_gameplay_placement("death_zone", true));
    let id = ed.place_at(&Mat4::translate(Vec3::new(5.0, -10.0, 0.0)))[0];
    let (_, left) = handle(&mut ed, id, "width", -1.0);
    let (i, h) = handle(&mut ed, id, "width", 1.0);
    ed.stretch(id, i, h.size + 8.2).unwrap();
    let (_, l2) = handle(&mut ed, id, "width", -1.0);
    let (_, r2) = handle(&mut ed, id, "width", 1.0);
    assert!((r2.size - (h.size + 8.0)).abs() < 0.01 && crate::math::length(l2.at - left.at) < 0.01);
    let (i, h) = handle(&mut ed, id, "height", 1.0);
    ed.stretch(id, i, h.size + 3.0).unwrap();
    let y = ed.scene.world_of(id).col3(3).y;
    assert!((y + 10.0).abs() < 0.01, "its base stays: {y}");
    ed.undo_redo(true);
    assert!((handle(&mut ed, id, "height", 1.0).1.size - h.size).abs() < 0.01);
  }

  // a rampart drawn corner by corner: its last end pulled along its wall, its first corner kept
  #[test]
  fn a_drawn_rampart_pulled_from_its_end() {
    let (mut ed, tmp) = editor("editor-stretch-path");
    let u = ed.rampart_kit("j3-test").unwrap().u;
    let p = StructureParams {
      kind: "rampart".into(),
      kit: "j3-test".into(),
      path: vec![[0.0, 0.0], [2.0 * u, 0.0], [2.0 * u, 2.0 * u]],
      ..Default::default()
    };
    let (roots, _) = ed.build_rampart(&p, &Mat4::default()).unwrap();
    let id = roots[0];
    let (i, h) = handle(&mut ed, id, "length", 1.0);
    assert!((h.size - 2.0 * u).abs() < 0.01 && (h.dir.z - 1.0).abs() < 0.01);
    let roots = ed.stretch(id, i, 3.0 * u).unwrap();
    let (_, p, _) = ed.structure_of(roots[0]).unwrap();
    assert_eq!(p.path.len(), 3);
    assert!(p.path[0][0].abs() < 0.01 && (p.path[2][1] - 3.0 * u).abs() < 0.01);
    let _ = std::fs::remove_dir_all(&tmp);
  }
}
