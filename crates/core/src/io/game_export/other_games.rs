//! The files of a level exported for Jak and Daxter ("jak1") or Jak II ("jak2"): what their level
//! builders read (goalc/build_level/jak1, jak2: `build-level`, `build-level2`), laid out as their
//! test-zone (custom_assets/<game>/levels/test-zone/, goal_src/<game>/levels/test-zone/). The decor,
//! its collision, the start and the checkpoints as continue points, the creatures placed (with their
//! code, models, nav meshes and patrols); what only Jak 3's export makes (its objects, zones,
//! behaviors) is left out by write.rs, with a note each.

use super::*;

/// The name of a game as its box has it
pub fn game_name(game: &str) -> &'static str {
  match game {
    "jak1" => "Jak and Daxter",
    "jak2" => "Jak II",
    _ => "Jak 3",
  }
}

/// Jak 1's sky: Sandover's, as the game's test-zone has it (its .jsonc's "sky" and "tex_remap"),
/// with the texture pages of village1 in its .gd, in village1's order
const K_JAK1_SKY_TPAGES: [u32; 5] = [398, 400, 399, 401, 1470];

/// `:x (meters ..) :y .. :z .. :w 1.0`, a position of the game's static vectors
fn vector_m(v: Vec3) -> String {
  format!(
    ":x {} :y {} :z {} :w 1.0",
    meters(v.x),
    meters(v.y),
    meters(v.z)
  )
}

/// The level for the builder (`<name>.jsonc`): Jak 1's reads `ambients` (required) and no regions;
/// Jak II's its `region_trees` (`regions_line`: OpenGOAL's builder dies without one)
pub(super) fn jsonc(
  game: &str,
  o: &LevelExportOptions,
  from: &str,
  auto_walls: bool,
  base_id: u32,
  regions_line: &str,
  art_groups: &[String],
  actors: &[String],
) -> String {
  let name = &o.name;
  let arts = art_groups
    .iter()
    .map(|a| format!("\"{a}\""))
    .collect::<Vec<_>>()
    .join(", ");
  let mut j = format!(
    "// {name}: exported by Jak Level Editor for {game_name} from {from}.
// To add it to the game: README.md, at the top of the export's folder.
{{
  \"long_name\": \"{name}\",
  \"iso_name\": \"{iso}\",
  \"nickname\": \"{nick}\",
  \"gltf_file\": \"custom_assets/{game}/levels/{name}/{name}.glb\",
  // the game's collision is in the file; the builder makes the rest from the decor's shape
  \"automatic_wall_detection\": {auto_walls},
  \"automatic_wall_angle\": 45.0,
  \"double_sided_collide\": false,
  \"base_id\": {base_id},
",
    game_name = game_name(game),
    iso = o.iso_name,
    nick = o.nickname,
  );
  if game == "jak1" {
    j +=
      "  // Sandover's sky, as the game's test-zone has it: the .gd lists village1's texture pages
  \"sky\": \"village1\",
  \"tex_remap\": \"village1\",
  \"textures\": [[\"village1-vis-alpha\"]],
  \"custom_models\": [],
  \"ambients\": [],
";
  } else {
    j += &format!(
      "  \"base_region_id\": {base_id},
{regions_line}  \"custom_models\": [],
  \"textures\": [],
"
    );
  }
  // the creatures: their models (art groups), their entities
  j += &format!("  \"art_groups\": [{arts}],\n  \"actors\": [");
  for (i, a) in actors.iter().enumerate() {
    j += if i == 0 { "\n    " } else { ",\n    " };
    j += a;
  }
  j += if actors.is_empty() {
    "]\n}\n"
  } else {
    "\n  ]\n}\n"
  };
  j
}

/// What the level's code (goal_src/<game>/levels/<name>/<name>-obs.gc) is compiled after in game.gp:
/// a file of the game's common code, as its test-zone's
pub fn code_dependency(game: &str) -> &'static str {
  match game {
    "jak2" => "process-focusable",
    _ => "entity-debug",
  }
}

/// The DGO (`<name>.gd`): Jak 1's sky textures, the game's code its creatures need (`code_files`),
/// the level's code (`code`: its file's stem), the art groups of its creatures, the level
pub(super) fn gd(
  game: &str,
  o: &LevelExportOptions,
  code_files: &[String],
  code: Option<&str>,
  art_groups: &[String],
) -> String {
  let mut gd = format!(
    ";; DGO definition file for {}, exported by Jak Level Editor for {}.\n(\"{}.DGO\"\n (\n",
    o.name,
    game_name(game),
    o.nickname.to_ascii_uppercase()
  );
  if game == "jak1" {
    for t in K_JAK1_SKY_TPAGES {
      gd += &format!("  \"tpage-{t}.go\"\n");
    }
  }
  for f in code_files {
    gd += &format!("  \"{f}.o\"\n");
  }
  if let Some(code) = code {
    gd += &format!("  \"{code}.o\"\n");
  }
  for ag in art_groups {
    gd += &format!("  \"{ag}.go\"\n");
  }
  gd += &format!("  \"{}.go\"\n  ))\n", o.name);
  gd
}

/// A continue point (where Jak starts or continues): `yaw` the way he faces, the camera 6 m behind
/// him and 3 m up, as Jak 3's (builder.rs)
fn continue_point(game: &str, name: &str, level: &str, at: Vec3, yaw: f32) -> String {
  let (s, c) = ((yaw / 2.0).sin(), (yaw / 2.0).cos());
  let cam = at + Quat::axis_angle(Vec3::new(0.0, 1.0, 0.0), yaw).rotate(Vec3::new(0.0, 3.0, -6.0));
  if game == "jak1" {
    return format!(
      "(new 'static 'continue-point
             :name \"{name}\"
             :level '{level}
             :trans (new 'static 'vector {})
             :quat (new 'static 'quaternion :y {} :w {})
             :camera-trans (new 'static 'vector {})
             :camera-rot (new 'static 'array float 9 1.0 0.0 0.0 0.0 1.0 0.0 0.0 0.0 1.0)
             :load-commands '()
             :vis-nick 'none
             :lev0 '{level}
             :disp0 'display
             :lev1 #f
             :disp1 #f)",
      vector_m(at),
      num(s as f64),
      num(c as f64),
      vector_m(cam),
    );
  }
  let none = "\n          (new 'static 'level-buffer-state :name #f :display? #f :force-vis? #f :force-inside? #f)";
  format!(
    "(new 'static 'continue-point
        :name \"{name}\"
        :level '{level}
        :trans (new 'static 'vector {})
        :quat (new 'static 'vector :y {} :w {})
        :camera-trans (new 'static 'vector {})
        :camera-rot (new 'static 'inline-array vector3s 3
          (new 'static 'vector3s :data (new 'static 'array float 3 1.0 0.0 0.0))
          (new 'static 'vector3s :data (new 'static 'array float 3 0.0 1.0 0.0))
          (new 'static 'vector3s :data (new 'static 'array float 3 0.0 0.0 1.0))
          )
        :on-goto #f
        :vis-nick #f
        :want (new 'static 'inline-array level-buffer-state 6
          (new 'static 'level-buffer-state :name '{level} :display? 'display :force-vis? #f :force-inside? #f){}
          )
        :want-sound (new 'static 'array symbol 3 #f #f #f)
        )",
    vector_m(at),
    num(s as f64),
    num(c as f64),
    vector_m(cam),
    none.repeat(5),
  )
}

/// The level's definition for the game's level-info.gc, as its test-zone's: its continue points
/// (`start`, the checkpoints: <name>-checkpoint-<n>), how low Jak falls (`bottom`), Jak II's haze
/// (its fog nearer), Jak II's `login`: its code (builder.rs level_login_code) called when the game
/// births it. The try in the game (game_test.rs) evaluates what is between `(define ` and
/// `(#when PC_PORT`.
pub(super) fn level_info(
  game: &str,
  o: &LevelExportOptions,
  start: (Vec3, f32),
  bottom: f32,
  checkpoints: &[(String, Vec3, f32)],
  haze: f32,
  sky: bool,
  login: bool,
) -> String {
  let sky = if sky { "#t" } else { "#f" };
  let (name, nick) = (&o.name, &o.nickname);
  let mut continues = continue_point(game, &format!("{name}-start"), name, start.0, start.1);
  for (k, (_, p, yaw)) in checkpoints.iter().enumerate() {
    continues += "\n        ";
    continues += &continue_point(
      game,
      &format!("{name}-checkpoint-{}", k + 1),
      name,
      *p + Vec3::new(0.0, 0.5, 0.0),
      *yaw,
    );
  }
  let define = if game == "jak1" {
    format!(
      "(define {name}
  (new 'static 'level-load-info
       :index 26 ;; the test-zone's: give it a number no other level has
       :name '{name}
       :visname '{name}-vis
       :nickname '{nick}
       :packages '()
       :sound-banks '()
       :music-bank #f
       :ambient-sounds '()
       :mood '*village1-mood*
       :mood-func 'update-mood-village1 ;; Sandover's, as the test-zone: its sky and its hours
       :ocean #f
       :sky {sky}
       :sun-fade 1.0
       :continues '({continues}
        )
       :tasks '()
       :priority 100
       :load-commands '()
       :alt-load-commands '()
       :bsp-mask #xffffffffffffffff
       :bsphere (new 'static 'sphere :w 167772160000.0)
       :bottom-height {bottom}
       :run-packages '()
       :wait-for-load #t
       )
  )",
      bottom = meters(bottom),
    )
  } else {
    let haze = haze.clamp(0.0, 1.0);
    let memory = match o.memory.as_str() {
      "medium" | "small-edge" | "small-center" => o.memory.as_str(),
      "tiny" => "small-edge",
      _ => "large",
    };
    let anims: String = [
      "tfrag", "pris", "shrub", "alpha", "water", "twarp", "pris2", "sprite", "map", "sky",
    ]
    .iter()
    .map(|a| format!("\n    :texture-anim-{a} #f"))
    .collect();
    format!(
      "(define {name}
  (new 'static 'level-load-info
    :index #x9e ;; the test-zone's: give it a number no other level has
    :name '{name}
    :visname '{name}-vis
    :nickname '{nick}
    :dbname '{name}
    :taskname 'default
    :packages '()
    :memory-mode (load-buffer-mode {memory})
    :music-bank #f
    :ambient-sounds '()
    :mood-func 'update-mood-default
    :mood-init #f
    :ocean #f
    :sky {sky}
    :use-camera-other #f
    :part-engine-max 16
    :continues '({continues}
      )
    :tasks '()
    :priority 100
    :load-commands '()
    :alt-load-commands '()
    :bsp-mask #xffffffffffffffff
    :buttom-height {bottom}
    :run-packages '()
    :wait-for-load #t
    :login-func {login_func}
    :activate-func #f
    :deactivate-func #f
    :kill-func #f
    :borrow-level (new 'static 'array symbol 2 #f #f)
    :borrow-display? (new 'static 'array symbol 2 #f #f)
    :base-task-mask (task-mask task0){anims}
    :draw-priority 10.0
    :fog-height (meters 80)
    :bigmap-id (bigmap-id city)
    :ocean-near-translucent? #t
    :ocean-far? #t
    :mood-range (new 'static 'mood-range :data (new 'static 'array float 4 0.0 1.0 {min_fog} 1.0))
    :max-rain 1.0
    :fog-mult {fog_mult}
    :ocean-alpha 1.0
    :extra-sound-bank #f
    )
  )",
      bottom = meters(bottom),
      login_func = if login {
        format!("'{name}-login")
      } else {
        "#f".into()
      },
      min_fog = num(haze as f64),
      fog_mult = num((1.0 - 0.75 * haze) as f64),
    )
  };
  format!(
    ";; add this at the end of goal_src/{game}/engine/level/level-info.gc\n\n{define}\n\n(#when PC_PORT\n  (cons! *level-load-list* '{name})\n  )\n"
  )
}

/// The README.md at the top of the export: how to add the level to the game
pub(super) fn readme(
  game: &str,
  scene: &Scene,
  o: &LevelExportOptions,
  rep: &LevelExportReport,
  game_gp: &[String],
) -> String {
  let (name, title) = (&o.name, game_name(game));
  let nick_upper = o.nickname.to_ascii_uppercase();
  let install_dir = format!("custom_assets/{game}/levels/{name}/");
  let from = if scene.settings.level.is_empty() {
    "a new level"
  } else {
    &scene.settings.level
  };
  let mut md = format!(
    "# {name} for {title}

Exported by Jak Level Editor from {from}: {} meshes ({} triangles), {} collision triangles of the game.

## What is in this folder

It is laid out like the jak-project checkout (OpenGOAL's source folder, the one with `goal_src` and
`custom_assets`) it goes into. OpenGOAL's own level builder for {title} builds it.

- `{install_dir}`: the level for OpenGOAL's level builder: `{name}.glb` (its decor and collision), `{name}.jsonc` (its names), `{name}.gd` (its DGO, {nick_upper}.DGO), `level-info.gc` (its definition in the game's code).{code}

## Adding it to the game

1. Copy the folder{folders} of this folder into your jak-project checkout: it merges with
   the folder of the same name there (nothing of the game is replaced: the level has a folder of
   its own).
2. In `goal_src/{game}/game.gp`, next to the lines of the test-zone:

   ```
",
    rep.meshes, rep.triangles, rep.collision_triangles,
    code = if rep.code_file.is_empty() {
      String::new()
    } else {
      format!(
        "\n- `goal_src/{game}/levels/{name}/{name}-obs.gc`: its code, for what the builder does not write: the tree its translucent surfaces are drawn through, its creatures' nav meshes, everything visible (else no creature is born)."
      )
    },
    folders = if rep.code_file.is_empty() {
      " `custom_assets`"
    } else {
      "s `custom_assets` and `goal_src`"
    },
  );
  for line in game_gp {
    md += &format!("   {line}\n");
  }
  md += &format!(
    "   ```

3. At the end of `goal_src/{game}/engine/level/level-info.gc`, add the definition of
   `{install_dir}level-info.gc` and give it an `:index` no other level has. The player starts at
   ({}, {}, {}) m.
4. Build the game: start the compiler (`goalc -g {game}`, or `task repl` in the checkout) and type
   `(mi)`.
5. Start the game there: start `gk -g {game} -- -boot -fakeiso -debug`, then in the REPL `(lt)`,{boundaries}
   `(start 'play (get-continue-by-name *game-info* \"{name}-start\"))`.

",
    num(o.start.x as f64),
    num(o.start.y as f64),
    num(o.start.z as f64),
    boundaries = if game == "jak1" {
      "\n   `(set! *load-boundary-list* #f)` (the game's load boundaries are lines of its own world:\n   crossing one loads the game's levels in place of this one) and"
    } else {
      " and"
    }
  );
  if !rep.notes.is_empty() {
    md += "## What the export changed\n\n";
    for note in &rep.notes {
      md += &format!(
        "- {}\n",
        strf!(tr_en(&note.key), note.count, note.detail.as_str())
      );
    }
    md += "\n";
  }
  md += &format!(
    "## Good to know

- A level for {title} gets what its level builder takes: the decor and its lighting (the 8 palettes
  of each vertex, which the game mixes with the hour of the day), its collision, where Jak starts
  and the checkpoints (continue points: the game starts Jak there, it does not take them as he
  passes by), the creatures placed (each with its code and model in the level's DGO, the nav mesh
  under it and a patrol around where it stands, set up by the level's code). The objects, zones,
  behaviors and sounds set in the editor are made for Jak 3 alone for now: the notes above say what
  was left out.
- The collision of the levels' own decor is the game's where the decor is still in place; where a
  piece was deleted, moved or hidden, it is taken out. The pieces placed or moved collide by their
  shape (invisible meshes `-collision-shape-*`, from both sides).
"
  );
  md += if game == "jak1" {
    "- The sky is Sandover's (village1), as the game's own test-zone has it: the `.gd` lists village1's
  texture pages, and the builder reads its sky from the game's `VI1.DGO`.
"
  } else {
    "- The level has one region that does nothing: OpenGOAL's builder needs one.
"
  };
  md
}

// --- the creatures of Jak 1 and Jak II --------------------------------------------------------------

/// The patrol of a creature of Jak 1 or Jak II (its res lump `path`): the nav enemies of both games
/// walk between its points once Jak is near (without one they stop for good). Where it stands, then
/// up to 4 points of the nav mesh `m` around it, 6 m away (3 m where the mesh is narrower), else
/// the middles of its nearest polygons
pub(super) fn patrol_path(m: &NavMeshData, at: Vec3) -> Value {
  let polys: Vec<Vec<Vec3>> = m
    .polys
    .iter()
    .filter(|p| p.pat & 1 == 0 && p.count >= 3)
    .map(|p| (0..p.count).map(|k| m.origin + m.verts[p.v[k]]).collect())
    .collect();
  let mean =
    |c: &Vec<Vec3>| c.iter().fold(Vec3::new(0.0, 0.0, 0.0), |a, &v| a + v) / c.len() as f32;
  // the polygon (convex) under a point: on the same side of each of its edges
  let under = |x: f32, z: f32| {
    polys.iter().find(|c| {
      let mut sign = 0.0f32;
      (0..c.len()).all(|k| {
        let (a, b) = (c[k], c[(k + 1) % c.len()]);
        let s = (b.x - a.x) * (z - a.z) - (b.z - a.z) * (x - a.x);
        if s.abs() < 1e-6 {
          return true;
        }
        if sign == 0.0 {
          sign = s.signum();
        }
        s.signum() == sign
      })
    })
  };
  let mut points = vec![at];
  let add = |p: Vec3, points: &mut Vec<Vec3>| {
    if points.len() < 5 && points.iter().all(|q| length(*q - p) > 1.0) {
      points.push(p);
    }
  };
  for r in [6.0f32, 3.0] {
    for k in [0, 2, 4, 6, 1, 3, 5, 7] {
      let a = k as f32 * std::f32::consts::FRAC_PI_4;
      let (x, z) = (at.x + r * a.cos(), at.z + r * a.sin());
      if let Some(c) = under(x, z) {
        add(Vec3::new(x, mean(c).y, z), &mut points);
      }
    }
  }
  // a mesh too narrow around it: the middles of its nearest polygons
  let mut mids: Vec<Vec3> = polys.iter().map(mean).collect();
  mids.sort_by(|a, b| length(*a - at).total_cmp(&length(*b - at)));
  for p in mids {
    if points.len() >= 3 {
      break;
    }
    add(p, &mut points);
  }
  let mut path = vec![json!("vector3m")];
  path.extend(points.iter().map(|p| json!([p.x, p.y, p.z])));
  Value::Array(path)
}

/// Jak 1's nav mesh of the editor's (engine/nav/navigate-h.gc): triangles facing up (its polygons
/// cut), at most 255 of them and of their corners, their neighbors, the route table (2 bits for each
/// pair of triangles: the side to leave the first by towards the second) and the tree find-poly
/// looks them up in; positions from its origin, the middle of its corners. Laid out as the Jak 1
/// add-on OpenGOAL Level Tools writes them (export/navmesh.py).
pub(super) struct Jak1Nav {
  origin: Vec3,
  radius: f32,
  verts: Vec<Vec3>,
  tris: Vec<[usize; 3]>,
  adj: Vec<[u8; 3]>,
  pats: Vec<u8>,
  route: Vec<u8>,
  /// center, half size, (left, right) byte offsets of a branch or the triangles of a leaf
  nodes: Vec<(Vec3, Vec3, Result<(usize, usize), Vec<usize>>)>,
}

impl Jak1Nav {
  /// None: no triangle, or over the game's 255 triangles or corners
  pub(super) fn new(m: &NavMeshData) -> Option<Self> {
    let mut tris: Vec<[usize; 3]> = Vec::new();
    let mut pats = Vec::new();
    for p in &m.polys {
      for k in 1..p.count.saturating_sub(1) {
        let (a, mut b, mut c) = (p.v[0], p.v[k], p.v[k + 1]);
        let (u, w) = (m.verts[b] - m.verts[a], m.verts[c] - m.verts[a]);
        // facing up as the game tests it (vector-3pt-cross!), else turned
        let y = u.z * w.x - u.x * w.z;
        if y.abs() < 1e-9 {
          continue;
        }
        if y < 0.0 {
          std::mem::swap(&mut b, &mut c);
        }
        tris.push([a, b, c]);
        pats.push(p.pat & 1);
      }
    }
    // the corners used, numbered again, around their middle
    let mut index: HashMap<usize, usize> = HashMap::new();
    let mut world: Vec<Vec3> = Vec::new();
    for t in &mut tris {
      for v in t.iter_mut() {
        *v = *index.entry(*v).or_insert_with(|| {
          world.push(m.origin + m.verts[*v]);
          world.len() - 1
        });
      }
    }
    let n = tris.len();
    if n == 0 || n > 255 || world.len() > 255 {
      return None;
    }
    let origin = world.iter().fold(Vec3::new(0.0, 0.0, 0.0), |a, &v| a + v) / world.len() as f32;
    let verts: Vec<Vec3> = world.iter().map(|&v| v - origin).collect();
    let radius = verts.iter().map(|&v| length(v)).fold(0.0, f32::max) + 5.0;
    // the neighbors: the triangle across each side (#xff none)
    let mut sides: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
      for k in 0..3 {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        sides.entry((a.min(b), a.max(b))).or_default().push(i);
      }
    }
    let adj: Vec<[u8; 3]> = tris
      .iter()
      .enumerate()
      .map(|(i, t)| {
        let mut out = [0xff; 3];
        for k in 0..3 {
          let (a, b) = (t[k], t[(k + 1) % 3]);
          if let Some(&o) = sides[&(a.min(b), a.max(b))].iter().find(|&&o| o != i) {
            out[k] = o as u8;
          }
        }
        out
      })
      .collect();
    // the route table: from each triangle, the side of the first step towards each other (3: none)
    let mut route = vec![0u8; (n * n * 2).div_ceil(8).div_ceil(4) * 4];
    for from in 0..n {
      let mut came: Vec<Option<(usize, usize)>> = vec![None; n];
      let mut seen = vec![false; n];
      seen[from] = true;
      let mut queue = std::collections::VecDeque::from([from]);
      while let Some(cur) = queue.pop_front() {
        for (side, &o) in adj[cur].iter().enumerate() {
          if o != 0xff && !seen[o as usize] {
            seen[o as usize] = true;
            came[o as usize] = Some((cur, side));
            queue.push_back(o as usize);
          }
        }
      }
      for to in 0..n {
        let mut hop = 3;
        if to != from && seen[to] {
          let mut at = to;
          while let Some((prev, side)) = came[at] {
            hop = side;
            if prev == from {
              break;
            }
            at = prev;
          }
        }
        let bit = (from * n + to) * 2;
        route[bit / 8] |= ((hop & 3) as u8) << (bit % 8);
      }
    }
    let mut nav = Self {
      origin,
      radius,
      verts,
      tris,
      adj,
      pats,
      route,
      nodes: Vec::new(),
    };
    nav.node((0..n).collect());
    Some(nav)
  }

  /// The node of the tree holding the triangles `ids` (its index): a leaf for 8 at most, else a
  /// branch splitting them in two along the box's longer side
  fn node(&mut self, mut ids: Vec<usize>) -> usize {
    let mut b = AABB::default();
    for &t in &ids {
      for &v in &self.tris[t] {
        b.add(self.verts[v]);
      }
    }
    let at = self.nodes.len();
    let half = (b.hi - b.lo) * 0.5 + Vec3::new(1.0, 5.0, 1.0);
    self
      .nodes
      .push(((b.lo + b.hi) * 0.5, half, Err(Vec::new())));
    if ids.len() <= 8 {
      self.nodes[at].2 = Err(ids);
      return at;
    }
    let along_x = b.hi.x - b.lo.x >= b.hi.z - b.lo.z;
    let mid = |t: usize| {
      self.tris[t]
        .iter()
        .map(|&v| {
          if along_x {
            self.verts[v].x
          } else {
            self.verts[v].z
          }
        })
        .sum::<f32>()
    };
    ids.sort_by(|a, b| mid(*a).total_cmp(&mid(*b)));
    let right = ids.split_off(ids.len() / 2);
    let l = self.node(ids);
    let r = self.node(right);
    self.nodes[at].2 = Ok((l * 48, r * 48));
    at
  }

  /// `(new 'static 'nav-mesh ...)`
  pub(super) fn code(&self) -> String {
    let v3 = |v: Vec3, k: &str| {
      format!(
        ":{k}-x {} :{k}-y {} :{k}-z {}",
        meters(v.x),
        meters(v.y),
        meters(v.z)
      )
    };
    let o = self.origin;
    let mut s = format!(
      "(new 'static 'nav-mesh
    :bounds (new 'static 'sphere :x {} :y {} :z {} :w {})
    :origin (new 'static 'vector {})
    :node-count {n}
    :nodes (new 'static 'inline-array nav-node {n}",
      meters(o.x),
      meters(o.y),
      meters(o.z),
      meters(self.radius),
      vector_m(o),
      n = self.nodes.len()
    );
    for (c, r, kind) in &self.nodes {
      s += &format!(
        "\n      (new 'static 'nav-node {} {} ",
        v3(*c, "center"),
        v3(*r, "radius")
      );
      s += &match kind {
        Ok((l, r)) => format!(":type 0 :left-offset {l} :right-offset {r})"),
        Err(t) => {
          let b: Vec<String> = (0..8)
            .map(|k| format!("#x{:x}", t.get(k).copied().unwrap_or(0)))
            .collect();
          format!(
            ":type 1 :num-tris {} :first-tris (new 'static 'array uint8 4 {}) :last-tris (new 'static 'array uint8 4 {}))",
            t.len(),
            b[..4].join(" "),
            b[4..].join(" ")
          )
        }
      };
    }
    s += &format!(
      ")\n    :vertex-count {n}\n    :vertex (new 'static 'inline-array nav-vertex {n}",
      n = self.verts.len()
    );
    for &v in &self.verts {
      s += &format!("\n      (new 'static 'nav-vertex {})", vector_m(v));
    }
    s += &format!(
      ")\n    :poly-count {n}\n    :poly (new 'static 'inline-array nav-poly {n}",
      n = self.tris.len()
    );
    for (i, ((t, a), pat)) in self.tris.iter().zip(&self.adj).zip(&self.pats).enumerate() {
      s += &format!(
        "\n      (new 'static 'nav-poly :id #x{i:x} :vertex (new 'static 'array uint8 3 #x{:x} #x{:x} #x{:x}) :adj-poly (new 'static 'array uint8 3 #x{:x} #x{:x} #x{:x}) :pat {pat})",
        t[0], t[1], t[2], a[0], a[1], a[2]
      );
    }
    s += &format!(
      ")\n    :route (new 'static 'inline-array vector4ub {}",
      self.route.len() / 4
    );
    for q in self.route.chunks(4) {
      s += &format!(
        "\n      (new 'static 'vector4ub :data (new 'static 'array uint8 4 #x{:x} #x{:x} #x{:x} #x{:x}))",
        q[0], q[1], q[2], q[3]
      );
    }
    s + ")\n    )"
  }
}

/// Jak 1's level code for its creatures: its nav meshes (`navs`: (its name, the mesh)), and
/// `<name>-login`, run once the game has its bsp: the creatures' entities given their nav meshes
/// (`links`: an actor's name, its mesh in `navs`) before they are born, everything visible (no
/// visibility data: with the PC setting "PS2 actor vis", on by default, no actor of the level is
/// born). Jak 1's level definition calls nothing of a level's own: its mood function, called every
/// frame, is this code's from the moment it is loaded, calling the login, then Sandover's.
pub(super) fn jak1_creature_code(
  name: &str,
  navs: &[(String, &Jak1Nav)],
  links: &[(String, usize)],
) -> String {
  let mut code = String::new();
  for (nav, mesh) in navs {
    code += &format!(
      ";; a nav mesh, where its creatures walk\n(define *{name}-{nav}* {})\n\n",
      mesh.code()
    );
  }
  let mut set = String::new();
  for (actor, k) in links {
    set += &format!(
      "\n                ((string= actor \"{actor}\") (set! (-> e nav-mesh) *{name}-{}*))",
      navs[*k].0
    );
  }
  let set = if set.is_empty() {
    String::new()
  } else {
    format!(
      "      ;; the creatures' nav meshes, before they are born
      (let ((actors (-> bsp actors)))
        (when (nonzero? actors)
          (dotimes (i (-> actors length))
            (let* ((e (-> actors data i actor))
                   (actor (res-lump-struct e 'name string))
                   )
              (cond{set}
                )
              )
            )
          )
        )
"
    )
  };
  code += &format!(
    ";; the list of what is visible: everything, filled by {name}-login
(define *{name}-vis* (new 'static 'array uint32 512))

;; What OpenGOAL's level builder does not write in the level, set once the game has its bsp
(defun {name}-login ((lev level))
  (let ((bsp (-> lev bsp)))
    (when (zero? (-> bsp visible-list-length))
{set}      ;; everything visible: the game copies this list in the level's vis-bits every frame
      (mem-set32! (the-as pointer *{name}-vis*) 512 -1)
      (set! (-> bsp all-visible-list) (the-as (pointer uint16) *{name}-vis*))
      (set! (-> bsp visible-list-length) 2048)
      )
    )
  (none)
  )

;; the level's mood function, every frame: its login once its bsp is there, then Sandover's
(defun {name}-mood ((ctx mood-context) (time float) (index int))
  (let ((lev (-> *level* level index)))
    (if (and (= (-> lev name) '{name}) (or (= (-> lev status) 'alive) (= (-> lev status) 'active)))
        ({name}-login lev)
        )
    )
  (update-mood-village1 ctx time index)
  (none)
  )

;; the level loading this code: its mood function from now on
(let ((lev (level-get *level* '{name})))
  (if lev
      (set! (-> lev mood-func) {name}-mood)
      )
  )
"
  );
  code
}
