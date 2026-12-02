//! Prefab recipes: a prefab told without any of the game's data, so that the editor can ship every
//! prefab to people who have never had its .glb, and build it again on their machine from the
//! levels they extracted from their own disc.
//!
//! A prefab .glb (<library>/prefabricated/...) holds copies of the game's meshes and textures: it
//! cannot be shared. Its recipe (`data/prefabs/<the same path>.json`, shipped with the editor) says
//! instead, for each of its elements:
//! - a piece of the game: the level it comes from and the name of the level's node whose mesh it
//!   copies, with what was done to it (moved, cut to a box, given a thickness, its colors made
//!   neutral or lit, its Jak II or Jak 1 textures renamed), and the node whose lighting it keeps;
//! - its collision: boxes of its elements and copies of their triangles, by reference;
//! - anything else (a roof, a part modelled in Blender or by hand): its own triangles, which are no
//!   one's but the prefab's author's, and the NAMES of the game's textures it is painted with (the
//!   pictures come from the user's levels). A texture made for the editor's prefabs ("custom-",
//!   "jle-", a small one: the collision's) is a file of the project, `data/prefabs/textures/`.
//!
//! `decompose` makes a recipe from a prefab .glb on the author's machine (with their extracted
//! levels); `bake` makes the .glb again from a recipe; `compare` checks that both say the same.
//! `ensure_baked` bakes the recipes shipped with the editor whose prefab is missing or older than
//! its recipe, for the levels the user has extracted.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::io::gltf::{ExportMode, ExportOptions, ImportOptions, export_glb, import_gltf};
use crate::math::{Mat4, Vec2, Vec3, Vec4, cross, dot, length, normalize};
use crate::scene::{
  AlphaMode, Material, Mesh, Node, Primitive, Scene, Texture, TodColors, blend_mode_from_name,
  blend_mode_name, kind_from_name, kind_name,
};

/// the version of the recipes' format
pub const FORMAT: u32 = 1;

// ------------------------------------------------------------------------------------------------
// the recipe
// ------------------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Recipe {
  pub format: u32,
  /// the prefab's path under <library>/prefabricated/, '/' separated
  pub file: String,
  /// the .glb's asset extras (`jle_prefab`: what the prefab is), as they are
  #[serde(default, skip_serializing_if = "Value::is_null")]
  pub asset: Value,
  /// the levels its pieces and textures come from: [game, level]
  pub sources: Vec<[String; 2]>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub materials: Vec<RMaterial>,
  pub nodes: Vec<RNode>,
}

/// A material of the parts that are not the game's: its texture by name, from a source level
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct RMaterial {
  pub name: String,
  /// "" for none
  #[serde(default, skip_serializing_if = "String::is_empty")]
  pub texture: String,
  /// the source level the texture is taken from; -1: a texture made for the editor's prefabs, the
  /// project's `textures/<texture>.png` next to the recipes
  #[serde(default = "minus_one")]
  pub src: i32,
  /// 0 opaque, 1 mask, 2 blend
  #[serde(default)]
  pub alpha: u8,
  #[serde(default, skip_serializing_if = "String::is_empty")]
  pub blend: String,
  #[serde(default)]
  pub cutoff: f32,
  pub base: [f32; 4],
  #[serde(default)]
  pub double_sided: bool,
  #[serde(default, skip_serializing_if = "is_false")]
  pub translucent: bool,
  /// the name the prefab gives the picture, when not the level's ("" the same)
  #[serde(default, skip_serializing_if = "String::is_empty")]
  pub rename: String,
}

/// the largest texture of a prefab's own that is not named as the editor's ("custom-", "jle-"): the
/// collision's clear one, the shapes' grid (64 x 64)
pub const OWN_TEXTURE_MAX: usize = 64 * 64;

/// a texture made for the editor's prefabs, read from the project's `textures` folder
pub fn read_texture(dir: &Path, name: &str) -> Result<Texture, String> {
  let path = dir.join(format!("{name}.png"));
  let img = image::open(&path)
    .map_err(|e| format!("{}: {e}", path.display()))?
    .to_rgba8();
  Ok(Texture {
    name: name.to_string(),
    width: img.width() as i32,
    height: img.height() as i32,
    rgba: img.into_raw(),
    ..Default::default()
  })
}

/// writes it there; a texture of that name with other pixels is an error (two prefabs disagree)
pub fn write_texture(dir: &Path, t: &Texture) -> Result<(), String> {
  if let Ok(old) = read_texture(dir, &t.name) {
    if old.width == t.width && old.height == t.height && old.rgba == t.rgba {
      return Ok(());
    }
    return Err(format!(
      "the texture {} exists in {} with other pixels",
      t.name,
      dir.display()
    ));
  }
  std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
  let path = dir.join(format!("{}.png", t.name));
  image::save_buffer(
    &path,
    &t.rgba,
    t.width as u32,
    t.height as u32,
    image::ExtendedColorType::Rgba8,
  )
  .map_err(|e| format!("{}: {e}", path.display()))
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct RNode {
  pub name: String,
  /// index in `nodes` of its parent, -1 for a root
  #[serde(default = "minus_one")]
  pub parent: i32,
  /// "group", "render", "collision", "actor", "navmesh"
  pub kind: String,
  /// its local matrix, column-major (the prefab's frame for a root)
  pub matrix: [f32; 16],
  #[serde(default, skip_serializing_if = "is_empty_object")]
  pub extras: Value,
  #[serde(default = "yes", skip_serializing_if = "is_true")]
  pub visible: bool,
  /// a piece of the game
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub piece: Option<RPiece>,
  /// the prefab's own triangles
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub mesh: Option<Vec<RPrim>>,
  /// their lighting, made for the prefab
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub light: Option<RTod>,
  /// a collision's boxes: each that of a node's mesh (its index in `nodes`), as the Blender
  /// add-on's make_collision boxes a piece: the bounds of its vertices, in its own frame
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub boxes: Vec<usize>,
  /// a collision's triangles copied from drawn nodes
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub copies: Vec<RCopy>,
  /// level meshes moved and turned into this element (pieces joined into one mesh in Blender)
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub parts: Vec<RPart>,
}

/// A level's mesh in an element, moved and turned: `matrix` takes the level mesh's frame to the
/// element's
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct RPart {
  pub src: usize,
  pub node: String,
  #[serde(default)]
  pub nth: u32,
  pub matrix: [f32; 16],
  /// its triangles kept, all when empty
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub keep: Vec<u32>,
  /// the element's own material for all of them (a collision's), -1 the level's
  #[serde(default = "minus_one")]
  pub material: i32,
  #[serde(default, skip_serializing_if = "is_false")]
  pub jak2: bool,
  /// Jak 1's: its materials renamed jak1-<name>
  #[serde(default, skip_serializing_if = "is_false")]
  pub jak1: bool,
  /// pictures of the level swapped for others, as a piece's
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub tex: Vec<RTex>,
  /// with `jak2` (`jak1`), its pictures the prefab names as the level does (not jak2-<name>)
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub plain: Vec<String>,
  /// its lighting in the element's own (`light`): per primitive kept, per vertex
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub light: Vec<Vec<u16>>,
}

/// Triangles of a node's mesh (its index in `nodes`), by their index in the baked mesh
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct RCopy {
  pub node: usize,
  pub tris: Vec<u32>,
}

/// whether a node is a collision of the prefab's (the Blender add-on's JSC_Collision_<surface>)
fn is_collision(n: &Node) -> bool {
  n.extras.get("jsc_collision").is_some()
}

/// The 12 triangles of the box the Blender add-on's make_collision gives a piece (core.py
/// collision_shapes: the bounds of its vertices in its frame, the corners in bound_box's order, six
/// quads, each cut along its first diagonal), in the frame `w` takes them to; None for no triangle
fn box_tris(mesh: &Mesh, w: &Mat4) -> Option<Vec<Tri>> {
  let mut lo = [f32::MAX; 3];
  let mut hi = [f32::MIN; 3];
  let mut any = false;
  for p in &mesh.prims {
    for &i in &p.idx {
      let v = p.pos[i as usize];
      // Blender's frame: (x, -z, y)
      for (k, x) in [v.x, -v.z, v.y].into_iter().enumerate() {
        lo[k] = lo[k].min(x);
        hi[k] = hi[k].max(x);
      }
      any = true;
    }
  }
  if !any {
    return None;
  }
  let mut corners = Vec::with_capacity(8);
  for x in [lo[0], hi[0]] {
    for (y, z) in [
      (lo[1], lo[2]),
      (lo[1], hi[2]),
      (hi[1], hi[2]),
      (hi[1], lo[2]),
    ] {
      // back in glTF's frame, then where `w` takes it
      corners.push(w.point(Vec3::new(x, z, -y)));
    }
  }
  let mut out = Vec::with_capacity(12);
  for q in [
    [0, 1, 2, 3],
    [4, 7, 6, 5],
    [0, 4, 5, 1],
    [1, 5, 6, 2],
    [2, 6, 7, 3],
    [3, 7, 4, 0],
  ] {
    out.push([corners[q[0]], corners[q[1]], corners[q[2]]]);
    out.push([corners[q[0]], corners[q[2]], corners[q[3]]]);
  }
  Some(out)
}

/// A collision node's triangles made from its references (`boxes`, `copies`), in its frame: the
/// baked scene's drawn nodes taken there
fn collision_refs(out: &Scene, rn: &RNode, i: usize) -> Result<Vec<Tri>, String> {
  let inv = out.world(&out.nodes[i]).inverse();
  let node = |k: usize| -> Result<(&Mesh, Mat4), String> {
    let n = out
      .nodes
      .get(k)
      .ok_or_else(|| format!("{}: a reference to node {k}, none", rn.name))?;
    let m = n
      .mesh
      .as_deref()
      .ok_or_else(|| format!("{}: node {k} has no mesh", rn.name))?;
    Ok((m, inv * out.world(n)))
  };
  let mut tris = Vec::new();
  for &k in &rn.boxes {
    let (m, w) = node(k)?;
    tris.extend(box_tris(m, &w).unwrap_or_default());
  }
  for c in &rn.copies {
    let (m, w) = node(c.node)?;
    let all = tris_of(m);
    for &t in &c.tris {
      let t = all
        .get(t as usize)
        .ok_or_else(|| format!("{}: node {} has no triangle {t}", rn.name, c.node))?;
      tris.push(t.map(|v| w.point(v)));
    }
  }
  Ok(tris)
}

/// A copy of a level's mesh and what was done to it, in that order: its positions moved by
/// `offset`, cut to `crop` (or to the triangles `keep`), given `solidify` meters of thickness
/// behind its faces, its colors made neutral or lit, its Jak II materials renamed jak2-<name> (Jak
/// 1's jak1-<name>)
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct RPiece {
  /// index in `sources`
  pub src: usize,
  /// the name of the level's node whose mesh it copies
  pub node: String,
  #[serde(default, skip_serializing_if = "is_zero3")]
  pub offset: [f32; 3],
  /// [min, max]: the triangles whose middle is in this box of the mesh's own frame
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub crop: Option<[[f32; 3]; 2]>,
  /// the triangles kept, counted over all the mesh's primitives (when no box tells them)
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub keep: Vec<u32>,
  #[serde(default, skip_serializing_if = "is_zero")]
  pub solidify: f32,
  /// "" kept, "neutral:<cap>", "lit:<gray>", "lit-self:<gray>", "list" (`col`)
  #[serde(default, skip_serializing_if = "String::is_empty")]
  pub colors: String,
  /// "list": the colors of the copy's vertices (before its thickness), when no rule tells them
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub col: Vec<f32>,
  #[serde(default, skip_serializing_if = "is_false")]
  pub jak2: bool,
  #[serde(default, skip_serializing_if = "is_false")]
  pub jak1: bool,
  /// the level's node whose lighting (its time-of-day colors) the copy keeps, "" none
  #[serde(default, skip_serializing_if = "String::is_empty")]
  pub tod: String,
  /// which of the level's nodes named `node` (Jak II's levels have names twice), from 0
  #[serde(default, skip_serializing_if = "is_zero_u32")]
  pub nth: u32,
  /// which of the level's nodes named `tod`
  #[serde(default, skip_serializing_if = "is_zero_u32")]
  pub tod_nth: u32,
  /// the copy's pictures swapped for others of the levels (an animated slot drawn with one of its
  /// frames, a wall retextured with another level's)
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub tex: Vec<RTex>,
  /// lighting made for the prefab (the editor's, not a level's: TodPalette::local), when it has
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub light: Option<RTod>,
}

/// A picture of a level's mesh swapped for another: `to`, taken from the source `src`
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct RTex {
  pub from: String,
  pub to: String,
  pub src: usize,
  /// the name the prefab gives it, when not the level's
  #[serde(default, skip_serializing_if = "String::is_empty")]
  pub rename: String,
}

/// Lighting made for the prefab (scene/relight's, the editor's): its palette (8 colors each, RGBA,
/// in hex) and each primitive's vertices' entries in it
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct RTod {
  pub palette: String,
  pub index: Vec<Vec<u16>>,
}

fn rtod_of(t: &TodColors) -> Option<RTod> {
  let pal = t.palette.as_ref()?;
  if !pal.local {
    return None;
  }
  Some(RTod {
    palette: pal.rgba.iter().map(|b| format!("{b:02x}")).collect(),
    index: t.index.clone(),
  })
}

fn tod_of_r(r: &RTod) -> TodColors {
  let rgba: Vec<u8> = (0..r.palette.len() / 2)
    .map(|i| u8::from_str_radix(&r.palette[i * 2..i * 2 + 2], 16).unwrap_or(0))
    .collect();
  TodColors {
    palette: Some(Arc::new(crate::scene::TodPalette {
      rgba,
      local: true,
      jak3: false,
    })),
    index: r.index.clone(),
  }
}

fn is_zero_u32(v: &u32) -> bool {
  *v == 0
}

/// A primitive of the prefab's own: rounded positions, normals, UVs, colors and triangles
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct RPrim {
  /// index in the recipe's `materials`, -1 none
  pub material: i32,
  pub pos: Vec<f32>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub nrm: Vec<f32>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub uv: Vec<f32>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub col: Vec<f32>,
  pub idx: Vec<u32>,
  /// collision: the surface of each triangle
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub pat: Vec<u32>,
}

fn minus_one() -> i32 {
  -1
}
fn yes() -> bool {
  true
}
fn is_true(b: &bool) -> bool {
  *b
}
fn is_false(b: &bool) -> bool {
  !*b
}
fn is_zero(f: &f32) -> bool {
  *f == 0.0
}
fn is_zero3(v: &[f32; 3]) -> bool {
  v.iter().all(|f| *f == 0.0)
}
fn is_empty_object(v: &Value) -> bool {
  v.is_null() || v.as_object().is_some_and(|o| o.is_empty())
}

/// `x` rounded to `digits` decimals, as the recipe keeps it
fn round(x: f32, digits: i32) -> f32 {
  let k = 10f32.powi(digits);
  (x * k).round() / k
}

impl Recipe {
  pub fn load(path: &Path) -> Result<Recipe, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let r: Recipe = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    if r.format > FORMAT {
      return Err(format!(
        "{}: recipe format {} is newer than this editor's",
        path.display(),
        r.format
      ));
    }
    Ok(r)
  }

  /// written compactly: one node or material a line, so that a change reads in a diff
  pub fn to_text(&self) -> String {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str(&format!(" \"format\": {},\n", self.format));
    s.push_str(&format!(" \"file\": {},\n", json!(self.file)));
    if !self.asset.is_null() {
      s.push_str(&format!(
        " \"asset\": {},\n",
        serde_json::to_string(&self.asset).unwrap()
      ));
    }
    s.push_str(&format!(
      " \"sources\": {},\n",
      serde_json::to_string(&self.sources).unwrap()
    ));
    if !self.materials.is_empty() {
      s.push_str(" \"materials\": [\n");
      for (i, m) in self.materials.iter().enumerate() {
        let sep = if i + 1 < self.materials.len() {
          ","
        } else {
          ""
        };
        s.push_str(&format!("  {}{sep}\n", serde_json::to_string(m).unwrap()));
      }
      s.push_str(" ],\n");
    }
    s.push_str(" \"nodes\": [\n");
    for (i, n) in self.nodes.iter().enumerate() {
      let sep = if i + 1 < self.nodes.len() { "," } else { "" };
      s.push_str(&format!("  {}{sep}\n", serde_json::to_string(n).unwrap()));
    }
    s.push_str(" ]\n}\n");
    s
  }

  /// the games whose levels it needs
  pub fn games(&self) -> Vec<String> {
    let mut g: Vec<String> = self.sources.iter().map(|s| s[0].clone()).collect();
    g.sort();
    g.dedup();
    g
  }
}

// ------------------------------------------------------------------------------------------------
// the levels: the user's extraction
// ------------------------------------------------------------------------------------------------

/// A level's decor, read once, with its nodes by name
pub struct Level {
  pub scene: Scene,
  /// node name -> the indices in scene.nodes of the nodes of that name (Jak II's levels have names
  /// twice)
  pub by_name: HashMap<String, Vec<usize>>,
  /// a node's name without its instance number ("city-slum-window-01" for
  /// "city-slum-window-01.mb-12") -> the indices of the nodes with a mesh of that name
  pub by_base: HashMap<String, Vec<usize>>,
  /// the same by `loose_name`
  pub by_loose: HashMap<String, Vec<usize>>,
  /// texture name -> index in scene.textures
  pub textures: HashMap<String, usize>,
}

/// The levels of a library (<library>/<game>/<level>/decor/<level>-background.glb), read when
/// asked and kept a while
pub struct Levels {
  pub root: PathBuf,
  cache: Vec<((String, String), Arc<Level>)>,
  /// each level's triangles by shape (`find_parts`)
  shapes: HashMap<(String, String), Arc<HashMap<[i32; 3], Vec<(u32, u32)>>>>,
  /// how many levels stay read
  pub keep: usize,
}

impl Levels {
  /// the level's triangles by shape: (node, triangle in `tris_of` order), one node per mesh
  fn shape_index(
    &mut self,
    game: &str,
    level: &str,
  ) -> Result<Arc<HashMap<[i32; 3], Vec<(u32, u32)>>>, String> {
    let key = (game.to_string(), level.to_string());
    if let Some(x) = self.shapes.get(&key) {
      return Ok(x.clone());
    }
    let lvl = self.get(game, level)?;
    let mut seen = HashSet::new();
    let mut map: HashMap<[i32; 3], Vec<(u32, u32)>> = HashMap::new();
    for (i, n) in lvl.scene.nodes.iter().enumerate() {
      let Some(m) = &n.mesh else { continue };
      if !seen.insert(Arc::as_ptr(m) as usize) {
        continue;
      }
      for (k, t) in tris_of(m).iter().enumerate() {
        map
          .entry(tri_shape(t))
          .or_default()
          .push((i as u32, k as u32));
      }
    }
    let x = Arc::new(map);
    if self.shapes.len() >= self.keep * 2 {
      self.shapes.clear();
    }
    self.shapes.insert(key, x.clone());
    Ok(x)
  }
}

/// a node's name without Blender's copy suffix (".001")
pub fn without_copy_suffix(name: &str) -> &str {
  let b = name.as_bytes();
  let mut end = b.len();
  while end >= 4
    && b[end - 4] == b'.'
    && b[end - 3].is_ascii_digit()
    && b[end - 2].is_ascii_digit()
    && b[end - 1].is_ascii_digit()
  {
    end -= 4;
  }
  &name[..end]
}

/// a piece's name: without the copy suffix and a tie instance's ".mb" and number
/// ("city-ind-beam-01" for "city-ind-beam-01.mb-12.001"); other names end in their own numbers
/// (a tfrag chunk "city-slumwall-05-10", a piece "city-ind-beam-01")
pub fn base_name(name: &str) -> String {
  let s = without_copy_suffix(name);
  if let Some(p) = s.rfind(".mb") {
    let rest = &s[p + 3..];
    if rest.is_empty()
      || (rest.starts_with('-') && rest.len() > 1 && rest[1..].bytes().all(|c| c.is_ascii_digit()))
    {
      return s[..p].to_string();
    }
  }
  s.to_string()
}

/// a name as tools/level_prefabs/blender_build.py source() finds a piece: without a copy suffix,
/// one "-<number>" and ".mb" ("city-black" for the tfrag chunk "city-black-232")
pub fn loose_name(name: &str) -> String {
  let mut s = without_copy_suffix(name).to_string();
  if let Some(p) = s.rfind('-')
    && p + 1 < s.len()
    && s[p + 1..].bytes().all(|c| c.is_ascii_digit())
  {
    s.truncate(p);
  }
  if s.ends_with(".mb") {
    s.truncate(s.len() - 3);
  }
  s
}

impl Levels {
  pub fn new(root: impl Into<PathBuf>) -> Self {
    Self {
      root: root.into(),
      cache: Vec::new(),
      shapes: HashMap::new(),
      keep: 8,
    }
  }

  /// a level's decor, or a model file when `level` is "<level>/models/<file>" (an actor's model,
  /// "common/models/<file>" for those of every level)
  pub fn background(&self, game: &str, level: &str) -> PathBuf {
    if level.contains('/') {
      return self.root.join(game).join(format!("{level}.glb"));
    }
    self
      .root
      .join(game)
      .join(level)
      .join("decor")
      .join(format!("{level}-background.glb"))
  }

  pub fn has(&self, game: &str, level: &str) -> bool {
    self.background(game, level).is_file()
  }

  pub fn get(&mut self, game: &str, level: &str) -> Result<Arc<Level>, String> {
    let key = (game.to_string(), level.to_string());
    if let Some(i) = self.cache.iter().position(|(k, _)| *k == key) {
      let e = self.cache.remove(i);
      let l = e.1.clone();
      self.cache.push(e);
      return Ok(l);
    }
    let path = self.background(game, level);
    if !path.is_file() {
      return Err(format!(
        "the level {game}/{level} is not extracted ({})",
        path.display()
      ));
    }
    let mut scene = Scene::new();
    import_gltf(&mut scene, &path, &ImportOptions::default())?;
    let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_base: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_loose: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, n) in scene.nodes.iter().enumerate() {
      by_name
        .entry(n.name.clone())
        .or_insert_with(Vec::new)
        .push(i);
      if n.mesh.is_some() {
        by_base.entry(base_name(&n.name)).or_default().push(i);
        by_loose.entry(loose_name(&n.name)).or_default().push(i);
      }
    }
    let mut textures = HashMap::new();
    for (i, t) in scene.textures.iter().enumerate() {
      textures.entry(t.name.clone()).or_insert(i);
    }
    let level = Arc::new(Level {
      scene,
      by_name,
      by_base,
      by_loose,
      textures,
    });
    self.cache.push((key, level.clone()));
    while self.cache.len() > self.keep {
      self.cache.remove(0);
    }
    Ok(level)
  }
}

// ------------------------------------------------------------------------------------------------
// triangles compared
// ------------------------------------------------------------------------------------------------

type Tri = [Vec3; 3];

fn tris_of(mesh: &Mesh) -> Vec<Tri> {
  let mut out = Vec::new();
  for p in &mesh.prims {
    for t in p.idx.chunks_exact(3) {
      out.push([
        p.pos[t[0] as usize],
        p.pos[t[1] as usize],
        p.pos[t[2] as usize],
      ]);
    }
  }
  out
}

fn centroid(t: &Tri) -> Vec3 {
  (t[0] + t[1] + t[2]) * (1.0 / 3.0)
}

fn near(a: Vec3, b: Vec3, tol: f32) -> bool {
  (a.x - b.x).abs() <= tol && (a.y - b.y).abs() <= tol && (a.z - b.z).abs() <= tol
}

/// the same three corners, in any order
fn same_tri(a: &Tri, b: &Tri, tol: f32) -> bool {
  let mut used = [false; 3];
  'outer: for p in a {
    for (j, q) in b.iter().enumerate() {
      if !used[j] && near(*p, *q, tol) {
        used[j] = true;
        continue 'outer;
      }
    }
    return false;
  }
  true
}

/// Triangles found by their middle (1 cm cells)
struct TriIndex {
  tris: Vec<Tri>,
  cells: HashMap<[i32; 3], Vec<u32>>,
}

const CELL: f32 = 0.01;

fn cell_of(p: Vec3) -> [i32; 3] {
  [
    (p.x / CELL).floor() as i32,
    (p.y / CELL).floor() as i32,
    (p.z / CELL).floor() as i32,
  ]
}

impl TriIndex {
  fn new(tris: Vec<Tri>) -> Self {
    let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
      cells
        .entry(cell_of(centroid(t)))
        .or_default()
        .push(i as u32);
    }
    Self { tris, cells }
  }

  /// a triangle of the index with the corners of `t` moved by `offset`, not yet in `used`
  fn find(&self, t: &Tri, offset: Vec3, tol: f32, used: &[bool]) -> Option<usize> {
    let tt = [t[0] + offset, t[1] + offset, t[2] + offset];
    let c = cell_of(centroid(&tt));
    for dx in -1..=1 {
      for dy in -1..=1 {
        for dz in -1..=1 {
          if let Some(v) = self.cells.get(&[c[0] + dx, c[1] + dy, c[2] + dz]) {
            for &i in v {
              if !used[i as usize] && same_tri(&tt, &self.tris[i as usize], tol) {
                return Some(i as usize);
              }
            }
          }
        }
      }
    }
    None
  }
}

/// How the triangles of a prefab's mesh (moved by `offset`) are found in a level's mesh
#[derive(Debug, Default, Clone)]
struct Match {
  offset: Vec3,
  /// the level's triangle each of the prefab's is, None for those not found
  of: Vec<Option<usize>>,
  found: usize,
  prefab: usize,
  source: usize,
}

const TOL: f32 = 0.002;

fn match_tris(prefab: &[Tri], source: &TriIndex, offset: Vec3) -> Match {
  let mut used = vec![false; source.tris.len()];
  let mut of = Vec::with_capacity(prefab.len());
  let mut found = 0;
  for t in prefab {
    let f = source.find(t, offset, TOL, &used);
    if let Some(i) = f {
      used[i] = true;
      found += 1;
    }
    of.push(f);
  }
  Match {
    offset,
    of,
    found,
    prefab: prefab.len(),
    source: source.tris.len(),
  }
}

/// the move from the prefab's frame to the level mesh's, by vote: the difference of the middles of
/// triangles of the same shape (a tfrag chunk is in the level's space, its copy around its center)
/// The offsets the vote favors, best first: a solidified sheet has its face and its back of the
/// same shapes, two offsets with as many votes (the caller tells them apart)
fn vote_offset(prefab: &[Tri], source: &[Tri]) -> Vec<Vec3> {
  let shape = |t: &Tri| -> [i32; 3] {
    let mut e = [
      length(t[1] - t[0]),
      length(t[2] - t[1]),
      length(t[0] - t[2]),
    ];
    e.sort_by(|a, b| a.partial_cmp(b).unwrap());
    [
      (e[0] * 500.0).round() as i32,
      (e[1] * 500.0).round() as i32,
      (e[2] * 500.0).round() as i32,
    ]
  };
  let mut by_shape: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
  for (i, t) in source.iter().enumerate() {
    by_shape.entry(shape(t)).or_default().push(i);
  }
  let mut votes: HashMap<[i32; 3], usize> = HashMap::new();
  let step = (prefab.len() / 60).max(1);
  let mut samples = 0;
  for t in prefab.iter().step_by(step) {
    samples += 1;
    let mut seen = HashSet::new();
    if let Some(v) = by_shape.get(&shape(t)) {
      for &i in v.iter().take(200) {
        let d = centroid(&source[i]) - centroid(t);
        let k = [
          (d.x * 100.0).round() as i32,
          (d.y * 100.0).round() as i32,
          (d.z * 100.0).round() as i32,
        ];
        if seen.insert(k) {
          *votes.entry(k).or_default() += 1;
        }
      }
    }
  }
  // a solidified sheet keeps one face in five of the level's (its back and rim are new): the
  // triangles found at that offset decide after
  let mut cells: Vec<([i32; 3], usize)> = votes
    .into_iter()
    .filter(|(_, n)| n * 6 >= samples && *n >= 2)
    .collect();
  cells.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
  cells
    .into_iter()
    .take(4)
    .filter_map(|(k, _)| {
      // the vote's cell, then its exact value from the triangles that agree
      let rough = Vec3::new(
        k[0] as f32 / 100.0,
        k[1] as f32 / 100.0,
        k[2] as f32 / 100.0,
      );
      let mut sum = Vec3::default();
      let mut cnt = 0.0;
      for t in prefab.iter().step_by(step) {
        if let Some(v) = by_shape.get(&shape(t)) {
          for &i in v.iter().take(200) {
            let d = centroid(&source[i]) - centroid(t);
            if near(d, rough, 0.011) {
              sum += d;
              cnt += 1.0;
              break;
            }
          }
        }
      }
      (cnt > 0.0).then(|| sum * (1.0 / cnt))
    })
    .collect()
}

/// how many of the triangles found face the way their level triangle does (a solidified sheet's
/// face does, its back is turned over)
fn same_facing(prefab: &[Tri], source: &[Tri], m: &Match) -> usize {
  let nrm = |t: &Tri| cross(t[1] - t[0], t[2] - t[0]);
  m.of
    .iter()
    .enumerate()
    .filter(|(i, o)| o.is_some_and(|j| dot(nrm(&prefab[*i]), nrm(&source[j])) > 0.0))
    .count()
}

// ------------------------------------------------------------------------------------------------
// colors
// ------------------------------------------------------------------------------------------------

const LUM: [f32; 3] = [0.2126, 0.7152, 0.0722];

fn lum(c: Vec4) -> f32 {
  c.x * LUM[0] + c.y * LUM[1] + c.z * LUM[2]
}

/// tools/level_prefabs/blender_build.py neutral(): each color's gray, at most `cap`, unless the
/// colors are gray already and dim enough
fn neutral_colors(cols: &[Vec4], cap: f32) -> Vec<Vec4> {
  if cols.is_empty() {
    return Vec::new();
  }
  let spread: f32 = cols
    .iter()
    .map(|c| c.x.max(c.y).max(c.z) - c.x.min(c.y).min(c.z))
    .sum::<f32>()
    / cols.len() as f32;
  let hi = cols
    .iter()
    .map(|c| c.x.max(c.y).max(c.z))
    .fold(0.0f32, f32::max);
  if spread < 0.06 && hi <= cap + 0.04 {
    return cols.to_vec();
  }
  cols
    .iter()
    .map(|c| {
      let g = lum(*c).min(cap);
      Vec4::new(g, g, g, c.w)
    })
    .collect()
}

/// blender_build.py lit(): a neutral gray whose mean is `level`, the piece's own shading softened
fn lit_colors(cols: &[Vec4], level: f32, self_lit: bool) -> Vec<Vec4> {
  if cols.is_empty() {
    return Vec::new();
  }
  let mean = cols.iter().map(|c| lum(*c)).sum::<f32>() / cols.len() as f32;
  cols
    .iter()
    .map(|c| {
      let g = (level * (lum(*c) / mean.max(1e-3)).sqrt()).min((1.25 * level).min(1.0));
      if self_lit {
        Vec4::new(c.x.max(g), c.y.max(g), c.z.max(g), c.w)
      } else {
        Vec4::new(g, g, g, c.w)
      }
    })
    .collect()
}

/// the colors of a mesh after a recipe's color step
fn apply_colors(cols: &[Vec4], op: &str) -> Vec<Vec4> {
  if let Some(cap) = op.strip_prefix("neutral:") {
    neutral_colors(cols, cap.parse().unwrap_or(0.36))
  } else if let Some(l) = op.strip_prefix("lit-self:") {
    lit_colors(cols, l.parse().unwrap_or(0.2), true)
  } else if let Some(l) = op.strip_prefix("lit:") {
    lit_colors(cols, l.parse().unwrap_or(0.2), false)
  } else {
    cols.to_vec()
  }
}

// ------------------------------------------------------------------------------------------------
// what a recipe does to a level's mesh
// ------------------------------------------------------------------------------------------------

/// The level's mesh as the recipe's piece wants it (its materials still the level's)
fn piece_mesh(src: &Mesh, tod: Option<&TodColors>, p: &RPiece) -> (Mesh, Option<TodColors>) {
  let off = Vec3::new(p.offset[0], p.offset[1], p.offset[2]);
  let keep: Option<HashSet<u32>> = (!p.keep.is_empty()).then(|| p.keep.iter().copied().collect());
  let mut out = Mesh::new();
  out.name = src.name.clone();
  out.extras = src.extras.clone();
  let mut tod_out: Vec<Vec<u16>> = Vec::new();
  let mut tri_base = 0u32;
  for (pi, prim) in src.prims.iter().enumerate() {
    let ntri = prim.tri_count() as u32;
    // the triangles kept: the box is in the mesh's own frame (before the offset)
    let mut kept = Vec::new();
    for (t, c) in prim.idx.chunks_exact(3).enumerate() {
      let ok = if let Some(k) = &keep {
        k.contains(&(tri_base + t as u32))
      } else if let Some(b) = &p.crop {
        let m = (prim.pos[c[0] as usize] + prim.pos[c[1] as usize] + prim.pos[c[2] as usize])
          * (1.0 / 3.0);
        (0..3).all(|i| {
          let v = [m.x, m.y, m.z][i];
          b[0][i] <= v && v <= b[1][i]
        })
      } else {
        true
      };
      if ok {
        kept.push((t, [c[0], c[1], c[2]]));
      }
    }
    tri_base += ntri;
    if kept.is_empty() {
      continue;
    }
    // the vertices they use, in their order
    let mut remap = vec![u32::MAX; prim.pos.len()];
    let mut np = Primitive {
      material: prim.material,
      extra_attrs: BTreeMap::new(),
      ..Default::default()
    };
    let mut ti: Vec<u16> = Vec::new();
    let src_tod = tod.and_then(|t| t.index.get(pi));
    for &(tn, t) in &kept {
      if let Some(&s) = prim.tri_pat.get(tn) {
        np.tri_pat.push(s);
      }
      for &v in &t {
        let v = v as usize;
        if remap[v] == u32::MAX {
          remap[v] = np.pos.len() as u32;
          np.pos.push(prim.pos[v] + off);
          if v < prim.nrm.len() {
            np.nrm.push(prim.nrm[v]);
          }
          if v < prim.uv.len() {
            np.uv.push(prim.uv[v]);
          }
          if v < prim.col.len() {
            np.col.push(prim.col[v]);
          }
          for (k, a) in &prim.extra_attrs {
            if v < a.len() {
              np.extra_attrs.entry(k.clone()).or_default().push(a[v]);
            }
          }
          if let Some(st) = src_tod
            && v < st.len()
          {
            ti.push(st[v]);
          }
        }
        np.idx.push(remap[v]);
      }
    }
    if np.tri_pat.len() != np.tri_count() {
      np.tri_pat.clear();
    }
    if np.nrm.len() != np.pos.len() {
      np.nrm.clear();
    }
    if np.uv.len() != np.pos.len() {
      np.uv.clear();
    }
    if np.col.len() != np.pos.len() {
      np.col.clear();
    }
    out.prims.push(np);
    tod_out.push(ti);
  }
  // the colors, then the thickness (blender_build.py mesh(), then blender_fill.py thin() at the
  // export): the shell copies the colors of its faces
  if p.colors == "list" {
    let mut k = 0;
    for prim in out.prims.iter_mut() {
      if prim.col.len() != prim.pos.len() {
        prim.col = vec![Vec4::new(1.0, 1.0, 1.0, 1.0); prim.pos.len()];
      }
      for c in prim.col.iter_mut() {
        if let Some(s) = p.col.get(k * 4..k * 4 + 4) {
          *c = Vec4::new(s[0], s[1], s[2], s[3]);
        }
        k += 1;
      }
    }
  } else if !p.colors.is_empty() {
    // the colors are the mesh's as a whole (blender_build.py: means over all its corners)
    let all: Vec<Vec4> = out
      .prims
      .iter()
      .flat_map(|p| p.col.iter().copied())
      .collect();
    let done = apply_colors(&all, &p.colors);
    let mut k = 0;
    for prim in out.prims.iter_mut() {
      for c in prim.col.iter_mut() {
        *c = done[k];
        k += 1;
      }
    }
  }
  if p.solidify > 0.0 {
    for (k, prim) in out.prims.iter_mut().enumerate() {
      let copies = solidify(prim, p.solidify);
      // the shell lit as the vertices it copies (tools/level_prefabs/tod.py: the nearest vertex's)
      if let Some(ti) = tod_out.get_mut(k)
        && !ti.is_empty()
      {
        for c in copies {
          let x = ti[c as usize];
          ti.push(x);
        }
      }
    }
  }
  if out.prims.iter().all(|p| p.nrm.is_empty()) {
    for prim in out.prims.iter_mut() {
      prim.compute_normals();
    }
  }
  let tod_new = match tod {
    Some(t) if !tod_out.is_empty() && tod_out.len() == out.prims.len() => Some(TodColors {
      palette: t.palette.clone(),
      index: tod_out,
    }),
    _ => None,
  };
  (out, tod_new)
}

/// Blender's Solidify as blender_fill.py thin() sets it (simple mode, offset -1, even thickness,
/// high quality normals, a rim), on the mesh Blender's glTF import makes of the primitive (its
/// vertices as they are, faces with a repeated vertex or the same vertices as another left out):
/// a copy of the faces behind them, turned over, and the open edges closed between both.
/// Returns, for each new vertex, the vertex it copies
fn solidify(p: &mut Primitive, thickness: f32) -> Vec<u32> {
  let n = p.pos.len();
  if n == 0 {
    return Vec::new();
  }
  // the faces Blender keeps (Mesh.validate())
  let mut seen_faces: HashSet<[u32; 3]> = HashSet::new();
  let faces: Vec<[u32; 3]> = p
    .idx
    .chunks_exact(3)
    .map(|t| [t[0], t[1], t[2]])
    .filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
    .filter(|t| {
      let mut k = *t;
      k.sort();
      seen_faces.insert(k)
    })
    .collect();
  // Blender's own arithmetic, in its frame (Z up: glTF's (x, y, z) is its (x, -z, y), a swap and
  // a sign, exact): where a quad's two triangles face opposite ways their normals cancel, and the
  // last bits of the sum decide which way the shell goes there, so every rounding is Blender's
  let bl: Vec<[f32; 3]> = p.pos.iter().map(|v| [v.x, -v.z, v.y]).collect();
  let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
  let dot3 = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  // normalize_v3: by the inverse of the length; the length, 0 when too short
  let norm_c = |v: [f32; 3]| -> ([f32; 3], f32) {
    let d = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if d > 1.0e-35 {
      let l = d.sqrt();
      let k = 1.0 / l;
      ([v[0] * k, v[1] * k, v[2] * k], l)
    } else {
      ([0.0; 3], 0.0)
    }
  };
  // angle_normalized_v3v3
  let angle_n = |a: [f32; 3], b: [f32; 3]| -> f32 {
    let half = |v: [f32; 3]| {
      ((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() / 2.0)
        .clamp(-1.0, 1.0)
        .asin()
    };
    if dot3(a, b) >= 0.0 {
      2.0 * half(sub(a, b))
    } else {
      std::f32::consts::PI - 2.0 * half([a[0] + b[0], a[1] + b[1], a[2] + b[2]])
    }
  };
  // the faces' normals (Newell's, as face_normals_true(); a face of no area looks up)
  let fnorm: Vec<[f32; 3]> = faces
    .iter()
    .map(|t| {
      let mut nn = [0.0f32; 3];
      let mut pv = bl[t[2] as usize];
      for &c in t {
        let cv = bl[c as usize];
        nn[0] += (pv[1] - cv[1]) * (pv[2] + cv[2]);
        nn[1] += (pv[2] - cv[2]) * (pv[0] + cv[0]);
        nn[2] += (pv[0] - cv[0]) * (pv[1] + cv[1]);
        pv = cv;
      }
      let (r, l) = norm_c(nn);
      if l == 0.0 { [0.0, 0.0, 1.0] } else { r }
    })
    .collect();
  // the edges in Blender's order (each face's, from its last corner on) and their faces: two at
  // most (a third makes the edge unusable, "3+ faces")
  let mut edge_faces: HashMap<(u32, u32), (i64, i64)> = HashMap::new();
  let mut edge_order: Vec<(u32, u32)> = Vec::new();
  for (fi, t) in faces.iter().enumerate() {
    for k in 0..3 {
      let (a, b) = (t[(k + 2) % 3], t[k]);
      let key = (a.min(b), a.max(b));
      let e = edge_faces.entry(key).or_insert_with(|| {
        edge_order.push(key);
        (-2, -2)
      });
      *e = match *e {
        (-2, _) => (fi as i64, -1),
        (p1, -1) if p1 != -1 => (p1, fi as i64),
        _ => (-1, -1),
      };
    }
  }
  // the high quality normals (mesh_calc_hq_normal): each edge's normal, its two faces' middle
  // weighted by their angle (mid_v3_v3v3_angle_weighted), or its one face's normal, summed at its
  // ends in the edges' order
  let mut vn = vec![[0.0f32; 3]; n];
  for key in &edge_order {
    let (p1, p2) = edge_faces[key];
    if p1 < 0 {
      continue;
    }
    let en = if p2 >= 0 {
      let (a, b) = (fnorm[p1 as usize], fnorm[p2 as usize]);
      let (r, l) = norm_c([a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
      let w = ((1.0 / (std::f64::consts::PI / 2.0)) * 2.0 * ((l as f64) / 2.0).acos()) as f32;
      [r[0] * w, r[1] * w, r[2] * w]
    } else {
      fnorm[p1 as usize]
    };
    for v in [key.0, key.1] {
      let x = &mut vn[v as usize];
      x[0] += en[0];
      x[1] += en[1];
      x[2] += en[2];
    }
  }
  for i in 0..n {
    let (r, l) = norm_c(vn[i]);
    vn[i] = if l != 0.0 {
      r
    } else {
      // Blender's vertex normal: the faces' normals weighted by their corner angles (the
      // position's direction when they cancel)
      let mut s = [0.0f32; 3];
      for (fi, t) in faces.iter().enumerate() {
        for k in 0..3 {
          if t[k] as usize == i {
            let a = norm_c(sub(bl[t[(k + 1) % 3] as usize], bl[i])).0;
            let b = norm_c(sub(bl[t[(k + 2) % 3] as usize], bl[i])).0;
            let w = angle_n(a, b);
            for c in 0..3 {
              s[c] += fnorm[fi][c] * w;
            }
          }
        }
      }
      let (r, l) = norm_c(s);
      if l != 0.0 { r } else { norm_c(bl[i]).0 }
    };
  }
  // even thickness: each vertex goes back further where its faces lean from its normal, by its
  // corners' angles (as Blender computes them inline: the angle between the incoming and the
  // outgoing edge); a corner on a 3+ faces edge counts as 1
  let mut push = vec![0.0f32; n];
  let mut accum = vec![0.0f32; n];
  let bad = |a: u32, b: u32| {
    edge_faces
      .get(&(a.min(b), a.max(b)))
      .is_some_and(|e| e.0 == -1)
  };
  for (fi, t) in faces.iter().enumerate() {
    let mut prev = norm_c(sub(bl[t[1] as usize], bl[t[2] as usize])).0;
    let mut cur = 2usize;
    for next in 0..3usize {
      let nx = norm_c(sub(bl[t[cur] as usize], bl[t[next] as usize])).0;
      let a = angle_n(prev, nx).max(f32::EPSILON);
      let v = t[cur] as usize;
      accum[v] += a;
      // the corner's edges as Blender's face_edges[i_curr], face_edges[i_next]
      if bad(t[cur], t[next]) || bad(t[next], t[(next + 1) % 3]) {
        push[v] += a;
      } else {
        let c = dot3(vn[v], fnorm[fi]).abs();
        push[v] += if c < 1e-8 { 1.0 } else { 1.0 / c } * a;
      }
      prev = nx;
      cur = next;
    }
  }
  let base = n as u32;
  // the copies in Blender's frame (the rim's triangles are cut there)
  let mut shell: Vec<[f32; 3]> = Vec::with_capacity(n);
  for i in 0..n {
    // the copy, ofs_orig (-thickness) along the normal; a vertex of no face stays (Blender's
    // "zero if unselected"); back in glTF's frame
    let mut q = bl[i];
    if accum[i] != 0.0 {
      let f = -thickness * (push[i] / accum[i]);
      for c in 0..3 {
        q[c] += vn[i][c] * f;
      }
    }
    shell.push(q);
    let q = Vec3::new(q[0], q[2], -q[1]);
    p.pos.push(q);
    if !p.nrm.is_empty() {
      let m = p.nrm[i];
      p.nrm.push(m * -1.0);
    }
    if !p.uv.is_empty() {
      let u = p.uv[i];
      p.uv.push(u);
    }
    if !p.col.is_empty() {
      let c = p.col[i];
      p.col.push(c);
    }
    for a in p.extra_attrs.values_mut() {
      if i < a.len() {
        let x = a[i];
        a.push(x);
      }
    }
  }
  // the back faces, turned over
  for t in &faces {
    p.idx.extend([t[0] + base, t[2] + base, t[1] + base]);
  }
  // the rim: the edges of one face only
  let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
  for t in &faces {
    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
      let k = (a.min(b), a.max(b));
      *edges.entry(k).or_default() += 1;
    }
  }
  // each a quad [b, a, a', b'] for the face's edge a -> b, cut as Blender cuts a quad
  // (is_quad_flip_v3_first_third_fast: along 0-2, or 1-3 when 0-2 would fold it)
  let flips = |v: [[f32; 3]; 4]| {
    let (d12, d13, d14) = (sub(v[1], v[0]), sub(v[2], v[0]), sub(v[3], v[0]));
    let cr = |a: [f32; 3], b: [f32; 3]| {
      [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
      ]
    };
    dot3(cr(d12, d13), cr(d14, d13)) > 0.0
  };
  for t in &faces {
    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
      if edges[&(a.min(b), a.max(b))] == 1 {
        if flips([
          bl[b as usize],
          bl[a as usize],
          shell[a as usize],
          shell[b as usize],
        ]) {
          p.idx.extend([b, a, b + base]);
          p.idx.extend([a, a + base, b + base]);
        } else {
          p.idx.extend([b, a, a + base]);
          p.idx.extend([b, a + base, b + base]);
        }
      }
    }
  }
  (0..n as u32).collect()
}

// ------------------------------------------------------------------------------------------------
// bake: a recipe made a prefab .glb
// ------------------------------------------------------------------------------------------------

/// The output scene's materials and textures, copied once from the levels
struct Copier {
  /// (source, level material, its game's prefix, the piece's swaps) -> material
  mats: HashMap<(usize, i32, &'static str, String), i32>,
  /// (source, level texture, its game's prefix) -> texture
  texs: HashMap<(usize, i32, &'static str), i32>,
}

/// What a prefab puts before the names of another game's pictures and materials, apart from Jak 3's
/// of the same names (editor/levels.rs make_game_level): Jak II's jak2-<name>, Jak 1's jak1-<name>
const GAME_PREFIXES: [&str; 2] = ["jak2-", "jak1-"];

/// a picture's or material's name without its game's prefix ("jng-grass" for "jak1-jng-grass")
fn plain_name(s: &str) -> &str {
  GAME_PREFIXES
    .iter()
    .find_map(|p| s.strip_prefix(p))
    .unwrap_or(s)
}

/// the prefix a piece's or a part's flags say ("" none)
fn game_prefix(jak1: bool, jak2: bool) -> &'static str {
  match (jak1, jak2) {
    (_, true) => "jak2-",
    (true, _) => "jak1-",
    _ => "",
  }
}

/// `s` named with `prefix` (once)
fn game_name(prefix: &str, s: &str) -> String {
  if prefix.is_empty() || s.is_empty() || s.starts_with(prefix) {
    s.to_string()
  } else {
    format!("{prefix}{s}")
  }
}

impl Copier {
  fn texture(
    &mut self,
    out: &mut Scene,
    src: usize,
    lvl: &Level,
    t: i32,
    prefix: &'static str,
  ) -> i32 {
    if t < 0 || t as usize >= lvl.scene.textures.len() {
      return -1;
    }
    *self.texs.entry((src, t, prefix)).or_insert_with(|| {
      let mut tex: Texture = lvl.scene.textures[t as usize].clone();
      tex.name = game_name(prefix, &tex.name);
      out.textures.push(tex);
      out.textures.len() as i32 - 1
    })
  }

  /// the level's material `m` copied once; its picture swapped when the piece says so (`swaps`:
  /// the picture's name -> the source and the index of the one drawn instead)
  #[allow(clippy::too_many_arguments)]
  fn material(
    &mut self,
    out: &mut Scene,
    src: usize,
    lvl: &Level,
    m: i32,
    prefix: &'static str,
    swaps: &[Swap],
    swap_key: &str,
  ) -> i32 {
    if m < 0 || m as usize >= lvl.scene.materials.len() {
      return -1;
    }
    let key = (src, m, prefix, swap_key.to_string());
    if let Some(&i) = self.mats.get(&key) {
      return i;
    }
    let mut mat: Material = lvl.scene.materials[m as usize].clone();
    let tname = lvl
      .scene
      .textures
      .get(mat.texture.max(0) as usize)
      .filter(|_| mat.texture >= 0)
      .map(|t| plain_name(&t.name).to_string())
      .unwrap_or_default();
    mat.texture = match swaps.iter().find(|(from, _, _, _, _)| *from == tname) {
      Some((_, ssrc, slvl, st, rename)) if !rename.is_empty() => {
        let mut tex: Texture = slvl.scene.textures[*st as usize].clone();
        tex.name = rename.clone();
        out.textures.push(tex);
        out.textures.len() as i32 - 1
      }
      Some((_, ssrc, slvl, st, _)) => self.texture(out, *ssrc, slvl, *st, prefix),
      None => self.texture(out, src, lvl, mat.texture, prefix),
    };
    mat.name = game_name(prefix, &mat.name);
    out.materials.push(mat);
    let i = out.materials.len() as i32 - 1;
    self.mats.insert(key, i);
    i
  }
}

/// The prefab of `recipe` as a scene: its roots are those of the recipe
/// `own(name)`: a texture made for the editor's prefabs (the project's file, or the prefab's own
/// picture while its recipe is made)
pub fn bake_scene(
  recipe: &Recipe,
  levels: &mut Levels,
  own: &mut dyn FnMut(&str) -> Result<Texture, String>,
) -> Result<(Scene, Vec<u32>), String> {
  let mut out = Scene::new();
  let mut copier = Copier {
    mats: HashMap::new(),
    texs: HashMap::new(),
  };
  let mut srcs: Vec<Arc<Level>> = Vec::new();
  for s in &recipe.sources {
    srcs.push(levels.get(&s[0], &s[1])?);
  }
  // the recipe's own materials
  let mut own_mats: Vec<i32> = Vec::new();
  for m in &recipe.materials {
    let mut mat = Material {
      name: m.name.clone(),
      alpha: match m.alpha {
        1 => AlphaMode::Mask,
        2 => AlphaMode::Blend,
        _ => AlphaMode::Opaque,
      },
      blend: blend_mode_from_name(&m.blend),
      cutoff: m.cutoff,
      base_color: Vec4::new(m.base[0], m.base[1], m.base[2], m.base[3]),
      double_sided: m.double_sided,
      translucent: m.translucent,
      ..Default::default()
    };
    if !m.texture.is_empty() && m.src < 0 {
      let t = own(&m.texture).map_err(|e| format!("{}: {e}", recipe.file))?;
      out.textures.push(t);
      mat.texture = out.textures.len() as i32 - 1;
    } else if !m.texture.is_empty() && m.src >= 0 && (m.src as usize) < srcs.len() {
      let lvl = &srcs[m.src as usize];
      let plain = plain_name(&m.texture);
      let t = lvl
        .textures
        .get(&m.texture)
        .or_else(|| lvl.textures.get(plain))
        .copied();
      match t {
        Some(t) => {
          // named <game>-<name> by the prefab, <name> by the level
          let prefix = GAME_PREFIXES
            .into_iter()
            .find(|p| m.texture.starts_with(p) && !lvl.textures.contains_key(&m.texture))
            .unwrap_or("");
          if m.rename.is_empty() {
            mat.texture = copier.texture(&mut out, m.src as usize, lvl, t as i32, prefix);
          } else {
            let mut tex = lvl.scene.textures[t].clone();
            tex.name = m.rename.clone();
            out.textures.push(tex);
            mat.texture = out.textures.len() as i32 - 1;
          }
        }
        None => {
          return Err(format!(
            "{}: the texture {} is not in {}/{}",
            recipe.file,
            m.texture,
            recipe.sources[m.src as usize][0],
            recipe.sources[m.src as usize][1]
          ));
        }
      }
    }
    out.materials.push(mat);
    own_mats.push(out.materials.len() as i32 - 1);
  }
  // the meshes made once, shared by the copies of a piece done alike
  let mut made: HashMap<String, (Arc<Mesh>, Option<Arc<TodColors>>)> = HashMap::new();
  let mut ids: Vec<u32> = Vec::new();
  let mut roots = Vec::new();
  for (i, rn) in recipe.nodes.iter().enumerate() {
    let mut n = Node {
      name: rn.name.clone(),
      kind: kind_from_name(&rn.kind, crate::scene::NodeKind::Group),
      local: crate::math::Transform::from_matrix(&Mat4 { m: rn.matrix }),
      extras: if rn.extras.is_null() {
        json!({})
      } else {
        rn.extras.clone()
      },
      visible: rn.visible,
      ..Default::default()
    };
    if rn.parent >= 0 {
      n.parent = *ids
        .get(rn.parent as usize)
        .ok_or_else(|| format!("{}: node {i} comes before its parent", recipe.file))?;
    }
    if let Some(p) = &rn.piece {
      let lvl = srcs
        .get(p.src)
        .ok_or_else(|| format!("{}: piece {} of no source", recipe.file, rn.name))?
        .clone();
      let key = serde_json::to_string(p).unwrap_or_default();
      let (mesh, tod) = if let Some(m) = made.get(&key) {
        m.clone()
      } else {
        let si = *lvl
          .by_name
          .get(&p.node)
          .and_then(|v| v.get(p.nth as usize))
          .ok_or_else(|| {
            format!(
              "{}: {} has no node {} (another version of the game, or of its extraction?)",
              recipe.file, recipe.sources[p.src][1], p.node
            )
          })?;
        let sn = &lvl.scene.nodes[si];
        let sm = sn
          .mesh
          .as_ref()
          .ok_or_else(|| format!("{}: {} has no mesh", recipe.file, p.node))?;
        let tod_node = if let Some(l) = &p.light {
          Some(Arc::new(tod_of_r(l)))
        } else if p.tod.is_empty() {
          None
        } else {
          lvl
            .by_name
            .get(&p.tod)
            .and_then(|v| v.get(p.tod_nth as usize))
            .and_then(|&k| lvl.scene.nodes[k].tod.clone())
        };
        // a piece's lighting made for the prefab is its own vertex for vertex: not cut again
        let (mut m, mut t) = piece_mesh(
          sm,
          if p.light.is_some() {
            None
          } else {
            tod_node.as_deref()
          },
          p,
        );
        if p.light.is_some() {
          t = tod_node.map(|x| (*x).clone());
        }
        let swaps = swaps_of(&p.tex, &srcs, recipe, &rn.name)?;
        let swap_key = serde_json::to_string(&p.tex).unwrap_or_default();
        for prim in m.prims.iter_mut() {
          prim.material = copier.material(
            &mut out,
            p.src,
            &lvl,
            prim.material,
            game_prefix(p.jak1, p.jak2),
            &swaps,
            &swap_key,
          );
        }
        let e = (Arc::new(m), t.map(Arc::new));
        made.insert(key, e.clone());
        e
      };
      n.mesh = Some(mesh);
      n.tod = tod;
    } else if let Some(prims) = &rn.mesh {
      let mut m = Mesh::new();
      m.name = rn.name.clone();
      for rp in prims {
        let v3 = |a: &[f32]| -> Vec<Vec3> {
          a.chunks_exact(3)
            .map(|c| Vec3::new(c[0], c[1], c[2]))
            .collect()
        };
        let mut p = Primitive {
          pos: v3(&rp.pos),
          nrm: v3(&rp.nrm),
          uv: rp
            .uv
            .chunks_exact(2)
            .map(|c| Vec2::new(c[0], c[1]))
            .collect(),
          col: rp
            .col
            .chunks_exact(4)
            .map(|c| Vec4::new(c[0], c[1], c[2], c[3]))
            .collect(),
          idx: rp.idx.clone(),
          material: if rp.material >= 0 {
            *own_mats.get(rp.material as usize).unwrap_or(&-1)
          } else {
            -1
          },
          tri_pat: rp.pat.clone(),
          ..Default::default()
        };
        if p.nrm.len() != p.pos.len() {
          p.compute_normals();
        }
        m.prims.push(p);
      }
      n.mesh = Some(Arc::new(m));
      n.tod = rn.light.as_ref().map(|l| Arc::new(tod_of_r(l)));
    }
    // the level meshes moved and turned into it
    if !rn.parts.is_empty() {
      let mut m = n.mesh.as_deref().cloned().unwrap_or_else(|| {
        let mut m = Mesh::new();
        m.name = rn.name.clone();
        m
      });
      for part in &rn.parts {
        let lvl = srcs
          .get(part.src)
          .ok_or_else(|| format!("{}: a part of {} from no source", recipe.file, rn.name))?
          .clone();
        let si = *lvl
          .by_name
          .get(&part.node)
          .and_then(|v| v.get(part.nth as usize))
          .ok_or_else(|| {
            format!(
              "{}: {} has no node {}",
              recipe.file, recipe.sources[part.src][1], part.node
            )
          })?;
        let sm = lvl.scene.nodes[si]
          .mesh
          .clone()
          .ok_or_else(|| format!("{}: {} has no mesh", recipe.file, part.node))?;
        let w = Mat4 { m: part.matrix };
        let keep: Option<HashSet<u32>> =
          (!part.keep.is_empty()).then(|| part.keep.iter().copied().collect());
        let swaps = swaps_of(&part.tex, &srcs, recipe, &rn.name)?;
        let swap_key = serde_json::to_string(&part.tex).unwrap_or_default();
        let mut t0 = 0u32;
        for sp in &sm.prims {
          let mut p = sp.clone();
          let count = p.idx.len() as u32 / 3;
          if let Some(k) = &keep {
            p.idx = p
              .idx
              .chunks_exact(3)
              .enumerate()
              .filter(|(j, _)| k.contains(&(t0 + *j as u32)))
              .flat_map(|(_, c)| c.to_vec())
              .collect();
          }
          t0 += count;
          if p.idx.is_empty() {
            continue;
          }
          let o = w.point(Vec3::default());
          for v in p.pos.iter_mut() {
            *v = w.point(*v);
          }
          for v in p.nrm.iter_mut() {
            *v = normalize(w.point(*v) - o);
          }
          p.tri_pat.clear();
          p.material = if part.material >= 0 {
            *own_mats.get(part.material as usize).unwrap_or(&-1)
          } else {
            let tname = lvl
              .scene
              .materials
              .get(sp.material.max(0) as usize)
              .and_then(|x| {
                lvl
                  .scene
                  .textures
                  .get(x.texture.max(0) as usize)
                  .filter(|_| x.texture >= 0)
              })
              .map(|t| plain_name(&t.name).to_string())
              .unwrap_or_default();
            let prefix = if part.plain.contains(&tname) {
              ""
            } else {
              game_prefix(part.jak1, part.jak2)
            };
            copier.material(
              &mut out,
              part.src,
              &lvl,
              sp.material,
              prefix,
              &swaps,
              &swap_key,
            )
          };
          m.prims.push(p);
        }
      }
      n.mesh = Some(Arc::new(m));
      // their lighting after the element's own
      if let Some(t) = &n.tod {
        let mut t2 = (**t).clone();
        for part in &rn.parts {
          t2.index.extend(part.light.iter().cloned());
        }
        n.tod = Some(Arc::new(t2));
      }
    }
    let id = out.add(n);
    ids.push(id);
    if rn.parent < 0 {
      roots.push(id);
    }
  }
  // the collision's boxes and copies, in the material of its own triangles
  for (i, rn) in recipe.nodes.iter().enumerate() {
    if rn.boxes.is_empty() && rn.copies.is_empty() {
      continue;
    }
    let tris = collision_refs(&out, rn, i)?;
    let mut m = out.nodes[i]
      .mesh
      .as_deref()
      .cloned()
      .unwrap_or_else(Mesh::new);
    let mut p = Primitive {
      material: m.prims.first().map(|q| q.material).unwrap_or(-1),
      ..Default::default()
    };
    for t in tris {
      for v in t {
        p.idx.push(p.pos.len() as u32);
        p.pos.push(v);
      }
    }
    p.compute_normals();
    m.prims.push(p);
    out.nodes[i].mesh = Some(Arc::new(m));
  }
  Ok((out, roots))
}

/// the pictures a piece or a part swaps, found in their levels
type Swap = (String, usize, Arc<Level>, i32, String);
fn swaps_of(
  tex: &[RTex],
  srcs: &[Arc<Level>],
  recipe: &Recipe,
  name: &str,
) -> Result<Vec<Swap>, String> {
  let mut swaps = Vec::new();
  for x in tex {
    let sl = srcs
      .get(x.src)
      .ok_or_else(|| format!("{}: a picture of {name} from no source", recipe.file))?
      .clone();
    let ti = sl
      .textures
      .get(&x.to)
      .or_else(|| {
        GAME_PREFIXES
          .iter()
          .find_map(|p| sl.textures.get(&game_name(p, &x.to)))
      })
      .copied()
      .ok_or_else(|| {
        format!(
          "{}: {} has no picture {}",
          recipe.file, recipe.sources[x.src][1], x.to
        )
      })?;
    swaps.push((x.from.clone(), x.src, sl, ti as i32, x.rename.clone()));
  }
  Ok(swaps)
}

/// Writes the asset extras of a .glb (`asset.extras`) as `extras`
pub fn set_asset_extras(path: &Path, extras: &Value) -> Result<(), String> {
  let data = std::fs::read(path).map_err(|e| e.to_string())?;
  if data.len() < 20 {
    return Err(format!("{}: not a .glb", path.display()));
  }
  let jl = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
  let mut j: Value = serde_json::from_slice(&data[20..20 + jl]).map_err(|e| e.to_string())?;
  j["asset"]["extras"] = extras.clone();
  let mut js = serde_json::to_vec(&j).map_err(|e| e.to_string())?;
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
  std::fs::write(path, out).map_err(|e| e.to_string())
}

/// The prefab of `recipe` written at `path`, its asset extras its recipe's with the recipe's mark
/// (`jle_recipe`: the recipe's hash, so that a newer recipe makes it again)
/// (`textures`: the project's folder of the textures made for its prefabs)
pub fn bake(
  recipe: &Recipe,
  levels: &mut Levels,
  path: &Path,
  textures: &Path,
) -> Result<(), String> {
  let (scene, roots) = bake_scene(recipe, levels, &mut |name| read_texture(textures, name))?;
  if let Some(d) = path.parent() {
    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
  }
  let tmp = path.with_extension("glb.tmp");
  export_glb(
    &scene,
    &tmp,
    &ExportOptions {
      mode: ExportMode::Prefab,
      only: roots,
      pivot: Mat4::default(),
      ..Default::default()
    },
  )?;
  let mut asset = if recipe.asset.is_object() {
    recipe.asset.clone()
  } else {
    json!({})
  };
  asset["jle_recipe"] = json!(recipe_hash(recipe));
  set_asset_extras(&tmp, &asset)?;
  std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// a short hash of a recipe's text (FNV-1a)
pub fn recipe_hash(recipe: &Recipe) -> String {
  let text = recipe.to_text();
  let mut h: u64 = 0xcbf29ce484222325;
  for b in text.bytes() {
    h ^= b as u64;
    h = h.wrapping_mul(0x100000001b3);
  }
  format!("{h:016x}")
}

// ------------------------------------------------------------------------------------------------
// decompose: a prefab .glb told as a recipe
// ------------------------------------------------------------------------------------------------

/// What `decompose` found, for its report
#[derive(Debug, Default, Clone)]
pub struct DecomposeReport {
  pub pieces: usize,
  pub own: usize,
  /// elements named as a piece of the game whose triangles are not the game's: kept as the
  /// prefab's own, to be looked at (a piece changed by hand would carry the game's data)
  pub suspects: Vec<String>,
  /// pieces whose colors no rule tells: their colors listed in the recipe
  pub colors_kept: Vec<String>,
  pub notes: Vec<String>,
  /// the textures made for the editor's prefabs it uses, to be the project's files
  pub textures: Vec<Texture>,
  /// the collision's triangles: by reference (boxes and copies), its own
  pub collision_refs: usize,
  pub collision_own: usize,
}

/// Hints for `decompose`: the levels to look into first (a recipe set's pieces, the prefab's own
/// level), in order
#[derive(Debug, Default, Clone)]
pub struct Hints {
  pub levels: Vec<[String; 2]>,
  /// for a piece name, the levels its recipe takes it from
  pub piece_levels: HashMap<String, Vec<[String; 2]>>,
  /// for a piece name, the source node whose lighting a recipe gave it (src_at)
  pub tod_of: HashMap<String, String>,
  /// for a texture name, the levels that have it
  pub texture_levels: HashMap<String, Vec<[String; 2]>>,
}

struct Sources {
  list: Vec<[String; 2]>,
}

impl Sources {
  fn index(&mut self, s: &[String; 2]) -> usize {
    if let Some(i) = self.list.iter().position(|x| x == s) {
      return i;
    }
    self.list.push(s.clone());
    self.list.len() - 1
  }
}

fn mat_alpha(a: AlphaMode) -> u8 {
  match a {
    AlphaMode::Opaque => 0,
    AlphaMode::Mask => 1,
    AlphaMode::Blend => 2,
  }
}

fn r4(v: &[f32]) -> Vec<f32> {
  v.iter().map(|x| round(*x, 4)).collect()
}

/// The recipe of the prefab at `path` (`file`: its path under prefabricated/), from the levels of
/// `levels`. An element named as a piece of the game but not made of its triangles is kept as the
/// prefab's own and named in `report.suspects`: the caller decides (it may hold the game's data)
pub fn decompose(
  path: &Path,
  file: &str,
  levels: &mut Levels,
  hints: &Hints,
  report: &mut DecomposeReport,
) -> Result<Recipe, String> {
  let mut scene = Scene::new();
  let res = import_gltf(&mut scene, path, &ImportOptions::default())?;
  let mut asset = res.asset_extras.clone();
  if let Some(o) = asset.as_object_mut() {
    o.remove("jle_recipe");
  }
  // the levels to look into: the hints', the prefab's own, those its elements say they come from
  let mut look: Vec<[String; 2]> = hints.levels.clone();
  let meta = asset.get("jle_prefab").cloned().unwrap_or(Value::Null);
  let mg = meta
    .get("game")
    .and_then(|v| v.as_str())
    .unwrap_or("")
    .to_string();
  let ml = meta
    .get("level")
    .and_then(|v| v.as_str())
    .unwrap_or("")
    .to_string();
  if !mg.is_empty() && !ml.is_empty() {
    look.push([mg.clone(), ml.clone()]);
  }
  for n in &scene.nodes {
    if let Some(imp) = n.extras.get("og_import") {
      let g = imp.get("game").and_then(|v| v.as_str()).unwrap_or("");
      let l = imp.get("level").and_then(|v| v.as_str()).unwrap_or("");
      if !g.is_empty() && !l.is_empty() {
        look.push([g.to_string(), l.to_string()]);
      }
    }
  }
  let mut seen = HashSet::new();
  look.retain(|s| seen.insert(s.clone()));
  look.retain(|s| levels.has(&s[0], &s[1]));

  let mut sources = Sources { list: Vec::new() };
  let mut materials: Vec<RMaterial> = Vec::new();
  let mut nodes: Vec<RNode> = Vec::new();
  let mut index_of: HashMap<u32, i32> = HashMap::new();
  // the triangle indices of the level meshes, made once
  let mut tri_cache: HashMap<usize, Arc<TriIndex>> = HashMap::new();
  // the collision nodes: (index in `nodes`, in the scene), made after the drawn elements
  let mut deferred: Vec<(usize, usize)> = Vec::new();

  // parents before children, as the scene has them
  let order = topo_order(&scene);
  for &ni in &order {
    let n = &scene.nodes[ni];
    let parent = if n.parent == 0 {
      -1
    } else {
      *index_of.get(&n.parent).unwrap_or(&-1)
    };
    let mut extras = n.extras.clone();
    if let Some(o) = extras.as_object_mut() {
      o.remove("og_tod");
    }
    let mut rn = RNode {
      name: n.name.clone(),
      parent,
      kind: kind_name(n.kind).to_string(),
      matrix: n.local.matrix().m,
      extras,
      visible: n.visible,
      piece: None,
      mesh: None,
      light: None,
      ..Default::default()
    };
    if n.mesh.is_some() && is_collision(n) {
      // its boxes and copies of the drawn elements' triangles, once they are known (below)
      deferred.push((nodes.len(), ni));
      report.own += 1;
    } else if let Some(mesh) = &n.mesh {
      let found = match find_piece(
        n,
        mesh,
        &scene,
        levels,
        &look,
        hints,
        &mut tri_cache,
        &mut sources,
      ) {
        Err(e) if e.ends_with(": SUSPECT") => {
          report.suspects.push(n.name.clone());
          None
        }
        r => r?,
      };
      match found {
        Some(p) => {
          if p.colors == "list" {
            report.colors_kept.push(n.name.clone());
          }
          rn.piece = Some(p);
          report.pieces += 1;
        }
        None => {
          // the prefab's own: a roof, collision, a modelled part (a shape named as a piece of the
          // game but of other triangles, an old editor's "floor"); one of the game's shapes moved
          // or changed is a suspect (above)
          // the game's meshes joined into it, moved and turned: by reference
          let tris = tris_of(mesh);
          let ptex = tri_textures(&scene, mesh);
          let mut used = vec![false; tris.len()];
          let order = part_levels(n, &scene, mesh, &look, hints);
          // Jak II's or Jak 1's materials renamed <game>-<name> by the prefab
          let prefix = GAME_PREFIXES
            .into_iter()
            .find(|g| {
              mesh.prims.iter().any(|q| {
                scene
                  .materials
                  .get(q.material.max(0) as usize)
                  .is_some_and(|m| {
                    m.name.starts_with(g)
                      || scene
                        .textures
                        .get(m.texture.max(0) as usize)
                        .is_some_and(|t| m.texture >= 0 && t.name.starts_with(g))
                  })
              })
            })
            .unwrap_or("");
          // the pictures' names as the prefab has them (jak2-, jak1- kept)
          let raw: Vec<String> = mesh
            .prims
            .iter()
            .flat_map(|q| {
              let name = scene
                .materials
                .get(q.material.max(0) as usize)
                .filter(|_| q.material >= 0)
                .and_then(|m| {
                  scene
                    .textures
                    .get(m.texture.max(0) as usize)
                    .filter(|_| m.texture >= 0)
                })
                .map(|t| t.name.clone())
                .unwrap_or_default();
              std::iter::repeat_n(name, q.tri_count())
            })
            .collect();
          rn.parts = find_parts(
            &tris,
            Some(&ptex),
            Some(&raw),
            &mut used,
            levels,
            &order,
            &mut sources,
            -1,
            prefix,
          )?;
          // the swapped pictures: the prefab's, found in the levels by name or pixels
          for part in rn.parts.iter_mut() {
            for x in part.tex.iter_mut() {
              let pt = scene
                .textures
                .iter()
                .find(|t| plain_name(&t.name) == x.to)
                .cloned()
                .ok_or_else(|| format!("{}: no picture {}", n.name, x.to))?;
              let mut look2 = vec![sources.list[part.src].clone()];
              look2.extend(order.iter().cloned());
              let (src, name) = find_texture(&pt, levels, &look2, hints, &mut sources)?
                .ok_or_else(|| format!("{}: the picture {} is in no level", n.name, pt.name))?;
              if name != x.to {
                x.rename = pt.name.clone();
              }
              x.to = name;
              x.src = src;
            }
          }
          // their lighting, when the element's is its own: each vertex's, found by its place
          if let Some(t) = n
            .tod
            .as_deref()
            .filter(|t| t.palette.as_ref().is_some_and(|p| p.local))
          {
            let mut at: HashMap<[i32; 3], u16> = HashMap::new();
            for (pi, q) in mesh.prims.iter().enumerate() {
              for (vi, v) in q.pos.iter().enumerate() {
                let k = [
                  (v.x * 1000.0).round() as i32,
                  (v.y * 1000.0).round() as i32,
                  (v.z * 1000.0).round() as i32,
                ];
                at.insert(
                  k,
                  t.index
                    .get(pi)
                    .and_then(|x| x.get(vi))
                    .copied()
                    .unwrap_or(0),
                );
              }
            }
            for part in rn.parts.iter_mut() {
              let s = &sources.list[part.src];
              let lvl = levels.get(&s[0], &s[1])?;
              let si = lvl
                .by_name
                .get(&part.node)
                .and_then(|v| v.get(part.nth as usize))
                .copied()
                .unwrap_or(0);
              let Some(sm) = lvl.scene.nodes[si].mesh.as_ref() else {
                continue;
              };
              let w = Mat4 { m: part.matrix };
              let keep: Option<HashSet<u32>> =
                (!part.keep.is_empty()).then(|| part.keep.iter().copied().collect());
              let mut t0 = 0u32;
              for sp in &sm.prims {
                let count = sp.idx.len() as u32 / 3;
                let any = (0..count).any(|j| keep.as_ref().is_none_or(|k| k.contains(&(t0 + j))));
                t0 += count;
                if !any {
                  continue;
                }
                part.light.push(
                  sp.pos
                    .iter()
                    .map(|v| {
                      let v = w.point(*v);
                      let k = [
                        (v.x * 1000.0).round() as i32,
                        (v.y * 1000.0).round() as i32,
                        (v.z * 1000.0).round() as i32,
                      ];
                      at.get(&k).copied().unwrap_or(0)
                    })
                    .collect(),
                );
              }
            }
          }
          rn.mesh = Some(own_prims(
            &mesh_without(mesh, &used),
            &scene,
            levels,
            &look,
            hints,
            &mut sources,
            &mut materials,
            &mut report.textures,
          )?);
          if let Some(t) = &n.tod {
            rn.light = rtod_of(t);
            if rn.light.is_none() {
              report.notes.push(format!(
                "{}: the level's lighting of an element of the prefab's own, left out",
                n.name
              ));
            }
          }
          report.own += 1;
        }
      }
    }
    index_of.insert(n.id, nodes.len() as i32);
    nodes.push(rn);
  }
  let mut recipe = Recipe {
    format: FORMAT,
    file: file.replace('\\', "/"),
    asset,
    sources: sources.list,
    materials,
    nodes,
  };
  if !deferred.is_empty() {
    collision_of(&mut recipe, &deferred, &scene, levels, &look, hints, report)?;
  }
  Ok(recipe)
}

/// The prefab's collision told by reference: the boxes the Blender add-on gave its drawn elements
/// and the copies of their triangles (the game's, as the recipe bakes them), its own triangles for
/// the rest (boxes of no element's bounds, shapes made for it)
fn collision_of(
  recipe: &mut Recipe,
  deferred: &[(usize, usize)],
  scene: &Scene,
  levels: &mut Levels,
  look: &[[String; 2]],
  hints: &Hints,
  report: &mut DecomposeReport,
) -> Result<(), String> {
  // the drawn elements as the recipe bakes them (their triangles in the bake's order)
  let own_tex = report.textures.clone();
  let (baked, _) = bake_scene(recipe, levels, &mut |name| {
    own_tex
      .iter()
      .find(|t| t.name == name)
      .cloned()
      .ok_or_else(|| format!("no texture {name}"))
  })?;
  let drawn: Vec<usize> = (0..recipe.nodes.len())
    .filter(|&i| baked.nodes[i].mesh.is_some() && !deferred.iter().any(|d| d.0 == i))
    .collect();
  let mut sources = Sources {
    list: std::mem::take(&mut recipe.sources),
  };
  for &(rc, nc) in deferred {
    let mesh = scene.nodes[nc].mesh.as_ref().unwrap();
    let ctris = tris_of(mesh);
    let index = TriIndex::new(ctris.clone());
    let mut used = vec![false; ctris.len()];
    let inv = baked.world(&baked.nodes[rc]).inverse();
    let mut boxes = Vec::new();
    for &d in &drawn {
      let w = inv * baked.world(&baked.nodes[d]);
      let Some(bt) = box_tris(baked.nodes[d].mesh.as_deref().unwrap(), &w) else {
        continue;
      };
      let mut hit: Vec<usize> = Vec::new();
      for t in &bt {
        match index.find(t, Vec3::default(), TOL, &used) {
          Some(i) if !hit.contains(&i) => hit.push(i),
          _ => break,
        }
      }
      if hit.len() == 12 {
        for i in hit {
          used[i] = true;
        }
        boxes.push(d);
      }
    }
    let mut copies = Vec::new();
    for &d in &drawn {
      let w = inv * baked.world(&baked.nodes[d]);
      let mut tris = Vec::new();
      for (k, t) in tris_of(baked.nodes[d].mesh.as_deref().unwrap())
        .iter()
        .enumerate()
      {
        if let Some(i) = index.find(&t.map(|v| w.point(v)), Vec3::default(), TOL, &used) {
          used[i] = true;
          tris.push(k as u32);
        }
      }
      if !tris.is_empty() {
        copies.push(RCopy { node: d, tris });
      }
    }
    // the levels' meshes moved into it (a level's collision copied), in its own material
    let mut probe = (**mesh).clone();
    for p in probe.prims.iter_mut() {
      p.idx.clear();
    }
    let probe = own_prims(
      &probe,
      scene,
      levels,
      look,
      hints,
      &mut sources,
      &mut recipe.materials,
      &mut report.textures,
    )?;
    let material = probe.first().map(|p| p.material).unwrap_or(-1);
    let mut order: Vec<[String; 2]> = sources.list.clone();
    for s in look {
      if !order.contains(s) {
        order.push(s.clone());
      }
    }
    let parts = find_parts(
      &ctris,
      None,
      None,
      &mut used,
      levels,
      &order,
      &mut sources,
      material,
      "",
    )?;
    // the rest, its own: positions only (a collision's normals are its faces'), each once
    let mut rest = (**mesh).clone();
    let mut t0 = 0;
    for p in rest.prims.iter_mut() {
      let count = p.idx.len() / 3;
      let mut pos: Vec<Vec3> = Vec::new();
      let mut at: HashMap<[u32; 3], u32> = HashMap::new();
      let mut idx = Vec::new();
      for (k, c) in p.idx.chunks_exact(3).enumerate() {
        if used[t0 + k] {
          continue;
        }
        for &v in c {
          let q = p.pos[v as usize];
          let i = *at
            .entry([q.x.to_bits(), q.y.to_bits(), q.z.to_bits()])
            .or_insert_with(|| {
              pos.push(q);
              pos.len() as u32 - 1
            });
          idx.push(i);
        }
      }
      t0 += count;
      *p = Primitive {
        pos,
        idx,
        material: p.material,
        ..Default::default()
      };
    }
    report.collision_refs += used.iter().filter(|u| **u).count();
    report.collision_own += used.iter().filter(|u| !**u).count();
    let prims = own_prims(
      &rest,
      scene,
      levels,
      look,
      hints,
      &mut sources,
      &mut recipe.materials,
      &mut report.textures,
    )?;
    let rn = &mut recipe.nodes[rc];
    rn.mesh = Some(prims);
    rn.boxes = boxes;
    rn.copies = copies;
    rn.parts = parts;
  }
  recipe.sources = sources.list;
  Ok(())
}

fn topo_order(scene: &Scene) -> Vec<usize> {
  let pos: HashMap<u32, usize> = scene
    .nodes
    .iter()
    .enumerate()
    .map(|(i, n)| (n.id, i))
    .collect();
  let mut done = vec![false; scene.nodes.len()];
  let mut out = Vec::new();
  fn visit(
    i: usize,
    scene: &Scene,
    pos: &HashMap<u32, usize>,
    done: &mut Vec<bool>,
    out: &mut Vec<usize>,
  ) {
    if done[i] {
      return;
    }
    done[i] = true;
    let p = scene.nodes[i].parent;
    if p != 0
      && let Some(&pi) = pos.get(&p)
    {
      visit(pi, scene, pos, done, out);
    }
    out.push(i);
  }
  for i in 0..scene.nodes.len() {
    visit(i, scene, &pos, &mut done, &mut out);
  }
  out
}

/// The names a prefab's element may go by in the levels: its own, its piece's, its loose one, and
/// the same without an old editor's extra number ("...mb-30-3")
fn name_keys(name: &str) -> Vec<String> {
  let mut keys = vec![base_name(name), loose_name(name)];
  let w = without_copy_suffix(name);
  // an actor's model placed as decor: "jak2-water-anim-..." for its file's "water-anim-...-lod0"
  let plain = w.strip_prefix("jak2-").unwrap_or(w);
  keys.push(format!("{plain}-lod0"));
  // the same without an old editor's extra numbers, one after the other ("...mb-57-2-2")
  let mut w = w;
  while let Some(p) = w.rfind('-')
    && p + 1 < w.len()
    && w[p + 1..].bytes().all(|c| c.is_ascii_digit())
  {
    w = &w[..p];
    keys.push(base_name(w));
    keys.push(loose_name(w));
  }
  keys.dedup();
  keys
}

/// The levels' nodes a prefab's element may copy: those of its name, then those of its piece and
/// loose names
fn candidates(name: &str, lvl: &Level) -> Vec<usize> {
  let mut out = Vec::new();
  let exact = without_copy_suffix(name);
  for &i in lvl.by_name.get(exact).into_iter().flatten() {
    if lvl.scene.nodes[i].mesh.is_some() {
      out.push(i);
    }
  }
  for k in name_keys(name) {
    for map in [&lvl.by_base, &lvl.by_loose] {
      for &i in map.get(&k).into_iter().flatten() {
        if !out.contains(&i) {
          out.push(i);
        }
      }
    }
  }
  out
}

/// each triangle's picture name (Jak II's "jak2-", Jak 1's "jak1-" left out), "" for none
fn tri_textures(sc: &Scene, mesh: &Mesh) -> Vec<String> {
  let mut out = Vec::new();
  for q in &mesh.prims {
    let name = sc
      .materials
      .get(q.material.max(0) as usize)
      .filter(|_| q.material >= 0)
      .and_then(|m| {
        sc.textures
          .get(m.texture.max(0) as usize)
          .filter(|_| m.texture >= 0)
      })
      .map(|t| plain_name(&t.name).to_string())
      .unwrap_or_default();
    for _ in 0..q.tri_count() {
      out.push(name.clone());
    }
  }
  out
}

#[allow(clippy::too_many_arguments)]
fn find_piece(
  n: &Node,
  mesh: &Mesh,
  scene: &Scene,
  levels: &mut Levels,
  look: &[[String; 2]],
  hints: &Hints,
  tri_cache: &mut HashMap<usize, Arc<TriIndex>>,
  sources: &mut Sources,
) -> Result<Option<RPiece>, String> {
  let prefab_tris = tris_of(mesh);
  if prefab_tris.is_empty() {
    return Ok(None);
  }
  let debug = std::env::var("RECIPE_DEBUG").is_ok_and(|d| !d.is_empty() && n.name.contains(&d));
  // the levels for this piece: the prefab's own first (its level, the levels its elements say they
  // come from: a level's instance names are found again in its neighbor, with other colors), then
  // those the recipes and the library take this piece from
  let mut order: Vec<[String; 2]> = look.to_vec();
  for k in name_keys(&n.name) {
    for s in hints.piece_levels.get(&k).into_iter().flatten() {
      if !order.contains(s) && levels.has(&s[0], &s[1]) {
        order.push(s.clone());
      }
    }
  }
  if debug {
    eprintln!(
      "{}: {} triangles, levels {:?}",
      n.name,
      prefab_tris.len(),
      order
    );
  }
  let ptex = tri_textures(scene, mesh);
  // the best found: fewest pictures swapped
  let mut best: Option<(usize, RPiece)> = None;
  let mut shapes_seen = 0usize;
  'levels: for s in &order {
    let lvl = levels.get(&s[0], &s[1])?;
    let mut tried: HashSet<usize> = HashSet::new();
    for ci in candidates(&n.name, &lvl) {
      let cm = lvl.scene.nodes[ci].mesh.as_ref().unwrap();
      let key = Arc::as_ptr(cm) as usize;
      if !tried.insert(key) {
        continue;
      }
      let idx = tri_cache
        .entry(key)
        .or_insert_with(|| Arc::new(TriIndex::new(tris_of(cm))))
        .clone();
      let mut m = match_tris(&prefab_tris, &idx, Vec3::default());
      // a piece placed by the editor sits on its bottom center, a tfrag chunk around its center
      if m.found < m.prefab.min(m.source) {
        let mut facing = same_facing(&prefab_tris, &idx.tris, &m);
        for off in vote_offset(&prefab_tris, &idx.tris) {
          let m2 = match_tris(&prefab_tris, &idx, off);
          let f2 = same_facing(&prefab_tris, &idx.tris, &m2);
          if (m2.found, f2) > (m.found, facing) {
            m = m2;
            facing = f2;
          }
        }
      }
      if debug {
        eprintln!(
          "  {} vs {}/{} {}: found {} of {} (level mesh {}), offset {:?}",
          n.name, s[0], s[1], lvl.scene.nodes[ci].name, m.found, m.prefab, m.source, m.offset
        );
        let bounds = |t: &[Tri]| {
          let mut lo = [f32::MAX; 3];
          let mut hi = [f32::MIN; 3];
          for v in t.iter().flatten() {
            for (k, x) in [v.x, v.y, v.z].into_iter().enumerate() {
              lo[k] = lo[k].min(x);
              hi[k] = hi[k].max(x);
            }
          }
          (lo, hi)
        };
        eprintln!(
          "    bounds {:?} / {:?}",
          bounds(&prefab_tris),
          bounds(&idx.tris)
        );
      }
      shapes_seen = shapes_seen
        .max(m.found)
        .max(shape_overlap(&prefab_tris, &idx.tris));
      let all_prefab = m.found == m.prefab;
      let all_source = m.found == m.source;
      let piece_kind = if all_prefab && all_source {
        "exact"
      } else if all_prefab && m.prefab < m.source {
        "crop"
      } else if all_source && m.prefab > m.source {
        "solidify"
      } else {
        continue;
      };
      // the pictures, triangle by triangle: the level's, or others swapped for them
      let stex = tri_textures(&lvl.scene, cm);
      let mut swap: BTreeMap<String, String> = BTreeMap::new();
      let mut clash = false;
      for (ti, of) in m.of.iter().enumerate() {
        let Some(si) = of else { continue };
        let (a, b) = (&stex[*si], &ptex[ti]);
        if a != b {
          match swap.get(a) {
            Some(x) if x != b => clash = true,
            _ => {
              swap.insert(a.clone(), b.clone());
            }
          }
        }
      }
      if clash {
        continue;
      }
      // where each swapped picture is: this level, the prefab's, the library's
      let mut tex = Vec::new();
      let mut missing = false;
      for (from, to) in &swap {
        // the prefab's picture of that name (its pixels, to find it under another name)
        let pt = mesh
          .prims
          .iter()
          .filter_map(|q| {
            scene
              .materials
              .get(q.material.max(0) as usize)
              .filter(|_| q.material >= 0)
          })
          .filter_map(|x| {
            scene
              .textures
              .get(x.texture.max(0) as usize)
              .filter(|_| x.texture >= 0)
          })
          .find(|t| plain_name(&t.name) == to.as_str())
          .cloned();
        let mut look2: Vec<[String; 2]> = vec![s.clone()];
        look2.extend(look.iter().cloned());
        let at = match &pt {
          Some(t) => find_texture(t, levels, &look2, hints, sources)?,
          None => None,
        };
        match at {
          Some((src, name)) => tex.push(RTex {
            from: from.clone(),
            rename: if name != *to {
              pt.as_ref().map(|t| t.name.clone()).unwrap_or_default()
            } else {
              String::new()
            },
            to: name,
            src,
          }),
          None => missing = true,
        }
      }
      if missing {
        if debug {
          eprintln!("    a swapped picture is in no level: {swap:?}");
        }
        continue;
      }
      let src = sources.index(s);
      let cname = lvl.scene.nodes[ci].name.clone();
      let nth = lvl
        .by_name
        .get(&cname)
        .and_then(|v| v.iter().position(|&x| x == ci))
        .unwrap_or(0) as u32;
      let mut p = RPiece {
        src,
        nth,
        node: cname,
        tex,
        // the recipe moves the level's mesh to the prefab's frame
        offset: [-m.offset.x, -m.offset.y, -m.offset.z].map(|v| round(v, 5)),
        ..Default::default()
      };
      if piece_kind == "crop" {
        let kept: Vec<u32> = m.of.iter().filter_map(|x| x.map(|i| i as u32)).collect();
        p.crop = crop_box(&idx.tris, &kept);
        if p.crop.is_none() {
          let mut k = kept.clone();
          k.sort();
          p.keep = k;
        }
      }
      if piece_kind == "solidify" {
        p.solidify = round(thin_thickness(scene, n, cm), 6);
      }
      // the materials: Jak II's renamed jak2-<name>, Jak 1's jak1-<name>?
      let lm: Vec<String> = cm
        .prims
        .iter()
        .filter_map(|q| {
          lvl
            .scene
            .materials
            .get(q.material.max(0) as usize)
            .map(|x| x.name.clone())
        })
        .collect();
      let pm: Vec<String> = mesh
        .prims
        .iter()
        .filter_map(|q| {
          scene
            .materials
            .get(q.material.max(0) as usize)
            .map(|x| x.name.clone())
        })
        .collect();
      let renamed =
        |g: &str| pm.iter().any(|x| x.starts_with(g)) && !lm.iter().any(|x| x.starts_with(g));
      p.jak2 = renamed("jak2-");
      p.jak1 = renamed("jak1-");
      // the colors: kept, neutral, lit, or listed
      let (op, list) = colors_op(
        mesh,
        cm,
        lvl.scene.nodes[ci].tod.as_deref(),
        &m,
        &p,
        &n.name,
      );
      p.colors = op;
      p.col = list;
      // the lighting: made for the prefab (kept), or a level node's
      if let Some(t) = &n.tod {
        if let Some(r) = rtod_of(t) {
          p.light = Some(r);
        } else {
          let (name, k) = tod_source(n, &lvl, ci, hints);
          p.tod = name;
          p.tod_nth = k;
        }
      }
      let cost = p.tex.len();
      if best.as_ref().is_none_or(|(c, _)| cost < *c) {
        best = Some((cost, p));
      }
      if cost == 0 {
        break 'levels;
      }
    }
  }
  if best.is_none() && shapes_seen * 2 >= prefab_tris.len() && !prefab_tris.is_empty() {
    // half its triangles have a level mesh's shapes: the game's geometry, moved or changed
    return Err(format!("{}: SUSPECT", n.name));
  }
  Ok(best.map(|(_, p)| p))
}

/// The move and turn taking triangle `a` onto `b` (same shape, sides of distinct lengths): its
/// corners told apart by the side facing them
fn rigid_from(a: &Tri, b: &Tri) -> Option<[f64; 12]> {
  let order = |t: &Tri| -> [Vec3; 3] {
    // the corner facing the shortest side first
    let mut c = [
      (length(t[1] - t[2]), t[0]),
      (length(t[2] - t[0]), t[1]),
      (length(t[0] - t[1]), t[2]),
    ];
    c.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
    [c[0].1, c[1].1, c[2].1]
  };
  frame_move(&order(a), &order(b))
}

/// the move and turn taking points `a` onto `b` (three each): rotation (row-major 3 x 3) then
/// translation
fn frame_move(a: &[Vec3; 3], b: &[Vec3; 3]) -> Option<[f64; 12]> {
  let f = |p: &[Vec3; 3]| -> Option<[[f64; 3]; 3]> {
    let d = |u: Vec3, v: Vec3| [(u.x - v.x) as f64, (u.y - v.y) as f64, (u.z - v.z) as f64];
    let n = |v: [f64; 3]| {
      let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
      (l > 1e-9).then(|| [v[0] / l, v[1] / l, v[2] / l])
    };
    let c = |a: [f64; 3], b: [f64; 3]| {
      [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
      ]
    };
    let x = n(d(p[1], p[0]))?;
    let z = n(c(d(p[1], p[0]), d(p[2], p[0])))?;
    Some([x, c(z, x), z])
  };
  let (fa, fb) = (f(a)?, f(b)?);
  // R = Fb^T Fa (the frames' axes as rows)
  let mut r = [0.0f64; 12];
  for i in 0..3 {
    for j in 0..3 {
      r[i * 3 + j] = (0..3).map(|k| fb[k][i] * fa[k][j]).sum();
    }
  }
  let pa = [a[0].x as f64, a[0].y as f64, a[0].z as f64];
  for i in 0..3 {
    r[9 + i] = b[0][i] as f64 - (0..3).map(|j| r[i * 3 + j] * pa[j]).sum::<f64>();
  }
  Some(r)
}

fn apply_move(m: &[f64; 12], v: Vec3) -> Vec3 {
  let p = [v.x as f64, v.y as f64, v.z as f64];
  let g = |i: usize| ((0..3).map(|j| m[i * 3 + j] * p[j]).sum::<f64>() + m[9 + i]) as f32;
  Vec3::new(g(0), g(1), g(2))
}

fn move_matrix(m: &[f64; 12]) -> [f32; 16] {
  // column-major
  let mut o = [0.0f32; 16];
  for c in 0..3 {
    for r in 0..3 {
      o[c * 4 + r] = m[r * 3 + c] as f32;
    }
  }
  o[12] = m[9] as f32;
  o[13] = m[10] as f32;
  o[14] = m[11] as f32;
  o[15] = 1.0;
  o
}

/// Level meshes moved and turned in an element's triangles `tris` (pieces joined into one mesh):
/// for each triangle not yet found, of a shape few of the levels' triangles have, the move that
/// takes such a triangle onto it, kept when it takes most of that triangle's mesh onto the element
/// (the pictures the same, `ptex`, when given). `used` marks the triangles found
#[allow(clippy::too_many_arguments)]
fn find_parts(
  tris: &[Tri],
  ptex: Option<&[String]>,
  raw: Option<&[String]>,
  used: &mut [bool],
  levels: &mut Levels,
  order: &[[String; 2]],
  sources: &mut Sources,
  material: i32,
  prefix: &'static str,
) -> Result<Vec<RPart>, String> {
  let index = TriIndex::new(tris.to_vec());
  let mut parts = Vec::new();
  // the largest triangles first: their corners tell the turn best
  let mut seeds: Vec<usize> = (0..tris.len()).collect();
  let area = |t: &Tri| length(cross(t[1] - t[0], t[2] - t[0]));
  seeds.sort_by(|&a, &b| area(&tris[b]).partial_cmp(&area(&tris[a])).unwrap());
  for s in order {
    if used.iter().all(|u| *u) {
      break;
    }
    if !levels.has(&s[0], &s[1]) {
      continue;
    }
    let shapes = levels.shape_index(&s[0], &s[1])?;
    let lvl = levels.get(&s[0], &s[1])?;
    let mut node_tris: HashMap<u32, (Arc<Vec<Tri>>, Arc<Vec<String>>)> = HashMap::new();
    let mut tried: HashSet<(u32, [i64; 3])> = HashSet::new();
    for &ti in &seeds {
      if used[ti] {
        continue;
      }
      let sh = tri_shape(&tris[ti]);
      if sh[0] < 25 || sh[1] - sh[0] < 3 || sh[2] - sh[1] < 3 {
        continue;
      }
      let Some(cands) = shapes.get(&sh) else {
        continue;
      };
      if cands.len() > 24 {
        continue;
      }
      for &(ni, k) in cands {
        let (nt, nx) = node_tris
          .entry(ni)
          .or_insert_with(|| {
            let m = lvl.scene.nodes[ni as usize].mesh.as_ref().unwrap();
            (Arc::new(tris_of(m)), Arc::new(tri_textures(&lvl.scene, m)))
          })
          .clone();
        let Some(mut mv) = rigid_from(&nt[k as usize], &tris[ti]) else {
          continue;
        };
        let key = (
          ni,
          [
            (mv[9] * 100.0) as i64,
            (mv[10] * 100.0) as i64,
            (mv[11] * 100.0) as i64,
          ],
        );
        if !tried.insert(key) {
          continue;
        }
        // the mesh moved: its triangles found in the element's
        let take = |mv: &[f64; 12], used: &[bool]| -> Vec<(u32, usize)> {
          let mut taken = used.to_vec();
          let mut hits = Vec::new();
          let mut left = Vec::new();
          for (j, t) in nt.iter().enumerate() {
            let w = t.map(|v| apply_move(mv, v));
            match index.find(&w, Vec3::default(), TOL, &taken) {
              Some(i) if ptex.is_none_or(|p| p[i] == nx[j]) => {
                taken[i] = true;
                hits.push((j as u32, i));
              }
              _ => left.push((j, w)),
            }
          }
          // the others: a picture swapped (told below)
          for (j, w) in left {
            if let Some(i) = index.find(&w, Vec3::default(), TOL, &taken) {
              taken[i] = true;
              hits.push((j as u32, i));
            }
          }
          hits
        };
        let hits = take(&mv, used);
        if debug_parts() {
          eprintln!(
            "  part? {}/{} {} ({} triangles): {} found",
            s[0],
            s[1],
            lvl.scene.nodes[ni as usize].name,
            nt.len(),
            hits.len()
          );
        }
        if hits.len() < 3 || hits.len() * 2 < nt.len().min(40) {
          continue;
        }
        // the move again from three far apart triangles found (their middles), the whole mesh
        let mids: Vec<(Vec3, Vec3)> = hits
          .iter()
          .map(|&(j, i)| (centroid(&nt[j as usize]), centroid(&tris[i])))
          .collect();
        let a = mids[0];
        let b = *mids
          .iter()
          .max_by(|x, y| length(x.0 - a.0).partial_cmp(&length(y.0 - a.0)).unwrap())
          .unwrap();
        let line = normalize(b.0 - a.0);
        let c = *mids
          .iter()
          .max_by(|x, y| {
            let d = |p: Vec3| length(cross(p - a.0, line));
            d(x.0).partial_cmp(&d(y.0)).unwrap()
          })
          .unwrap();
        if let Some(m2) = frame_move(&[a.0, b.0, c.0], &[a.1, b.1, c.1]) {
          let h2 = take(&m2, used);
          if h2.len() >= hits.len() {
            mv = m2;
          }
        }
        let mut hits = take(&mv, used);
        // each level picture swapped for one other at most: the triangles of a picture swapped for
        // several stay the element's own
        let mut swap: BTreeMap<String, String> = BTreeMap::new();
        let mut clash: HashSet<String> = HashSet::new();
        if let Some(p) = ptex {
          for &(j, i) in &hits {
            let (a, b) = (&nx[j as usize], &p[i]);
            if a != b {
              match swap.get(a) {
                Some(x) if x != b => {
                  clash.insert(a.clone());
                }
                Some(_) => {}
                None => {
                  swap.insert(a.clone(), b.clone());
                }
              }
            }
          }
          if !clash.is_empty() {
            hits.retain(|&(j, _)| !clash.contains(&nx[j as usize]));
            swap.retain(|k, _| !clash.contains(k));
          }
        }
        if hits.len() < 3 {
          continue;
        }
        for &(_, i) in &hits {
          used[i] = true;
        }
        let nth = lvl
          .by_name
          .get(&lvl.scene.nodes[ni as usize].name)
          .and_then(|v| v.iter().position(|&x| x == ni as usize))
          .unwrap_or(0) as u32;
        let mut keep: Vec<u32> = hits.iter().map(|h| h.0).collect();
        keep.sort();
        // Jak II's (Jak 1's) pictures renamed jak2-<name> (jak1-) by the prefab, or some of them
        // kept as they are
        let (mut renamed, mut plain) = (false, Vec::new());
        if let Some(raw) = raw {
          for &(j, i) in &hits {
            if !prefix.is_empty() && raw[i].starts_with(prefix) {
              renamed = true;
            } else if !plain.contains(&nx[j as usize]) {
              plain.push(nx[j as usize].clone());
            }
          }
        }
        plain.sort();
        parts.push(RPart {
          src: sources.index(s),
          node: lvl.scene.nodes[ni as usize].name.clone(),
          nth,
          matrix: move_matrix(&mv),
          keep: if keep.len() == nt.len() {
            Vec::new()
          } else {
            keep
          },
          material,
          jak2: renamed && prefix == "jak2-",
          jak1: renamed && prefix == "jak1-",
          // where the swapped pictures are is told by the caller
          tex: swap
            .into_iter()
            .map(|(from, to)| RTex {
              from,
              to,
              src: usize::MAX,
              rename: String::new(),
            })
            .collect(),
          plain: if renamed { plain } else { Vec::new() },
          light: Vec::new(),
        });
        break;
      }
    }
  }
  Ok(parts)
}

/// RECIPE_PARTS set: find_parts tells what it tries
fn debug_parts() -> bool {
  static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
  *ON.get_or_init(|| std::env::var("RECIPE_PARTS").is_ok())
}

/// the mesh without the triangles `used` marks (tris_of order)
fn mesh_without(mesh: &Mesh, used: &[bool]) -> Mesh {
  let mut m = mesh.clone();
  let mut t0 = 0;
  for p in m.prims.iter_mut() {
    let count = p.idx.len() / 3;
    let idx: Vec<u32> = p
      .idx
      .chunks_exact(3)
      .enumerate()
      .filter(|(k, _)| !used[t0 + k])
      .flat_map(|(_, c)| c.to_vec())
      .collect();
    p.idx = idx;
    t0 += count;
  }
  m
}

/// the levels where an element's parts may come from: the prefab's, its name's, its pictures'
fn part_levels(
  n: &Node,
  scene: &Scene,
  mesh: &Mesh,
  look: &[[String; 2]],
  hints: &Hints,
) -> Vec<[String; 2]> {
  let mut out: Vec<[String; 2]> = look.to_vec();
  let mut add = |v: Option<&Vec<[String; 2]>>| {
    for s in v.into_iter().flatten().take(4) {
      if !out.contains(s) {
        out.push(s.clone());
      }
    }
  };
  for k in name_keys(&n.name) {
    add(hints.piece_levels.get(&k));
  }
  let mut texs: Vec<String> = tri_textures(scene, mesh);
  texs.sort();
  texs.dedup();
  for t in texs.iter().take(8) {
    add(hints.texture_levels.get(t));
  }
  out
}

/// a triangle's shape: the lengths of its sides, to 2 mm, shortest first
fn tri_shape(t: &Tri) -> [i32; 3] {
  let mut e = [
    length(t[1] - t[0]),
    length(t[2] - t[1]),
    length(t[0] - t[2]),
  ];
  e.sort_by(|a, b| a.partial_cmp(b).unwrap());
  [
    (e[0] * 500.0).round() as i32,
    (e[1] * 500.0).round() as i32,
    (e[2] * 500.0).round() as i32,
  ]
}

/// For each element of a recipe told by its own triangles: (its name, its distinctive triangles,
/// how many of those have the shape of a triangle of the recipe's source levels). Distinctive: at
/// least 5 cm on every side, sides of distinct lengths, no right angle, a shape the levels have 24
/// times at most (a box's or a plane's halves, the grid's squares say nothing of the game; a model
/// copied has many other triangles). A high share is
/// the game's geometry carried as the prefab's own (pieces joined into one mesh)
pub fn audit_own(
  recipe: &Recipe,
  levels: &mut Levels,
) -> Result<Vec<(String, usize, usize)>, String> {
  let mut have = Vec::new();
  for s in &recipe.sources {
    have.push(levels.shape_index(&s[0], &s[1])?);
  }
  let mut out = Vec::new();
  for n in &recipe.nodes {
    let Some(prims) = &n.mesh else { continue };
    let (mut big, mut game) = (0, 0);
    for p in prims {
      for t in p.idx.chunks_exact(3) {
        let v = |i: u32| {
          Vec3::new(
            p.pos[i as usize * 3],
            p.pos[i as usize * 3 + 1],
            p.pos[i as usize * 3 + 2],
          )
        };
        let tri = [v(t[0]), v(t[1]), v(t[2])];
        let sh = tri_shape(&tri);
        if sh[0] < 25 || sh[1] - sh[0] < 3 || sh[2] - sh[1] < 3 {
          continue;
        }
        let right = (0..3).any(|k| {
          let (a, b) = (tri[(k + 1) % 3] - tri[k], tri[(k + 2) % 3] - tri[k]);
          dot(a, b).abs() < 0.01 * length(a) * length(b)
        });
        if right {
          continue;
        }
        let seen: usize = have.iter().map(|h| h.get(&sh).map_or(0, |c| c.len())).sum();
        if seen > 24 {
          continue;
        }
        big += 1;
        if seen > 0 {
          game += 1;
        }
      }
    }
    out.push((n.name.clone(), big, game));
  }
  Ok(out)
}

/// how many of `prefab`'s triangles have the shape (the lengths of their sides, to 2 mm) of one of
/// `source`'s: the same geometry anywhere, turned or moved
fn shape_overlap(prefab: &[Tri], source: &[Tri]) -> usize {
  let shape = |t: &Tri| -> [i32; 3] {
    let mut e = [
      length(t[1] - t[0]),
      length(t[2] - t[1]),
      length(t[0] - t[2]),
    ];
    e.sort_by(|a, b| a.partial_cmp(b).unwrap());
    [
      (e[0] * 500.0).round() as i32,
      (e[1] * 500.0).round() as i32,
      (e[2] * 500.0).round() as i32,
    ]
  };
  let have: HashSet<[i32; 3]> = source.iter().map(shape).collect();
  prefab.iter().filter(|t| have.contains(&shape(t))).count()
}

/// the box of the kept triangles' middles, when it keeps exactly them
fn crop_box(tris: &[Tri], kept: &[u32]) -> Option<[[f32; 3]; 2]> {
  let mut lo = [f32::MAX; 3];
  let mut hi = [f32::MIN; 3];
  for &k in kept {
    let c = centroid(&tris[k as usize]);
    for (i, v) in [c.x, c.y, c.z].into_iter().enumerate() {
      lo[i] = lo[i].min(v);
      hi[i] = hi[i].max(v);
    }
  }
  let b = [
    lo.map(|v| round(v - 0.001, 4)),
    hi.map(|v| round(v + 0.001, 4)),
  ];
  let set: HashSet<u32> = kept.iter().copied().collect();
  for (i, t) in tris.iter().enumerate() {
    let c = centroid(t);
    let inside = (0..3).all(|k| {
      let v = [c.x, c.y, c.z][k];
      b[0][k] <= v && v <= b[1][k]
    });
    if inside != set.contains(&(i as u32)) {
      return None;
    }
  }
  Some(b)
}

/// the thickness blender_fill.py thin() gives a standing sheet: 3% of its longest side (the level
/// mesh's, scaled as the prefab places it), 0.2 to 0.6 m
fn thin_thickness(scene: &Scene, n: &Node, src: &Mesh) -> f32 {
  let w = scene.world(n);
  let mut lo = [f32::MAX; 3];
  let mut hi = [f32::MIN; 3];
  for p in &src.prims {
    for &i in &p.idx {
      let v = p.pos[i as usize];
      for (k, x) in [v.x, v.y, v.z].into_iter().enumerate() {
        lo[k] = lo[k].min(x);
        hi[k] = hi[k].max(x);
      }
    }
  }
  let longest = (0..3)
    .map(|k| (hi[k] - lo[k]) as f64 * length(w.col3(k)) as f64)
    .fold(0.0, f64::max);
  (0.03 * longest).clamp(0.2, 0.6) as f32
}

/// the thickness a Solidify gave the element: its shell's distance from its faces
#[allow(dead_code)]
fn solidify_thickness(n: &Node, mesh: &Mesh, m: &Match, prefab: &[Tri]) -> f32 {
  let _ = (n, mesh);
  // a shell triangle's middle is `thickness` behind the plane of the face it copies; measure the
  // largest distance of the unmatched triangles' corners from the matched faces' planes
  let faces: Vec<&Tri> = prefab
    .iter()
    .zip(&m.of)
    .filter(|(_, o)| o.is_some())
    .map(|(t, _)| t)
    .collect();
  let others: Vec<&Tri> = prefab
    .iter()
    .zip(&m.of)
    .filter(|(_, o)| o.is_none())
    .map(|(t, _)| t)
    .collect();
  let mut best = 0.0f32;
  for t in others.iter().take(400) {
    // its nearest face by middle
    let c = centroid(t);
    let mut near_d = f32::MAX;
    let mut dist = 0.0;
    for f in &faces {
      let fc = centroid(f);
      let d = length(fc - c);
      if d < near_d {
        near_d = d;
        let nrm = normalize(cross(f[1] - f[0], f[2] - f[0]));
        dist = dot(c - f[0], nrm).abs();
      }
    }
    best = best.max(dist);
  }
  round(best, 4)
}

fn self_lit(name: &str) -> bool {
  let n = name.to_lowercase();
  ["litwindow", "lamp", "light", "neon", "window-flat-lit"]
    .iter()
    .any(|k| n.contains(k))
    || n.ends_with("lit")
}

/// each triangle of a mesh, in `tris_of`'s order: its primitive and its three vertices
fn tri_refs(mesh: &Mesh) -> Vec<(usize, [u32; 3])> {
  let mut out = Vec::new();
  for (pi, p) in mesh.prims.iter().enumerate() {
    for t in p.idx.chunks_exact(3) {
      out.push((pi, [t[0], t[1], t[2]]));
    }
  }
  out
}

/// the first vertex of each primitive in a list of all the mesh's vertices
fn vertex_base(mesh: &Mesh) -> Vec<usize> {
  let mut b = Vec::new();
  let mut k = 0;
  for p in &mesh.prims {
    b.push(k);
    k += p.pos.len();
  }
  b
}

/// the level mesh's vertices (all primitives counted) in the order `piece_mesh` gives the copy's
fn copy_order(src: &Mesh, p: &RPiece) -> Vec<usize> {
  let base = vertex_base(src);
  let keep: Option<HashSet<u32>> = (!p.keep.is_empty()).then(|| p.keep.iter().copied().collect());
  let mut order = Vec::new();
  let mut tri_base = 0u32;
  for (pi, prim) in src.prims.iter().enumerate() {
    let mut seen = vec![false; prim.pos.len()];
    for (t, c) in prim.idx.chunks_exact(3).enumerate() {
      let ok = if let Some(k) = &keep {
        k.contains(&(tri_base + t as u32))
      } else if let Some(b) = &p.crop {
        let m = (prim.pos[c[0] as usize] + prim.pos[c[1] as usize] + prim.pos[c[2] as usize])
          * (1.0 / 3.0);
        (0..3).all(|i| {
          let v = [m.x, m.y, m.z][i];
          b[0][i] <= v && v <= b[1][i]
        })
      } else {
        true
      };
      if ok {
        for &v in c {
          if !seen[v as usize] {
            seen[v as usize] = true;
            order.push(base[pi] + v as usize);
          }
        }
      }
    }
    tri_base += prim.tri_count() as u32;
  }
  order
}

/// How the element's colors come from the level mesh's, corner by corner of the triangles matched:
/// a rule, or the list of its colors (rounded) in the copy's vertex order
fn colors_op(
  mesh: &Mesh,
  src: &Mesh,
  src_tod: Option<&TodColors>,
  m: &Match,
  p: &RPiece,
  name: &str,
) -> (String, Vec<f32>) {
  let has_cols = mesh.prims.iter().any(|q| !q.col.is_empty());
  if !has_cols {
    return (String::new(), Vec::new());
  }
  let white = Vec4::new(1.0, 1.0, 1.0, 1.0);
  let sbase = vertex_base(src);
  let src_cols: Vec<Vec4> = src
    .prims
    .iter()
    .flat_map(|q| (0..q.pos.len()).map(|i| q.col.get(i).copied().unwrap_or(white)))
    .collect();
  let srefs = tri_refs(src);
  let prefs = tri_refs(mesh);
  // (level vertex, the prefab's color at that corner)
  let mut pairs: Vec<(usize, Vec4)> = Vec::new();
  for (ti, of) in m.of.iter().enumerate() {
    let Some(si) = of else { continue };
    let (pp, pv) = prefs[ti];
    let (sp, sv) = srefs[*si];
    let pq = &mesh.prims[pp];
    let sq = &src.prims[sp];
    for &v in &pv {
      let at = pq.pos[v as usize] + m.offset;
      let best = sv
        .iter()
        .min_by(|a, b| {
          let da = length(sq.pos[**a as usize] - at);
          let db = length(sq.pos[**b as usize] - at);
          da.partial_cmp(&db).unwrap()
        })
        .unwrap();
      pairs.push((
        sbase[sp] + *best as usize,
        pq.col.get(v as usize).copied().unwrap_or(white),
      ));
    }
  }
  // the copy's vertices, the rules made over them as blender_build.py does over the copied mesh
  let order = copy_order(src, p);
  let copy_cols: Vec<Vec4> = order.iter().map(|&g| src_cols[g]).collect();
  let mut at_copy: HashMap<usize, usize> = HashMap::new();
  for (i, &g) in order.iter().enumerate() {
    at_copy.insert(g, i);
  }
  let pairs: Vec<(usize, Vec4)> = pairs
    .into_iter()
    .filter_map(|(g, c)| at_copy.get(&g).map(|&i| (i, c)))
    .collect();
  let listed = || -> (String, Vec<f32>) {
    let mut cols = copy_cols.clone();
    for (b, c) in &pairs {
      cols[*b] = *c;
    }
    (
      "list".to_string(),
      cols
        .iter()
        .flat_map(|c| [c.x, c.y, c.z, c.w])
        .map(|v| round(v, 3))
        .collect(),
    )
  };
  if pairs.is_empty() {
    return listed();
  }
  let err = |cols: &[Vec4]| -> f32 {
    pairs
      .iter()
      .map(|(b, c)| {
        let d = cols[*b];
        (d.x - c.x)
          .abs()
          .max((d.y - c.y).abs())
          .max((d.z - c.z).abs())
          .max((d.w - c.w).abs())
      })
      .fold(0.0, f32::max)
  };
  const OK: f32 = 0.02;
  if err(&copy_cols) <= OK {
    return (String::new(), Vec::new());
  }
  let rocky = {
    let l = name.to_lowercase();
    ["crater", "rubble", "rock", "stone-chunk", "debris"]
      .iter()
      .any(|k| l.contains(k))
  };
  for cap in [if rocky { 0.26 } else { 0.36 }, 0.36, 0.26] {
    if err(&neutral_colors(&copy_cols, cap)) <= OK {
      return (format!("neutral:{cap}"), Vec::new());
    }
  }
  let mean = pairs
    .iter()
    .map(|(_, c)| (c.x + c.y + c.z) / 3.0)
    .sum::<f32>()
    / pairs.len() as f32;
  let sl = self_lit(name);
  for level in [round(mean, 2), 0.14, 0.16, 0.17, 0.18, 0.2, 0.22, 0.25, 0.3] {
    if err(&lit_colors(&copy_cols, level, sl)) <= OK {
      return (
        format!("{}:{level}", if sl { "lit-self" } else { "lit" }),
        Vec::new(),
      );
    }
  }
  if std::env::var("RECIPE_DEBUG").is_ok_and(|d| !d.is_empty() && name.contains(&d)) {
    let nc = neutral_colors(&copy_cols, 0.36);
    for (b, c) in pairs.iter().take(5) {
      eprintln!(
        "  level {:.4} prefab {:.4} neutral {:.4}",
        copy_cols[*b].x, c.x, nc[*b].x
      );
      if let Some(t) = src_tod
        && let Some(pal) = &t.palette
      {
        // the level vertex's palettes: the copy's vertex b is the level's order[b]
        let g = order[*b];
        let (mut pi, mut v) = (0, g);
        while pi < src.prims.len() && v >= src.prims[pi].pos.len() {
          v -= src.prims[pi].pos.len();
          pi += 1;
        }
        if let Some(&k) = t.index.get(pi).and_then(|x| x.get(v)) {
          let s = &pal.rgba[k as usize * 32..k as usize * 32 + 32];
          eprintln!(
            "    tod {:?}",
            s.chunks(4).map(|q| q[0]).collect::<Vec<u8>>()
          );
        }
      }
    }
  }
  listed()
}

/// The level's node whose time-of-day colors the element has (its name, which of that name): the
/// recipe's hint, else the node of the same mesh lit as the element is, else the node matched
fn tod_source(n: &Node, lvl: &Level, ci: usize, hints: &Hints) -> (String, u32) {
  let nth_of = |i: usize| -> (String, u32) {
    let name = lvl.scene.nodes[i].name.clone();
    let k = lvl
      .by_name
      .get(&name)
      .and_then(|v| v.iter().position(|&x| x == i))
      .unwrap_or(0) as u32;
    (name, k)
  };
  if let Some(h) = hints.tod_of.get(&base_name(&n.name))
    && let Some(&i) = lvl.by_name.get(h).and_then(|v| v.first())
  {
    return nth_of(i);
  }
  let mesh = lvl.scene.nodes[ci].mesh.as_ref().unwrap();
  let fallback = if lvl.scene.nodes[ci].tod.is_some() {
    nth_of(ci)
  } else {
    (String::new(), 0)
  };
  let Some(pt) = &n.tod else {
    return fallback;
  };
  let Some(pp) = &pt.palette else {
    return fallback;
  };
  let target: Vec<Vec<u8>> = (0..pt.index.first().map(|v| v.len()).unwrap_or(0).min(16))
    .filter_map(|v| {
      let k = *pt.index.first()?.get(v)? as usize;
      pp.rgba.get(k * 32..k * 32 + 32).map(|s| s.to_vec())
    })
    .collect();
  let mut best = (0usize, None);
  for (i, sn) in lvl.scene.nodes.iter().enumerate() {
    if !sn.mesh.as_ref().is_some_and(|m| Arc::ptr_eq(m, mesh)) {
      continue;
    }
    let Some(t) = &sn.tod else { continue };
    let Some(pal) = &t.palette else { continue };
    let have: HashSet<Vec<u8>> = t
      .index
      .first()
      .into_iter()
      .flatten()
      .filter_map(|&k| {
        pal
          .rgba
          .get(k as usize * 32..k as usize * 32 + 32)
          .map(|s| s.to_vec())
      })
      .collect();
    let score = target.iter().filter(|c| have.contains(*c)).count();
    if score > best.0 {
      best = (score, Some(i));
    }
  }
  match best.1 {
    Some(i) => nth_of(i),
    None => fallback,
  }
}

/// Where a picture of the prefab is in the levels: (the source, the picture's name there). By its
/// name (Jak II's "jak2-", Jak 1's "jak1-" left out), else under a shorter name with the same
/// pixels (an older editor named "ctyn-beams" "fl-ctyn-beams")
fn find_texture(
  t: &Texture,
  levels: &mut Levels,
  look: &[[String; 2]],
  hints: &Hints,
  sources: &mut Sources,
) -> Result<Option<(usize, String)>, String> {
  let tex = t.name.clone();
  let plain = plain_name(&tex).to_string();
  let mut names = vec![tex.clone(), plain.clone()];
  if let Some(p) = plain.find('-') {
    names.push(plain[p + 1..].to_string());
  }
  names.dedup();
  for (k, name) in names.iter().enumerate() {
    let mut wher: Vec<[String; 2]> = look.to_vec();
    for s in hints.texture_levels.get(name).into_iter().flatten().take(6) {
      if !wher.contains(s) {
        wher.push(s.clone());
      }
    }
    for w in &wher {
      if !levels.has(&w[0], &w[1]) {
        continue;
      }
      let lvl = levels.get(&w[0], &w[1])?;
      let Some(&ti) = lvl.textures.get(name) else {
        continue;
      };
      // the same name, or the same pixels under another
      let same = k < 2 || {
        let lt = &lvl.scene.textures[ti];
        lt.width == t.width
          && lt.height == t.height
          && lt.rgba.len() == t.rgba.len()
          && lt
            .rgba
            .iter()
            .zip(&t.rgba)
            .map(|(a, b)| (*a as i32 - *b as i32).abs())
            .sum::<i32>()
            <= 2 * t.rgba.len() as i32
      };
      if same {
        return Ok(Some((sources.index(w), name.clone())));
      }
    }
  }
  Ok(None)
}

/// The element's triangles as the prefab's own, its materials' textures by name
fn own_prims(
  mesh: &Mesh,
  scene: &Scene,
  levels: &mut Levels,
  look: &[[String; 2]],
  hints: &Hints,
  sources: &mut Sources,
  materials: &mut Vec<RMaterial>,
  textures: &mut Vec<Texture>,
) -> Result<Vec<RPrim>, String> {
  let mut out = Vec::new();
  for q in &mesh.prims {
    let material = if q.material >= 0 && (q.material as usize) < scene.materials.len() {
      let m = &scene.materials[q.material as usize];
      let tex = if m.texture >= 0 {
        scene
          .textures
          .get(m.texture as usize)
          .map(|t| t.name.clone())
          .unwrap_or_default()
      } else {
        String::new()
      };
      // the level that has the texture, or the picture itself when it is one of ours: a small one
      // (the collision's, the shapes' grid) or the editor's own ("jle-...")
      let mut src = -1;
      let mut level_name = String::new();
      if !tex.is_empty() {
        let t = &scene.textures[m.texture as usize];
        if let Some((s, name)) = find_texture(t, levels, look, hints, sources)? {
          src = s as i32;
          level_name = name;
        }
        if src < 0 {
          // made for the editor's prefabs: a file of the project
          if tex.starts_with("custom-")
            || tex.starts_with("jle-")
            || (t.width * t.height) as usize <= OWN_TEXTURE_MAX
          {
            if !textures.iter().any(|x: &Texture| x.name == tex) {
              textures.push(t.clone());
            }
          } else {
            return Err(format!(
              "the texture {tex} ({}x{}) of {} is in none of the levels looked into ({:?}): a texture made for the editor's prefabs is named custom-<name> (a file of data/prefabs/textures/), a texture of the game is used by its name",
              t.width, t.height, mesh.name, look
            ));
          }
        }
      }
      // the picture named as the prefab names it, taken under the level's name
      let rename = if !level_name.is_empty() && level_name != tex && level_name != plain_name(&tex)
      {
        tex.clone()
      } else {
        String::new()
      };
      let rm = RMaterial {
        name: m.name.clone(),
        // the prefab's name when the level's is the same without its game's prefix ("jak2-")
        texture: if level_name.is_empty() || level_name == plain_name(&tex) {
          tex
        } else {
          level_name
        },
        rename,
        src,
        alpha: mat_alpha(m.alpha),
        blend: blend_mode_name(m.blend).to_string(),
        cutoff: round(m.cutoff, 4),
        base: [
          m.base_color.x,
          m.base_color.y,
          m.base_color.z,
          m.base_color.w,
        ]
        .map(|v| round(v, 4)),
        double_sided: m.double_sided,
        translucent: m.translucent,
      };
      match materials.iter().position(|x| *x == rm) {
        Some(i) => i as i32,
        None => {
          materials.push(rm);
          materials.len() as i32 - 1
        }
      }
    } else {
      -1
    };
    let flat3 = |v: &[Vec3]| -> Vec<f32> { v.iter().flat_map(|p| [p.x, p.y, p.z]).collect() };
    out.push(RPrim {
      material,
      pos: r4(&flat3(&q.pos)),
      nrm: q
        .nrm
        .iter()
        .flat_map(|p| [p.x, p.y, p.z])
        .map(|v| round(v, 3))
        .collect(),
      uv: q
        .uv
        .iter()
        .flat_map(|p| [p.x, p.y])
        .map(|v| round(v, 4))
        .collect(),
      col: q
        .col
        .iter()
        .flat_map(|c| [c.x, c.y, c.z, c.w])
        .map(|v| round(v, 3))
        .collect(),
      idx: q.idx.clone(),
      pat: q.tri_pat.clone(),
    });
  }
  Ok(out)
}

// ------------------------------------------------------------------------------------------------
// compare: a baked prefab against the one it was told from
// ------------------------------------------------------------------------------------------------

/// What differs between two prefabs (empty: the same), element by element in order
pub fn compare(a: &Path, b: &Path) -> Result<Vec<String>, String> {
  let mut sa = Scene::new();
  let ra = import_gltf(&mut sa, a, &ImportOptions::default())?;
  let mut sb = Scene::new();
  let rb = import_gltf(&mut sb, b, &ImportOptions::default())?;
  let mut diffs = Vec::new();
  let mut ea = ra.asset_extras.clone();
  let mut eb = rb.asset_extras.clone();
  for e in [&mut ea, &mut eb] {
    if let Some(o) = e.as_object_mut() {
      o.remove("jle_recipe");
    }
    if is_empty_object(e) {
      *e = Value::Null;
    }
  }
  if ea != eb {
    diffs.push(format!("asset extras: {ea} / {eb}"));
  }
  let oa = topo_order(&sa);
  let ob = topo_order(&sb);
  if oa.len() != ob.len() {
    diffs.push(format!("{} elements / {}", oa.len(), ob.len()));
    return Ok(diffs);
  }
  for (&ia, &ib) in oa.iter().zip(&ob) {
    let (na, nb) = (&sa.nodes[ia], &sb.nodes[ib]);
    if na.name != nb.name || na.kind != nb.kind {
      diffs.push(format!(
        "{} ({:?}) / {} ({:?})",
        na.name, na.kind, nb.name, nb.kind
      ));
      continue;
    }
    let wa = sa.world(na);
    let wb = sb.world(nb);
    if wa.m.iter().zip(&wb.m).any(|(x, y)| (x - y).abs() > 0.002) {
      diffs.push(format!("{}: matrix", na.name));
    }
    match (&na.mesh, &nb.mesh) {
      (Some(ma), Some(mb)) => {
        let ta = tris_of(ma);
        let tb = tris_of(mb);
        let idx = TriIndex::new(tb.clone());
        let m = match_tris(&ta, &idx, Vec3::default());
        let tol_ok = m.found == ta.len() && ta.len() == tb.len();
        if !tol_ok {
          // the bounds say where the shapes differ
          let bounds = |t: &[Tri]| -> ([f32; 3], [f32; 3]) {
            let mut lo = [f32::MAX; 3];
            let mut hi = [f32::MIN; 3];
            for tri in t {
              for p in tri {
                for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                  lo[i] = lo[i].min(v);
                  hi[i] = hi[i].max(v);
                }
              }
            }
            (lo, hi)
          };
          let (la, ha) = bounds(&ta);
          let (lb, hb) = bounds(&tb);
          let close = (0..3).all(|i| (la[i] - lb[i]).abs() < 0.02 && (ha[i] - hb[i]).abs() < 0.02);
          let msg = format!(
            "{}: {} of {} triangles found among {}{}",
            na.name,
            m.found,
            ta.len(),
            tb.len(),
            if close {
              " (bounds within 2 cm)".to_string()
            } else {
              format!(" (other bounds: {la:?}-{ha:?} / {lb:?}-{hb:?})")
            }
          );
          diffs.push(msg);
        }
        // the textures by name, as sets
        let texs = |s: &Scene, mm: &Mesh| -> Vec<String> {
          let mut v: Vec<String> = mm
            .prims
            .iter()
            .filter_map(|q| s.materials.get(q.material.max(0) as usize))
            .filter_map(|m| {
              s.textures
                .get(m.texture.max(0) as usize)
                .map(|t| t.name.clone())
            })
            .collect();
          v.sort();
          v.dedup();
          v
        };
        let (xa, xb) = (texs(&sa, ma), texs(&sb, mb));
        if xa != xb {
          diffs.push(format!("{}: textures {:?} / {:?}", na.name, xa, xb));
        }
        if na.tod.is_some() != nb.tod.is_some() {
          diffs.push(format!(
            "{}: lighting {} / {}",
            na.name,
            na.tod.is_some(),
            nb.tod.is_some()
          ));
        }
      }
      (None, None) => {}
      _ => diffs.push(format!("{}: mesh / no mesh", na.name)),
    }
  }
  Ok(diffs)
}

// ------------------------------------------------------------------------------------------------
// the editor's prefabs made from the recipes it ships
// ------------------------------------------------------------------------------------------------

/// The recipes under `dir` (data/prefabs), with their paths
pub fn list_recipes(dir: &Path) -> Vec<PathBuf> {
  let mut out = Vec::new();
  fn walk(d: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(d) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.path());
    for e in entries {
      let p = e.path();
      if p.is_dir() {
        walk(&p, out);
      } else if p.extension().is_some_and(|x| x == "json") {
        out.push(p);
      }
    }
  }
  walk(dir, &mut out);
  out
}

/// A .glb's asset extras, from its JSON chunk alone
pub fn asset_extras(path: &Path) -> Option<Value> {
  use std::io::Read;
  let mut f = std::fs::File::open(path).ok()?;
  let mut head = [0u8; 20];
  f.read_exact(&mut head).ok()?;
  if &head[0..4] != b"glTF" {
    return None;
  }
  let jl = u32::from_le_bytes(head[12..16].try_into().ok()?) as usize;
  let mut js = vec![0u8; jl];
  f.read_exact(&mut js).ok()?;
  let j: Value = serde_json::from_slice(&js).ok()?;
  j.get("asset").and_then(|a| a.get("extras")).cloned()
}

/// The recipe mark (`jle_recipe`) of a prefab .glb, "" for none
pub fn baked_hash(path: &Path) -> String {
  asset_extras(path)
    .and_then(|e| {
      e.get("jle_recipe")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
    })
    .unwrap_or_default()
}

/// What `ensure_baked` did
#[derive(Debug, Default, Clone)]
pub struct EnsureReport {
  pub baked: Vec<String>,
  pub up_to_date: usize,
  /// recipes whose game is not extracted: (file, the games missing)
  pub missing_game: Vec<(String, Vec<String>)>,
  pub failed: Vec<(String, String)>,
}

/// Bakes the recipes of `recipes_dir` into `prefab_dir` (<library>/prefabricated) whose prefab is
/// missing or was baked from another recipe, from the levels of `library` (<library>); a prefab the
/// user changed (no recipe mark) is never overwritten. `progress(done, total)` after each.
pub fn ensure_baked(
  recipes_dir: &Path,
  library: &Path,
  prefab_dir: &Path,
  mut progress: impl FnMut(usize, usize),
) -> EnsureReport {
  let mut rep = EnsureReport::default();
  let mut levels = Levels::new(library);
  let list = list_recipes(recipes_dir);
  let total = list.len();
  // the recipes sorted by their first source, so that a level is read once
  let mut recipes: Vec<(PathBuf, Recipe)> = Vec::new();
  for p in list {
    match Recipe::load(&p) {
      Ok(r) => recipes.push((p, r)),
      Err(e) => rep.failed.push((p.display().to_string(), e)),
    }
  }
  recipes.sort_by(|a, b| a.1.sources.first().cmp(&b.1.sources.first()));
  for (i, (_, r)) in recipes.iter().enumerate() {
    let out = prefab_dir.join(&r.file);
    let missing: Vec<String> = r
      .sources
      .iter()
      .filter(|s| !levels.has(&s[0], &s[1]))
      .map(|s| format!("{}/{}", s[0], s[1]))
      .collect();
    if !missing.is_empty() {
      let mut games: Vec<String> = missing
        .iter()
        .map(|m| m.split('/').next().unwrap_or("").to_string())
        .collect();
      games.dedup();
      rep.missing_game.push((r.file.clone(), missing));
    } else if out.is_file() {
      let h = baked_hash(&out);
      if h == recipe_hash(r) {
        rep.up_to_date += 1;
      } else if h.is_empty() {
        // made by hand or by Blender, not from this recipe: left as it is
        rep.up_to_date += 1;
      } else {
        match bake(r, &mut levels, &out, &recipes_dir.join("textures")) {
          Ok(()) => rep.baked.push(r.file.clone()),
          Err(e) => rep.failed.push((r.file.clone(), e)),
        }
      }
    } else {
      match bake(r, &mut levels, &out, &recipes_dir.join("textures")) {
        Ok(()) => rep.baked.push(r.file.clone()),
        Err(e) => rep.failed.push((r.file.clone(), e)),
      }
    }
    progress(i + 1, total);
  }
  rep
}

#[cfg(test)]
mod tests {
  use super::*;

  /// the shipped recipes (data/prefabs) never name a piece of a Jak 1 level as Jak II's: its pictures
  /// jak1-<name> (never jak2-), its og_import Jak 1's (the export's Jak 1 props read it), and a piece
  /// flagged Jak 1 comes from a Jak 1 level
  #[test]
  fn shipped_recipes_keep_each_piece_s_game() {
    fn files(dir: &Path, out: &mut Vec<PathBuf>) {
      for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
          files(&p, out);
        } else if p.extension().is_some_and(|x| x == "json") {
          out.push(p);
        }
      }
    }
    let mut list = Vec::new();
    files(
      &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/prefabs"),
      &mut list,
    );
    assert!(!list.is_empty());
    let mut wrong = Vec::new();
    for f in list {
      let j: Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
      let sources = j["sources"].as_array().cloned().unwrap_or_default();
      for n in j["nodes"].as_array().into_iter().flatten() {
        for p in [&n["piece"], &n["part"]] {
          let Some(src) = p["src"].as_i64().filter(|s| *s >= 0) else {
            continue;
          };
          let game = sources
            .get(src as usize)
            .and_then(|s| s[0].as_str())
            .unwrap_or("");
          let imported = n["extras"]["og_import"]["game"].as_str().unwrap_or(game);
          let jak1 = game == "jak1";
          if (jak1 && (p["jak2"] == true || imported == "jak2")) || (p["jak1"] == true && !jak1) {
            wrong.push(format!(
              "{}: {} ({game}, og_import {imported})",
              f.display(),
              n["name"]
            ));
          }
        }
      }
    }
    assert!(
      wrong.is_empty(),
      "{} pieces of Jak 1 named as Jak II's, e.g. {:?}",
      wrong.len(),
      &wrong[..wrong.len().min(3)]
    );
  }

  /// a flat sheet facing up gets its copy `thickness` under it and a rim of two triangles per edge
  #[test]
  fn solidify_flat_sheet() {
    let mut p = Primitive {
      pos: vec![
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(1.0, 0.0, 1.0),
        Vec3::new(1.0, 0.0, 0.0),
      ],
      idx: vec![0, 1, 2, 0, 2, 3],
      ..Default::default()
    };
    let up = cross(p.pos[1] - p.pos[0], p.pos[2] - p.pos[0]).y.signum();
    solidify(&mut p, 0.2);
    assert_eq!(p.pos.len(), 8);
    for i in 0..4 {
      let d = p.pos[i + 4] - p.pos[i];
      assert!(
        (d.y + 0.2 * up).abs() < 1e-6 && d.x.abs() < 1e-6 && d.z.abs() < 1e-6,
        "{d:?}"
      );
    }
    assert_eq!(p.idx.len() / 3, 2 + 2 + 8);
  }

  /// the move found between a triangle and its moved copy takes the first onto the second
  #[test]
  fn rigid_move_found() {
    let a: Tri = [
      Vec3::new(0.0, 0.0, 0.0),
      Vec3::new(2.0, 0.0, 0.0),
      Vec3::new(0.3, 1.1, 0.4),
    ];
    let (c, s) = (0.6f32, 0.8f32);
    let turn =
      |v: Vec3| Vec3::new(c * v.x - s * v.z, v.y, s * v.x + c * v.z) + Vec3::new(5.0, -2.0, 7.0);
    let b: Tri = a.map(turn);
    let m = rigid_from(&a, &b).unwrap();
    let probe = Vec3::new(1.5, -0.7, 3.0);
    assert!(length(apply_move(&m, probe) - turn(probe)) < 1e-4);
  }

  /// a piece of Jak 1 baked from its level: the level's picture and material named as the editor
  /// names a level of Jak 1's (jak1-<name>: editor/levels.rs make_game_level), and the recipe says so
  #[test]
  fn jak1_piece_renamed() {
    assert_eq!(plain_name("jak1-jng-grass"), "jng-grass");
    assert_eq!(plain_name("jak2-city-wall"), "city-wall");
    assert_eq!(plain_name("city-wall"), "city-wall");
    assert_eq!(game_name("jak1-", "jak1-jng-grass"), "jak1-jng-grass");
    // the level (what Levels::get reads from <library>/jak1/jungle/decor/)
    let mut scene = Scene::new();
    scene.textures.push(Texture {
      name: "jng-grass".into(),
      width: 1,
      height: 1,
      rgba: vec![255; 4],
      ..Default::default()
    });
    scene.materials.push(Material {
      name: "jng-grass".into(),
      texture: 0,
      ..Default::default()
    });
    let mut mesh = Mesh::new();
    let mut prim = Primitive {
      pos: vec![
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
      ],
      idx: vec![0, 1, 2],
      material: 0,
      ..Default::default()
    };
    prim.compute_normals();
    mesh.prims.push(prim);
    scene.add(Node {
      name: "jng-rock-0".into(),
      kind: crate::scene::NodeKind::Render,
      mesh: Some(Arc::new(mesh)),
      ..Default::default()
    });
    let level = Level {
      by_name: HashMap::from([("jng-rock-0".to_string(), vec![0])]),
      by_base: HashMap::new(),
      by_loose: HashMap::new(),
      textures: HashMap::from([("jng-grass".to_string(), 0)]),
      scene,
    };
    let mut levels = Levels::new("no-library");
    levels
      .cache
      .push((("jak1".into(), "jungle".into()), Arc::new(level)));
    let piece = RPiece {
      node: "jng-rock-0".into(),
      jak1: true,
      ..Default::default()
    };
    assert!(
      serde_json::to_string(&piece)
        .unwrap()
        .contains("\"jak1\":true")
    );
    let recipe = Recipe {
      format: FORMAT,
      file: "game/jak1/jungle/rock.glb".into(),
      sources: vec![["jak1".into(), "jungle".into()]],
      nodes: vec![RNode {
        name: "jng-rock-0".into(),
        parent: -1,
        kind: "render".into(),
        matrix: Mat4::default().m,
        visible: true,
        piece: Some(piece),
        ..Default::default()
      }],
      ..Default::default()
    };
    let (out, roots) = bake_scene(&recipe, &mut levels, &mut |n| Err(n.to_string())).unwrap();
    assert_eq!(roots.len(), 1);
    assert_eq!(out.textures.len(), 1);
    assert_eq!(out.textures[0].name, "jak1-jng-grass");
    assert_eq!(out.materials[0].name, "jak1-jng-grass");
    let m = out.nodes[0].mesh.as_ref().unwrap();
    assert_eq!(out.materials[m.prims[0].material as usize].texture, 0);
  }
}
