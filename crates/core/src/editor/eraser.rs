//! The eraser, as a life simulation's sledgehammer or a strategy game editor's delete: what the
//! cursor points at is outlined red, a click deletes it, the button held over several deletes them
//! all when let go (one undo step). It takes away what the user put: a prefab, a structure, a group
//! whole; a detail of the ground, or an element in no group, alone. The ground itself never: the
//! Terrain tab's eraser takes painted ground away. The view: ui/render/eraser_tool.svelte.ts.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::ground_details::K_GROUND_DETAIL;
use super::{Editor, ToolMode};
use crate::history::NodeChange;
use crate::i18n::tr;
use crate::math::{Ray, normalize};
use crate::scene::pick::pick;
use crate::strf;

impl Editor {
  /// The eraser (another tool going on stops)
  pub fn start_eraser(&mut self) {
    self.stop_placement();
    self.stop_preview();
    match self.tool {
      ToolMode::Terrain => self.stop_terrain_brush(),
      ToolMode::Topology => self.stop_topology(),
      ToolMode::Collision => self.stop_collision_tool(),
      ToolMode::Build => self.stop_build(),
      _ => {}
    }
    self.tool = ToolMode::Erase;
  }

  /// back to selecting
  pub fn stop_eraser(&mut self) {
    if self.tool == ToolMode::Erase {
      self.tool = ToolMode::Select;
    }
  }

  /// What erasing the element `id` takes away: its roots (none: the ground, nothing)
  pub fn erase_target(&self, id: u32) -> Vec<u32> {
    let id = self.selectable(id);
    if id == 0 {
      return Vec::new();
    }
    // a detail of the ground: itself
    let mut at = self.scene.find(id);
    while let Some(n) = at {
      if n.extras.get(K_GROUND_DETAIL).is_some() {
        return vec![n.id];
      }
      at = self.scene.find(n.parent);
    }
    match self.group_of(id) {
      0 => vec![id],
      g => self.group_info(g).map_or_else(|| vec![id], |g| g.roots),
    }
  }

  /// `ids` and what is under them deleted: one undo step. How many.
  pub fn erase(&mut self, ids: &[u32]) -> usize {
    let set: BTreeSet<u32> = ids
      .iter()
      .copied()
      .filter(|&id| self.scene.find(id).is_some_and(|n| !n.locked))
      .collect();
    // those under another one of them go with it
    let roots: Vec<u32> = set
      .iter()
      .copied()
      .filter(|&id| {
        let mut p = self.scene.find(id).map_or(0, |n| n.parent);
        while p != 0 {
          if set.contains(&p) {
            return false;
          }
          p = self.scene.find(p).map_or(0, |n| n.parent);
        }
        true
      })
      .collect();
    if roots.is_empty() {
      return 0;
    }
    let mut c = NodeChange::new(&self.scene);
    c.save_subtrees(&self.scene, &roots);
    self.scene.remove(&roots);
    self
      .history
      .push(c.commit(&self.scene, strf!(tr("undo.erase"), roots.len()), None));
    self.selection.retain(|id| self.scene.find(*id).is_some());
    self.fix_primary();
    roots.len()
  }

  /// The calls of the eraser (api.rs): None when `name` is not one of them
  pub(crate) fn eraser_call(&mut self, name: &str, a: &Value) -> Option<Result<Value, String>> {
    Some(match name {
      "start_eraser" => {
        self.start_eraser();
        Ok(Value::Null)
      }
      "stop_eraser" => {
        self.stop_eraser();
        Ok(Value::Null)
      }
      // {origin, dir} -> what a click there takes away: {roots, name} (empty: nothing)
      "erase_target" => {
        let v = |k: &str| serde_json::from_value(a.get(k)?.clone()).ok();
        let ray = Ray::new(
          v("origin").unwrap_or_default(),
          normalize(v("dir").unwrap_or_default()),
        );
        let h = pick(&self.scene, &ray, &self.pick_filter(a));
        let roots = if h.hit() {
          self.erase_target(h.node)
        } else {
          Vec::new()
        };
        // its name: its group's, else its own
        let name = roots.first().map_or(String::new(), |&r| {
          match self.group_info(self.group_of(r)) {
            Some(g) if roots.len() > 1 || g.roots.len() == 1 => g.name,
            _ => self
              .scene
              .find(r)
              .map(|n| n.name.clone())
              .unwrap_or_default(),
          }
        });
        Ok(json!({ "roots": roots, "name": name }))
      }
      // {ids} -> how many were taken away
      "erase" => {
        let ids: Vec<u32> = a
          .get("ids")
          .and_then(|v| serde_json::from_value(v.clone()).ok())
          .unwrap_or_default();
        Ok(json!({ "erased": self.erase(&ids) }))
      }
      _ => return None,
    })
  }
}

#[cfg(test)]
mod tests {
  use serde_json::json;

  use crate::editor::{Editor, ToolMode};
  use crate::io::test_library::make_box;
  use crate::scene::{Node, NodeKind};

  // a click of the eraser: a prefab placed goes whole, an element alone, the ground never; one
  // undo step brings them back
  #[test]
  fn the_eraser_takes_away_what_was_put() {
    let mut ed = Editor::new();
    ed.write_prefs = false;
    let add = |ed: &mut Editor, locked: bool| {
      ed.scene.add(Node {
        kind: NodeKind::Render,
        mesh: Some(make_box("box", -1)),
        locked,
        ..Default::default()
      })
    };
    let ground = add(&mut ed, true);
    let alone = add(&mut ed, false);
    let (a, b) = (add(&mut ed, false), add(&mut ed, false));
    ed.selection = [a, b].into_iter().collect();
    ed.group_selection("house");
    ed.selection.clear();
    assert!(ed.erase_target(ground).is_empty(), "the ground: never");
    assert_eq!(ed.erase_target(alone), [alone]);
    let mut house = ed.erase_target(b);
    house.sort_unstable();
    assert_eq!(house, [a, b], "a group: whole");
    ed.call("start_eraser", &json!({})).unwrap();
    assert_eq!(ed.tool, ToolMode::Erase);
    let r = ed
      .call("erase", &json!({"ids": [a, b, alone, ground]}))
      .unwrap();
    assert_eq!(r["erased"], 3);
    assert!(ed.scene.find(a).is_none() && ed.scene.find(ground).is_some());
    ed.undo_redo(true);
    assert!(ed.scene.find(a).is_some() && ed.scene.find(alone).is_some());
    ed.escape();
    assert_eq!(ed.tool, ToolMode::Select);
  }
}
