//! The game's own zones of the document's levels: the regions their extraction kept
//! (`region_trees` of each level.json: spheres, faces Jak crosses, volumes), each with what its
//! scripts do in a word (an ambient loop, a voice line, water, a fall to death, the loading of the
//! levels around, the camera). The Game tab lists them, the view draws them (`level_regions`), and
//! one can be made a zone of the editor's to change it (`region_to_zone`): a box at its place doing
//! the same, the game's region left out of the export of the level it replaces
//! (LevelSettings::regions_replaced).

use serde_json::{Value, json};

use super::Editor;
use crate::i18n::tr;
use crate::io::zones::{Zone, zone_json};
use crate::math::{Mat4, Vec3, vmax, vmin};
use crate::scene::NodeKind;

/// What a region does, read from its scripts: (kind, the name it plays or loads)
pub fn region_action(tree: &str, r: &Value) -> (&'static str, String) {
  let script: String = ["on-enter", "on-inside", "on-exit"]
    .iter()
    .filter_map(|k| r.get(*k).and_then(Value::as_str))
    .collect::<Vec<_>>()
    .join(" ");
  // the first string after `call` in the script: (sound-play-loop "can-fire") -> can-fire
  let quoted = |call: &str| -> Option<String> {
    let at = script.find(call)? + call.len();
    let rest = &script[at..];
    let a = rest.find('"')? + 1;
    let b = rest[a..].find('"')? + a;
    Some(rest[a..b].to_string())
  };
  // the first quoted symbol after `call`: (want-display (quote ctyslumb) ...) -> ctyslumb
  let symbol = |call: &str| -> Option<String> {
    let at = script.find(call)? + call.len();
    let rest = &script[at..];
    let a = rest.find("(quote ")? + 7;
    let b = rest[a..].find(')')? + a;
    Some(rest[a..b].to_string())
  };
  if let Some(s) = quoted("sound-play-loop") {
    return ("sound", s);
  }
  if let Some(s) = quoted("talker-spawn") {
    return ("voice", s);
  }
  if tree == "water" || script.contains("(water ") {
    return ("water", String::new());
  }
  if script.contains("endlessfall") {
    return ("death", String::new());
  }
  for call in ["want-display", "want-load", "want-vis", "want-sound"] {
    if let Some(s) = symbol(call) {
      return ("load", s);
    }
  }
  if let Some(s) = quoted("want-continue") {
    return ("load", s);
  }
  if tree == "camera" {
    return ("camera", String::new());
  }
  ("other", String::new())
}

fn vec3(v: &Value) -> Option<Vec3> {
  let a = v.as_array()?;
  Some(Vec3::new(
    a.first()?.as_f64()? as f32,
    a.get(1)?.as_f64()? as f32,
    a.get(2)?.as_f64()? as f32,
  ))
}

// the quads a region draws: a face's, a volume's faces'
fn quads(r: &Value) -> Vec<[Vec3; 4]> {
  let face = |f: &Value| -> Option<[Vec3; 4]> {
    let p = f.get("points")?.as_array()?;
    Some([
      vec3(p.first()?)?,
      vec3(p.get(1)?)?,
      vec3(p.get(3)?)?,
      vec3(p.get(2)?)?,
    ])
  };
  match r.get("shape").and_then(Value::as_str) {
    Some("face") => r.get("face").and_then(face).into_iter().collect(),
    Some("volume") => r["volume"]["faces"]
      .as_array()
      .map(|f| f.iter().filter_map(face).collect())
      .unwrap_or_default(),
    _ => Vec::new(),
  }
}

impl Editor {
  /// The names of the document's levels of Jak 3: the one opened, the ones added
  fn region_levels(&self) -> Vec<String> {
    let mut out = Vec::new();
    let main = &self.scene.settings.level;
    if !main.is_empty() && self.library.level(main).is_some() {
      out.push(main.clone());
    }
    for n in &self.scene.nodes {
      if n.kind != NodeKind::Group {
        continue;
      }
      // a level added, or a level of yours linked into a project: the game's level it is made of
      let name = n
        .extras
        .get("og_project_settings")
        .and_then(|s| s.get("level"))
        .or_else(|| n.extras.get("og_level"))
        .and_then(Value::as_str);
      if let Some(name) = name
        && !out.iter().any(|l| l == name)
        && self.library.level(name).is_some()
      {
        out.push(name.to_string());
      }
    }
    out
  }

  /// The levels of Jak 1 and Jak II in the document as their game has them, opened or added from
  /// its list (a level of yours made of one may have been moved elsewhere): (its name in the
  /// document, its game, its name in the game)
  fn other_game_levels(&self) -> Vec<(String, &'static str, String)> {
    let mut names: Vec<&str> = Vec::new();
    if self.project_path.is_empty() {
      names.push(&self.scene.settings.level);
    }
    for n in &self.scene.nodes {
      if n.kind == NodeKind::Group && n.extras.get("og_project_settings").is_none() {
        names.extend(n.extras.get("og_level").and_then(Value::as_str));
      }
    }
    let mut out = Vec::new();
    for doc in names {
      for game in ["jak1", "jak2"] {
        if let Some(name) = doc.strip_prefix(game).and_then(|r| r.strip_prefix('-'))
          && !out
            .iter()
            .any(|(d, _, _): &(String, &str, String)| d == doc)
        {
          out.push((doc.to_string(), game, name.to_string()));
        }
      }
    }
    out
  }

  /// `level_regions {}`: [{level, tree, id, shape, kind, name, script, center, radius, quads,
  /// replaced}] of the document's levels (quads: [[4 points]] of a face or a volume), and their
  /// continue points (kind "continue": where Jak starts and comes back, the levels shown there in
  /// `script`)
  pub fn level_regions(&mut self) -> Value {
    let mut out = Vec::new();
    // Jak 1's and Jak II's levels as their game has them: their continue points
    for (level, game, name) in self.other_game_levels() {
      let path = crate::io::game_data::data_dir()
        .join(game)
        .join("continues.json");
      let data: Value = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
      for c in data[name.as_str()].as_array().into_iter().flatten() {
        let shows: Vec<&str> = c["shows"]
          .as_array()
          .into_iter()
          .flatten()
          .filter_map(Value::as_str)
          .collect();
        out.push(json!({
          "level": level,
          "tree": "continues",
          "id": 0,
          "shape": "point",
          "kind": "continue",
          "name": c["name"],
          "script": format!("{}: {}", tr("game.region.continue.loads"), shows.join(" ")),
          "center": c["position"],
          "radius": 1.5,
          "quads": [],
          "replaced": false,
        }));
      }
    }
    if let Some(data) = self.game_data() {
      for level in self.region_levels() {
        for c in data
          .level(&level)
          .map(|l| l.continues.clone())
          .unwrap_or_default()
        {
          let p = c.position;
          out.push(json!({
            "level": level,
            "tree": "continues",
            "id": 0,
            "shape": "point",
            "kind": "continue",
            "name": c.name,
            "script": format!("{}: {}", tr("game.region.continue.loads"), c.shows.join(" ")),
            "center": [p.x, p.y, p.z],
            "radius": 1.5,
            "quads": [],
            "replaced": false,
          }));
        }
      }
    }
    for level in self.region_levels() {
      let Some(e) = self.library.level(&level) else {
        continue;
      };
      let Some(trees) = e.region_trees.as_object() else {
        continue;
      };
      for (tree, t) in trees {
        for r in t["regions"].as_array().into_iter().flatten() {
          let Some(b) = r["bsphere"].as_array().filter(|b| b.len() == 4) else {
            continue;
          };
          let id = r["id"].as_u64().unwrap_or(0);
          let (kind, name) = region_action(tree, r);
          let script: String = ["on-enter", "on-inside", "on-exit"]
            .iter()
            .filter_map(|k| r.get(*k).and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n");
          let quads: Vec<Value> = quads(r)
            .iter()
            .map(|q| json!(q.iter().map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>()))
            .collect();
          out.push(json!({
            "level": level,
            "tree": tree,
            "id": id,
            "shape": r["shape"],
            "kind": kind,
            "name": name,
            "script": script.chars().take(400).collect::<String>(),
            "center": [b[0], b[1], b[2]],
            "radius": b[3],
            "quads": quads,
            "replaced": self.scene.settings.regions_replaced.contains(&format!("{level}:{id}")),
          }));
        }
      }
    }
    json!(out)
  }

  /// `set_region_left_out {level, id, out}`: the game's region left out of the export of the level
  /// replaced (out: true), or kept again (a door's hiding spot where the door was taken out, a
  /// camera that no longer fits). One undo step.
  pub fn set_region_left_out(&mut self, a: &Value) -> Result<Value, String> {
    let level = a["level"].as_str().unwrap_or_default();
    let id = a["id"].as_u64().ok_or("id: a region's")?;
    let out = a["out"].as_bool().unwrap_or(true);
    let key = format!("{level}:{id}");
    let before = self.scene.settings.regions_replaced.clone();
    let mut after = before.clone();
    after.retain(|k| *k != key);
    if out {
      after.push(key);
    }
    if after == before {
      return Ok(self.level_regions());
    }
    self.scene.settings.regions_replaced = after.clone();
    self.history.push(crate::history::HistoryEntry::new(
      crate::i18n::tr("undo.region_left_out"),
      move |s| s.settings.regions_replaced = before.clone(),
      move |s| s.settings.regions_replaced = after.clone(),
    ));
    Ok(self.level_regions())
  }

  /// `region_to_zone {level, id}`: a zone of the editor's at the region's place doing what it
  /// does (its ambient loop, its voice line, its water), to be changed in the inspector; the game's
  /// region left out of the export (one undo step for the zone). Answers {ids}.
  pub fn region_to_zone(&mut self, a: &Value) -> Result<Value, String> {
    let level = a["level"].as_str().unwrap_or_default().to_string();
    let id = a["id"].as_u64().ok_or("id: a region's")?;
    let entry = self
      .library
      .level(&level)
      .ok_or("level: not in the library")?;
    let (tree, r) = entry
      .region_trees
      .as_object()
      .into_iter()
      .flatten()
      .flat_map(|(tree, t)| {
        t["regions"]
          .as_array()
          .into_iter()
          .flatten()
          .map(move |r| (tree.clone(), r.clone()))
      })
      .find(|(_, r)| r["id"].as_u64() == Some(id))
      .ok_or("id: no such region in the level")?;
    let (kind, name) = region_action(&tree, &r);
    let mut zone = Zone::default();
    match kind {
      "sound" => zone.sound = name,
      "voice" => zone.voice = name,
      "water" => zone.water = "swim".into(),
      _ => return Err(format!("a region that {kind}s cannot be made a zone")),
    }
    // its size: the box in its sphere, or around its faces
    let b = r["bsphere"].as_array().ok_or("no bsphere")?;
    let center = Vec3::new(
      b[0].as_f64().unwrap_or(0.0) as f32,
      b[1].as_f64().unwrap_or(0.0) as f32,
      b[2].as_f64().unwrap_or(0.0) as f32,
    );
    let radius = b[3].as_f64().unwrap_or(4.0) as f32;
    let points: Vec<Vec3> = quads(&r).into_iter().flatten().collect();
    let (lo, hi) = if points.is_empty() {
      let h = radius * 0.7;
      (center - Vec3::new(h, h, h), center + Vec3::new(h, h, h))
    } else {
      let mut lo = points[0];
      let mut hi = points[0];
      for p in &points {
        lo = vmin(lo, *p);
        hi = vmax(hi, *p);
      }
      // a face crossed: 2 m deep at least
      let pad = Vec3::new(1.0, 0.0, 1.0);
      (lo - pad, hi + pad)
    };
    if !self.start_gameplay_placement(if kind == "water" { "water" } else { "zone" }, true) {
      return Err("no zone can be placed now".into());
    }
    let (material, color, tile) = self.zone_look(&zone);
    let size = hi - lo;
    {
      let pl = self.placement_mut();
      pl.material = material;
      pl.shape.color = color;
      pl.shape.tile = tile;
      pl.shape.size = Vec3::new(size.x.max(1.0), size.y.max(1.0), size.z.max(1.0));
      pl.extras = json!({ "og_zone": zone_json(&zone) });
    }
    // a shape stands on its foot: its bottom in the middle
    let foot = Vec3::new((lo.x + hi.x) * 0.5, lo.y, (lo.z + hi.z) * 0.5);
    let ids = self.place_at(&Mat4::translate(foot));
    self.stop_placement();
    if ids.is_empty() {
      return Err("the zone was not placed".into());
    }
    let key = format!("{level}:{id}");
    if !self.scene.settings.regions_replaced.contains(&key) {
      self.scene.settings.regions_replaced.push(key);
    }
    self.selection = ids.iter().copied().collect();
    self.primary = ids[0];
    Ok(json!({"ids": ids}))
  }
}

#[cfg(test)]
mod tests {
  /// a region of the game left out of the export, put back, undone
  #[test]
  fn a_region_left_out_and_put_back() {
    let mut ed = crate::editor::Editor::new();
    ed.write_prefs = false;
    ed.new_level();
    let a = |out: bool| serde_json::json!({"level": "ctysluma", "id": 7, "out": out});
    ed.set_region_left_out(&a(true)).unwrap();
    assert_eq!(ed.scene.settings.regions_replaced, ["ctysluma:7"]);
    ed.set_region_left_out(&a(false)).unwrap();
    assert!(ed.scene.settings.regions_replaced.is_empty());
    ed.call("undo", &serde_json::json!({})).unwrap();
    assert_eq!(ed.scene.settings.regions_replaced, ["ctysluma:7"]);
  }

  use super::*;

  /// a level of Jak 1 opened from its list shows its continue points (data/jak1/continues.json);
  /// a level of yours named after one (it may have been moved) does not
  #[test]
  fn the_continue_points_of_jak1s_levels() {
    let mut ed = crate::editor::Editor::new();
    ed.write_prefs = false;
    ed.new_level();
    ed.scene.settings.level = "jak1-village1".into();
    let points = |ed: &mut crate::editor::Editor| -> Vec<String> {
      let r = ed.level_regions();
      r.as_array()
        .unwrap()
        .iter()
        .filter(|x| x["kind"] == "continue")
        .map(|x| x["name"].as_str().unwrap().to_string())
        .collect()
    };
    let shown = points(&mut ed);
    assert!(shown.iter().any(|n| n == "village1-hut"), "{shown:?}");
    ed.project_path = "projects/j1-village1/j1-village1.glb".into();
    assert!(points(&mut ed).is_empty());
  }

  #[test]
  fn reads_what_regions_do() {
    let r = |s: &str| json!({"on-inside": s});
    assert_eq!(
      region_action("target", &r("(sound-play-loop \"can-fire\")")),
      ("sound", "can-fire".to_string())
    );
    assert_eq!(
      region_action("target", &r("(talker-spawn \"hang001\")")),
      ("voice", "hang001".to_string())
    );
    assert_eq!(
      region_action("water", &r("(water ocean 0 (swim wade))")).0,
      "water"
    );
    assert_eq!(region_action("target", &r("(endlessfall)")).0, "death");
    assert_eq!(
      region_action(
        "target",
        &json!({"on-enter": "(want-display (quote ctyslumb) (quote display))"})
      ),
      ("load", "ctyslumb".to_string())
    );
    assert_eq!(
      region_action("camera", &r("(setting-pers calm mode #t)")).0,
      "camera"
    );
    assert_eq!(region_action("target", &r("(hide-door)")).0, "other");
    let face = json!({"shape": "face", "face": {"points": [[0,0,0],[0,1,0],[1,0,0],[1,1,0]]}});
    let q = quads(&face);
    assert_eq!(q.len(), 1);
    // around the quad, not across it
    assert_eq!(q[0][1], Vec3::new(0.0, 1.0, 0.0));
    assert_eq!(q[0][2], Vec3::new(1.0, 1.0, 0.0));
  }
}
