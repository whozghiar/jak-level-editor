//! The files of a level exported for Jak and Daxter ("jak1") or Jak II ("jak2"): what their level
//! builders read (goalc/build_level/jak1, jak2: `build-level`, `build-level2`), laid out as their
//! test-zone (custom_assets/<game>/levels/test-zone/, goal_src/<game>/levels/test-zone/). The decor,
//! its collision, the start and the checkpoints as continue points; what only Jak 3's export makes
//! (actors, zones, the level's code) is left out by write.rs, with a note each.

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
) -> String {
  let name = &o.name;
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
  \"art_groups\": [],
  \"custom_models\": [],
  \"ambients\": [],
";
  } else {
    j += &format!(
      "  \"base_region_id\": {base_id},
{regions_line}  \"art_groups\": [],
  \"custom_models\": [],
  \"textures\": [],
"
    );
  }
  j += "  \"actors\": []\n}\n";
  j
}

/// The DGO (`<name>.gd`): the level, and Jak 1's sky textures
pub(super) fn gd(game: &str, o: &LevelExportOptions) -> String {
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
/// (its fog nearer). The try in the game (game_test.rs) evaluates what is between `(define ` and
/// `(#when PC_PORT`.
pub(super) fn level_info(
  game: &str,
  o: &LevelExportOptions,
  start: (Vec3, f32),
  bottom: f32,
  checkpoints: &[(String, Vec3, f32)],
  haze: f32,
) -> String {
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
       :sky #t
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
    :sky #t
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
    :login-func #f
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

- `{install_dir}`: the level for OpenGOAL's level builder: `{name}.glb` (its decor and collision), `{name}.jsonc` (its names), `{name}.gd` (its DGO, {nick_upper}.DGO), `level-info.gc` (its definition in the game's code).

## Adding it to the game

1. Copy the folder `custom_assets` of this folder into your jak-project checkout: it merges with
   the folder of the same name there (nothing of the game is replaced: the level has a folder of
   its own).
2. In `goal_src/{game}/game.gp`, next to the lines of the test-zone:

   ```
",
    rep.meshes, rep.triangles, rep.collision_triangles,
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
5. Start the game there: start `gk -g {game} -- -boot -fakeiso -debug`, then in the REPL `(lt)` and
   `(start 'play (get-continue-by-name *game-info* \"{name}-start\"))`.

",
    num(o.start.x as f64),
    num(o.start.y as f64),
    num(o.start.z as f64)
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
  passes by). The objects, zones, behaviors, nav meshes and sounds set in the editor are made for
  Jak 3 alone for now: the notes above say what was left out.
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
