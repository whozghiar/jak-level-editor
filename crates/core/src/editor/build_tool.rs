//! The Build tool: walls, gates, watchtowers, floors, ceilings and stairs of a zone's kit of
//! prefabs (editor/ramparts), built the way a strategy game or a life simulation builds them.
//! - Walls: the button held where a wall starts, the mouse drags it (its length whole modules, its
//!   way snapped by the gizmo's rotation step), let go: built. Once a module long its way is kept:
//!   the mouse turning aside puts a corner there and the wall goes on at a right angle, as many
//!   times as the mouse turns, all built when let go. A wall started on the end of a
//!   rampart of the same kit goes on with it, a corner where the user clicked; one started or
//!   ended on another corner joins it (ended on its own first corner: an enclosure).
//! - Gates and watchtowers: the wall (the corner) of a rampart under the cursor is replaced by the
//!   kit's gate (watchtower), in its own kit; clicked again, the wall comes back. Elsewhere a click
//!   places one on its own.
//! - Floors and ceilings: the button held drags a rectangle of tiles on the module's grid, lined up
//!   with the rampart corner nearby; a ceiling at the walls' top.
//! - Stairs: held at their foot, dragged the way they go up, as many flights as dragged (a click:
//!   one), as wide as the panel says; of the kit's stairs or of the game's (editor/stairs).
//!
//! A storey is the walls' height above the ground first built on. The view
//! (ui/render/build_tool.svelte.ts) draws `build_hover`'s pieces see-through and sends the button.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::groups::{group_tag, new_group_id, set_group_tag};
use super::ramparts::{K_RAMPART, RampartKit, RampartPiece, plan_rampart, yaw_along};
use super::stairs::{StairSource, plan_stairs};
use super::structures::{K_STRUCTURE, StructureParams};
use super::{Editor, ToolMode};
use crate::i18n::tr;
use crate::io::asset_library::merge_mesh;
use crate::io::catalog::{list_parts, part_mesh};
use crate::math::{Mat4, Quat, Ray, Vec3, normalize, ray_plane};
use crate::scene::pick::{PickFilter, pick};
use crate::scene::{Mesh, Primitive};
use crate::strf;

/// on each piece the Build tool placed outside a rampart (a floor or ceiling tile, stairs, a gate
/// or a watchtower on its own): {what, kit, at: the matrix it was placed at (a tile's: its cell)}
pub const K_BUILD: &str = "og_build";

/// the most tiles a side of one drag
const K_MAX_TILES: i32 = 40;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BuildWhat {
  #[default]
  Wall,
  Gate,
  Tower,
  Floor,
  Ceiling,
  Stairs,
}

impl BuildWhat {
  pub fn key(self) -> &'static str {
    match self {
      BuildWhat::Wall => "wall",
      BuildWhat::Gate => "gate",
      BuildWhat::Tower => "tower",
      BuildWhat::Floor => "floor",
      BuildWhat::Ceiling => "ceiling",
      BuildWhat::Stairs => "stairs",
    }
  }

  pub fn from_key(k: &str) -> Option<BuildWhat> {
    [
      BuildWhat::Wall,
      BuildWhat::Gate,
      BuildWhat::Tower,
      BuildWhat::Floor,
      BuildWhat::Ceiling,
      BuildWhat::Stairs,
    ]
    .into_iter()
    .find(|w| w.key() == k)
  }

  /// The kit piece a prefab's name is ("prefab-j3-ctyind-kit-gate"): its zone and the tool that
  /// builds with it (a corner, a wall: walls drawn)
  pub fn of_prefab(name: &str) -> Option<(String, BuildWhat)> {
    let (zone, piece) = name.strip_prefix("prefab-")?.rsplit_once("-kit-")?;
    let what = match piece {
      "corner" | "wall" | "wall-double" => BuildWhat::Wall,
      other => BuildWhat::from_key(other)?,
    };
    Some((zone.to_string(), what))
  }
}

/// The Build tool's state (Editor::build)
#[derive(Default)]
pub(crate) struct BuildState {
  pub what: BuildWhat,
  pub kit: String,
  /// 0: on the ground; 1, 2...: that many walls' heights above `base`
  pub storey: i32,
  /// the ground's height the last storey 0 was built on
  pub base: f32,
  /// degrees: the way of stairs, a gate on its own, a wall clicked without a drag (R)
  pub yaw: f32,
  /// dragged from a panel: one build, then back to selecting
  pub once: bool,
  /// stairs: the game's stair piece and its level ("": the kit's stairs), their width (0: one
  /// flight's)
  pub stairs_piece: String,
  pub stairs_level: String,
  pub stairs_width: f32,
  press: Option<Press>,
  /// the floors' last grid (a corner of it, its turn): the next floors line up with them
  grid: Option<(Vec3, f32)>,
  /// the kit's pieces drawn see-through, merged into the document once (by prefab path)
  meshes: HashMap<String, Arc<Mesh>>,
  /// the prefabs of the tool's kit (their meshes asked for)
  paths: Vec<String>,
  document: u64,
}

/// where the button went down
#[derive(Clone, Debug)]
struct Press {
  at: Vec3,
  /// the rampart corner it went down on
  on: Option<CornerAt>,
  /// floors and ceilings: their grid
  grid: (Vec3, f32),
  /// a wall: the way of its leg going on, once a module long; the corners where it turned
  lead: Option<Vec3>,
  turns: Vec<Vec3>,
}

/// a corner of a rampart in the level
#[derive(Clone, Debug)]
struct CornerAt {
  gid: u32,
  at: Vec3,
  /// one of its ends: Some(true) its first corner, Some(false) its last (an enclosure has none)
  end: Option<bool>,
  kit: String,
  /// degrees: the way of its wall there
  turn: f32,
}

/// what letting the button go does
enum Action {
  None,
  /// a new rampart: its params, its frame
  New(StructureParams, Mat4),
  /// a rampart made longer from one of its ends
  Extend {
    gid: u32,
    p: StructureParams,
    frame: Mat4,
    at_start: bool,
    end: Vec3,
    join: bool,
  },
  /// a rampart made again (a bay a gate, a corner a watchtower, and back)
  Set {
    gid: u32,
    p: StructureParams,
    frame: Mat4,
  },
  /// prefabs placed (path, matrix)
  Place(Vec<(String, Mat4)>),
  /// stairs (editor/stairs) with their foot there
  Stairs(StructureParams, Mat4),
}

struct Plan {
  action: Action,
  /// what it puts, drawn see-through
  ghosts: Vec<(String, Mat4)>,
  label: String,
}

impl Plan {
  fn none(label: String) -> Plan {
    Plan {
      action: Action::None,
      ghosts: Vec::new(),
      label,
    }
  }
}

fn yaw(deg: f32) -> Mat4 {
  Mat4::rotate(Quat::axis_angle(Vec3::new(0.0, 1.0, 0.0), deg.to_radians()))
}

/// the distance on the ground
fn flat(a: Vec3, b: Vec3) -> f32 {
  (a.x - b.x).hypot(a.z - b.z)
}

/// the kit's pieces the tool puts
fn kit_paths(kit: &RampartKit) -> Vec<String> {
  kit
    .paths
    .iter()
    .chain([&kit.floor, &kit.ceiling, &kit.stairs])
    .filter(|p| !p.is_empty())
    .cloned()
    .collect()
}

impl Editor {
  /// The Build tool with a zone's kit: Err when the kit is not complete or lacks that piece
  pub fn start_build(&mut self, what: BuildWhat, kit: &str, once: bool) -> Result<(), String> {
    let k = self.rampart_kit(kit)?;
    let lacks = match what {
      BuildWhat::Floor => k.floor.is_empty(),
      BuildWhat::Ceiling => k.ceiling.is_empty(),
      BuildWhat::Stairs => k.stairs.is_empty() && self.build.stairs_piece.is_empty(),
      _ => false,
    };
    if lacks {
      return Err(strf!(
        tr("build.tool.lacks"),
        kit,
        tr(&format!("build.tool.{}", what.key()))
      ));
    }
    self.stop_placement();
    self.stop_preview();
    match self.tool {
      ToolMode::Terrain => self.stop_terrain_brush(),
      ToolMode::Topology => self.stop_topology(),
      ToolMode::Collision => self.stop_collision_tool(),
      _ => {}
    }
    let b = &mut self.build;
    if b.kit != kit {
      b.grid = None;
    }
    b.what = what;
    b.kit = kit.into();
    b.once = once;
    b.press = None;
    b.paths = kit_paths(&k);
    self.tool = ToolMode::Build;
    self.build_meshes();
    Ok(())
  }

  /// Escape while the button is held: the drag dropped (false: none going on)
  pub(crate) fn build_cancel_press(&mut self) -> bool {
    self.build.press.take().is_some()
  }

  /// back to selecting
  pub fn stop_build(&mut self) {
    if self.tool == ToolMode::Build {
      self.tool = ToolMode::Select;
    }
    self.build.press = None;
  }

  /// A prefab's mesh drawn see-through, merged into the document once (asked for: None while it
  /// is read)
  fn build_mesh(&mut self, path: &str) -> Option<Arc<Mesh>> {
    if self.build.document != self.document_epoch {
      self.build.document = self.document_epoch;
      self.build.meshes.clear();
    }
    if let Some(m) = self.build.meshes.get(path) {
      return Some(m.clone());
    }
    // a block under stairs: a box 1 m across, its base's middle at its origin
    if path == "box" {
      let m = Arc::new(unit_box());
      self.build.meshes.insert(path.to_string(), m.clone());
      return Some(m);
    }
    // a piece of a level's decor: "part:<background>|<its name>"
    if let Some((bg, name)) = path.strip_prefix("part:").and_then(|p| p.split_once('|')) {
      let decor = self.decor_scene_of(bg)?;
      let part = list_parts(&decor).into_iter().find(|c| c.name == name)?;
      let mesh = part_mesh(&decor, &part)?;
      let m = merge_mesh(&mut self.scene, &mesh, &decor.textures, &decor.materials);
      self.build.meshes.insert(path.to_string(), m.clone());
      return Some(m);
    }
    let lm = self.catalog.store.model(path, true)?;
    let m = merge_mesh(&mut self.scene, &lm.mesh, &lm.textures, &lm.materials);
    self.build.meshes.insert(path.to_string(), m.clone());
    Some(m)
  }

  /// the tool's kit's meshes merged as they are read (the library's poll)
  pub(crate) fn build_meshes(&mut self) {
    for path in self.build.paths.clone() {
      self.build_mesh(&path);
    }
  }

  /// the Build tool waits for its kit's files
  pub(crate) fn build_waiting(&self) -> bool {
    self.tool == ToolMode::Build
      && (self.build.document != self.document_epoch
        || self
          .build
          .paths
          .iter()
          .any(|p| !self.build.meshes.contains_key(p) && !self.catalog.store.failed_model(p)))
  }

  /// the meshes it draws (the scene's answers serve them: mesh/<uid>)
  pub(crate) fn build_preview_meshes(&self) -> Vec<Arc<Mesh>> {
    if self.tool != ToolMode::Build || self.build.document != self.document_epoch {
      return Vec::new();
    }
    self.build.meshes.values().cloned().collect()
  }

  /// get_state.build while building: {what, kit, storey, base, u, h, tile, has: {floor, ceiling, stairs}}
  pub(crate) fn build_state(&mut self) -> Value {
    if self.tool != ToolMode::Build {
      return Value::Null;
    }
    let kit = self.rampart_kit(&self.build.kit.clone()).ok();
    let b = &self.build;
    json!({
      "what": b.what,
      "kit": b.kit,
      "storey": b.storey,
      "base": b.base,
      "yaw": b.yaw,
      "u": kit.as_ref().map(|k| k.u),
      "h": kit.as_ref().map(|k| k.h),
      "tile": kit.as_ref().map(|k| k.tile),
      "has": kit.as_ref().map(|k| json!({
        "floor": !k.floor.is_empty(), "ceiling": !k.ceiling.is_empty(), "stairs": !k.stairs.is_empty()
      })),
      "meshes": b.meshes.len(),
      "stairs": {"piece": b.stairs_piece, "level": b.stairs_level, "width": b.stairs_width},
    })
  }

  /// what get_state.build is made of (state_key)
  pub(crate) fn build_key(&self) -> Value {
    if self.tool != ToolMode::Build {
      return Value::Null;
    }
    let b = &self.build;
    json!([
      b.what,
      b.kit,
      b.storey,
      b.base,
      b.yaw,
      b.meshes.len(),
      b.document,
      b.stairs_piece,
      b.stairs_level,
      b.stairs_width
    ])
  }

  // ----------------------------------------------------------------------------------------------
  // where the cursor is
  // ----------------------------------------------------------------------------------------------

  /// the height of the storey built on (None: storey 0, the ground under the cursor)
  fn storey_height(&self, kit: &RampartKit) -> Option<f32> {
    (self.build.storey > 0).then_some(self.build.base + self.build.storey as f32 * kit.h)
  }

  /// what the Build tool built (the cursor looks through it to the ground)
  fn built_roots(&self) -> Vec<u32> {
    self
      .scene
      .nodes
      .iter()
      .filter(|n| n.extras.get(K_RAMPART).is_some() || n.extras.get(K_BUILD).is_some())
      .map(|n| n.id)
      .collect()
  }

  /// Where the cursor points: on the plane at `y`, else (storey 0) on the ground under it, through
  /// what was built, else on the plane y 0 not too far; snapped (x and z) with the gizmo's snap
  fn build_point(&self, ray: &Ray, y: Option<f32>) -> Option<Vec3> {
    let up = Vec3::new(0.0, 1.0, 0.0);
    let mut p = match y {
      Some(y) => match ray_plane(ray, Vec3::new(0.0, y, 0.0), up) {
        Some(t) if t > 0.0 && t < 4000.0 => ray.at(t),
        _ => return None,
      },
      None => {
        let f = PickFilter {
          actors: false,
          include_locked: true,
          exclude_list: self.built_roots(),
          ..Default::default()
        };
        let hit = pick(&self.scene, &Ray::new(ray.o, normalize(ray.d)), &f);
        if hit.hit() {
          hit.point
        } else {
          match ray_plane(ray, Vec3::default(), up) {
            Some(t) if t > 0.0 && t < 2000.0 => ray.at(t),
            _ => return None,
          }
        }
      }
    };
    // the gizmo's step, else half a meter: the kits' modules are whole meters
    let snap = &self.gizmo.snap;
    let s = if snap.enabled && snap.translate > 0.0 {
      snap.translate
    } else {
      0.5
    };
    p.x = (p.x / s).round() * s;
    p.z = (p.z / s).round() * s;
    Some(p)
  }

  /// the way of a wall or stairs: the gizmo's rotation step, else 15 degrees
  fn turn_step(&self) -> f32 {
    let snap = &self.gizmo.snap;
    if snap.enabled && snap.rotate_deg > 0.0 {
      snap.rotate_deg
    } else {
      15.0
    }
  }

  /// the ramparts of the level: their group, how they are made, their frame, their kit
  fn ramparts(&mut self) -> Vec<(u32, StructureParams, Mat4, RampartKit)> {
    let anchors: Vec<u32> = self
      .scene
      .nodes
      .iter()
      .filter(|n| {
        n.extras
          .get(K_STRUCTURE)
          .and_then(|s| s.get("kind"))
          .and_then(Value::as_str)
          == Some("rampart")
      })
      .map(|n| n.id)
      .collect();
    let mut kits: HashMap<String, RampartKit> = HashMap::new();
    let mut out = Vec::new();
    for id in anchors {
      let Some((gid, p, frame)) = self.structure_of(id) else {
        continue;
      };
      let kit = match kits.get(&p.kit) {
        Some(k) => k.clone(),
        None => match self.rampart_kit(&p.kit) {
          Ok(k) => {
            kits.insert(p.kit.clone(), k.clone());
            k
          }
          Err(_) => continue,
        },
      };
      out.push((gid, p, frame, kit));
    }
    out
  }

  /// rampart `gid`: how it is made, its frame
  fn rampart_of_group(&self, gid: u32) -> Option<(StructureParams, Mat4)> {
    let anchor = self
      .scene
      .nodes
      .iter()
      .find(|n| group_tag(n) == gid && n.extras.get(K_STRUCTURE).is_some())?;
    self.structure_of(anchor.id).map(|(_, p, f)| (p, f))
  }

  /// the rampart corner nearest `at` on the ground (within `radius` m, at about its height)
  fn corner_near(&mut self, at: Vec3, radius: f32) -> Option<CornerAt> {
    let mut best: Option<(f32, CornerAt)> = None;
    for (gid, p, frame, kit) in self.ramparts() {
      let plan = plan_rampart(&kit, &p);
      let n = plan.points.len();
      for (i, &pt) in plan.points.iter().enumerate() {
        let w = frame.point(pt);
        let d = flat(w, at);
        if d > radius || (w.y - at.y).abs() > kit.h * 0.5 || best.as_ref().is_some_and(|b| b.0 <= d)
        {
          continue;
        }
        let way = if i + 1 < n {
          plan.points[i + 1] - pt
        } else if i > 0 {
          pt - plan.points[i - 1]
        } else {
          Vec3::new(1.0, 0.0, 0.0)
        };
        let end = match () {
          _ if plan.closed => None,
          _ if i == 0 => Some(true),
          _ if i + 1 == n => Some(false),
          _ => None,
        };
        best = Some((
          d,
          CornerAt {
            gid,
            at: w,
            end,
            kit: p.kit.clone(),
            turn: yaw_along(frame.dir(way)),
          },
        ));
      }
    }
    best.map(|b| b.1)
  }

  /// the floors' grid at `p`: a rampart corner's nearby (its walls' way), else the last floors',
  /// else the world's
  fn grid_at(&mut self, p: Vec3, kit: &RampartKit) -> (Vec3, f32) {
    if let Some(c) = self.corner_near(p, kit.u * 3.0) {
      return (c.at, c.turn);
    }
    self.build.grid.unwrap_or((Vec3::default(), 0.0))
  }

  // ----------------------------------------------------------------------------------------------
  // what a press, a drag, a click would build
  // ----------------------------------------------------------------------------------------------

  fn build_plan(&mut self, ray: &Ray) -> Plan {
    let Ok(kit) = self.rampart_kit(&self.build.kit.clone()) else {
      return Plan::none(String::new());
    };
    let press = self.build.press.clone();
    let y = press
      .as_ref()
      .map(|p| p.at.y)
      .or_else(|| self.storey_height(&kit));
    let cursor = self.build_point(ray, y);
    match self.build.what {
      BuildWhat::Gate | BuildWhat::Tower => self.swap_plan(&kit, ray, cursor),
      what => {
        let Some(c) = cursor else {
          return Plan::none(String::new());
        };
        match what {
          BuildWhat::Wall => self.wall_plan(&kit, press.as_ref(), c),
          BuildWhat::Stairs => self.stairs_build_plan(&kit, press.as_ref(), c),
          _ => self.tiles_plan(&kit, press.as_ref(), c),
        }
      }
    }
  }

  /// A wall from where the button went down to the cursor: whole modules along the way dragged
  fn wall_plan(&mut self, kit: &RampartKit, press: Option<&Press>, cursor: Vec3) -> Plan {
    let Some(press) = press else {
      // where it would start: on a rampart's corner (it goes on from there), else a new corner
      return match self.corner_near(cursor, kit.u * 0.34) {
        Some(c) => Plan::none(
          tr(if c.end.is_some() && c.kit == kit.zone {
            "build.wall.go_on"
          } else {
            "build.wall.from_corner"
          })
          .to_string(),
        ),
        None => Plan {
          action: Action::None,
          ghosts: vec![(
            kit.path(RampartPiece::Corner).to_string(),
            Mat4::translate(cursor),
          )],
          label: tr("build.wall.start").to_string(),
        },
      };
    };
    let a = press.at;
    // the corners it turned at, its leg going on from the last one
    // the way the mouse drags from the start, snapped by the rotation step: the first leg's
    let snapped = {
      let step = self.turn_step();
      let deg = (yaw_along(Vec3::new(cursor.x - a.x, 0.0, cursor.z - a.z)) / step).round() * step;
      Vec3::new(deg.to_radians().cos(), 0.0, -deg.to_radians().sin())
    };
    let (lead, turns) = wall_turns(kit.u, a, press.lead, &press.turns, cursor, snapped);
    if let Some(p) = self.build.press.as_mut() {
      (p.lead, p.turns) = (lead, turns.clone());
    }
    let last = turns.last().copied().unwrap_or(a);
    let d = Vec3::new(cursor.x - last.x, 0.0, cursor.z - last.z);
    let len = d.x.hypot(d.z);
    let dragged = len > kit.u * 0.3 || !turns.is_empty();
    let way = match lead {
      Some(w) => w,
      None => {
        let mut deg = if dragged {
          yaw_along(d)
        } else {
          self.build.yaw
        };
        let step = self.turn_step();
        deg = (deg / step).round() * step;
        Vec3::new(deg.to_radians().cos(), 0.0, -deg.to_radians().sin())
      }
    };
    let n = if !dragged {
      1.0
    } else if lead.is_some() {
      ((d.x * way.x + d.z * way.z) / kit.u).round().max(0.0)
    } else {
      (len / kit.u).round().max(1.0)
    };
    let mut end = last + way * (n * kit.u);
    // ended on a rampart's corner: joined to it (on its own first one: closed)
    let join = self
      .corner_near(end, kit.u * 0.34)
      .filter(|c| flat(c.at, a) > 0.1);
    if let Some(c) = &join {
      end = Vec3::new(c.at.x, a.y, c.at.z);
    }
    // a rampart's end goes on with it while the wall is straight; turned, it is a wall of its own
    let cont = press
      .on
      .as_ref()
      .filter(|c| c.end.is_some() && c.kit == kit.zone && turns.is_empty())
      .cloned();
    // the new pieces alone, see-through: the corner it starts on and the one it joins are there
    let mut path = vec![[0.0, 0.0]];
    path.extend(turns.iter().map(|t| [t.x - a.x, t.z - a.z]));
    if flat(end, last) > 0.1 {
      path.push([end.x - a.x, end.z - a.z]);
    }
    let mut seg = StructureParams {
      kind: "rampart".into(),
      kit: kit.zone.clone(),
      path,
      ..Default::default()
    };
    if press.on.is_some() {
      seg.bare.push(0);
    }
    if join.is_some() {
      let last = plan_rampart(kit, &seg).corners - 1;
      seg.bare.push(last);
    }
    let frame = Mat4::translate(a);
    let plan = plan_rampart(kit, &seg);
    let ghosts = plan
      .pieces
      .iter()
      .map(|(piece, m, _)| (kit.path(*piece).to_string(), frame * *m))
      .collect();
    let walked: f32 = std::iter::once(a)
      .chain(turns.iter().copied())
      .chain(std::iter::once(end))
      .collect::<Vec<_>>()
      .windows(2)
      .map(|w| flat(w[1], w[0]))
      .sum();
    let mut label = strf!(tr("build.wall.length"), plan.bays, walked);
    let closes = matches!((&cont, &join), (Some(c), Some(j)) if j.gid == c.gid && j.end.is_some());
    if closes {
      label = format!("{label} - {}", tr("build.wall.closes"));
    } else if join.is_some() {
      label = format!("{label} - {}", tr("build.wall.joins"));
    }
    let action = match cont.and_then(|c| self.rampart_of_group(c.gid).map(|r| (c, r))) {
      Some((c, (p, frame))) => Action::Extend {
        gid: c.gid,
        p,
        frame,
        at_start: c.end == Some(true),
        end,
        join: join.is_some(),
      },
      None => Action::New(seg, frame),
    };
    Plan {
      action,
      ghosts,
      label,
    }
  }

  /// A gate on the wall under the cursor (a watchtower on the corner), in place of it; or one on
  /// its own where the cursor points
  fn swap_plan(&mut self, kit: &RampartKit, ray: &Ray, cursor: Option<Vec3>) -> Plan {
    let tower = self.build.what == BuildWhat::Tower;
    let hit = self.pick_surface(ray);
    if hit.hit() {
      let r = self.rampart_piece_of(hit.node);
      let piece = r["piece"].as_str().unwrap_or_default();
      let index = r["index"].as_i64().unwrap_or(-1) as i32;
      let fits = if tower {
        piece == "corner" || piece == "tower"
      } else {
        piece == "wall" || piece == "gate"
      };
      if fits
        && let Some((gid, p, frame)) = self.structure_of(hit.node)
        && let Ok(k) = self.rampart_kit(&p.kit)
      {
        let mut q = p.clone();
        let list = if tower { &mut q.towers } else { &mut q.gates };
        let adding = !list.contains(&index);
        if adding {
          list.push(index);
          list.sort_unstable();
        } else {
          list.retain(|&i| i != index);
        }
        // what it becomes, where the piece it replaces stands, of the rampart's own kit
        let becomes = match (tower, adding) {
          (true, true) => RampartPiece::Tower,
          (true, false) => RampartPiece::Corner,
          (false, true) => RampartPiece::Gate,
          (false, false) => RampartPiece::Wall,
        };
        let of_kind = |pc: RampartPiece| {
          if tower {
            matches!(pc, RampartPiece::Corner | RampartPiece::Tower)
          } else {
            matches!(pc, RampartPiece::Wall | RampartPiece::Gate)
          }
        };
        let ghosts = plan_rampart(&k, &p)
          .pieces
          .iter()
          .filter(|(pc, _, i)| *i == index && of_kind(*pc))
          .map(|(_, m, _)| (k.path(becomes).to_string(), frame * *m))
          .collect();
        let label = tr(match (tower, adding) {
          (true, true) => "build.tower.here",
          (true, false) => "build.tower.back",
          (false, true) => "build.gate.here",
          (false, false) => "build.gate.back",
        });
        return Plan {
          action: Action::Set { gid, p: q, frame },
          ghosts,
          label: label.to_string(),
        };
      }
    }
    let Some(at) = cursor else {
      return Plan::none(String::new());
    };
    let path = kit
      .path(if tower {
        RampartPiece::Tower
      } else {
        RampartPiece::Gate
      })
      .to_string();
    let m = Mat4::translate(at) * yaw(self.build.yaw);
    Plan {
      action: Action::Place(vec![(path.clone(), m)]),
      ghosts: vec![(path, m)],
      label: tr(if tower {
        "build.tower.alone"
      } else {
        "build.gate.alone"
      })
      .to_string(),
    }
  }

  /// Floor (ceiling) tiles over the rectangle from where the button went down to the cursor, on
  /// the grid of the kit's module; not where a tile already is
  fn tiles_plan(&mut self, kit: &RampartKit, press: Option<&Press>, cursor: Vec3) -> Plan {
    let ceiling = self.build.what == BuildWhat::Ceiling;
    let path = if ceiling { &kit.ceiling } else { &kit.floor }.clone();
    let (origin, deg) = match press {
      Some(p) => p.grid,
      None => self.grid_at(cursor, kit),
    };
    let g = Mat4::translate(Vec3::new(origin.x, 0.0, origin.z)) * yaw(deg);
    let inv = g.inverse();
    let u = kit.tile;
    let to = inv.point(cursor);
    let from = press.map_or(to, |p| {
      // a point on a line of the grid counts in the cell toward the cursor
      let l = inv.point(p.at);
      Vec3::new(
        l.x + (to.x - l.x).signum() * 0.01 * u,
        0.0,
        l.z + (to.z - l.z).signum() * 0.01 * u,
      )
    });
    let cell = |l: Vec3| ((l.x / u).floor() as i32, (l.z / u).floor() as i32);
    let ((i0, j0), (i1, j1)) = (cell(from), cell(to));
    let clamp = |a: i32, b: i32| (a.min(b), a.max(b).min(a.min(b) + K_MAX_TILES - 1));
    let ((ia, ib), (ja, jb)) = (clamp(i0, i1), clamp(j0, j1));
    let y = press.map_or(cursor.y, |p| p.at.y) + if ceiling { kit.h } else { 0.05 };
    // the floors and ceilings there already
    let slabs: Vec<Vec3> = self
      .scene
      .nodes
      .iter()
      .filter(|n| {
        n.extras
          .get(K_BUILD)
          .and_then(|b| b.get("what"))
          .and_then(Value::as_str)
          .is_some_and(|w| w == "floor" || w == "ceiling")
      })
      .map(|n| n.id)
      .collect::<Vec<_>>()
      .into_iter()
      .map(|id| self.scene.world_of(id).col3(3))
      .collect();
    let mut tiles = Vec::new();
    for i in ia..=ib {
      for j in ja..=jb {
        let c = g.point(Vec3::new((i as f32 + 0.5) * u, 0.0, (j as f32 + 0.5) * u));
        let at = Vec3::new(c.x, y, c.z);
        if slabs
          .iter()
          .any(|s| flat(*s, at) < u * 0.25 && (s.y - at.y).abs() < 0.6)
        {
          continue;
        }
        tiles.push((path.clone(), Mat4::translate(at) * yaw(deg)));
      }
    }
    let (w, d) = ((ib - ia + 1) as f32 * u, (jb - ja + 1) as f32 * u);
    let label = strf!(
      tr(if ceiling {
        "build.ceiling.tiles"
      } else {
        "build.floor.tiles"
      }),
      tiles.len(),
      w,
      d
    );
    Plan {
      action: Action::Place(tiles.clone()),
      ghosts: tiles,
      label,
    }
  }

  /// Stairs from where the button went down, going up the way dragged: as many flights as the
  /// drag is long (a click: one), as wide as the panel says; the kit's stairs or the game's
  fn stairs_build_plan(&mut self, kit: &RampartKit, press: Option<&Press>, cursor: Vec3) -> Plan {
    let a = press.map_or(cursor, |p| p.at);
    let d = Vec3::new(cursor.x - a.x, 0.0, cursor.z - a.z);
    let dragged = press.is_some() && d.x.hypot(d.z) > 1.0;
    let mut deg = if dragged {
      d.x.atan2(d.z).to_degrees()
    } else {
      self.build.yaw
    };
    let step = self.turn_step();
    deg = (deg / step).round() * step;
    let b = &self.build;
    let mut p = StructureParams {
      kind: "stairs".into(),
      kit: kit.zone.clone(),
      piece: b.stairs_piece.clone(),
      level: b.stairs_level.clone(),
      size: Vec3::new(b.stairs_width, 0.0, 0.0),
      ..Default::default()
    };
    let f = match self.stair_flight(&p) {
      Ok(f) => f,
      Err(e) if e == "reading" => return Plan::none(tr("build.house.reading").to_string()),
      Err(e) => return Plan::none(e),
    };
    if dragged {
      // the length dragged along their way: that many flights
      let (sin, cos) = deg.to_radians().sin_cos();
      let along = d.x * sin + d.z * cos;
      let n = (along / f.flight.run).round().clamp(1.0, 40.0);
      p.size.y = n * f.flight.rise;
    }
    let plan = plan_stairs(&f.flight, p.size.x, p.size.y);
    let foot = Mat4::translate(a) * yaw(deg);
    let key = match &f.source {
      StairSource::Part { background, part } => format!("part:{background}|{}", part.name),
      StairSource::Prefab(path) => path.clone(),
    };
    let mut ghosts: Vec<(String, Mat4)> = plan
      .flights
      .iter()
      .map(|m| (key.clone(), foot * *m))
      .collect();
    ghosts.extend(plan.blocks.iter().map(|(at, size)| {
      (
        "box".to_string(),
        foot * Mat4::translate(*at) * Mat4::scale(*size),
      )
    }));
    let label = strf!(tr("build.stairs.size"), plan.up, plan.size.y, plan.size.x);
    Plan {
      action: Action::Stairs(p, foot),
      ghosts,
      label,
    }
  }

  // ----------------------------------------------------------------------------------------------
  // building it
  // ----------------------------------------------------------------------------------------------

  fn build_do(&mut self, action: Action) -> Result<Vec<u32>, String> {
    match action {
      Action::None => Ok(Vec::new()),
      Action::New(p, frame) => self.build_rampart(&p, &frame).map(|r| r.0),
      Action::Extend {
        gid,
        p,
        frame,
        at_start,
        end,
        join,
      } => self.extend_rampart(gid, &p, &frame, at_start, &[end], join),
      Action::Set { gid, p, frame } => self.rebuild_rampart(gid, &p, &frame),
      Action::Place(items) => Ok(self.build_place(&items)),
      Action::Stairs(p, foot) => {
        let (roots, _) = self.build_stairs(&p, &foot)?;
        // the cursor looks through them to the ground
        let kit = self.build.kit.clone();
        for &id in &roots {
          if let Some(n) = self.scene.find_mut(id) {
            n.extras[K_BUILD] = json!({"what": "stairs", "kit": kit});
          }
        }
        Ok(roots)
      }
    }
  }

  /// prefabs placed in one group, one undo step, selected
  #[cfg(test)]
  pub(crate) fn build_place_items(&mut self, items: &[(String, Mat4)]) -> Vec<u32> {
    self.build_place(items)
  }

  /// prefabs placed in one group, one undo step, selected
  fn build_place(&mut self, items: &[(String, Mat4)]) -> Vec<u32> {
    if items.is_empty() {
      return Vec::new();
    }
    let (what, kit) = (self.build.what.key(), self.build.kit.clone());
    let saved = (self.tool, self.placing.placement.clone());
    self.begin_place_batch();
    let gid = new_group_id(&self.scene);
    let name = format!("{what}-{kit}");
    let mut roots = Vec::new();
    for (path, m) in items {
      self.start_placement(path, &name, false);
      let placed = self.place_at(m);
      for &id in &placed {
        if let Some(n) = self.scene.find_mut(id) {
          set_group_tag(n, gid, &name, false);
          n.extras[K_BUILD] = json!({"what": what, "kit": kit, "at": m.m});
        }
      }
      roots.extend(placed);
    }
    let label = strf!(tr(&format!("undo.build.{what}")), &kit);
    self.finish_place_batch(None, Some(label));
    (self.tool, self.placing.placement) = saved;
    self.selection = roots.iter().copied().collect();
    if let Some(&r) = roots.first() {
      self.primary = r;
    }
    roots
  }

  /// what a plan shows: {pieces: [{mesh, version, matrix}], label, ok}
  fn plan_json(&mut self, plan: &Plan) -> Value {
    let pieces: Vec<Value> = plan
      .ghosts
      .iter()
      .filter_map(|(path, m)| {
        let mesh = self.build_mesh(path)?;
        Some(json!({"mesh": mesh.uid as u32, "version": mesh.version as u32, "matrix": m}))
      })
      .collect();
    json!({
      "pieces": pieces,
      "label": plan.label,
      // red: nothing would be built (a corner where a wall would start is not nothing)
      "ok": !matches!(plan.action, Action::None) || !plan.ghosts.is_empty(),
      "pressed": self.build.press.is_some(),
    })
  }

  /// The Build tool's calls (api.rs): None when `name` is not one of them
  pub(crate) fn build_call(&mut self, name: &str, a: &Value) -> Option<Result<Value, String>> {
    let ray = || -> Option<Ray> {
      let v = |k: &str| serde_json::from_value::<Vec3>(a.get(k)?.clone()).ok();
      Some(Ray::new(v("origin")?, v("dir")?))
    };
    let s = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or_default();
    Some(match name {
      // {what, kit, once?, storey?}
      "start_build" => {
        let Some(what) = BuildWhat::from_key(s("what")) else {
          return Some(Err(
            "what: wall, gate, tower, floor, ceiling or stairs".into(),
          ));
        };
        let kit = if s("kit").is_empty() {
          self.build.kit.clone()
        } else {
          s("kit").to_string()
        };
        if let Some(st) = a.get("storey").and_then(Value::as_i64) {
          self.build.storey = st.clamp(0, 8) as i32;
        }
        let once = a.get("once").and_then(Value::as_bool).unwrap_or(false);
        self.start_build(what, &kit, once).map(|_| Value::Null)
      }
      "stop_build" => {
        self.stop_build();
        Ok(Value::Null)
      }
      // {storey?, yaw?, stairs_piece?, stairs_level?, stairs_width?}
      "set_build" => {
        if let Some(st) = a.get("storey").and_then(Value::as_i64) {
          self.build.storey = st.clamp(0, 8) as i32;
        }
        if let Some(p) = a.get("stairs_piece").and_then(Value::as_str) {
          self.build.stairs_piece = p.strip_suffix(".mb").unwrap_or(p).into();
          self.build.stairs_level = s("stairs_level").into();
        }
        if let Some(w) = a.get("stairs_width").and_then(Value::as_f64) {
          self.build.stairs_width = (w as f32).clamp(0.0, 120.0);
        }
        if let Some(y) = a.get("yaw").and_then(Value::as_f64) {
          self.build.yaw = (y as f32).rem_euclid(360.0);
        }
        Ok(Value::Null)
      }
      // {degrees}: R
      "build_turn" => {
        let d = a.get("degrees").and_then(Value::as_f64).unwrap_or(90.0) as f32;
        self.build.yaw = (self.build.yaw + d).rem_euclid(360.0);
        Ok(Value::Null)
      }
      // {origin, dir} -> what would be built: {pieces, label, ok, pressed} (null: not building)
      "build_hover" | "build_press" => {
        if self.tool != ToolMode::Build {
          return Some(Ok(Value::Null));
        }
        let Some(ray) = ray() else {
          return Some(Err("origin, dir: the cursor's ray".into()));
        };
        if name == "build_press" {
          self.build_press(&ray);
        }
        let plan = self.build_plan(&ray);
        Ok(self.plan_json(&plan))
      }
      // {origin, dir}: let go (or a click, a panel's drop): built -> {roots}
      "build_release" => {
        if self.tool != ToolMode::Build {
          return Some(Ok(json!({"roots": []})));
        }
        let Some(ray) = ray() else {
          return Some(Err("origin, dir: the cursor's ray".into()));
        };
        let plan = self.build_plan(&ray);
        if let Some(p) = self.build.press.take()
          && matches!(self.build.what, BuildWhat::Floor | BuildWhat::Ceiling)
        {
          self.build.grid = Some(p.grid);
        }
        let r = self.build_do(plan.action);
        if self.build.once {
          self.stop_build();
        }
        r.map(|roots| json!({"roots": roots}))
      }
      "build_cancel" => {
        self.build.press = None;
        Ok(Value::Null)
      }
      _ => return None,
    })
  }

  /// the button down: where, on what corner, on which grid
  fn build_press(&mut self, ray: &Ray) {
    self.build.press = None;
    let Ok(kit) = self.rampart_kit(&self.build.kit.clone()) else {
      return;
    };
    let y = self.storey_height(&kit);
    let Some(mut at) = self.build_point(ray, y) else {
      return;
    };
    if self.build.storey == 0 {
      self.build.base = at.y;
    }
    let on = if self.build.what == BuildWhat::Wall {
      self.corner_near(at, kit.u * 0.34)
    } else {
      None
    };
    if let Some(c) = &on {
      at = c.at;
    }
    let grid = if matches!(self.build.what, BuildWhat::Floor | BuildWhat::Ceiling) {
      self.grid_at(at, &kit)
    } else {
      (at, 0.0)
    };
    self.build.press = Some(Press {
      at,
      on,
      grid,
      lead: None,
      turns: Vec::new(),
    });
  }
}

/// A box 1 m across, its base's middle at its origin (the see-through block under stairs)
fn unit_box() -> Mesh {
  let mut p = Primitive::default();
  let faces = [
    (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
    (Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)),
    (Vec3::new(0.0, 0.0, 1.0), Vec3::new(-1.0, 0.0, 0.0)),
    (Vec3::new(0.0, 0.0, -1.0), Vec3::new(1.0, 0.0, 0.0)),
    (Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 0.0, 0.0)),
    (Vec3::new(0.0, -1.0, 0.0), Vec3::new(-1.0, 0.0, 0.0)),
  ];
  for (nrm, u) in faces {
    let v = crate::math::cross(nrm, u);
    let c = Vec3::new(0.0, 0.5, 0.0) + nrm * 0.5;
    let base = p.pos.len() as u32;
    for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
      p.pos.push(c + u * a + v * b);
      p.nrm.push(nrm);
    }
    p.idx
      .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
  }
  let mut m = Mesh::new();
  m.prims.push(p);
  m
}

#[cfg(test)]
#[path = "build_tool_tests.rs"]
mod tests;

/// A wall dragged: the way of its leg going on (kept once the leg is a module `u` long) and the
/// corners it turned at. The mouse a module aside of the leg puts a corner at the leg's last whole
/// module and turns the wall a right angle toward it; back over the last corner, that turn is
/// undone.
fn wall_turns(
  u: f32,
  start: Vec3,
  lead: Option<Vec3>,
  turns: &[Vec3],
  cursor: Vec3,
  snapped: Vec3,
) -> (Option<Vec3>, Vec<Vec3>) {
  let mut turns = turns.to_vec();
  let mut lead = lead;
  let last = turns.last().copied().unwrap_or(start);
  let d = Vec3::new(cursor.x - last.x, 0.0, cursor.z - last.z);
  let Some(way) = lead else {
    // its way (snapped) kept once a module long
    if d.x.hypot(d.z) >= u {
      lead = Some(snapped);
    }
    return (lead, turns);
  };
  let along = d.x * way.x + d.z * way.z;
  let side = Vec3::new(-way.z, 0.0, way.x);
  let aside = d.x * side.x + d.z * side.z;
  let n = (along / u).round();
  if aside.abs() > 0.6 * u && n >= 1.0 {
    // turned: a corner at the leg's end, the next leg at a right angle toward the mouse
    turns.push(last + way * (n * u));
    lead = Some(side * aside.signum());
  } else if along < -0.4 * u && !turns.is_empty() {
    // back over the last corner: that turn undone, the leg before it going on
    let gone = turns.pop().unwrap();
    let before = turns.last().copied().unwrap_or(start);
    let back = Vec3::new(gone.x - before.x, 0.0, gone.z - before.z);
    let l = back.x.hypot(back.z).max(1e-4);
    lead = Some(Vec3::new(back.x / l, 0.0, back.z / l));
  }
  (lead, turns)
}

#[cfg(test)]
mod wall_turn_tests {
  use super::*;

  #[test]
  fn a_wall_dragged_turns_at_right_angles() {
    let u = 10.0;
    let a = Vec3::default();
    const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
    // not a module yet: no way kept
    let (lead, turns) = wall_turns(u, a, None, &[], Vec3::new(5.0, 0.0, 0.0), X);
    assert!(lead.is_none() && turns.is_empty());
    // a module along x: kept
    let (lead, turns) = wall_turns(u, a, lead, &turns, Vec3::new(31.0, 0.0, 0.0), X);
    assert_eq!(lead, Some(Vec3::new(1.0, 0.0, 0.0)));
    // the mouse aside: a corner at 30 m, then along +z
    let (lead, turns) = wall_turns(u, a, lead, &turns, Vec3::new(31.0, 0.0, 9.0), X);
    assert_eq!(turns, vec![Vec3::new(30.0, 0.0, 0.0)]);
    assert_eq!(lead, Some(Vec3::new(0.0, 0.0, 1.0)));
    // back over it: undone
    let (lead, turns) = wall_turns(u, a, lead, &turns, Vec3::new(30.0, 0.0, -6.0), X);
    assert!(turns.is_empty());
    assert_eq!(lead, Some(Vec3::new(1.0, 0.0, 0.0)));
  }
}
