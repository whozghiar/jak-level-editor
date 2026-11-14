//! A ground and what lies on it. The terrain tool lays a plain ground of one of a level's grounds
//! (one texture of its ground: terrain_ground lists them); the details (rocks, pebbles, a road's
//! damage, craters) are prefabs placed on it. Documents made before that keep the details the tool
//! strewed then (K_GROUND_DETAIL): they stay on their ground when it is raised, dug, smoothed or
//! flattened, and go with the ground erased under them.

use serde_json::{Value, json};

use super::Editor;
use crate::history::NodeChange;
use crate::math::{Mat4, Vec3};
use crate::scene::terrain::{TerrainGrid, node_terrain, terrain_height};

/// on each detail strewn by the tool before: {terrain: its terrain's key, lift: meters above the
/// ground under it, r: its radius, flat: laid on the ground (a dirt patch)}
pub const K_GROUND_DETAIL: &str = "og_ground_detail";

/// on a terrain with such details: what they know it by (its id changes when the level is saved
/// and opened again)
pub const K_TERRAIN_KEY: &str = "og_terrain_key";

/// The ground's height under a detail at (x, z) of radius `r` (the terrain's space): the lowest of
/// its middle and four points around it on the ground, or its middle's (`flat`); None off the ground
fn ground_under(g: &TerrainGrid, x: f32, z: f32, r: f32, flat: bool) -> Option<f32> {
  let middle = terrain_height(g, x, z)?;
  if flat {
    return Some(middle);
  }
  let d = r * 0.7;
  Some(
    [(d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d)]
      .iter()
      .filter_map(|&(dx, dz)| terrain_height(g, x + dx, z + dz))
      .fold(middle, f32::min),
  )
}

impl Editor {
  /// The grounds the terrain brush can lay of `level` (the call terrain_ground): {grounds: its
  /// floor's texture and its other ground textures, each a ground of its own ({name, background}:
  /// pictures palette?background=&name=)};
  /// {reading} while its decor is read, {failed}, null for no level of the library
  pub(crate) fn terrain_ground(&mut self, level: &str) -> Value {
    let Some(bg) = self.kit_background(level) else {
      return Value::Null;
    };
    let Some(style) = self.level_style(level).cloned() else {
      return if self.level_style_failed(level) {
        json!({"failed": true})
      } else {
        json!({"reading": true})
      };
    };
    // its grounds: its floor's texture and its other ground textures, each a ground of its own
    let grounds: Vec<Value> = std::iter::once(&style.floor)
      .chain(&style.patches)
      .filter(|x| x.material >= 0)
      .map(|x| json!({"name": x.texture, "background": bg}))
      .collect();
    json!({"grounds": grounds, "valid": style.valid()})
  }

  /// The details on terrain `id` (their ids)
  pub(crate) fn details_of(&self, id: u32) -> Vec<u32> {
    let Some(key) = self
      .scene
      .find(id)
      .and_then(|n| n.extras.get(K_TERRAIN_KEY))
      .and_then(Value::as_str)
    else {
      return Vec::new();
    };
    self
      .scene
      .nodes
      .iter()
      .filter(|n| {
        n.extras
          .get(K_GROUND_DETAIL)
          .and_then(|d| d.get("terrain"))
          .and_then(Value::as_str)
          == Some(key)
      })
      .map(|n| n.id)
      .collect()
  }

  /// After terrain `id`'s ground changed: its details set on it again where it is now, those whose
  /// ground was erased taken away; each saved in `change` first
  pub(crate) fn details_follow(&mut self, id: u32, change: &mut NodeChange) {
    let Some(g) = self.scene.find(id).and_then(node_terrain) else {
      return;
    };
    let world = self.scene.world_of(id);
    let inv = world.inverse();
    let mut gone = Vec::new();
    for d in self.details_of(id) {
      let Some(n) = self.scene.find(d) else {
        continue;
      };
      let e = &n.extras[K_GROUND_DETAIL];
      let (lift, r, flat) = (
        e["lift"].as_f64().unwrap_or(0.0) as f32,
        e["r"].as_f64().unwrap_or(0.5) as f32,
        e["flat"].as_bool().unwrap_or(false),
      );
      let m = self.scene.world_of(d);
      let p = inv.point(m.col3(3));
      let (i, k) = ((p.x / g.cell).floor() as i32, (p.z / g.cell).floor() as i32);
      let ground = (g.at(i, k) == TerrainGrid::GROUND)
        .then(|| ground_under(&g, p.x, p.z, r, flat))
        .flatten();
      match ground {
        None => gone.push(d),
        Some(h) => {
          let dy = h + lift - p.y;
          if dy.abs() > 1e-3 {
            change.save(&self.scene, d);
            let up = world.dir(Vec3::new(0.0, dy, 0.0));
            self.scene.set_world(d, &(Mat4::translate(up) * m));
          }
        }
      }
    }
    if !gone.is_empty() {
      change.save_subtrees(&self.scene, &gone);
      self.scene.remove(&gone);
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::scene::{Node, NodeKind};

  /// hills generated: a plain ground, nothing strewn on it; a detail of an older document stays
  /// on the ground raised under it and goes with the ground erased
  #[test]
  fn a_plain_ground_and_the_details_of_older_documents() {
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.new_level();
    let call = |ed: &mut Editor, name: &str, a: Value| ed.call(name, &a).unwrap();
    call(&mut ed, "start_terrain_brush", json!({}));
    call(&mut ed, "set_brush", json!({"gen_size": [32, 32], "hills": 0, "seed": 3}));
    let nodes = ed.scene.nodes.len();
    call(&mut ed, "terrain_generate", json!({"at": [0, 0, 0]}));
    let terrain = ed.terrain.node;
    assert!(terrain != 0 && ed.scene.nodes.len() == nodes + 1, "only the ground");
    // a rock strewn by an older version
    ed.scene.find_mut(terrain).unwrap().extras[K_TERRAIN_KEY] = json!("k1");
    let rock = ed.scene.add(Node {
      name: "rock".into(),
      kind: NodeKind::Render,
      extras: json!({K_GROUND_DETAIL: {"terrain": "k1", "lift": 0.0, "r": 0.5, "flat": false}}),
      ..Default::default()
    });
    ed.scene.set_world(rock, &Mat4::translate(Vec3::new(1.0, 0.0, 1.0)));
    let down = |x: f32, dt: f32| json!({"origin": [x, 60.0, 1.0], "dir": [0.0, -1.0, 0.0], "dt": dt});
    call(&mut ed, "set_brush", json!({"mode": "raise", "size": 12, "strength": 4}));
    call(&mut ed, "brush_press", down(1.0, 0.2));
    for _ in 0..5 {
      call(&mut ed, "brush_drag", down(1.0, 0.2));
    }
    call(&mut ed, "brush_release", down(1.0, 0.0));
    let g = node_terrain(ed.scene.find(terrain).unwrap()).unwrap();
    let y = ed.scene.world_of(rock).col3(3).y;
    assert!(y > 1.0 && (y - terrain_height(&g, 1.0, 1.0).unwrap()).abs() < 0.6, "{y}");
    call(&mut ed, "set_brush", json!({"mode": "erase", "size": 6}));
    call(&mut ed, "brush_press", down(1.0, 0.016));
    call(&mut ed, "brush_release", down(1.0, 0.0));
    assert!(ed.scene.find(rock).is_none());
  }
}

#[cfg(test)]
mod brightness_tests {
  use super::*;
  use crate::math::Vec4;
  use crate::scene::pick::PickFilter;

  /// a level's ground style lit like its open ground: the industrial zone's pavement as bright as
  /// where Jak walks (0.39 averaged with its tunnels and covered streets), the desert's cave floor
  /// (drawn dark) no patch of its sand; skipped without the extracted game
  #[test]
  fn styles_lit_like_their_open_ground() {
    let Some(root) = crate::io::test_library::real_library() else {
      eprintln!("skipped: no library/jak3/library.json");
      return;
    };
    let lum = |c: Vec4| 0.299 * c.x + 0.587 * c.y + 0.114 * c.z;
    for lv in ["ctyinda", "desertb"] {
      let mut ed = Editor::new();
      ed.write_prefs = false;
      ed.set_library(root.to_str().unwrap());
      ed.call("open_level", &json!({"name": lv})).unwrap();
      for _ in 0..6000 {
        ed.poll_library_work();
        if ed.document_open() && ed.level_style(lv).is_some() {
          break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
      }
      let st = ed.level_style(lv).unwrap();
      for s in std::iter::once(&st.floor).chain(&st.patches) {
        assert!(lum(s.color) > 0.45, "{lv}: {} lit {:?}", s.texture, s.color);
      }
      assert!(
        !st.patches.iter().any(|p| p.texture.contains("cave")),
        "{lv}: {:?}",
        st.patches
      );
    }
  }

  /// a desert ground generated in an empty level lit as the desert lights its floors in the sun:
  /// its own palettes, the sun's (2 and 3) about half of the ambient's as on the desert's open
  /// floors, not the city's sixth (it came out a third darker than the desert's sand); skipped
  /// without the extracted game
  #[test]
  fn a_ground_away_from_the_decor_lit_like_its_style_in_the_sun() {
    let Some(root) = crate::io::test_library::real_library() else {
      eprintln!("skipped: no library/jak3/library.json");
      return;
    };
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.set_library(root.to_str().unwrap());
    ed.call("new_level", &json!({})).unwrap();
    for _ in 0..6000 {
      ed.poll_library_work();
      if ed.document_open() && ed.level_style("desertb").is_some() {
        break;
      }
      std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let open = ed.level_style("desertb").unwrap().open_ratios.unwrap();
    ed.call("start_terrain_brush", &json!({})).unwrap();
    ed.call(
      "set_brush",
      &json!({"style_level": "desertb", "gen_size": [24, 24], "hills": 2, "details": 0}),
    )
    .unwrap();
    ed.call("terrain_generate", &json!({"at": [0, 0, 0]}))
      .unwrap();
    let n = ed.scene.find(ed.terrain.node).unwrap();
    let tod = n.tod.as_ref().expect("palettes of its own");
    assert!(tod.fits(n.mesh.as_ref().unwrap()));
    let rgba = &tod.palette.as_ref().unwrap().rgba;
    let (mut sun, mut ambient) = (0f32, 0f32);
    for c in rgba.chunks_exact(32) {
      ambient += (c[0] as f32 + c[1] as f32 + c[2] as f32) / 3.0;
      sun += (c[8] as f32 + c[9] as f32 + c[10] as f32) / 3.0;
    }
    let lum = |c: [f32; 3]| (c[0] + c[1] + c[2]) / 3.0;
    let (got, want) = (sun / ambient, lum(open[2]) / lum(open[0]));
    assert!(
      want > 0.4 && (got - want).abs() < 0.05,
      "sun {got}, the desert's open floors {want}"
    );
  }

  /// a district's ground generated beside the slums, off their ground, lit like their open ground
  /// in the sun (the light of their roofs and alleys within 64 m left it a third darker than their
  /// plaza); skipped without the extracted game
  #[test]
  fn a_ground_beside_the_level_lit_like_its_open_ground() {
    let Some(root) = crate::io::test_library::real_library() else {
      eprintln!("skipped: no library/jak3/library.json");
      return;
    };
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.set_library(root.to_str().unwrap());
    ed.call("open_level", &json!({"name": "ctysluma"})).unwrap();
    for _ in 0..6000 {
      ed.poll_library_work();
      if ed.document_open() && ed.scene.nodes.len() > 1000 && ed.level_style("ctysluma").is_some() {
        break;
      }
      std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let open = ed.level_style("ctysluma").unwrap().open_ratios.unwrap();
    ed.call("start_terrain_brush", &json!({})).unwrap();
    ed.call(
      "set_brush",
      &json!({"style_level": "ctysluma", "gen_size": [40, 30], "hills": 1, "details": 0}),
    )
    .unwrap();
    // north of the row of houses closing the plaza: nothing of the level's ground there
    ed.call("terrain_generate", &json!({"at": [1045, 8, 60]}))
      .unwrap();
    let n = ed.scene.find(ed.terrain.node).unwrap();
    let tod = n.tod.as_ref().expect("palettes of its own");
    assert!(tod.fits(n.mesh.as_ref().unwrap()));
    let rgba = &tod.palette.as_ref().unwrap().rgba;
    let (mut sun, mut ambient) = (0f32, 0f32);
    for c in rgba.chunks_exact(32) {
      ambient += (c[0] as f32 + c[1] as f32 + c[2] as f32) / 3.0;
      sun += (c[8] as f32 + c[9] as f32 + c[10] as f32) / 3.0;
    }
    let lum = |c: [f32; 3]| (c[0] + c[1] + c[2]) / 3.0;
    let (got, want) = (sun / ambient, lum(open[2]) / lum(open[0]));
    assert!((got - want).abs() < 0.05, "sun {got}, the slums' open ground {want}");
  }

  /// a patch generated on the slums' square as bright as the square under it (lit from its
  /// surroundings alone it came out a third darker); skipped without the extracted game
  #[test]
  fn a_patch_as_bright_as_the_ground_it_lies_on() {
    let Some(root) = crate::io::test_library::real_library() else {
      eprintln!("skipped: no library/jak3/library.json");
      return;
    };
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.set_library(root.to_str().unwrap());
    ed.call("open_level", &json!({"name": "ctysluma"})).unwrap();
    for _ in 0..6000 {
      ed.poll_library_work();
      if ed.document_open() && ed.scene.nodes.len() > 1000 && ed.level_style("ctysluma").is_some() {
        break;
      }
      std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let lum = |c: Vec4| 0.299 * c.x + 0.587 * c.y + 0.114 * c.z;
    // the square's own ground under the patch
    let f = PickFilter {
      actors: false,
      include_locked: true,
      ..Default::default()
    };
    let (mut under, mut n) = (0.0, 0.0);
    for x in (846..875).step_by(3) {
      for z in (214..250).step_by(3) {
        // the square's own ground, not its dirt patches, pebbles and grass
        let Some(h) = crate::editor::terrain_tool::ground_hit(
          &ed.scene,
          Vec3::new(x as f32, 30.0, z as f32),
          Vec3::new(0.0, -1.0, 0.0),
          &f,
          40.0,
        ) else {
          continue;
        };
        let p =
          ed.scene.find(h.node).unwrap().mesh.as_ref().unwrap().prims[h.prim as usize].clone();
        if p.col.is_empty() {
          continue;
        }
        let t = &p.idx[h.tri as usize * 3..h.tri as usize * 3 + 3];
        under +=
          lum((p.col[t[0] as usize] + p.col[t[1] as usize] + p.col[t[2] as usize]) * (1.0 / 3.0));
        n += 1.0;
      }
    }
    ed.call("start_terrain_brush", &json!({})).unwrap();
    ed.call(
      "set_brush",
      &json!({"style_level": "ctysluma", "floor_texture": "city-slum-ground-2-ditch-03", "gen_size": [30, 40],
        "hills": 2}),
    )
    .unwrap();
    ed.call("terrain_generate", &json!({"at": [860, 8, 232]}))
      .unwrap();
    let mesh = ed
      .scene
      .find(ed.terrain.node)
      .unwrap()
      .mesh
      .clone()
      .unwrap();
    let cols: Vec<Vec4> = mesh
      .prims
      .iter()
      .flat_map(|p| p.col.iter().copied())
      .collect();
    let mean = cols.iter().map(|&c| lum(c)).sum::<f32>() / cols.len() as f32;
    assert!(
      n > 50.0 && (mean - under / n).abs() < 0.03,
      "patch {mean} on ground {}",
      under / n
    );
    // one ground, never a mix: its cells all of the ground chosen (the dirt of the slums' ditches here), not the
    // square's cobbles and ditches under them
    let g = crate::scene::terrain::node_terrain(ed.scene.find(ed.terrain.node).unwrap()).unwrap();
    let mut used: Vec<String> = g
      .look
      .iter()
      .zip(&g.cells)
      .filter(|&(_, &c)| c == crate::scene::terrain::TerrainGrid::GROUND)
      .filter_map(|(&l, _)| {
        let m = ed
          .scene
          .materials
          .get(usize::try_from(g.looks[l as usize].floor_material).ok()?)?;
        let t = ed.scene.textures.get(usize::try_from(m.texture).ok()?)?;
        Some(t.name.clone())
      })
      .collect();
    used.sort();
    used.dedup();
    assert_eq!(used, ["city-slum-ground-2-ditch-03"]);
  }
}
