//! Prefabs: elements of a level saved together (a building and its props, a group of crates...)
//! to be put again in any level. Each prefab is a .glb in the prefab folder
//! (<library>/prefabricated/): the elements with their hierarchy, around a pivot at the bottom
//! center of their bounds, so that a prefab sits on the surface it is placed on.
//!
//! Three kinds, by folder:
//! - the user's own: <prefabricated>/*.glb, named by their file;
//! - the game's: <prefabricated>/game/<game>/<level>/*.glb, the game's assemblies (made in
//!   Blender by tools/level_prefabs/game_build.py);
//! - custom ones: <prefabricated>/custom/*.glb, new prefabs in a level's style
//!   ("prefab-j3-ctyind-wall", tools/level_prefabs/recipes_<set>.py).
//!
//! The game's and the custom ones reach the users as recipes (data/prefabs/, io/recipes.rs), baked
//! into these files from each user's extracted levels.
//!
//! A file made in Blender says what it is in its asset extras: `jle_prefab` {kind, name, game,
//! level, type (a game's: house, building, structure, machine, furniture, nature, misc) or zone (a
//! custom one's: "j3-ctyind"), description}.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use crate::io::asset_library::{file_mtime, from_path, merge_mesh};
use crate::io::gltf::{ExportMode, ExportOptions, ImportOptions, export_glb, import_gltf};
use crate::math::{AABB, Mat4, Transform, Vec3};
use crate::scene::{Mesh, NodeKind, Scene};

#[derive(Clone, Debug, Default)]
pub struct PrefabInfo {
  /// shown: the file name without .glb, or the name its maker gave it
  pub name: String,
  pub path: String,
  pub mtime: i64,
  /// "" the user's own, "game" a prefab of the game, "custom" one in a level's style
  pub kind: String,
  /// a game's prefab: its type (house, building, structure, machine, furniture, nature, misc); a
  /// custom one: its zone ("j3-ctyind": the game and the level that inspired it)
  pub category: String,
  pub description: String,
  /// "" Jak 3, "jak2" Jak II, "jak1" (a custom one inspired by The Precursor Legacy)
  pub game: String,
  /// the level it comes from
  pub level: String,
  /// a modular kit's piece (custom prefab-<zone>-kit-*): its module, meters: corners every U, a
  /// corner T wide, walls L long, H high ([U, T, L, H]; empty: none)
  pub module: Vec<f32>,
  /// a kit's corner set on a turn's bisector where its rampart turns (its "turn": "bisect": a corner
  /// deeper than wide, the port's buttresses)
  pub bisect: bool,
  /// a kit's gate: the objects of the game placed with it (an airlock's doors): their type and their
  /// place in the gate, x, y, z and yaw in degrees (its "objects")
  pub objects: Vec<(String, [f32; 4])>,
}

/// The user's own prefabs: the .glb files of `folder` itself.
pub fn list_prefabs(folder: &str) -> Vec<PrefabInfo> {
  let mut out = Vec::new();
  let Ok(entries) = std::fs::read_dir(folder) else {
    return out;
  };
  for e in entries.flatten() {
    let path = e.path();
    if !e.file_type().is_ok_and(|t| t.is_file()) || path.extension().is_none_or(|x| x != "glb") {
      continue;
    }
    out.push(PrefabInfo {
      name: path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned(),
      path: from_path(&path),
      mtime: file_mtime(&path),
      ..Default::default()
    });
  }
  out.sort_by(|a, b| a.name.cmp(&b.name));
  out
}

/// What a prefab made in Blender says it is: its asset extras' `jle_prefab` (only the file's
/// header and JSON chunk are read).
pub fn prefab_meta(path: &Path) -> Option<Value> {
  #[derive(serde::Deserialize)]
  struct Asset {
    extras: Option<Value>,
  }
  #[derive(serde::Deserialize)]
  struct Doc {
    asset: Option<Asset>,
  }
  let mut f = std::fs::File::open(path).ok()?;
  let mut head = [0u8; 20];
  f.read_exact(&mut head).ok()?;
  if &head[0..4] != b"glTF" || &head[16..20] != b"JSON" {
    return None;
  }
  let len = u32::from_le_bytes(head[12..16].try_into().ok()?) as usize;
  let mut json = vec![0u8; len];
  f.read_exact(&mut json).ok()?;
  let doc: Doc = serde_json::from_slice(&json).ok()?;
  doc.asset?.extras?.get("jle_prefab").cloned()
}

/// "jak3" and "" are Jak 3 (""), others as they are
fn game_key(g: &str) -> String {
  if g == "jak3" {
    String::new()
  } else {
    g.to_string()
  }
}

/// The prefabs of a kind ("game", "custom"): every .glb under `dir`, described by their extras,
/// else by their path (game/<game>/<level>/<name>.glb) or name (prefab-<zone>-...). `known`: what
/// an earlier listing read, kept while a file's time is the same.
pub fn list_described(
  dir: &Path,
  kind: &str,
  known: &HashMap<String, PrefabInfo>,
) -> Vec<PrefabInfo> {
  let mut out = Vec::new();
  let mut todo = vec![dir.to_path_buf()];
  while let Some(d) = todo.pop() {
    let Ok(entries) = std::fs::read_dir(&d) else {
      continue;
    };
    for e in entries.flatten() {
      let path = e.path();
      if e.file_type().is_ok_and(|t| t.is_dir()) {
        todo.push(path);
        continue;
      }
      if path.extension().is_none_or(|x| x != "glb") {
        continue;
      }
      let p = from_path(&path);
      let mtime = file_mtime(&path);
      if let Some(k) = known.get(&p).filter(|k| k.mtime == mtime && k.kind == kind) {
        out.push(k.clone());
        continue;
      }
      let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
      let rel: Vec<String> = path
        .strip_prefix(dir)
        .map(|r| r.iter().map(|c| c.to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
      let mut info = PrefabInfo {
        name: stem.clone(),
        path: p,
        mtime,
        kind: kind.to_string(),
        ..Default::default()
      };
      if kind == "game" {
        // game/<game>/<level>/<name>.glb
        info.game = game_key(rel.first().map_or("", String::as_str));
        info.level = rel
          .get(1)
          .filter(|_| rel.len() > 2)
          .cloned()
          .unwrap_or_default();
        info.category = "misc".into();
      } else {
        // prefab-<game>-<level>-...: its zone
        let parts: Vec<&str> = stem.split('-').collect();
        if parts.len() > 3 && parts[0] == "prefab" {
          info.category = format!("{}-{}", parts[1], parts[2]);
          info.level = parts[2].to_string();
        }
      }
      if let Some(m) = prefab_meta(&path) {
        let s = |k: &str| m.get(k).and_then(Value::as_str).map(str::to_string);
        info.name = s("name").filter(|n| !n.is_empty()).unwrap_or(info.name);
        info.description = s("description").unwrap_or_default();
        if let Some(g) = s("game") {
          info.game = game_key(&g);
        }
        info.level = s("level").unwrap_or(info.level);
        info.category = s(if kind == "game" { "type" } else { "zone" }).unwrap_or(info.category);
        info.module = m
          .get("module")
          .and_then(Value::as_array)
          .map(|a| {
            a.iter()
              .filter_map(Value::as_f64)
              .map(|v| v as f32)
              .collect()
          })
          .unwrap_or_default();
        info.bisect = s("turn").as_deref() == Some("bisect");
        info.objects = m
          .get("objects")
          .and_then(Value::as_array)
          .map(|a| {
            a.iter()
              .filter_map(|o| {
                let o = o.as_array()?;
                let f = |i: usize| o.get(i).and_then(Value::as_f64).map(|v| v as f32);
                Some((o.first()?.as_str()?.to_string(), [f(1)?, f(2)?, f(3)?, f(4)?]))
              })
              .collect()
          })
          .unwrap_or_default();
      }
      out.push(info);
    }
  }
  out.sort_by(|a, b| {
    (&a.game, &a.level, &a.category, &a.name).cmp(&(&b.game, &b.level, &b.category, &b.name))
  });
  out
}

/// A file name for a prefab name ("Pipes & crates" -> "Pipes_crates.glb"), not taken in `folder`.
pub fn new_prefab_path(folder: &str, name: &str) -> String {
  let mut base = String::new();
  for c in name.chars() {
    if c.is_ascii_alphanumeric() || c == '-' || c == '_' || !c.is_ascii() {
      base.push(c);
    } else if !base.is_empty() && !base.ends_with('_') {
      base.push('_');
    }
  }
  let base = match base.trim_end_matches('_') {
    "" => "prefab",
    b => b,
  };
  let mut path = format!("{folder}/{base}.glb");
  let mut i = 2;
  while Path::new(&path).exists() {
    path = format!("{folder}/{base}-{i}.glb");
    i += 1;
  }
  path
}

/// Writes `roots` (and their descendants) to a prefab file.
pub fn save_prefab(scene: &Scene, roots: &[u32], path: &str) -> Result<(), String> {
  if roots.is_empty() {
    return Err("nothing selected".into());
  }
  // the pivot: bottom center of everything the prefab holds
  let mut b = AABB::default();
  for (&id, below) in roots.iter().zip(scene.descendants_of(roots)) {
    for id in std::iter::once(id).chain(below) {
      if let Some(n) = scene.find(id) {
        b.add_box(&scene.world_bounds(n));
      }
    }
  }
  let mut o = ExportOptions {
    mode: ExportMode::Prefab,
    only: roots.to_vec(),
    ..Default::default()
  };
  if b.valid() {
    o.pivot = Mat4::translate(Vec3::new(b.center().x, b.lo.y, b.center().z));
  }
  if let Some(dir) = Path::new(path).parent() {
    let _ = std::fs::create_dir_all(dir);
  }
  export_glb(scene, path, &o)
}

pub fn load_prefab(path: &str, out: &mut Scene) -> Result<(), String> {
  import_gltf(out, path, &ImportOptions::default()).map(|_| ())
}

/// Puts a prefab in a document at `m`: new nodes, the roots at the top of the document, named
/// apart from the document's (its actors like the game names them: <type>-<number>, in their data
/// too). Meshes are merged into the document once (`merged`, per prefab mesh: `mesh_key`) and
/// shared by later placements. Returns the new roots.
pub fn place_prefab(
  doc: &mut Scene,
  prefab: &Scene,
  m: &Mat4,
  merged: &mut HashMap<usize, Arc<Mesh>>,
) -> Vec<u32> {
  let mut ids: HashMap<u32, u32> = HashMap::with_capacity(prefab.nodes.len());
  for n in &prefab.nodes {
    ids.insert(n.id, doc.next_id);
    doc.next_id += 1;
  }
  let mut names: HashSet<String> = doc.nodes.iter().map(|n| n.name.clone()).collect();
  let mut free_name = |base: &str, numbered: bool| {
    let mut name = if numbered {
      format!("{base}-1")
    } else {
      base.to_string()
    };
    let mut i = 2;
    while names.contains(&name) {
      name = format!("{base}-{i}");
      i += 1;
    }
    names.insert(name.clone());
    name
  };
  let mut roots = Vec::new();
  for src in &prefab.nodes {
    let mut n = src.clone();
    n.id = ids[&src.id];
    n.parent = match ids.get(&src.parent) {
      Some(&p) if src.parent != 0 => p,
      _ => 0,
    };
    if n.parent == 0 {
      n.local = Transform::from_matrix(&(*m * src.local.matrix()));
      roots.push(n.id);
    }
    // two actors of a level cannot share a name (the game finds them by it): a placed actor is
    // named like the game names them, <type>-<number>; the other roots apart from the document's
    let etype = if n.kind == NodeKind::Actor {
      n.extras
        .get("etype")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
    } else {
      String::new()
    };
    if !etype.is_empty() {
      n.name = free_name(&etype, true);
      if let Some(lump) = n.extras.get_mut("lump").and_then(|l| l.as_object_mut()) {
        lump.insert("name".into(), n.name.clone().into());
      }
    } else if n.parent == 0 {
      n.name = free_name(&n.name, false);
    }
    if let Some(mesh) = &src.mesh {
      let shared = merged
        .entry(Arc::as_ptr(mesh) as usize)
        .or_insert_with(|| merge_mesh(doc, mesh, &prefab.textures, &prefab.materials));
      n.mesh = Some(shared.clone());
    }
    if let Some(extras) = n.extras.as_object_mut() {
      // a placed actor is a new one: the game gives it its id
      if n.kind == NodeKind::Actor {
        extras.remove("aid");
      }
      // the groups it was made of: the prefab placed is one (the editor's place_at)
      extras.remove("og_group");
    }
    doc.add(n);
  }
  roots
}
