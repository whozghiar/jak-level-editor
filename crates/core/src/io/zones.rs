//! The zones of a level: boxes placed in the editor (a node's `og_zone`) that change the game while
//! Jak is in them. The export writes each one as regions of the level, the game's own way of doing
//! it (goal_src/jak3/engine/level/region.gc, its scripts run by engine/util/script.gc):
//! - water: the region tree `water`, read by water.gc: Jak wades and swims up to the box's top
//!   (`(water height <meters> (swim wade))`, Haven's sea too: its top at the ocean's 0 m), or up to
//!   the waves of a water of the game in it (`(water water-anim "<actor>" ...)`)
//! - the rest: the region tree `target` (Jak's position): a voice line of the game with its hint
//!   and a task closed when he enters; an ambient loop, a music and the follow camera's distance
//!   and height while he is inside
//!
//! What a zone can play: data/jak3/zones.json (tools/gen_zone_data.py); Jak 1's and Jak II's
//! musics and ambient loops too ("jak1-<name>", "jak2-<name>": io/game_audio, the level's own bank).
//!
//! A water zone is seen: its `look` (K_WATER_LOOKS) is a water texture of the game's levels, tinted
//! the color of that place's water, drawn on the zone in the editor and, by the export, as a
//! see-through surface at its top (water_surface); "ocean" (K_OCEAN_LOOK) is Haven's sea, which the
//! game's ocean draws (the export's `ocean`): no surface of its own.

use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::math::{AABB, Mat4, Vec2, Vec3, Vec4, cross, dot, length, normalize};
use crate::scene::{Mesh, NodeKind, Primitive};

/// A look of water: a water texture of a level of the game (`file`, a .glb of the library's jak3/
/// holding it, the image named `texture`), its color (`tint`: the water's color there, the vertex
/// colors), how see-through (`alpha`), meters per repeat of the texture, the levels whose water it
/// is (their names begin so)
pub struct WaterLook {
  pub id: &'static str,
  pub file: &'static str,
  pub texture: &'static str,
  pub tint: [f32; 3],
  pub alpha: f32,
  pub tile: f32,
  pub levels: &'static [&'static str],
}

/// The looks of water, the texture of the levels that have one (the city's canals are its ocean:
/// the sewers' still water tinted their green-blue)
pub const K_WATER_LOOKS: [WaterLook; 8] = [
  WaterLook {
    id: "city",
    file: "sewg/decor/sewg-background.glb",
    texture: "sewer-water-still-01-g-dest",
    tint: [0.48, 0.72, 0.68],
    alpha: 0.72,
    tile: 4.0,
    levels: &[
      "cty", "lcity", "hiphog", "vinroom", "onintent", "freehq", "gungame", "ltow", "lfac",
    ],
  },
  WaterLook {
    id: "sewer",
    file: "sewg/decor/sewg-background.glb",
    texture: "sewer-water-still-01-g-dest",
    tint: [0.55, 0.62, 0.32],
    alpha: 0.85,
    tile: 4.0,
    levels: &["sew"],
  },
  WaterLook {
    id: "oasis",
    file: "halfpipe/decor/halfpipe-background.glb",
    texture: "ya-water",
    tint: [0.85, 1.0, 1.0],
    alpha: 0.62,
    tile: 5.0,
    levels: &["was", "des", "oasis", "temple", "lwas", "halfpipe"],
  },
  WaterLook {
    id: "palace",
    file: "waspala/models/water-anim-waspala-thronesec-lod0.glb",
    texture: "waspala-water-dest",
    tint: [0.42, 0.66, 0.9],
    alpha: 0.6,
    tile: 3.0,
    levels: &["waspala"],
  },
  WaterLook {
    id: "forest",
    file: "wascitya/models/wascity-water-pump-lod0.glb",
    texture: "fora-water-dest",
    tint: [0.62, 0.86, 0.72],
    alpha: 0.66,
    tile: 3.0,
    levels: &["for", "lfor"],
  },
  WaterLook {
    id: "ruins",
    file: "rubblea2/decor/rubblea2-background.glb",
    texture: "rub-water-wave-01-dest",
    tint: [0.6, 0.72, 0.66],
    alpha: 0.7,
    tile: 3.0,
    levels: &["rubble", "ruins", "stadium", "mine", "prec", "factory"],
  },
  WaterLook {
    id: "nest",
    file: "nstb/models/water-anim-nst-lake-lod0.glb",
    texture: "nstb-water",
    tint: [0.8, 0.74, 0.46],
    alpha: 0.85,
    tile: 5.0,
    levels: &["nst", "lnst", "volcano", "tower"],
  },
  // Haven's sea: drawn by the game's ocean, the editor showing it as the city's water, darker
  WaterLook {
    id: K_OCEAN_LOOK,
    file: "sewg/decor/sewg-background.glb",
    texture: "sewer-water-still-01-g-dest",
    tint: [0.22, 0.45, 0.48],
    alpha: 0.8,
    tile: 8.0,
    levels: &[],
  },
];

/// The look of a water the game's ocean draws (Haven's sea): the export writes no surface for it
pub const K_OCEAN_LOOK: &str = "ocean";

/// What an element is for the game, as View, the Gameplay tab and the Zones tab sort them: the
/// gameplay elements "start", "checkpoint", "creature", "death_zone", "water" (Jak swims in it),
/// or "zone" (a box loading levels, playing a music, a sound, a voice line); None for the rest
pub fn gameplay_kind(kind: NodeKind, extras: &Value) -> Option<&'static str> {
  use crate::editor::arrange::{K_CHECKPOINT, K_SPAWN, K_START};
  match kind {
    NodeKind::Actor => match extras["etype"].as_str() {
      Some(K_START) => Some("start"),
      Some(K_CHECKPOINT) => Some("checkpoint"),
      Some(crate::scene::light_bake::K_LAMP) => Some("lamp"),
      _ if extras.get(K_SPAWN).is_some() => Some("creature"),
      _ => None,
    },
    NodeKind::Render if extras["og_decor"]["collision"]["event"] == "endlessfall" => {
      Some("death_zone")
    }
    NodeKind::Render => match extras.get("og_zone") {
      Some(z) if z.get("water").is_some() => Some("water"),
      Some(_) => Some("zone"),
      None => None,
    },
    _ => None,
  }
}

/// A box the game never draws (a zone, a death zone): the editor draws it see-through, in its color,
/// in the game view too (never with the level's decor, which the game view draws as the game does)
pub fn editor_only(kind: NodeKind, extras: &Value) -> bool {
  matches!(gameplay_kind(kind, extras), Some("zone" | "death_zone"))
}

/// What View shows: the gameplay elements (View > Gameplay), the zones (View > Zones), Haven's sea
/// (View > Ocean: the game's, and the water of the look "ocean"), the light sources (Lighting)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
  pub gameplay: bool,
  pub zones: bool,
  pub sea: bool,
  pub lights: bool,
}

impl Default for Shown {
  fn default() -> Self {
    Self {
      gameplay: true,
      zones: true,
      sea: true,
      lights: true,
    }
  }
}

/// A crate or a precursor orb of the three games (its actor: crate, market-crate, money, skill...;
/// a crate of Jak 1 kept as a prop that breaks): never drawn in the editor, exported all the same
pub fn is_pickup(kind: NodeKind, extras: &Value) -> bool {
  match kind {
    NodeKind::Actor => extras["etype"].as_str().is_some_and(|t| {
      matches!(t, "money" | "skill" | "orb-cache-top")
        || t.ends_with("crate")
        || t.starts_with("crate-")
    }),
    NodeKind::Render => crate::io::prop_actors::active(extras).1.is_some(),
    _ => false,
  }
}

/// Whether View shows an element (true for anything but the gameplay elements, the zones, the
/// crates and orbs)
pub fn view_shows(kind: NodeKind, extras: &Value, s: Shown) -> bool {
  if is_pickup(kind, extras) {
    return false;
  }
  match gameplay_kind(kind, extras) {
    None => true,
    Some("zone") => s.zones,
    Some("lamp") => s.lights,
    Some(_) if extras["og_zone"]["look"] == K_OCEAN_LOOK => s.sea,
    Some(_) => s.gameplay,
  }
}

/// Whether an element is of what a tab lets select: "gameplay" (its gameplay elements, not the
/// light sources of the Lighting tab), "zones" (its zones), "" anything
pub fn selectable_in(only: &str, kind: NodeKind, extras: &Value) -> bool {
  match (only, gameplay_kind(kind, extras)) {
    ("", _) => true,
    ("zones", k) => k == Some("zone"),
    ("gameplay", k) => k.is_some_and(|k| k != "zone" && k != "lamp"),
    _ => true,
  }
}

/// The look of water by its id (the city's when unknown)
pub fn water_look(id: &str) -> &'static WaterLook {
  K_WATER_LOOKS
    .iter()
    .find(|l| l.id == id)
    .unwrap_or(&K_WATER_LOOKS[0])
}

/// The look of the water of `level` (a level of the game): the city's for the others
pub fn water_look_for(level: &str) -> &'static WaterLook {
  K_WATER_LOOKS
    .iter()
    .find(|l| l.levels.iter().any(|p| level.starts_with(p)))
    .unwrap_or(&K_WATER_LOOKS[0])
}

/// What a zone does (all "" / 0: nothing)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zone {
  /// "swim" (Jak wades where it is shallow, swims where it is deep), "wade" (never deeper), ""
  pub water: String,
  /// an ambient loop of the game (or of Jak 1, Jak II: "jak1-<name>"), played while Jak is inside
  pub sound: String,
  /// a music of the game (or of Jak 1, Jak II), played while Jak is inside
  pub music: String,
  /// a voice line of the game (its hint shown with it), played once when Jak enters
  pub voice: String,
  /// the follow camera while Jak is inside: meters behind him, above him (0: the game's)
  pub camera_distance: f32,
  pub camera_height: f32,
  /// a task node of the game closed when Jak enters
  pub task: String,
  /// the look of its water (K_WATER_LOOKS: "" for a zone without water)
  pub look: String,
  /// the levels the game loads and shows when Jak enters, by name, separated by spaces (the
  /// city's center "ctywide-ff"); the levels it wanted already stay, as many as it holds (3, or as
  /// many as the zone loads), the zone's first: "" none
  pub loads: String,
  /// the levels the game lets go when Jak enters, separated by spaces: "" none
  pub unloads: String,
  /// what it is for, in a few words (the user's: the editor shows it, the game never reads it)
  pub description: String,
  /// the color it is drawn in, in the editor only: "rrggbb" ("" its default purple)
  pub color: String,
}

/// A zone's color "rrggbb" as r, g, b in 0..1 (None: not one)
pub fn zone_color(hex: &str) -> Option<[f32; 3]> {
  if hex.len() != 6 {
    return None;
  }
  let c = |i: usize| {
    u8::from_str_radix(&hex[i..i + 2], 16)
      .ok()
      .map(|v| v as f32 / 255.0)
  };
  Some([c(0)?, c(2)?, c(4)?])
}

/// level names as a script holds them, separated by spaces
fn clean_names(s: &str) -> String {
  s.split(|c: char| c.is_whitespace() || c == ',')
    .map(clean)
    .filter(|n| !n.is_empty())
    .take(8)
    .collect::<Vec<_>>()
    .join(" ")
}

/// a name as a script can hold it between quotes (the game's names: letters, digits, - and _)
fn clean(s: &str) -> String {
  s.chars()
    .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
    .take(64)
    .collect()
}

/// The zone of a node's extras (its `og_zone`); None when it is not a zone
pub fn zone_of(extras: &Value) -> Option<Zone> {
  let z = extras.get("og_zone").filter(|z| z.is_object())?;
  let s = |k: &str| clean(z.get(k).and_then(Value::as_str).unwrap_or_default());
  let f = |k: &str| {
    z.get(k)
      .and_then(Value::as_f64)
      .unwrap_or(0.0)
      .clamp(0.0, 200.0) as f32
  };
  let water = s("water");
  Some(Zone {
    water: if ["swim", "wade"].contains(&water.as_str()) {
      water
    } else {
      String::new()
    },
    sound: s("sound"),
    music: s("music"),
    voice: s("voice"),
    camera_distance: f("camera_distance"),
    camera_height: f("camera_height"),
    task: s("task"),
    look: s("look"),
    loads: clean_names(z.get("loads").and_then(Value::as_str).unwrap_or_default()),
    unloads: clean_names(z.get("unloads").and_then(Value::as_str).unwrap_or_default()),
    description: z
      .get("description")
      .and_then(Value::as_str)
      .unwrap_or_default()
      .chars()
      .map(|c| if c.is_control() { ' ' } else { c })
      .take(300)
      .collect::<String>()
      .trim()
      .to_string(),
    color: Some(s("color").to_ascii_lowercase())
      .filter(|c| zone_color(c).is_some())
      .unwrap_or_default(),
  })
}

/// What a node's `og_zone` holds for `z` (only what is set)
pub fn zone_json(z: &Zone) -> Value {
  let mut o = json!({});
  for (k, v) in [
    ("water", &z.water),
    ("sound", &z.sound),
    ("music", &z.music),
    ("voice", &z.voice),
    ("task", &z.task),
    ("look", &z.look),
    ("loads", &z.loads),
    ("unloads", &z.unloads),
    ("description", &z.description),
    ("color", &z.color),
  ] {
    if !v.is_empty() {
      o[k] = v.as_str().into();
    }
  }
  if z.camera_distance > 0.0 {
    o["camera_distance"] = z.camera_distance.into();
  }
  if z.camera_height > 0.0 {
    o["camera_height"] = z.camera_height.into();
  }
  o
}

/// meters as a script writes them: a float, 3 decimals at most
fn m(v: f32) -> String {
  let s = format!("{v:.3}");
  let s = s.trim_end_matches('0');
  if s.ends_with('.') {
    format!("{s}0")
  } else {
    s.to_string()
  }
}

/// forms run together
fn together(forms: &[String]) -> Option<String> {
  match forms.len() {
    0 => None,
    1 => Some(forms[0].clone()),
    _ => Some(format!("(begin {})", forms.join(" "))),
  }
}

/// The box of a zone in the world: its 6 faces (outward normal and its distance from the origin,
/// its 4 corners), its bounding sphere, its top
pub struct ZoneBox {
  pub faces: Vec<(Vec3, f32, [Vec3; 4])>,
  pub center: Vec3,
  pub radius: f32,
  pub top: f32,
  world: Mat4,
  local: AABB,
}

/// How far a water's region reaches above its surface: the game finds the water of Jak (of his
/// board) from points above him, and its own water regions reach 10 to 80 m higher than their
/// water; one ending at the surface loses the water a frame in two (a board bobs on it)
pub const K_WATER_REGION_ABOVE: f32 = 10.0;

impl ZoneBox {
  /// `local` (the mesh's bounds) placed by `world`
  pub fn new(world: &Mat4, local: &AABB) -> ZoneBox {
    let (l, h) = (local.lo, local.hi);
    let c = |x: f32, y: f32, z: f32| world.point(Vec3::new(x, y, z));
    let center = world.point(local.center());
    // each face's corners, in order around it
    let quads = [
      [
        c(l.x, l.y, l.z),
        c(l.x, h.y, l.z),
        c(l.x, h.y, h.z),
        c(l.x, l.y, h.z),
      ],
      [
        c(h.x, l.y, l.z),
        c(h.x, l.y, h.z),
        c(h.x, h.y, h.z),
        c(h.x, h.y, l.z),
      ],
      [
        c(l.x, l.y, l.z),
        c(l.x, l.y, h.z),
        c(h.x, l.y, h.z),
        c(h.x, l.y, l.z),
      ],
      [
        c(l.x, h.y, l.z),
        c(h.x, h.y, l.z),
        c(h.x, h.y, h.z),
        c(l.x, h.y, h.z),
      ],
      [
        c(l.x, l.y, l.z),
        c(h.x, l.y, l.z),
        c(h.x, h.y, l.z),
        c(l.x, h.y, l.z),
      ],
      [
        c(l.x, l.y, h.z),
        c(l.x, h.y, h.z),
        c(h.x, h.y, h.z),
        c(h.x, l.y, h.z),
      ],
    ];
    let mut faces = Vec::new();
    let (mut radius, mut top) = (0.0f32, f32::MIN);
    for q in quads {
      let mut n = normalize(cross(q[1] - q[0], q[3] - q[0]));
      let mid = (q[0] + q[1] + q[2] + q[3]) * 0.25;
      if dot(n, mid - center) < 0.0 {
        n = n * -1.0;
      }
      faces.push((n, dot(n, q[0]), q));
      for p in q {
        radius = radius.max(length(p - center));
        top = top.max(p.y);
      }
    }
    ZoneBox {
      faces,
      center,
      radius,
      top,
      world: *world,
      local: *local,
    }
  }

  /// Its extent seen from above: x0, z0, x1, z1 (meters)
  pub fn xz_bounds(&self) -> (f32, f32, f32, f32) {
    let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in self.faces.iter().flat_map(|f| f.2) {
      b = (b.0.min(p.x), b.1.min(p.z), b.2.max(p.x), b.3.max(p.z));
    }
    b
  }

  /// The same box `dy` meters taller at its top
  pub fn raised(&self, dy: f32) -> ZoneBox {
    let mut local = self.local;
    local.hi.y += dy / length(self.world.col3(1)).max(1e-6);
    ZoneBox::new(&self.world, &local)
  }

  /// `p` in the box, as the game tests it (region.gc: behind every face)
  pub fn contains(&self, p: Vec3) -> bool {
    self.faces.iter().all(|(n, w, _)| dot(p, *n) - w <= 0.0)
  }

  /// The region of the box for OpenGOAL's level builder (a volume), with its scripts
  fn region(&self, id: u32, scripts: &[(&str, String)]) -> Value {
    let v = |p: Vec3| json!([p.x, p.y, p.z]);
    let faces: Vec<Value> = self
      .faces
      .iter()
      // the corners as a strip (A B D C), as the game's own faces: region.gc tests a crossing in
      // the triangles (p0 p1 p2) and (p1 p2 p3), which would miss a quarter of a face going round
      .map(|(n, w, q)| {
        let strip = [q[0], q[1], q[3], q[2]].map(v);
        json!({"normal": [n.x, n.y, n.z, w], "points": strip})
      })
      .collect();
    let c = self.center;
    let mut r = json!({
      "id": id,
      "shape": "volume",
      "bsphere": [c.x, c.y, c.z, self.radius],
      "volume": {"faces": faces},
    });
    for (k, s) in scripts {
      r[*k] = s.as_str().into();
    }
    r
  }
}

/// The water seen at the top of a zone `b`: its top face in cells of 8 m at most (the game lights
/// each vertex), the texture repeating every `look.tile` meters along x and z, its vertices white
/// (the look's color is in its texture), drawing `material`
pub fn water_surface(b: &ZoneBox, look: &WaterLook, material: i32) -> Mesh {
  // the face looking up the most
  let top = b
    .faces
    .iter()
    .max_by(|a, c| a.0.y.total_cmp(&c.0.y))
    .map(|f| f.2)
    .unwrap_or_default();
  let along = |a: Vec3, c: Vec3| ((length(c - a) / 8.0).ceil() as usize).max(1);
  let (nu, nv) = (along(top[0], top[1]), along(top[0], top[3]));
  let at = |u: f32, v: f32| {
    let a = top[0] + (top[1] - top[0]) * u;
    let c = top[3] + (top[2] - top[3]) * u;
    a + (c - a) * v
  };
  let mut p = Primitive {
    material,
    ..Default::default()
  };
  let white = Vec4::new(1.0, 1.0, 1.0, 1.0);
  for j in 0..=nv {
    for i in 0..=nu {
      let q = at(i as f32 / nu as f32, j as f32 / nv as f32);
      p.pos.push(q);
      p.nrm.push(Vec3::new(0.0, 1.0, 0.0));
      p.uv.push(Vec2::new(q.x / look.tile, q.z / look.tile));
      p.col.push(white);
    }
  }
  let row = nu as u32 + 1;
  for j in 0..nv as u32 {
    for i in 0..nu as u32 {
      let k = j * row + i;
      // seen from above (counter-clockwise from +y)
      let quad = [k, k + row, k + row + 1, k, k + row + 1, k + 1];
      let up = cross(
        p.pos[(k + row) as usize] - p.pos[k as usize],
        p.pos[(k + 1) as usize] - p.pos[k as usize],
      );
      if up.y >= 0.0 {
        p.idx.extend(quad);
      } else {
        p.idx
          .extend([k, k + row + 1, k + row, k, k + 1, k + row + 1]);
      }
    }
  }
  let mut m = Mesh::new();
  m.name = "water-surface".into();
  m.prims.push(p);
  m
}

/// The water seen at the top of a zone of another shape than a box (a round basin's: a cylinder):
/// the triangles of `mesh` (placed by `world`) facing up at its top, the texture repeating every
/// `look.tile` meters along x and z, drawing `material`
pub fn water_surface_of(world: &Mat4, mesh: &Mesh, look: &WaterLook, material: i32) -> Mesh {
  let tris: Vec<[Vec3; 3]> = mesh
    .prims
    .iter()
    .flat_map(|p| {
      p.idx.chunks_exact(3).filter_map(move |t| {
        let v = |k: usize| p.pos.get(t[k] as usize).map(|&q| world.point(q));
        Some([v(0)?, v(1)?, v(2)?])
      })
    })
    .collect();
  let top = tris
    .iter()
    .flat_map(|t| t.iter().map(|q| q.y))
    .fold(f32::MIN, f32::max);
  let mut p = Primitive {
    material,
    ..Default::default()
  };
  for t in &tris {
    let n = cross(t[1] - t[0], t[2] - t[0]);
    if length(n) < 1e-9 || normalize(n).y.abs() < 0.95 || t.iter().any(|q| q.y < top - 0.05) {
      continue;
    }
    // seen from above
    let order = if n.y > 0.0 { [0, 1, 2] } else { [0, 2, 1] };
    for k in order {
      let q = t[k];
      p.idx.push(p.pos.len() as u32);
      p.pos.push(q);
      p.nrm.push(Vec3::new(0.0, 1.0, 0.0));
      p.uv.push(Vec2::new(q.x / look.tile, q.z / look.tile));
      p.col.push(Vec4::new(1.0, 1.0, 1.0, 1.0));
    }
  }
  let mut m = Mesh::new();
  m.name = "water-surface".into();
  m.prims.push(p);
  m
}

/// What the game draws of a zone (a node's `extras`, `world` and `mesh`): a water's surface at its
/// top (a box's in cells, another shape's own top), in the zone's material, its texture still (the
/// game animates the textures of its own levels only: the level builder gives a custom level's
/// none). None for a zone without water and Haven's sea (the game's ocean draws it). The export
/// writes it, the game view draws it.
pub fn zone_water_surface(extras: &Value, world: &Mat4, mesh: &Mesh) -> Option<Mesh> {
  let z = zone_of(extras)?;
  if z.water.is_empty() || z.look == K_OCEAN_LOOK {
    return None;
  }
  let material = mesh.prims.first().map_or(-1, |p| p.material);
  let look = water_look(&z.look);
  let boxed = extras["og_shape"]["kind"]
    .as_str()
    .is_none_or(|k| k == "box");
  Some(if boxed {
    water_surface(&ZoneBox::new(world, &mesh.bounds()), look, material)
  } else {
    water_surface_of(world, mesh, look, material)
  })
}

/// The code of `level` its zones' loads call (`(apply jle-<level>-zone-f<n>)` in their scripts:
/// a region's script runs only the game's script forms, and `apply` calls a function of no
/// argument): the levels a zone loads, first, then those the game wants already but the ones it
/// lets go, as many as it holds (3, or as many as the zone loads); those it loads shown. Each level
/// has its own: a function of a level let go is gone with it.
fn zone_levels_code(level: &str) -> String {
  format!(
    "(defun jle-{level}-zone-levels ((loads pair) (unloads pair))
  \"A zone's levels: those it loads, then those wanted already but the ones it lets go.\"
  (when (-> *level* border?)
    (let ((names (new 'static 'boxed-array :type symbol :length 10 :allocated-length 10))
          (n 0)
          (p loads)
          )
      (dotimes (i 10)
        (set! (-> names i) #f)
        )
      (while (and (not (null? p)) (< n 10))
        (set! (-> names n) (the-as symbol (car p)))
        (+! n 1)
        (set! p (cdr p))
        )
      (let ((most (max 3 n)))
        (dotimes (i 10)
          (let ((lev (-> *load-state* want i name)))
            (when (and lev (< n most) (not (member lev loads)) (not (member lev unloads)))
              (set! (-> names n) lev)
              (+! n 1)
              )
            )
          )
        )
      (want-levels *load-state* (-> names data))
      (set! p loads)
      (while (not (null? p))
        (want-display-level *load-state* (the-as symbol (car p)) 'display)
        (set! p (cdr p))
        )
      )
    )
  (none)
  )

"
  )
}

/// The code of `level` giving Haven's sea to its zones of the look "ocean" (`rects`: x0, z0, x1, z1
/// in meters), run when the level loads: the city's ocean map leaves out cells near the city
/// (along its walls the game draws no sea and finds no water). A 96 m cell it has nothing of gets
/// the open sea's (a cell whose 16 cells of 24 m are all sea), a 24 m cell left out a mask of sea
/// all over (no bit of land), so that the game draws its sea there as everywhere else. "" for no
/// rect.
pub fn ocean_fill_code(level: &str, rects: &[(f32, f32, f32, f32)]) -> String {
  if rects.is_empty() {
    return String::new();
  }
  let level = clean(level);
  let mut code = format!(
    "(defun jle-{level}-ocean-fill ((x0 float) (z0 float) (x1 float) (z1 float))
  \"Haven's sea over x0..x1, z0..z1 (meters) where the city's ocean map has none.\"
  (let ((map (the-as ocean-map *ocean-map-city*))
        (deep -1)
        )
    ;; a 96 m cell of open sea: its 16 cells of 24 m all sea, no bit of land
    (dotimes (i 2304)
      (let ((ti (-> map ocean-trans-indices data i)))
        (when (and (= deep -1) (!= (-> ti parent) -1))
          (let ((all #t))
            (dotimes (k 16)
              (let ((v (-> map ocean-near-indices data (-> ti child) data k)))
                (if (or (= v #xffff) (nonzero? (-> map ocean-mid-masks data v dword)))
                    (set! all #f)
                    )
                )
              )
            (if all
                (set! deep i)
                )
            )
          )
        )
      )
    (when (!= deep -1)
      (let* ((sea (-> map ocean-trans-indices data deep))
             (full (-> map ocean-near-indices data (-> sea child) data 0))
             (z z0)
             )
        (while (< z z1)
          (let ((x x0))
            (while (< x x1)
              (let* ((fx (- (* 4096.0 x) (-> map start-corner x)))
                     (fz (- (* 4096.0 z) (-> map start-corner z)))
                     (cx (the int (/ fx (meters 96))))
                     (cz (the int (/ fz (meters 96))))
                     )
                (when (and (>= fx 0.0) (>= fz 0.0) (< cx 48) (< cz 48))
                  (let ((ti (-> map ocean-trans-indices data (+ (* 48 cz) cx))))
                    (cond
                      ;; a 96 m cell the map has nothing of: the open sea's
                      ((= (-> ti parent) -1)
                       (set! (-> ti parent) (-> sea parent))
                       (set! (-> ti child) (-> sea child))
                       ;; and drawn: its bit of land cleared in the mask of its block of 768 m
                       (let ((mm (-> map ocean-mid-masks data (-> map ocean-mid-indices data (+ (* 6 (/ cz 8)) (/ cx 8))))))
                         (set! (-> mm mask (logand cz 7)) (logand (-> mm mask (logand cz 7)) (lognot (ash 1 (logand cx 7)))))
                         )
                       )
                      ;; one of its 24 m cells left out: a mask of sea all over
                      (else
                        (let ((k (+ (* 4 (logand (the int (/ fz (meters 24))) 3)) (logand (the int (/ fx (meters 24))) 3))))
                          (when (= (-> map ocean-near-indices data (-> ti child) data k) #xffff)
                            (set! (-> map ocean-near-indices data (-> ti child) data k) full)
                            )
                          )
                        )
                      )
                    )
                  )
                )
              (+! x 12.0)
              )
            )
          (+! z 12.0)
          )
        )
      )
    )
  (none)
  )

;; Haven's sea under the level's zones of the look \"ocean\", when the level loads
"
  );
  for (x0, z0, x1, z1) in rects {
    code += &format!(
      "(jle-{level}-ocean-fill {} {} {} {})\n",
      m(*x0),
      m(*z0),
      m(*x1),
      m(*z1)
    );
  }
  code.push('\n');
  code
}

/// The regions of zone `z` in `b`: (the region tree, the region); `water_actor` the name of a water
/// of the game in it (Jak swims in its waves), ids from `next_id`; the code its loads call added
/// to `code` (the code of `level`)
pub fn zone_regions(
  z: &Zone,
  b: &ZoneBox,
  water_actor: Option<&str>,
  next_id: &mut u32,
  level: &str,
  code: &mut String,
) -> Vec<(&'static str, Value)> {
  let mut out = Vec::new();
  let mut id = || {
    *next_id += 1;
    *next_id - 1
  };
  if !z.water.is_empty() {
    let how = if z.water == "wade" {
      "(wade)"
    } else {
      "(swim wade)"
    };
    // Haven's sea too (look "ocean") at the box's top: the city's own regions follow the ocean
    // (`(water ocean 0 ...)`), but in the game a board on them bobs (the water lost one frame in
    // two) and there is no water where the ocean is not drawn (along the city's walls)
    let water = match water_actor {
      Some(a) => format!("(water water-anim \"{}\" {how})", clean(a)),
      None => format!("(water height {} {how})", m(b.top)),
    };
    let reach = b.raised(K_WATER_REGION_ABOVE);
    out.push(("water", reach.region(id(), &[("on-inside", water)])));
  }
  let mut enter = Vec::new();
  if !z.voice.is_empty() {
    enter.push(format!("(talker-spawn \"{}\")", z.voice));
  }
  if !z.task.is_empty() {
    enter.push(format!("(task-close! \"{}\")", z.task));
  }
  if !z.loads.is_empty() || !z.unloads.is_empty() {
    let level = clean(level);
    if !code.contains(&format!("(defun jle-{level}-zone-levels ")) {
      *code += &zone_levels_code(&level);
    }
    // the level's zones' functions numbered in turn
    let k = code.matches(&format!("(defun jle-{level}-zone-f")).count();
    let f = format!("jle-{level}-zone-f{k}");
    *code += &format!(
      "(defun {f} ()
  (jle-{level}-zone-levels '({}) '({}))
  (none)
  )

",
      z.loads, z.unloads
    );
    enter.push(format!("(apply {f})"));
  }
  let mut inside = Vec::new();
  // its ambient loop and music, Jak 3's or Jak 1's and Jak II's (io/game_audio: the level's bank)
  super::game_audio::zone_forms(&z.sound, &z.music, level, &mut enter, &mut inside, code);
  let mut camera = |setting: &str, v: f32| {
    if v > 0.0 {
      inside.push(format!(
        "(setting-pers {setting} value (meters {}) mode (quote abs))",
        m(v)
      ));
    }
  };
  camera("string-min-length", z.camera_distance);
  camera("string-max-length", z.camera_distance);
  camera("string-min-height", z.camera_height);
  camera("string-max-height", z.camera_height);
  let mut scripts = Vec::new();
  if let Some(s) = together(&enter) {
    scripts.push(("on-enter", s));
  }
  if let Some(s) = together(&inside) {
    scripts.push(("on-inside", s));
  }
  if !scripts.is_empty() {
    out.push(("target", b.region(id(), &scripts)));
  }
  out
}

/// A voice line of the game: its name, who speaks (daxter, alert...), its hint's text id ("": none)
#[derive(Clone, Debug, Default)]
pub struct Voice {
  pub name: String,
  pub who: String,
  pub text: String,
}

/// An ambient loop of the game: its name, a level that plays it, the sound banks that level loads
#[derive(Clone, Debug, Default)]
pub struct Sound {
  pub name: String,
  pub level: String,
  pub banks: Vec<String>,
}

/// What a zone can play (data/jak3/zones.json)
#[derive(Clone, Debug, Default)]
pub struct ZoneChoices {
  pub musics: Vec<String>,
  pub voices: Vec<Voice>,
  pub sounds: Vec<Sound>,
}

impl ZoneChoices {
  pub fn from_json(j: &Value) -> ZoneChoices {
    let list = |k: &str| {
      j.get(k)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    };
    let s = |v: &Value, k: &str| {
      v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
    };
    ZoneChoices {
      musics: list("musics")
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect(),
      voices: list("voices")
        .iter()
        .map(|v| Voice {
          name: s(v, "name"),
          who: s(v, "who"),
          text: s(v, "text"),
        })
        .collect(),
      sounds: list("sounds")
        .iter()
        .map(|v| Sound {
          name: s(v, "name"),
          level: s(v, "level"),
          banks: v["banks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| b.as_str().map(String::from))
            .collect(),
        })
        .collect(),
    }
  }

  /// For the interface: {musics, voices: [{name, who, text}], sounds: [{name, level}]}
  pub fn to_json(&self) -> Value {
    json!({
      "musics": self.musics,
      "voices": self.voices.iter().map(|v| json!({"name": v.name, "who": v.who, "text": v.text})).collect::<Vec<_>>(),
      "sounds": self.sounds.iter().map(|s| json!({"name": s.name, "level": s.level})).collect::<Vec<_>>(),
    })
  }

  /// The sound banks the level must load for these ambient loops: the game loads 3 at most
  pub fn banks_for(&self, sounds: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in sounds {
      for b in self
        .sounds
        .iter()
        .filter(|s| &s.name == name)
        .flat_map(|s| &s.banks)
      {
        if !out.contains(b) {
          out.push(b.clone());
        }
      }
    }
    out.truncate(3);
    out
  }
}

/// data/jak3/zones.json, read once (empty lists when it is missing)
pub fn zone_choices() -> &'static ZoneChoices {
  static CHOICES: OnceLock<ZoneChoices> = OnceLock::new();
  CHOICES.get_or_init(|| {
    let path = super::game_data::data_dir().join("jak3").join("zones.json");
    let j = std::fs::read(&path)
      .ok()
      .and_then(|b| serde_json::from_slice(&b).ok())
      .unwrap_or_default();
    ZoneChoices::from_json(&j)
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::math::{Quat, Transform};

  #[test]
  fn crates_and_orbs_never_shown() {
    let actor = |t: &str| json!({ "etype": t });
    for t in [
      "crate",
      "market-crate",
      "crate-darkeco-cluster",
      "cranecrate",
      "money",
      "skill",
    ] {
      assert!(
        !view_shows(NodeKind::Actor, &actor(t), Shown::default()),
        "{t}"
      );
    }
    for t in [
      "crater-drifting-smoke-black-small-part",
      "burning-bush",
      "ecovent",
    ] {
      assert!(
        view_shows(NodeKind::Actor, &actor(t), Shown::default()),
        "{t}"
      );
    }
    // a crate of Jak 1 kept as a prop that breaks; a prop that only turns is shown
    let prop = |d: Value| json!({ "og_decor": d });
    let crate_prop = prop(json!({"break": {"strength": "wood", "contents": "orb", "count": 1}}));
    assert!(!view_shows(NodeKind::Render, &crate_prop, Shown::default()));
    let sail = prop(json!({"motion": {"axis": "x", "turn": 22.5}}));
    assert!(view_shows(NodeKind::Render, &sail, Shown::default()));
  }

  #[test]
  fn a_zone_written_as_the_games_regions() {
    // a box 10 x 4 x 6, its top 3 m up, turned 90 degrees
    let local = AABB {
      lo: Vec3::new(-5.0, -2.0, -3.0),
      hi: Vec3::new(5.0, 2.0, 3.0),
    };
    let world = Transform {
      t: Vec3::new(100.0, 1.0, 0.0),
      r: Quat::axis_angle(Vec3::new(0.0, 1.0, 0.0), std::f32::consts::FRAC_PI_2),
      ..Default::default()
    }
    .matrix();
    let b = ZoneBox::new(&world, &local);
    assert!((b.top - 3.0).abs() < 1e-4 && (b.radius - 38f32.sqrt()).abs() < 1e-3);
    // inside and outside as the game tests it: turned, it is 6 m along x and 10 along z
    assert!(b.contains(Vec3::new(102.5, 0.0, 4.5)));
    assert!(!b.contains(Vec3::new(104.0, 0.0, 0.0)) && !b.contains(Vec3::new(100.0, 3.5, 0.0)));
    // water up to its top; a voice and a task when Jak enters, a loop, a music, the camera inside
    let z = zone_of(&json!({"og_zone": {
      "water": "swim", "voice": "DSbop002", "task": "city-port-introduction",
      "sound": "port-ambient", "music": "city1", "camera_distance": 12, "camera_height": 4,
      "look": "city",
    }}))
    .unwrap();
    let mut id = 7;
    let mut code = String::new();
    let r = zone_regions(&z, &b, None, &mut id, "lv", &mut code);
    assert!(code.is_empty(), "no code for what scripts do");
    assert_eq!(id, 9);
    assert_eq!(r[0].0, "water");
    assert_eq!(r[0].1["on-inside"], "(water height 3.0 (swim wade))");
    assert_eq!(r[0].1["volume"]["faces"].as_array().unwrap().len(), 6);
    assert_eq!(r[1].0, "target");
    assert_eq!(
      r[1].1["on-enter"],
      "(begin (talker-spawn \"DSbop002\") (task-close! \"city-port-introduction\"))"
    );
    let inside = r[1].1["on-inside"].as_str().unwrap();
    assert!(inside.starts_with(
      "(begin (sound-play-loop \"port-ambient\") (setting-pers music mode (quote city1))"
    ));
    assert!(
      inside.contains("(setting-pers string-max-length value (meters 12.0) mode (quote abs))")
    );
    assert!(
      inside.contains("(setting-pers string-min-height value (meters 4.0) mode (quote abs))")
    );
    // a face: its corners as a strip (its diagonals p0 p3 and p1 p2 meet at its middle, as the
    // game's), its normal out of the box, w its distance from the origin along it
    for f in r[0].1["volume"]["faces"].as_array().unwrap() {
      let p = |i: usize, k: usize| f["points"][i][k].as_f64().unwrap();
      for k in 0..3 {
        assert!((p(0, k) + p(3, k) - p(1, k) - p(2, k)).abs() < 1e-4, "{f}");
      }
    }
    // the water's region reaches above its surface (3 m), as the game's: its top 13 m up; the
    // other regions end at the box
    let f = &r[0].1["volume"]["faces"][3];
    assert!((f["normal"][1].as_f64().unwrap() - 1.0).abs() < 1e-5);
    assert!((f["normal"][3].as_f64().unwrap() - 13.0).abs() < 1e-4);
    assert!((r[1].1["volume"]["faces"][3]["normal"][3].as_f64().unwrap() - 3.0).abs() < 1e-4);
    // a zone loading and letting go of levels: a function of the level's code its region applies,
    // the level's helper once
    let loading = zone_of(
      &json!({"og_zone": {"loads": "ctywide-ff, mydist  mybeach", "unloads": "ctysluma ctyindb"}}),
    )
    .unwrap();
    assert!(loading.loads == "ctywide-ff mydist mybeach" && loading.unloads == "ctysluma ctyindb");
    let r = zone_regions(&loading, &b, None, &mut id, "lv", &mut code);
    assert_eq!(r[0].1["on-enter"], "(apply jle-lv-zone-f0)");
    assert!(code.contains(
      "(defun jle-lv-zone-f0 ()
  (jle-lv-zone-levels '(ctywide-ff mydist mybeach) '(ctysluma ctyindb))"
    ));
    let unloading = zone_of(&json!({"og_zone": {"unloads": "mybeach"}})).unwrap();
    zone_regions(&unloading, &b, None, &mut id, "lv", &mut code);
    assert!(code.contains(
      "(defun jle-lv-zone-f1 ()
  (jle-lv-zone-levels '() '(mybeach))"
    ));
    assert_eq!(code.matches("(defun jle-lv-zone-levels ").count(), 1);
    assert_eq!(
      code.matches('(').count(),
      code.matches(')').count(),
      "{code}"
    );
    // a water of the game in it: Jak swims in its waves; wading only
    let wade = Zone {
      water: "wade".into(),
      ..Default::default()
    };
    let r = zone_regions(&wade, &b, Some("water-anim-1"), &mut id, "lv", &mut code);
    assert_eq!(r.len(), 1);
    assert_eq!(
      r[0].1["on-inside"],
      "(water water-anim \"water-anim-1\" (wade))"
    );
    // Haven's sea: at the box's top too (a board rides it steady, there is water where the ocean
    // is not drawn)
    let sea = Zone {
      water: "swim".into(),
      look: K_OCEAN_LOOK.into(),
      ..Default::default()
    };
    let r = zone_regions(&sea, &b, None, &mut id, "lv", &mut code);
    assert_eq!(r[0].1["on-inside"], "(water height 3.0 (swim wade))");
    // where the city's ocean map has no sea, the level's code gives it some, over the box seen
    // from above (turned: 6 m along x, 10 along z)
    let (x0, z0, x1, z1) = b.xz_bounds();
    assert!((x0 - 97.0).abs() < 1e-3 && (z0 + 5.0).abs() < 1e-3);
    assert!((x1 - 103.0).abs() < 1e-3 && (z1 - 5.0).abs() < 1e-3);
    let fill = ocean_fill_code("lv", &[b.xz_bounds()]);
    assert!(
      fill.contains("(defun jle-lv-ocean-fill ")
        && fill.contains("\n(jle-lv-ocean-fill 97.0 -5.0 103.0 5.0)\n")
    );
    assert_eq!(
      fill.matches('(').count(),
      fill.matches(')').count(),
      "{fill}"
    );
    assert!(ocean_fill_code("lv", &[]).is_empty());
    // its water seen: the top, 2 x 1 cells of 8 m at most for 10 x 6 m, white (its color in its
    // texture), the texture's size, facing up
    let city = water_look("city");
    let surface = water_surface(&b, city, 5);
    let p = &surface.prims[0];
    assert!(p.material == 5 && p.pos.len() == 6 && p.idx.len() == 12);
    assert!(p.pos.iter().all(|q| (q.y - 3.0).abs() < 1e-4));
    assert_eq!(p.col[0], Vec4::new(1.0, 1.0, 1.0, 1.0));
    let (a, c, d) = (
      p.pos[p.idx[0] as usize],
      p.pos[p.idx[1] as usize],
      p.pos[p.idx[2] as usize],
    );
    assert!(cross(c - a, d - a).y > 0.0);
    assert!((p.uv[0].x - p.pos[0].x / 4.0).abs() < 1e-5);
    // a round basin's water: the top of a cylinder, all its triangles up there, facing up
    let disc = crate::scene::shapes::make_shape(
      &crate::scene::shapes::ShapeParams {
        kind: "cylinder".into(),
        size: Vec3::new(8.0, 2.0, 8.0),
        sides: 12,
        ..Default::default()
      },
      3,
    );
    let round = water_surface_of(&Mat4::translate(Vec3::new(0.0, 1.0, 0.0)), &disc, city, 3);
    let q = &round.prims[0];
    assert!(
      q.idx.len() >= 30 && q.pos.iter().all(|v| (v.y - 3.0).abs() < 1e-4),
      "{}",
      q.idx.len()
    );
    for t in q.idx.chunks(3) {
      let (a, c, d) = (
        q.pos[t[0] as usize],
        q.pos[t[1] as usize],
        q.pos[t[2] as usize],
      );
      assert!(cross(c - a, d - a).y >= 0.0);
    }
    // the look of a level's water; unknown: the city's
    assert_eq!(water_look_for("sewg").id, "sewer");
    assert_eq!(water_look_for("ctysluma").id, "city");
    assert_eq!(water_look_for("wascitya").id, "oasis");
    assert_eq!(water_look("nope").id, "city");
    // what a script cannot hold is taken out of the names; what is set reads back
    let odd =
      zone_of(&json!({"og_zone": {"voice": "a\") (endlessfall", "water": "lava"}})).unwrap();
    assert!(odd.voice == "aendlessfall" && odd.water.is_empty());
    assert_eq!(zone_of(&json!({"og_zone": zone_json(&z)})).unwrap(), z);
    assert!(zone_of(&json!({})).is_none());
    let mut code = String::new();
    assert!(zone_regions(&Zone::default(), &b, None, &mut id, "lv", &mut code).is_empty());
  }

  #[test]
  fn the_banks_of_the_ambient_loops() {
    let c = ZoneChoices::from_json(&json!({
      "musics": ["city1"],
      "voices": [{"name": "DSbop002", "who": "daxter", "text": "press-to-jump"}],
      "sounds": [
        {"name": "port-ambient", "level": "ctyport", "banks": ["ctyporth"]},
        {"name": "forest-brook", "level": "foresta", "banks": ["forest1", "forest2", "forest3"]},
      ],
    }));
    assert_eq!(c.banks_for(&["port-ambient".into()]), ["ctyporth"]);
    // 3 at most, the first sounds' first
    assert_eq!(
      c.banks_for(&["port-ambient".into(), "forest-brook".into()]),
      ["ctyporth", "forest1", "forest2"]
    );
    assert_eq!(c.to_json()["voices"][0]["text"], "press-to-jump");
    // the shipped lists, when present
    let shipped = zone_choices();
    if !shipped.musics.is_empty() {
      assert!(shipped.musics.iter().any(|m| m == "city1"));
      assert!(shipped.voices.len() > 300 && shipped.sounds.len() > 40);
    }
  }
}
