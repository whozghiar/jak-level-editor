//! The Lighting tab's calls: the level's light computed (scene/light_bake), the lamps' settings, and
//! the light around a lamp made again whenever one is placed, moved, set or deleted.

use serde_json::{Value, json};

use super::Editor;
use crate::history::NodeChange;
use crate::i18n::tr;
use crate::math::{AABB, Vec3};
use crate::scene::NodeKind;
use crate::scene::light_bake::{
  BakeSettings, K_LAMP_KEY, LampSettings, bake_light, bake_targets, lamp_of, lamp_position,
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
    if let Some(n) = self.scene.find_mut(id) {
      n.extras[K_LAMP_KEY] = json!(new);
    }
    // its bulb of its color
    let bulb = self.scene.descendants(id);
    for b in bulb {
      if let Some(n) = self.scene.find_mut(b)
        && n.extras.get("og_marker").is_some()
      {
        n.mesh = Some(super::arrange::lamp_mesh(new.rgb()));
      }
    }
    self.relight_lamps_near(&mut change, &[(at, old.radius.max(new.radius))]);
    self.scene.begin_frame();
    self
      .history
      .push(change.commit(&self.scene, tr("undo.lamp").to_string(), None));
    Ok(json!(new))
  }

  pub(crate) fn lighting_call(&mut self, name: &str, a: &Value) -> Option<Result<Value, String>> {
    Some(match name {
      "bake_light" => self.bake_light_call(a),
      "set_lamp" => self.set_lamp(a),
      _ => return None,
    })
  }
}

#[cfg(test)]
mod tests {
  use std::sync::Arc;

  use super::*;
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
}
