//! The Lighting tab's calls: the level's light computed (scene/light_bake), the lamps' settings, and
//! the light around a lamp made again whenever one is placed, moved, set or deleted.

use serde_json::{Value, json};

use super::Editor;
use crate::history::NodeChange;
use crate::i18n::tr;
use crate::math::{AABB, Quat, Vec3};
use crate::scene::NodeKind;
use crate::scene::light_bake::{
  BakeSettings, K_LAMP_GAME, K_LAMP_KEY, LampSettings, bake_light, bake_targets, lamp_of,
  lamp_position,
};
use crate::strf;

impl Editor {
  /// The lamps among `ids` and under them: where each lights from, how far
  pub(crate) fn lamp_spheres(&self, ids: &[u32]) -> Vec<(Vec3, f32)> {
    let mut all: Vec<u32> = ids.to_vec();
    for below in self.scene.descendants_of(ids) {
      all.extend(below);
    }
    all
      .into_iter()
      .filter_map(|id| {
        let n = self.scene.find(id).filter(|n| n.kind == NodeKind::Actor)?;
        let l = lamp_of(&n.extras)?;
        Some((lamp_position(&self.scene.world_of(id)), l.radius))
      })
      .collect()
  }

  /// The lamps' light made again on what is within `spheres` (the light of the sun kept), within
  /// `change` (saved before they change)
  pub(crate) fn relight_lamps_near(&mut self, change: &mut NodeChange, spheres: &[(Vec3, f32)]) {
    if spheres.is_empty() {
      return;
    }
    self.scene.begin_frame();
    let cache = self.scene.cache();
    let near: Vec<u32> = bake_targets(&self.scene, &[])
      .into_iter()
      .filter(|&i| {
        let b = &cache.bounds[i];
        spheres.iter().any(|&(c, r)| {
          let mut s = AABB::default();
          s.add(c - Vec3::new(r, r, r));
          s.add(c + Vec3::new(r, r, r));
          b.overlaps(&s)
        })
      })
      .map(|i| self.scene.nodes[i].id)
      .collect();
    if near.is_empty() {
      return;
    }
    for &id in &near {
      change.save(&self.scene, id);
    }
    let lamps_only = BakeSettings {
      daylight: false,
      ..Default::default()
    };
    if let Err(e) = bake_light(&mut self.scene, &near, &lamps_only) {
      crate::log_warn!("%s", e);
    }
  }

  /// `bake_light {ids? | selection?, sun, corners, daylight, lamps}`: the light of the elements among
  /// `ids` (or selected; all the level's when none) computed, one undo step: {nodes, vertices, lamps, seconds}
  pub fn bake_light_call(&mut self, a: &Value) -> Result<Value, String> {
    let settings: BakeSettings = serde_json::from_value(a.clone()).unwrap_or_default();
    // `selection`: the elements selected
    let ids: Vec<u32> = if a.get("selection").and_then(Value::as_bool) == Some(true) {
      self.selection_roots()
    } else {
      a.get("ids")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default()
    };
    self.scene.begin_frame();
    let targets: Vec<u32> = bake_targets(&self.scene, &ids)
      .into_iter()
      .map(|i| self.scene.nodes[i].id)
      .collect();
    if targets.is_empty() {
      return Err(tr("light.nothing").to_string());
    }
    let started = std::time::Instant::now();
    let mut change = NodeChange::new(&self.scene);
    for &id in &targets {
      change.save(&self.scene, id);
    }
    let report = bake_light(&mut self.scene, &targets, &settings)
      .map_err(|_| tr("light.too_large").to_string())?;
    self.scene.begin_frame();
    self.history.push(change.commit(
      &self.scene,
      strf!(tr("undo.bake_light"), report.nodes),
      None,
    ));
    let seconds = started.elapsed().as_secs_f32();
    crate::log_info!(tr("log.bake_light"), report.nodes, report.lamps, seconds);
    Ok(
      json!({"nodes": report.nodes, "vertices": report.vertices, "lamps": report.lamps,
      "seconds": seconds}),
    )
  }

  /// `set_lamp {id, color?, radius?, intensity?, when?}`: a lamp's settings, its light around it
  /// made again, one undo step
  pub fn set_lamp(&mut self, a: &Value) -> Result<Value, String> {
    let id = a.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
    let Some(old) = self.scene.find(id).and_then(|n| lamp_of(&n.extras)) else {
      return Err(format!("{id}: not a lamp"));
    };
    let mut merged = serde_json::to_value(&old).unwrap_or_default();
    for k in ["color", "radius", "intensity", "when"] {
      if let Some(v) = a.get(k) {
        merged[k] = v.clone();
      }
    }
    let new = serde_json::from_value::<LampSettings>(merged)
      .unwrap_or_default()
      .clamped();
    let mut change = NodeChange::new(&self.scene);
    change.save_subtree(&self.scene, id);
    let at = lamp_position(&self.scene.world_of(id));
    self.set_lamp_settings(id, &new);
    self.relight_lamps_near(&mut change, &[(at, old.radius.max(new.radius))]);
    self.scene.begin_frame();
    self
      .history
      .push(change.commit(&self.scene, tr("undo.lamp").to_string(), None));
    Ok(json!(new))
  }

  /// a lamp's settings and its bulb of its color
  fn set_lamp_settings(&mut self, id: u32, lamp: &LampSettings) {
    if let Some(n) = self.scene.find_mut(id) {
      n.extras[K_LAMP_KEY] = json!(lamp);
    }
    for b in self.scene.descendants(id) {
      if let Some(n) = self.scene.find_mut(b)
        && n.extras.get("og_marker").is_some()
      {
        n.mesh = Some(super::arrange::lamp_mesh(lamp.rgb(), 0.0));
      }
    }
  }

  /// `reset_lamp {id}`: a light source of the game's level as the game has it again (its
  /// settings, where it is, where it faces: og_lamp_game), the light around where it was and where
  /// it is made again, one undo step
  pub fn reset_lamp(&mut self, a: &Value) -> Result<Value, String> {
    let id = a.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
    let n = self.scene.find(id);
    let (Some(old), Some(was)) = (
      n.and_then(|n| lamp_of(&n.extras)),
      n.and_then(|n| n.extras.get(K_LAMP_GAME)).cloned(),
    ) else {
      return Err(tr("light.reset.not_game").to_string());
    };
    let lamp = serde_json::from_value::<LampSettings>(was["lamp"].clone())
      .unwrap_or_default()
      .clamped();
    let f = |k: &str, i: usize| was[k][i].as_f64().unwrap_or(0.0) as f32;
    let mut change = NodeChange::new(&self.scene);
    change.save_subtree(&self.scene, id);
    let before = lamp_position(&self.scene.world_of(id));
    if let Some(n) = self.scene.find_mut(id) {
      n.local.t = Vec3::new(f("t", 0), f("t", 1), f("t", 2));
      n.local.r = Quat {
        x: f("r", 0),
        y: f("r", 1),
        z: f("r", 2),
        w: f("r", 3),
      };
    }
    self.set_lamp_settings(id, &lamp);
    self.scene.begin_frame();
    let after = lamp_position(&self.scene.world_of(id));
    self.relight_lamps_near(&mut change, &[(before, old.radius), (after, lamp.radius)]);
    self.scene.begin_frame();
    self
      .history
      .push(change.commit(&self.scene, tr("undo.lamp_reset").to_string(), None));
    Ok(json!(lamp))
  }

  /// `make_light_source {id?}`: an element of the level (else the one selected) made a light
  /// source: one at its middle, of the settings of the next ones (`lamp`, else the placement's),
  /// lighting around it at once, selected; one undo step: {id}
  pub fn make_light_source(&mut self, a: &Value) -> Result<Value, String> {
    let id = a
      .get("id")
      .and_then(Value::as_u64)
      .map_or(self.primary, |i| i as u32);
    let n = self
      .scene
      .find(id)
      .ok_or_else(|| tr("light.make.nothing").to_string())?;
    let name = format!("{}-light", n.name.trim_end_matches(".mb"));
    let b = self.subtree_bounds(id).0;
    if !b.valid() {
      return Err(tr("light.make.nothing").to_string());
    }
    let lamp: LampSettings =
      serde_json::from_value(a.get("lamp").cloned().unwrap_or(self.placing.lamp.clone()))
        .unwrap_or_default();
    let lamp = lamp.clamped();
    let parent = self.level_of(id);
    let at = self.scene.world_of(parent).inverse().point(b.center());
    let mut change = NodeChange::new(&self.scene);
    let light = self.add_light_source(
      parent,
      &name,
      crate::math::Transform {
        t: at,
        ..Default::default()
      },
      &lamp,
      json!({}),
    );
    self.scene.begin_frame();
    let spheres = self.lamp_spheres(&[light]);
    self.relight_lamps_near(&mut change, &spheres);
    self.scene.begin_frame();
    self
      .history
      .push(change.commit(&self.scene, tr("undo.make_light").to_string(), None));
    self.selection = [light].into_iter().collect();
    self.primary = light;
    Ok(json!({"id": light}))
  }

  pub(crate) fn lighting_call(&mut self, name: &str, a: &Value) -> Option<Result<Value, String>> {
    Some(match name {
      "bake_light" => self.bake_light_call(a),
      "set_lamp" => self.set_lamp(a),
      "reset_lamp" => self.reset_lamp(a),
      "make_light_source" => self.make_light_source(a),
      _ => return None,
    })
  }
}

#[cfg(test)]
mod tests {
  use std::sync::Arc;

  use super::*;
  use crate::math::length;
  use crate::scene::light_bake::K_LAMP;
  use crate::scene::{Mesh, Node, Primitive};

  /// an editor with a floor of 1 m squares, 20 m across, its middle at the origin
  fn editor_with_floor() -> (Editor, u32) {
    let mut ed = Editor::new();
    ed.write_prefs = false;
    let mut p = Primitive::default();
    for z in 0..=20 {
      for x in 0..=20 {
        p.pos.push(Vec3::new(x as f32 - 10.0, 0.0, z as f32 - 10.0));
        p.nrm.push(Vec3::new(0.0, 1.0, 0.0));
      }
    }
    for z in 0..20u32 {
      for x in 0..20u32 {
        let a = z * 21 + x;
        p.idx.extend([a, a + 21, a + 1, a + 1, a + 21, a + 22]);
      }
    }
    let mut mesh = Mesh::new();
    mesh.prims.push(p);
    let floor = ed.scene.add(Node {
      name: "floor".into(),
      kind: NodeKind::Render,
      mesh: Some(Arc::new(mesh)),
      ..Default::default()
    });
    ed.scene.begin_frame();
    (ed, floor)
  }

  #[test]
  fn a_lamp_placed_lights_around_it_and_its_light_goes_with_it() {
    let (mut ed, floor) = editor_with_floor();
    let lit = |ed: &Editor| -> u32 {
      let n = ed.scene.find(floor).unwrap();
      let Some(tod) = &n.tod else { return 0 };
      let pal = tod.palette.as_ref().unwrap();
      (0..pal.size())
        .map(|c| pal.rgba[c * 32 + 20] as u32)
        .max()
        .unwrap_or(0)
    };
    assert_eq!(lit(&ed), 0);
    ed.call(
      "start_gameplay_placement",
      &json!({"what": "lamp", "once": true,
      "lamp": {"color": "ffffff", "radius": 8.0, "when": "night"}}),
    )
    .unwrap();
    ed.place_at(&crate::math::Mat4::identity());
    let lamp = ed.primary;
    assert!(
      lit(&ed) > 40,
      "the floor lit at night by the lamp: {}",
      lit(&ed)
    );
    // its settings: always on, red; the night's palette empty again
    ed.call(
      "set_lamp",
      &json!({"id": lamp, "when": "always", "color": "ff0000"}),
    )
    .unwrap();
    assert!(lit(&ed) < 5, "{}", lit(&ed));
    let list = ed.call("gameplay_list", &json!({})).unwrap();
    let item = list
      .as_array()
      .unwrap()
      .iter()
      .find(|i| i["id"] == lamp)
      .unwrap();
    assert_eq!(
      (item["kind"].as_str(), item["lamp"]["when"].as_str()),
      (Some("lamp"), Some("always"))
    );
    // deleted: no light of its own left, undone: back
    ed.selection = [lamp].into_iter().collect();
    ed.primary = lamp;
    ed.delete_selection();
    let n = ed.scene.find(floor).unwrap();
    let pal = n.tod.as_ref().unwrap().palette.as_ref().unwrap();
    assert!(
      (0..pal.size()).all(|c| pal.rgba[c * 32 + 24] < 10),
      "always-on palette as before"
    );
    ed.undo_redo(true);
    assert!(ed.scene.find(lamp).is_some());
    // the whole level computed: one undo step
    let r = ed.call("bake_light", &json!({})).unwrap();
    assert!(r["nodes"].as_u64().unwrap() >= 1 && r["lamps"] == 1, "{r}");
  }

  // an element selected made a light source: a circle in its middle, selected, one undo step
  #[test]
  fn the_selection_made_a_light_source() {
    let (mut ed, floor) = editor_with_floor();
    ed.primary = 0;
    assert!(
      ed.call("make_light_source", &json!({})).is_err(),
      "nothing selected"
    );
    ed.selection = [floor].into_iter().collect();
    ed.primary = floor;
    let before = ed.history.revision();
    let r = ed
      .call(
        "make_light_source",
        &json!({"lamp": {"color": "ff0000", "radius": 6.0}}),
      )
      .unwrap();
    let id = r["id"].as_u64().unwrap() as u32;
    let n = ed.scene.find(id).unwrap();
    assert_eq!(n.name, "floor-light");
    assert_eq!(n.extras["etype"], K_LAMP);
    assert_eq!(n.extras[K_LAMP_KEY]["color"], "ff0000");
    assert!(
      length(ed.scene.world_of(id).col3(3)) < 1e-3,
      "in the floor's middle"
    );
    assert_eq!(ed.primary, id);
    assert_eq!(ed.history.revision(), before + 1, "one undo step");
    ed.undo_redo(true);
    assert!(ed.scene.find(id).is_none());
  }

  // a light source of the game changed, then as the game has it again: one undo step
  #[test]
  fn a_game_light_reset() {
    use crate::scene::light_bake::game_lamp_changed;
    let (mut ed, _) = editor_with_floor();
    let game = LampSettings {
      color: "ffffff".into(),
      radius: 6.0,
      intensity: 1.0,
      when: "always".into(),
    };
    let was = json!({K_LAMP_GAME: {"lamp": game, "t": [1.0, 3.0, 2.0], "r": [0.0, 0.0, 0.0, 1.0]}});
    let local = crate::math::Transform {
      t: Vec3::new(1.0, 3.0, 2.0),
      ..Default::default()
    };
    let id = ed.add_light_source(0, "game-light", local, &game, was);
    ed.scene.begin_frame();
    let changed = |ed: &Editor| game_lamp_changed(ed.scene.find(id).unwrap());
    assert_eq!(changed(&ed), Some(false));
    assert!(ed.call("reset_lamp", &json!({"id": 0})).is_err());
    ed.call(
      "set_lamp",
      &json!({"id": id, "color": "ff0000", "radius": 9.0}),
    )
    .unwrap();
    ed.scene.find_mut(id).unwrap().local.t = Vec3::new(5.0, 3.0, 2.0);
    assert_eq!(changed(&ed), Some(true));
    let before = ed.history.revision();
    ed.call("reset_lamp", &json!({"id": id})).unwrap();
    assert_eq!(changed(&ed), Some(false), "its settings and place back");
    assert_eq!(ed.history.revision(), before + 1, "one undo step");
    ed.undo_redo(true);
    assert_eq!(changed(&ed), Some(true));
  }
}
