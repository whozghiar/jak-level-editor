//! The level's light computed (the Lighting tab's Compute the light, the MCP's `bake_light`), as
//! Theory-box's Jak 1 Level Builder bakes it in Blender with Cycles: rays from each vertex of the
//! elements against the level's geometry, written into the 8 palettes the game mixes by the hour
//! (game/mood.rs):
//!
//!   palette 0       the sky and the day's sun: darker where the sky is hidden (corners, under a
//!                   roof) and in the shadows of the 4 directions of the sun
//!   palettes 1..4   the sun from each of its 4 directions (the moon at night): dark where that
//!                   direction is in shadow
//!   palettes 5..7   the light sources: on at night, always on, flickering (update-mood-ctyindb)
//!
//! A light source is a circle lighting from its middle, mostly toward where it faces (its node's -y:
//! down until it is turned). The game's own (its level's light-hash, read by import_game_lights)
//! light only once changed: their light is already in the level as the game's artists lit it.
//!
//! An element keeps the light it had before (the game's artists', a new ground's: Node::unlit, kept
//! the first time), which every computation darkens where it finds shadows and dark corners (1 in
//! the open) and adds the lamps to: computing twice never darkens it. Its vertices far brighter than
//! the rest of it (a lit window, a lamp's glass) keep their light of the sun and the sky.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::bvh::Bvh;
use super::relight::{K_LIT_HERE, add_color, brightness, scale_light, shown_colors, world_normal};
use super::{AlphaMode, NodeKind, Scene, TodColors, TodPalette, tod_from_color, tod_ratios};
use crate::game::mood::K_DIRECTIONS;
use crate::math::{AABB, Ray, Vec3, Vec4, cross, dot, length, normalize};

/// A lamp's settings, on its marker (an actor of type K_LAMP)
pub const K_LAMP_KEY: &str = "og_lamp";
/// The lamps' actor type: a marker of the editor, never exported as an actor
pub const K_LAMP: &str = "light-lamp";
/// meters: a light source placed on the ground is put this high above it
pub const K_LAMP_HEIGHT: f32 = 2.5;
/// A light source of the game's level: its settings and where it was when read
/// ({lamp, t, r}); changed, it lights (game_lamp_changed)
pub const K_LAMP_GAME: &str = "og_lamp_game";

/// What a lamp lights in the game
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LampSettings {
  /// "rrggbb"
  pub color: String,
  /// meters: how far it lights
  pub radius: f32,
  /// 1: the texture at its full color at the lamp's foot
  pub intensity: f32,
  /// "night" (from 18:00 to 6:00), "always", "flicker"
  pub when: String,
}

impl Default for LampSettings {
  fn default() -> Self {
    Self {
      color: "ffd08a".into(),
      radius: 10.0,
      intensity: 1.0,
      when: "night".into(),
    }
  }
}

impl LampSettings {
  /// the palette it lights (game/mood.rs: 5 on at night, 6 always on, 7 flickering)
  pub fn layer(&self) -> usize {
    match self.when.as_str() {
      "always" => 6,
      "flicker" => 7,
      _ => 5,
    }
  }

  pub fn rgb(&self) -> [f32; 3] {
    crate::io::zones::zone_color(&self.color).unwrap_or([1.0, 0.82, 0.54])
  }

  /// its values kept within what makes sense
  pub fn clamped(mut self) -> Self {
    self.radius = self.radius.clamp(1.0, 100.0);
    self.intensity = self.intensity.clamp(0.0, 4.0);
    if !matches!(self.when.as_str(), "night" | "always" | "flicker") {
      self.when = "night".into();
    }
    if crate::io::zones::zone_color(&self.color).is_none() {
      self.color = Self::default().color;
    }
    self
  }
}

/// A lamp's settings when `extras` are a lamp's
pub fn lamp_of(extras: &Value) -> Option<LampSettings> {
  if extras["etype"] != K_LAMP {
    return None;
  }
  Some(
    serde_json::from_value::<LampSettings>(extras.get(K_LAMP_KEY).cloned().unwrap_or(json!({})))
      .unwrap_or_default()
      .clamped(),
  )
}

/// How the light is computed
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BakeSettings {
  /// 0..1: how much of the day's light comes from the sun (its shadows), the rest from the sky
  pub sun: f32,
  /// 0..1: how dark the corners and what is under a roof get
  pub corners: f32,
  /// the sun and the sky computed (palettes 0..4); else those kept as they are
  pub daylight: bool,
  /// the lamps computed (palettes 5..7); else those kept as they are
  pub lamps: bool,
}

impl Default for BakeSettings {
  fn default() -> Self {
    Self {
      sun: 0.4,
      corners: 0.5,
      daylight: true,
      lamps: true,
    }
  }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct BakeReport {
  /// the elements lit
  pub nodes: usize,
  pub vertices: usize,
  /// the lamps lighting them
  pub lamps: usize,
}

/// the darkest a shadow gets (the game shows the darkest colors black)
const K_LIFT: f32 = 0.2;
/// how much of the sky a surface hiding it gives back (its light bounced)
const K_BOUNCE: f32 = 0.35;
/// the rays toward the sky, per vertex, and how far a corner darkens
const K_SKY_RAYS: usize = 12;
const K_SKY_REACH: f32 = 12.0;
/// meters: how far a shadow is cast
const K_SUN_REACH: f32 = 400.0;
/// the most vertices lit at once
pub const K_BAKE_MAX_VERTICES: usize = 3_000_000;

struct Lamp {
  pos: Vec3,
  /// where it faces
  dir: Vec3,
  rgb: [f32; 3],
  radius: f32,
  intensity: f32,
  layer: usize,
}

/// what the rays hit: the level's geometry in the world, one tree
struct Occluders {
  pos: Vec<Vec3>,
  idx: Vec<u32>,
  bvh: Bvh,
}

impl Occluders {
  fn blocked(&self, o: Vec3, d: Vec3, reach: f32) -> bool {
    self
      .bvh
      .occluded(&Ray::new(o, d), &self.pos, &self.idx, reach)
  }
}

/// a node of the level's own geometry: drawn, of the document, not an actor's model, a zone, a
/// marker or a backdrop far away
fn level_geometry(scene: &Scene, i: usize) -> bool {
  let cache = scene.cache();
  let n = &scene.nodes[i];
  let Some(mesh) = &n.mesh else { return false };
  n.kind == NodeKind::Render
    && cache.visible.get(i) == Some(&true)
    && cache.reference.get(i) != Some(&true)
    && cache.actor.get(i).is_some_and(|&a| a == 0)
    && !crate::io::zones::editor_only(n.kind, &n.extras)
    && n.extras.get("og_marker").is_none()
    && mesh.extras.get("og_backdrop").is_none()
}

/// the level's geometry, within `region` when there is one
fn occluders(scene: &Scene, region: Option<&AABB>) -> Occluders {
  let cache = scene.cache();
  let (mut pos, mut idx) = (Vec::new(), Vec::new());
  for i in 0..cache.count.min(scene.nodes.len()) {
    if !level_geometry(scene, i) || region.is_some_and(|r| !cache.bounds[i].overlaps(r)) {
      continue;
    }
    let w = &cache.worlds[i];
    for p in &scene.nodes[i].mesh.as_ref().unwrap().prims {
      // glass, water and glows let the light through
      let see_through = usize::try_from(p.material)
        .ok()
        .and_then(|m| scene.materials.get(m))
        .is_some_and(|m| m.alpha == AlphaMode::Blend);
      if see_through || p.idx.is_empty() {
        continue;
      }
      let first = pos.len() as u32;
      pos.extend(p.pos.iter().map(|&q| w.point(q)));
      idx.extend(p.idx.iter().map(|&k| first + k));
    }
  }
  let bvh = Bvh::build(&pos, &idx);
  Occluders { pos, idx, bvh }
}

fn lamps(scene: &Scene) -> Vec<Lamp> {
  let cache = scene.cache();
  let mut out = Vec::new();
  for (i, n) in scene.nodes.iter().enumerate().take(cache.count) {
    if n.kind != NodeKind::Actor || !cache.visible[i] || cache.reference[i] {
      continue;
    }
    let Some(l) = lamp_of(&n.extras) else {
      continue;
    };
    if game_lamp_changed(n) == Some(false) {
      continue;
    }
    let w = &cache.worlds[i];
    out.push(Lamp {
      pos: lamp_position(w),
      dir: normalize(w.point(Vec3::new(0.0, -1.0, 0.0)) - lamp_position(w)),
      rgb: l.rgb(),
      radius: l.radius,
      intensity: l.intensity,
      layer: l.layer(),
    });
  }
  out
}

/// where a light source (its world matrix) lights from: its middle
pub fn lamp_position(w: &crate::math::Mat4) -> Vec3 {
  w.col3(3)
}

/// Whether a light source of the game's level was changed since it was read (its settings, where
/// it is, where it faces); None for another node
pub fn game_lamp_changed(n: &super::Node) -> Option<bool> {
  let was = n.extras.get(K_LAMP_GAME)?;
  let now = lamp_of(&n.extras)?;
  let then: LampSettings = serde_json::from_value::<LampSettings>(was["lamp"].clone())
    .ok()?
    .clamped();
  let near = |v: &Value, now: &[f32]| {
    v.as_array().is_some_and(|a| {
      a.len() == now.len()
        && a
          .iter()
          .zip(now)
          .all(|(x, y)| (x.as_f64().unwrap_or(f64::MAX) as f32 - y).abs() < 1e-3)
    })
  };
  let (t, r) = (n.local.t, n.local.r);
  let same = now.color.eq_ignore_ascii_case(&then.color)
    && (now.radius - then.radius).abs() < 1e-3
    && (now.intensity - then.intensity).abs() < 1e-3
    && now.when == then.when
    && near(&was["t"], &[t.x, t.y, t.z])
    && near(&was["r"], &[r.x, r.y, r.z, r.w]);
  Some(!same)
}

/// the directions toward the sky around +y, as many as K_SKY_RAYS, denser toward the top (cosine
/// weighted: what lights a surface most)
fn sky_directions() -> [Vec3; K_SKY_RAYS] {
  let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
  std::array::from_fn(|j| {
    let u = (j as f32 + 0.5) / K_SKY_RAYS as f32;
    let r = u.sqrt();
    let phi = j as f32 * golden;
    Vec3::new(r * phi.cos(), (1.0 - u).sqrt(), r * phi.sin())
  })
}

fn hash01(p: Vec3) -> f32 {
  let mut x = (p.x * 73.0) as i32 as u32
    ^ ((p.y * 179.0) as i32 as u32).rotate_left(11)
    ^ ((p.z * 283.0) as i32 as u32).rotate_left(22);
  x ^= x >> 16;
  x = x.wrapping_mul(0x7feb352d);
  x ^= x >> 15;
  (x & 0xffff) as f32 / 65536.0
}

/// one vertex to light: where, its normal, its light before anything was computed (`unlit`) and
/// now (`current`: what a part of the computation left out keeps)
struct Vertex {
  p: Vec3,
  n: Vec3,
  unlit: [u8; 32],
  current: [u8; 32],
  /// far brighter than its element: its light of the sun and the sky kept (a lit window, a lamp's
  /// glass)
  glow: bool,
}

/// the light of a vertex: its 8 palettes. Its own light (the game's artists', a new ground's) times
/// the shadows and the dark corners found (1 in the open), plus the lamps' light.
fn light(
  v: &Vertex,
  occ: &Occluders,
  lamps: &[Lamp],
  sky: &[Vec3; K_SKY_RAYS],
  s: &BakeSettings,
) -> [u8; 32] {
  let mut out = v.current;
  let n = if length(v.n) > 0.5 {
    v.n
  } else {
    Vec3::new(0.0, 1.0, 0.0)
  };
  let o = v.p + n * 0.04;
  // palette k of its own light, times `f`, plus `add` (the color at its brightest times it)
  let base = brightest(&v.unlit);
  let put = |out: &mut [u8; 32], k: usize, f: f32, add: [f32; 3]| {
    for ch in 0..3 {
      let x = v.unlit[k * 4 + ch] as f32 * f + base[ch] * add[ch] * 127.5;
      out[k * 4 + ch] = x.round().clamp(0.0, 255.0) as u8;
    }
  };
  if s.daylight && v.glow {
    out[..20].copy_from_slice(&v.unlit[..20]);
  } else if s.daylight {
    // the sky: rays around the normal, a frame turned by a vertex's own angle (no bands)
    let t = normalize(if n.y.abs() < 0.9 {
      cross(n, Vec3::new(0.0, 1.0, 0.0))
    } else {
      cross(n, Vec3::new(1.0, 0.0, 0.0))
    });
    let b = cross(n, t);
    let a = hash01(v.p) * std::f32::consts::TAU;
    let (ca, sa) = (a.cos(), a.sin());
    let mut open = 0.0;
    for d in sky {
      let (x, z) = (d.x * ca - d.z * sa, d.x * sa + d.z * ca);
      let dir = t * x + n * d.y + b * z;
      open += if occ.blocked(o, dir, K_SKY_REACH) {
        K_BOUNCE
      } else {
        1.0
      };
    }
    let sky_light = 1.0 - s.corners * (1.0 - open / K_SKY_RAYS as f32);
    // the sun from its 4 directions: each one's palette dark where it is in shadow; palette 0 by
    // how much of the sun reaching its way is not (a wall the sun never faces: as lit as the sky)
    let shade = (2.0 * s.sun).min(1.0);
    let (mut faced, mut reached) = (0f32, 0f32);
    for (k, d) in K_DIRECTIONS.iter().enumerate() {
      let d = Vec3::new(d[0], d[1], d[2]);
      let c = dot(n, d);
      let lit = c <= 0.0 || !occ.blocked(o + d * 0.02, d, K_SUN_REACH);
      if c > 0.0 {
        faced += c;
        if lit {
          reached += c;
        }
      }
      put(
        &mut out,
        k + 1,
        if lit { 1.0 } else { 1.0 - shade },
        [0.0; 3],
      );
    }
    let unshadowed = if faced > 0.0 {
      reached / faced
    } else {
      sky_light
    };
    let f0 = K_LIFT + (1.0 - K_LIFT) * ((1.0 - s.sun) * sky_light + s.sun * unshadowed);
    put(&mut out, 0, f0, [0.0; 3]);
  }
  if s.lamps {
    let mut add = [[0f32; 3]; 3];
    for l in lamps {
      let to = l.pos - v.p;
      let d = length(to);
      if d >= l.radius || d < 1e-4 {
        continue;
      }
      let dir = to * (1.0 / d);
      // a little round the side of what faces away
      let wrap = ((dot(n, dir) + 0.3) / 1.3).max(0.0);
      // mostly where the circle faces: a quarter beside it, nothing behind it
      let facing = ((1.0 - dot(l.dir, dir)) * 0.5).powi(2);
      if wrap * facing <= 0.0 || occ.blocked(o, dir, (d - 0.4).max(0.0)) {
        continue;
      }
      // bright near it, fading to nothing at its reach
      let f = (1.0 - (d / l.radius).powi(2)).powi(2) * wrap * facing * l.intensity;
      for ch in 0..3 {
        add[l.layer - 5][ch] += l.rgb[ch] * f;
      }
    }
    for (k, a) in add.iter().enumerate() {
      put(&mut out, 5 + k, 1.0, *a);
    }
  }
  out
}

/// a vertex's color at its brightest, as the editor's own view shows it (1: the texture as it is)
fn brightest(c: &[u8]) -> [f32; 3] {
  let mut best = [0f32; 3];
  for k in 0..8 {
    for ch in 0..3 {
      best[ch] = best[ch].max(c[k * 4 + ch] as f32 / 127.5);
    }
  }
  best
}

fn median(v: &mut [f32]) -> f32 {
  if v.is_empty() {
    return 1.0;
  }
  let mid = v.len() / 2;
  *v.select_nth_unstable_by(mid, f32::total_cmp).1
}

/// The elements whose light is computed (their indices): the level's geometry among `ids` and under
/// them, all of it when `ids` is empty (the world matrices of the last frame)
pub fn bake_targets(scene: &Scene, ids: &[u32]) -> Vec<usize> {
  let count = scene.cache().count.min(scene.nodes.len());
  let chosen: Option<std::collections::HashSet<usize>> = (!ids.is_empty()).then(|| {
    let mut set: std::collections::HashSet<usize> =
      ids.iter().filter_map(|&id| scene.index_of(id)).collect();
    for below in scene.descendants_of(ids) {
      set.extend(below.into_iter().filter_map(|id| scene.index_of(id)));
    }
    set
  });
  (0..count)
    .filter(|&i| level_geometry(scene, i) && chosen.as_ref().is_none_or(|c| c.contains(&i)))
    .collect()
}

/// A node's light before anything was computed: kept from the first computation (Node::unlit), else
/// its light now without the brightness set on it, else its colors lit as new geometry
fn unlit_of(scene: &Scene, i: usize, ratios: &dyn Fn() -> [f32; 8]) -> TodColors {
  let n = &scene.nodes[i];
  let mesh = n.mesh.as_ref().unwrap();
  if let Some(u) = n.unlit.as_ref().filter(|u| u.fits(mesh)) {
    return TodColors::clone(u);
  }
  if let Some(t) = n.tod.as_ref().filter(|t| t.fits(mesh)) {
    let k = brightness(n).max(0.05);
    let mut t = TodColors::clone(t);
    if (k - 1.0).abs() > 1e-4 {
      let mut p = TodPalette::clone(t.palette.as_ref().unwrap());
      for (b, x) in p.rgba.iter_mut().enumerate() {
        if b % 4 != 3 {
          *x = (*x as f32 / k).round().clamp(0.0, 255.0) as u8;
        }
      }
      t.palette = Some(Arc::new(p));
    }
    return t;
  }
  let ratios = ratios();
  let mut palette = TodPalette {
    local: true,
    ..Default::default()
  };
  let mut colors: HashMap<[u8; 32], u16> = HashMap::new();
  let mut t = TodColors::default();
  for p in &mesh.prims {
    let base_color = usize::try_from(p.material)
      .ok()
      .and_then(|m| scene.materials.get(m))
      .map_or(Vec4::new(1.0, 1.0, 1.0, 1.0), |m| m.base_color);
    let mut index = Vec::with_capacity(p.pos.len());
    for v in 0..p.pos.len() {
      let c = p
        .col
        .get(v)
        .copied()
        .unwrap_or(Vec4::new(1.0, 1.0, 1.0, 1.0));
      let shown = Vec4::new(
        c.x * base_color.x,
        c.y * base_color.y,
        c.z * base_color.z,
        c.w,
      );
      index.push(add_color(
        &mut colors,
        &mut palette,
        tod_from_color(shown, &ratios),
      ));
    }
    t.index.push(index);
  }
  t.palette = Some(Arc::new(palette));
  t
}

/// Computes the light of the elements among `ids` and under them (all the level's when empty), one
/// call: their palettes (the game view, the export) and their colors (the editor's own view).
pub fn bake_light(scene: &mut Scene, ids: &[u32], s: &BakeSettings) -> Result<BakeReport, String> {
  scene.begin_frame(); // the world matrices after the last changes
  let cache = scene.cache();
  let targets = bake_targets(scene, ids);
  let vertices: usize = targets
    .iter()
    .map(|&i| {
      scene.nodes[i]
        .mesh
        .as_ref()
        .unwrap()
        .prims
        .iter()
        .map(|p| p.pos.len())
        .sum::<usize>()
    })
    .sum();
  if vertices > K_BAKE_MAX_VERTICES {
    return Err(format!("{vertices} > {K_BAKE_MAX_VERTICES}"));
  }
  let lamps = lamps(scene);
  // the lamps alone: only what is between the elements and the lamps around them
  let region = (!s.daylight).then(|| {
    let reach = lamps.iter().map(|l| l.radius).fold(0.0, f32::max);
    let mut r = AABB::default();
    for &i in &targets {
      r.add_box(&cache.bounds[i]);
    }
    r.expanded(reach)
  });
  let occ = occluders(scene, region.as_ref());
  let sky = sky_directions();
  // the light new geometry gets from its colors: the level's (not what is being lit)
  let ratios = std::cell::OnceCell::new();
  let level_ratios = || {
    *ratios.get_or_init(|| {
      let is_target: std::collections::HashSet<usize> = targets.iter().copied().collect();
      let ids: Vec<u32> = (0..scene.nodes.len())
        .filter(|i| !is_target.contains(i))
        .map(|i| scene.nodes[i].id)
        .collect();
      tod_ratios(scene, &ids)
    })
  };

  // each element's vertices: its light before anything was computed, its light now
  let mut all: Vec<Vertex> = Vec::with_capacity(vertices);
  let mut unlits: Vec<Arc<TodColors>> = Vec::with_capacity(targets.len());
  for &i in &targets {
    let n = &scene.nodes[i];
    let mesh = n.mesh.as_ref().unwrap();
    let unlit = unlit_of(scene, i, &level_ratios);
    let current: &TodColors = n.tod.as_deref().filter(|t| t.fits(mesh)).unwrap_or(&unlit);
    let w = &cache.worlds[i];
    let color = |t: &TodColors, pi: usize, v: usize| -> [u8; 32] {
      let at = t.index[pi][v] as usize * 32;
      t.palette.as_ref().unwrap().rgba[at..at + 32]
        .try_into()
        .unwrap()
    };
    // its glows: far brighter than most of it
    let lum = |c: &[u8; 32]| {
      let b = brightest(c);
      (b[0] + b[1] + b[2]) / 3.0
    };
    let mut lums: Vec<f32> = Vec::new();
    for (pi, p) in mesh.prims.iter().enumerate() {
      for v in (0..p.pos.len()).step_by(3) {
        lums.push(lum(&color(&unlit, pi, v)));
      }
    }
    let glow_line = (median(&mut lums) * 1.6).max(0.9);
    for (pi, p) in mesh.prims.iter().enumerate() {
      for v in 0..p.pos.len() {
        let u = color(&unlit, pi, v);
        all.push(Vertex {
          p: w.point(p.pos[v]),
          n: world_normal(w, p.nrm.get(v)),
          unlit: u,
          current: color(current, pi, v),
          glow: lum(&u) > glow_line,
        });
      }
    }
    unlits.push(Arc::new(unlit));
  }

  // the rays, on every core
  let mut lit: Vec<[u8; 32]> = vec![[0; 32]; all.len()];
  let threads = std::thread::available_parallelism()
    .map_or(4, |n| n.get())
    .max(1);
  let chunk = all.len().div_ceil(threads).max(1);
  std::thread::scope(|sc| {
    for (vs, out) in all.chunks(chunk).zip(lit.chunks_mut(chunk)) {
      let (occ, lamps, sky) = (&occ, &lamps, &sky);
      sc.spawn(move || {
        for (v, o) in vs.iter().zip(out.iter_mut()) {
          *o = light(v, occ, lamps, sky, s);
        }
      });
    }
  });

  // each element's palette of its own, and its colors
  let mut at = 0;
  let mut report = BakeReport {
    lamps: lamps.len(),
    ..Default::default()
  };
  for (t, &i) in targets.iter().enumerate() {
    let mesh = scene.nodes[i].mesh.clone().unwrap();
    let mut palette = TodPalette {
      local: true,
      ..Default::default()
    };
    let mut colors: HashMap<[u8; 32], u16> = HashMap::new();
    let mut tod = TodColors::default();
    let mut full = false;
    for p in &mesh.prims {
      let mut index = Vec::with_capacity(p.pos.len());
      for _ in 0..p.pos.len() {
        let mut c = lit[at];
        at += 1;
        if colors.len() >= 65535 && !colors.contains_key(&c) {
          // ponytail: past 65535 colors an element's light is rounded; a terrain that large would
          // need splitting
          for b in c.iter_mut() {
            *b &= 0xf8;
          }
          full = colors.len() >= 65535 && !colors.contains_key(&c);
          if full {
            break;
          }
        }
        index.push(add_color(&mut colors, &mut palette, c));
      }
      if full {
        break;
      }
      tod.index.push(index);
    }
    if full {
      continue;
    }
    let shown = shown_colors(scene, &mesh, &palette.rgba, &tod.index);
    tod.palette = Some(Arc::new(palette));
    let n = &mut scene.nodes[i];
    let k = brightness(n);
    n.mesh = Some(Arc::new(shown));
    n.tod = Some(Arc::new(tod));
    n.unlit = Some(unlits[t].clone());
    n.extras[K_LIT_HERE] = Value::Bool(true);
    scale_light(n, k);
    report.nodes += 1;
    report.vertices += mesh.prims.iter().map(|p| p.pos.len()).sum::<usize>();
  }
  scene.begin_frame();
  Ok(report)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::math::Transform;
  use crate::scene::Node;
  use crate::scene::shapes::{ShapeParams, make_shape};

  fn add_box(s: &mut Scene, name: &str, size: Vec3, at: Vec3) -> u32 {
    s.add(Node {
      name: name.into(),
      kind: NodeKind::Render,
      mesh: Some(make_shape(
        &ShapeParams {
          kind: "box".into(),
          size,
          ..Default::default()
        },
        -1,
      )),
      local: Transform {
        t: at,
        ..Default::default()
      },
      ..Default::default()
    })
  }

  /// a flat ground of 1 m squares, `w` x `d` meters, its middle at the origin
  fn add_grid(s: &mut Scene, w: usize, d: usize) -> u32 {
    let mut p = crate::scene::Primitive::default();
    for z in 0..=d {
      for x in 0..=w {
        p.pos.push(Vec3::new(
          x as f32 - w as f32 / 2.0,
          0.0,
          z as f32 - d as f32 / 2.0,
        ));
        p.nrm.push(Vec3::new(0.0, 1.0, 0.0));
      }
    }
    for z in 0..d as u32 {
      for x in 0..w as u32 {
        let a = z * (w as u32 + 1) + x;
        let b = a + w as u32 + 1;
        p.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
      }
    }
    let mut mesh = crate::scene::Mesh::new();
    mesh.prims.push(p);
    s.add(Node {
      name: "ground".into(),
      kind: NodeKind::Render,
      mesh: Some(Arc::new(mesh)),
      ..Default::default()
    })
  }

  /// a vertex's palettes nearest to `at`, on the top of node `id`
  fn palettes_at(s: &Scene, id: u32, at: Vec3) -> [u8; 32] {
    let n = s.find(id).unwrap();
    let (mesh, tod) = (n.mesh.as_ref().unwrap(), n.tod.as_ref().unwrap());
    let w = s.world_of(id);
    let mut best = (f32::MAX, [0u8; 32]);
    for (pi, p) in mesh.prims.iter().enumerate() {
      for (v, &q) in p.pos.iter().enumerate() {
        let d = length(w.point(q) - at);
        let up = p.nrm.get(v).is_some_and(|n| n.y > 0.9);
        if up && d < best.0 {
          let c = tod.index[pi][v] as usize * 32;
          best = (
            d,
            tod.palette.as_ref().unwrap().rgba[c..c + 32]
              .try_into()
              .unwrap(),
          );
        }
      }
    }
    best.1
  }

  #[test]
  fn shadows_corners_and_lamps() {
    // a ground, a roof over part of it, a lamp lit at night near the other end
    let mut s = Scene::new();
    let ground = add_grid(&mut s, 40, 10);
    add_box(
      &mut s,
      "roof",
      Vec3::new(10.0, 0.5, 30.0),
      Vec3::new(-12.0, 4.0, 0.0),
    );
    let lamp = s.add(Node {
      name: "lamp".into(),
      kind: NodeKind::Actor,
      extras: json!({"etype": K_LAMP, K_LAMP_KEY: {"color": "ff4000", "radius": 6.0, "intensity": 2.0}}),
      local: Transform {
        t: Vec3::new(14.0, K_LAMP_HEIGHT, 0.0),
        ..Default::default()
      },
      ..Default::default()
    });
    let r = bake_light(&mut s, &[], &BakeSettings::default()).unwrap();
    assert_eq!((r.nodes, r.lamps), (2, 1), "{r:?}");
    // the ground under the roof: darker than in the open, out of the sun
    let open = palettes_at(&s, ground, Vec3::new(5.0, 0.0, 0.0));
    let under = palettes_at(&s, ground, Vec3::new(-12.0, 0.0, 0.0));
    assert!(
      open[0] > 110 && (under[0] as u32) < open[0] as u32 * 3 / 4,
      "{} {}",
      open[0],
      under[0]
    );
    // the high sun's palettes: none under the roof (the low sun's gets under its edge)
    assert!(
      open[8] > 10 && under[8] < open[8] / 3 && under[12] < open[12] / 3,
      "{:?} {:?}",
      &open[4..20],
      &under[4..20]
    );
    // the lamp: its color near it, at night (palette 5), nothing far from it
    let near = palettes_at(&s, ground, Vec3::new(14.0, 0.0, 0.0));
    assert!(
      near[20] > 60 && near[20] as u32 > near[21] as u32 * 2 && near[22] < 5,
      "{:?}",
      &near[20..24]
    );
    assert!(open[20] < 5, "{}", open[20]);
    // computing again changes nothing (its own color kept)
    let again = bake_light(&mut s, &[], &BakeSettings::default()).unwrap();
    assert_eq!(again.nodes, 2);
    assert_eq!(palettes_at(&s, ground, Vec3::new(-12.0, 0.0, 0.0)), under);
    // the lamps alone: the day's light kept, the lamp moved lights elsewhere
    s.find_mut(lamp).unwrap().local.t = Vec3::new(5.0, K_LAMP_HEIGHT, 0.0);
    let only = BakeSettings {
      daylight: false,
      ..Default::default()
    };
    bake_light(&mut s, &[ground], &only).unwrap();
    let moved = palettes_at(&s, ground, Vec3::new(5.0, 0.0, 0.0));
    assert!(
      moved[20] > 60 && moved[0] == open[0],
      "{} {}",
      moved[20],
      moved[0]
    );
    assert!(palettes_at(&s, ground, Vec3::new(14.0, 0.0, 0.0))[20] < 5);
    // turned to face up: the ground under it unlit
    s.find_mut(lamp).unwrap().local.r =
      crate::math::Quat::axis_angle(Vec3::new(1.0, 0.0, 0.0), std::f32::consts::PI);
    bake_light(&mut s, &[ground], &only).unwrap();
    assert!(palettes_at(&s, ground, Vec3::new(5.0, 0.0, 0.0))[20] < 5);
    // a light source of the game: no light of its own until changed
    let n = s.find_mut(lamp).unwrap();
    n.local.r = crate::math::Quat::default();
    let (t, r) = (n.local.t, n.local.r);
    n.extras[K_LAMP_GAME] =
      json!({"lamp": n.extras[K_LAMP_KEY], "t": [t.x, t.y, t.z], "r": [r.x, r.y, r.z, r.w]});
    assert_eq!(game_lamp_changed(s.find(lamp).unwrap()), Some(false));
    bake_light(&mut s, &[ground], &only).unwrap();
    assert!(palettes_at(&s, ground, Vec3::new(5.0, 0.0, 0.0))[20] < 5);
    s.find_mut(lamp).unwrap().extras[K_LAMP_KEY]["intensity"] = json!(1.5);
    assert_eq!(game_lamp_changed(s.find(lamp).unwrap()), Some(true));
    bake_light(&mut s, &[ground], &only).unwrap();
    assert!(palettes_at(&s, ground, Vec3::new(5.0, 0.0, 0.0))[20] > 60);
  }
}
