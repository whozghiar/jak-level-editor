//! Stretch handles, as a life simulation or a strategy game's editor has them: a box made in the
//! editor (a zone, the death zone, water) selected shows arrows on its sides and its top, one
//! dragged makes it larger or smaller, the other side staying where it was. Nothing else is
//! stretched: objects and prefabs keep the game's size. The view (ui/render/stretch_tool.svelte.ts)
//! draws them beside the gizmo, and the new size by the cursor while dragging.

use serde_json::{Value, json};

use super::Editor;
use crate::math::{Mat4, Transform, Vec3, normalize};
use crate::scene::NodeKind;
use crate::scene::shapes::{node_shape, reshape};

/// how a handle changes its element
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pull {
  /// a side of its box along an axis of its frame (side 1: +, -1: -), the other side kept
  Side { axis: usize, side: f32 },
}

#[derive(Clone, Debug)]
struct Handle {
  /// what it changes: "width", "depth", "height"
  what: &'static str,
  /// where it is drawn and the way it pulls, in the world
  at: Vec3,
  dir: Vec3,
  /// the size it changes now, its steps and bounds
  size: f32,
  step: f32,
  min: f32,
  max: f32,
  pull: Pull,
}

struct Handles {
  /// what it is made of (the view stretches them while a handle is dragged)
  roots: Vec<u32>,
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

impl Editor {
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
      roots: vec![id],
      frame,
      lo,
      hi,
      list,
    })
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

  pub(crate) fn stretch_handles(&mut self, id: u32) -> Value {
    match self.box_handles_of(id) {
      Some(h) => json!({
        "group": 0,
        "roots": h.roots,
        "frame": h.frame.m,
        "lo": h.lo,
        "hi": h.hi,
        "handles": h.list.iter().map(|k| {
          let Pull::Side { axis, side } = k.pull;
          json!({"what": k.what, "at": k.at, "dir": k.dir, "size": k.size, "step": k.step,
            "min": k.min, "max": k.max, "axis": axis, "side": side})
        }).collect::<Vec<_>>(),
      }),
      None => Value::Null,
    }
  }

  /// `id` with handle `index` pulled to `size` (whole steps): its other side where it was, one undo
  /// step. Its roots.
  pub fn stretch(&mut self, id: u32, index: usize, size: f32) -> Result<Vec<u32>, String> {
    let hs = self.box_handles_of(id).ok_or("nothing to stretch")?;
    let h = hs.list.get(index).ok_or("no such handle")?.clone();
    let size = snapped(size, h.step, h.min, h.max);
    if (size - h.size).abs() < 1e-3 {
      return Ok(Vec::new());
    }
    let Pull::Side { axis, .. } = h.pull;
    self.stretch_box(id, &h, axis, size);
    Ok(hs.roots)
  }

  /// The calls of the handles (api.rs): None when `name` is not one of them
  pub(crate) fn stretch_call(&mut self, name: &str, a: &Value) -> Option<Result<Value, String>> {
    let id = a.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
    Some(match name {
      // {id} -> its handles (null: none)
      "stretch_handles" => Ok(self.stretch_handles(id)),
      // {id, handle, size} -> its new size
      "stretch" => {
        let index = a.get("handle").and_then(Value::as_u64).unwrap_or(0) as usize;
        let size = a.get("size").and_then(Value::as_f64).unwrap_or(0.0) as f32;
        self
          .stretch(id, index, size)
          .map(|roots| json!({"roots": roots}))
      }
      _ => return None,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// the handle `what` on `side` (an end: -1 its first, 1 its last)
  fn handle(ed: &mut Editor, id: u32, what: &str, side: f32) -> (usize, Handle) {
    let hs = ed.box_handles_of(id).unwrap();
    hs.list
      .iter()
      .enumerate()
      .find(|(_, h)| {
        let Pull::Side { side: s, .. } = h.pull;
        h.what == what && s == side
      })
      .map(|(i, h)| (i, h.clone()))
      .unwrap()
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
}
