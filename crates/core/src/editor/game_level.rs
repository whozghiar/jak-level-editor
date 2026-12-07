//! What the editor reads of the game's levels from the game installed, besides the library: their
//! light sources (what lights Jak and the objects as they go by) and their nav meshes (where their
//! creatures walk), both in the level's bsp as the game's decompiler dumped it
//! (<data>/decompiler_out/<game>/raw_obj/<bsp>.go: Jak II and Jak 3's levels). Read into the
//! document as a level is opened or added (load_game_extras; import_game_lights and
//! import_game_navmeshes for the MCP), they are listed, changed and computed with the editor's own;
//! the ones of the game keep what they were (og_lamp_game, og_navmesh_game).

use std::path::Path;

use serde_json::{Value, json};

use super::Editor;
use super::levels::{LevelRole, split_document_level};
use crate::history::NodeChange;
use crate::i18n::tr;
use crate::io::extraction::bsp::{dgo_objects, read_lights, read_navmeshes};
use crate::io::game_install::disc_folder;
use crate::math::{Quat, Transform, Vec3, cross, dot, length, normalize};
use crate::scene::light_bake::{K_LAMP, K_LAMP_GAME, K_LAMP_KEY, LampSettings};
use crate::scene::{Node, NodeKind};
use crate::strf;

/// marks a nav mesh read from the game's level
pub const K_NAVMESH_GAME: &str = "og_navmesh_game";

/// a rotation turning a light source's -y (where it faces) toward `dir`
fn facing(dir: Vec3) -> Quat {
  let down = Vec3::new(0.0, -1.0, 0.0);
  if length(dir) < 1e-3 {
    return Quat::default();
  }
  let d = normalize(dir);
  let c = dot(down, d).clamp(-1.0, 1.0);
  if c < -0.9999 {
    return Quat::axis_angle(Vec3::new(1.0, 0.0, 0.0), std::f32::consts::PI);
  }
  let axis = cross(down, d);
  if length(axis) < 1e-6 {
    return Quat::default();
  }
  Quat::axis_angle(axis, c.acos())
}

impl Editor {
  /// The document's levels of the game, changed or not (a level of the game changed is saved as
  /// <level>_custom, its name kept): (their group, 0 for the one opened; the game whose library
  /// holds them; their name there)
  fn game_levels_of_document(&self) -> Vec<(u32, &'static str, String)> {
    let mut out = Vec::new();
    for l in self.document_levels().iter() {
      if l.reference {
        continue;
      }
      let (game, name) = split_document_level(&l.name);
      let games: &[&'static str] = match game {
        "" => &["jak3", "jak2"],
        "jak2" => &["jak2"],
        _ => continue,
      };
      let group = if l.role == LevelRole::Main {
        0
      } else {
        l.group
      };
      if let Some(g) = games
        .iter()
        .find(|g| self.game_library(g).level(name).is_some())
      {
        out.push((group, *g, name.to_string()));
      }
    }
    out
  }

  /// The bsp of a level of `game`'s library, as the game installed has it: its DGO (the library's)
  /// and its last object (the decompiler's dgo.txt); why not, as a text of the interface
  pub(crate) fn game_level_bsp(&self, game: &str, level: &str) -> Result<Vec<u8>, String> {
    let lib = self.game_library(game);
    let entry = lib
      .level(level)
      .ok_or_else(|| strf!(tr("game_level.not_game"), level))?;
    let (folder, _) = self.game_folder(game);
    let data = disc_folder(game, Path::new(&folder))
      .and_then(|iso| iso.parent()?.parent().map(Path::to_path_buf))
      .ok_or_else(|| tr("game_level.no_install").to_string())?;
    let decomp = data.join("decompiler_out").join(game);
    let listing = std::fs::read_to_string(decomp.join("dgo.txt"))
      .map_err(|_| tr("game_level.no_files").to_string())?;
    let bsp = dgo_objects(&listing)
      .get(&entry.dgo)
      .and_then(|o| o.last().cloned())
      .ok_or_else(|| tr("game_level.no_files").to_string())?;
    std::fs::read(decomp.join("raw_obj").join(format!("{bsp}.go")))
      .map_err(|_| tr("game_level.no_files").to_string())
  }

  /// A light source added under `parent` (0: the level opened): a marker of the editor (an actor of
  /// type K_LAMP, never exported) and its circle
  pub(crate) fn add_light_source(
    &mut self,
    parent: u32,
    name: &str,
    local: Transform,
    lamp: &LampSettings,
    extras: Value,
  ) -> u32 {
    let mut e = json!({"etype": K_LAMP, K_LAMP_KEY: lamp});
    if let Some(o) = extras.as_object() {
      for (k, v) in o {
        e[k] = v.clone();
      }
    }
    let id = self.scene.add(Node {
      parent,
      name: name.into(),
      kind: NodeKind::Actor,
      extras: e,
      local,
      ..Default::default()
    });
    self.scene.add(Node {
      parent: id,
      name: format!("{K_LAMP}-flag"),
      kind: NodeKind::Render,
      mesh: Some(super::arrange::lamp_mesh(lamp.rgb(), 0.0)),
      extras: json!({"og_marker": true}),
      ..Default::default()
    });
    id
  }

  /// The light sources of the document's levels of the game not in it yet, read from the game
  /// installed (`fresh`: only into a level holding none of them, so that one deleted stays
  /// deleted): (the nodes added, the levels read, why a level could not be read)
  fn add_game_lights(&mut self, fresh: bool) -> (Vec<u32>, Vec<String>, Option<String>) {
    let (mut added, mut names, mut error) = (Vec::new(), Vec::new(), None);
    for (group, game, level) in self.game_levels_of_document() {
      let lights = match self
        .game_level_bsp(game, &level)
        .and_then(|d| read_lights(&d))
      {
        Ok(l) => l,
        Err(e) => {
          error = Some(e);
          continue;
        }
      };
      let had: std::collections::HashSet<String> = self
        .scene
        .nodes
        .iter()
        .filter(|n| n.parent == group && n.extras.get(K_LAMP_GAME).is_some())
        .map(|n| n.name.clone())
        .collect();
      if fresh && !had.is_empty() {
        continue;
      }
      for l in lights.into_iter().filter(|l| !had.contains(&l.name)) {
        // its color at its brightest channel 1, the rest as its strength
        let top = l.color.iter().copied().fold(0.0f32, f32::max).max(1e-3);
        let hex: String = l
          .color
          .iter()
          .map(|c| format!("{:02x}", ((c / top).clamp(0.0, 1.0) * 255.0).round() as u8))
          .collect();
        let lamp = LampSettings {
          color: hex,
          radius: l.radius,
          intensity: top * l.brightness.max(0.0),
          when: "always".into(),
        }
        .clamped();
        let local = Transform {
          t: l.pos,
          r: facing(l.dir),
          ..Default::default()
        };
        let (t, r) = (local.t, local.r);
        let was = json!({K_LAMP_GAME: {"lamp": lamp, "t": [t.x, t.y, t.z],
          "r": [r.x, r.y, r.z, r.w]}});
        added.push(self.add_light_source(group, &l.name, local, &lamp, was));
      }
      names.push(level);
    }
    (added, names, error)
  }

  /// The nav meshes of the document's levels of the game not in it yet, read from the game
  /// installed (`fresh`: as add_game_lights): (the nodes added, the levels read, why a level could
  /// not be read)
  fn add_game_navmeshes(&mut self, fresh: bool) -> (Vec<u32>, Vec<String>, Option<String>) {
    let (mut added, mut names, mut error) = (Vec::new(), Vec::new(), None);
    for (group, game, level) in self.game_levels_of_document() {
      let meshes = match self
        .game_level_bsp(game, &level)
        .and_then(|d| read_navmeshes(&d))
      {
        Ok(m) => m,
        Err(e) => {
          error = Some(e);
          continue;
        }
      };
      let had: std::collections::HashSet<String> = self
        .scene
        .nodes
        .iter()
        .filter(|n| n.parent == group && n.extras.get(K_NAVMESH_GAME).is_some())
        .map(|n| n.name.clone())
        .collect();
      if fresh && !had.is_empty() {
        continue;
      }
      for (name, mesh) in meshes.into_iter().filter(|(n, _)| !had.contains(n)) {
        let mut node = crate::navmesh::navmesh_node(&mesh, &name);
        node.parent = group;
        node.extras[K_NAVMESH_GAME] = json!(true);
        added.push(self.scene.add(node));
      }
      names.push(level);
    }
    (added, names, error)
  }

  /// What the game installed has of the document's levels of the game, read as a level or a
  /// project is opened or a level added: their light sources and nav meshes, listed in the Lighting
  /// and Nav-mesh tabs, into the levels holding none yet. Part of the level as it was (no undo step
  /// of their own); nothing when the game is not installed.
  pub(crate) fn load_game_extras(&mut self) {
    let lights = self.add_game_lights(true).0.len();
    let meshes = self.add_game_navmeshes(true).0.len();
    if lights + meshes > 0 {
      self.scene.begin_frame();
      crate::log_info!(tr("log.game_extras"), lights, meshes);
    }
  }

  /// `import_game_lights {}`: the light sources of the document's levels of the game (Jak II, Jak
  /// 3) not in it yet, read from the game installed, added once (one undo step); they light the
  /// level once changed: {added, levels}
  pub fn import_game_lights(&mut self) -> Result<Value, String> {
    if self.game_levels_of_document().is_empty() {
      return Err(tr("game_level.none").to_string());
    }
    let change = NodeChange::new(&self.scene);
    let (added, names, error) = self.add_game_lights(false);
    if added.is_empty() {
      return match error {
        Some(e) if names.is_empty() => Err(e),
        _ => Ok(json!({"added": 0, "levels": names})),
      };
    }
    self.scene.begin_frame();
    self.history.push(change.commit(
      &self.scene,
      strf!(tr("undo.game_lights"), added.len()),
      None,
    ));
    crate::log_info!(tr("log.game_lights"), added.len());
    Ok(json!({"added": added.len(), "levels": names}))
  }

  /// `import_game_navmeshes {}`: the nav meshes of the document's levels of the game (Jak II, Jak
  /// 3) not in it yet, read from the game installed, added once (one undo step): {added, levels}
  pub fn import_game_navmeshes(&mut self) -> Result<Value, String> {
    if self.game_levels_of_document().is_empty() {
      return Err(tr("game_level.none").to_string());
    }
    let change = NodeChange::new(&self.scene);
    let (added, names, error) = self.add_game_navmeshes(false);
    if added.is_empty() {
      return match error {
        Some(e) if names.is_empty() => Err(e),
        _ => Ok(json!({"added": 0, "levels": names})),
      };
    }
    self.scene.begin_frame();
    self.history.push(change.commit(
      &self.scene,
      strf!(tr("undo.game_navmeshes"), added.len()),
      None,
    ));
    Ok(json!({"added": added.len(), "levels": names}))
  }

  pub(crate) fn game_level_call(
    &mut self,
    name: &str,
    _a: &Value,
  ) -> Option<Result<Value, String>> {
    Some(match name {
      "import_game_lights" => self.import_game_lights(),
      "import_game_navmeshes" => self.import_game_navmeshes(),
      _ => return None,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_game_light_faces_where_it_shines() {
    let down = Vec3::new(0.0, -1.0, 0.0);
    for d in [
      Vec3::new(1.0, 0.0, 0.0),
      Vec3::new(0.0, 1.0, 0.0),
      Vec3::new(0.3, -0.5, 0.8),
      down,
    ] {
      let r = facing(d).rotate(down);
      assert!(length(r - normalize(d)) < 1e-3, "{d:?}: {r:?}");
    }
    assert_eq!(facing(Vec3::default()), Quat::default(), "all around: down");
  }
}
