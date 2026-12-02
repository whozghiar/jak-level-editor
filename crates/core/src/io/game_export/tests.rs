use super::*;
use crate::io::asset_library::AssetLibrary;
use crate::io::game_data::tests::real_data;
use crate::io::test_library::{
  glb_accessor_bytes, make_box, make_floor, read_glb_json, real_library, temp_dir,
};
use crate::scene::story::{StoryView, apply_story};
use crate::scene::{AlphaMode, Material, TodColors, TodPalette};

fn read_text(p: &Path) -> String {
  std::fs::read_to_string(p).unwrap_or_default()
}

/// a .jsonc of the builder, its comment lines left out
fn read_jsonc(p: &Path) -> Value {
  let text = read_text(p);
  let lines: Vec<&str> = text
    .lines()
    .filter(|l| !l.trim_start().starts_with("//"))
    .collect();
  serde_json::from_str(&lines.join("\n")).unwrap_or(Value::Null)
}

/// the nodes of a .glb by name: their extras
fn glb_extras(glb: &Value) -> HashMap<String, Value> {
  glb["nodes"]
    .as_array()
    .into_iter()
    .flatten()
    .map(|n| {
      (
        n["name"].as_str().unwrap_or_default().to_string(),
        n.get("extras").cloned().unwrap_or_else(|| json!({})),
      )
    })
    .collect()
}

fn render(name: &str, mesh: Arc<Mesh>, parent: u32, at: Vec3) -> Node {
  let mut n = Node {
    name: name.into(),
    kind: NodeKind::Render,
    parent,
    mesh: Some(mesh),
    ..Default::default()
  };
  n.local.t = at;
  n
}

fn group(name: &str) -> Node {
  Node {
    name: name.into(),
    kind: NodeKind::Group,
    ..Default::default()
  }
}

#[test]
fn surfaces_as_the_builder_takes_them() {
  let (wall, loss) = builder_surface(0x5cc8); // stone wall, nopilot
  assert!(wall.material == 0 && wall.mode == 1 && wall.event == 0 && loss == "nopilot");
  assert_eq!(builder_surface((28 << 10) | (13 << 18)).1, "rail"); // hdwood, rail
  let (hdwood, loss) = builder_surface(28 << 10);
  assert!(hdwood.material == 6 && loss == "hdwood");
  let (wood, loss) = builder_surface((6 << 10) | (1 << 16) | 4); // wood, nolos, noedge
  assert!(
    wood.material == 6 && wood.nolineofsight && wood.noedge && loss.is_empty(),
    "export: collision surfaces as the builder takes them (Jak 1's fields), what is lost said"
  );
}

#[test]
fn lumps_as_the_builder_reads_them() {
  let v = builder_lump_value;
  assert_eq!(v(&json!("abc"), "string"), json!("abc"));
  assert_eq!(v(&json!("'steel"), "symbol"), json!("'steel"));
  assert_eq!(
    v(&json!(["'a", "'b"]), "symbol"),
    json!(["symbol", "a", "b"])
  );
  assert_eq!(v(&json!(1.5), "float"), json!(["float", 1.5]));
  assert_eq!(v(&json!([3, 4]), "uint8"), json!(["uint32", 3, 4]));
  assert_eq!(
    v(&json!([1, 2, 3, 4]), "vector"),
    json!(["vector", [1.0, 2.0, 3.0, 4.0]])
  );
  assert_eq!(
    v(&json!("'citb-bunny"), "type"),
    json!(["type", "citb-bunny"])
  );
  assert_eq!(
    v(&json!("(want-load 'a)"), "pair"),
    json!(["pair", "(want-load 'a)"])
  );
  assert_eq!(v(&json!(3), ""), json!(["int32", 3]));
  assert!(v(&json!([1]), "actor-group").is_null());
  // the regions' scripts: their integers as floats, not inside a string
  assert_eq!(
    builder_script("(want-vis 'a 2 -3 \"x 4\") (b 1.5)"),
    "(want-vis 'a 2.0 -3.0 \"x 4\") (b 1.5)"
  );
  assert!(
    default_nickname("my-test") == "mte"
      && default_nickname("a") == "max"
      && default_iso_name("my-test") == "MYTEST"
      && default_iso_name("--") == "CUSTOM"
      && num(-0.00001) == "0.0"
      && num(1115.82081) == "1115.8208"
      && num(2.0) == "2.0"
  );
}

/// a small level: its shell with the game's collision, a box placed, actors; then the same in
/// place of ctyindb (src/app/selftest.cpp)
#[test]
fn a_small_level() {
  let data = real_data();
  let tmp = temp_dir("game-export");
  let mut s = Scene::new();
  s.settings.level = "testlvl".into();
  // blended with its texture's alpha, as the levels' materials nearly all are: still a wall
  let m = Material {
    name: "stone".into(),
    alpha: AlphaMode::Blend,
    base_color: crate::math::Vec4::new(2.0, 2.0, 2.0, 2.0), // a level's (the PS2's colors)
    ..Default::default()
  };
  let mat = s.add_material(m.clone());
  let glass = s.add_material(Material {
    name: "glass".into(),
    translucent: true, // drawn by the game without writing its depth
    ..m
  });
  let tfrag_id = s.add(group("testlvl-tfrag-normal"));
  let mut floor = render(
    "testlvl-floor",
    make_floor(mat),
    tfrag_id,
    Vec3::new(0.0, 0.0, 0.0),
  );
  {
    // its lighting in the game: one color, each of its 8 palettes recognizable
    let mut pal = TodPalette::default();
    for k in 0..8u8 {
      pal.rgba.extend([10 + k, 20 + k, 30 + k, 128]);
    }
    floor.tod = Some(Arc::new(TodColors {
      palette: Some(Arc::new(pal)),
      index: vec![vec![0; floor.mesh.as_ref().unwrap().prims[0].pos.len()]],
    }));
  }
  s.add(floor);
  let col_group = s.add(group("testlvl-collision"));
  let mut col_mesh = make_floor(-1);
  Arc::make_mut(&mut col_mesh).prims[0].tri_pat = vec![0x5cc8, 28 << 10];
  s.add(Node {
    name: "testlvl-collision-0".into(),
    kind: NodeKind::Collision,
    parent: col_group,
    mesh: Some(col_mesh),
    ..Default::default()
  });
  let mut bx = render("box-1", make_box("box", mat), 0, Vec3::new(10.0, 0.0, 0.0));
  bx.local.s = Vec3::new(3.0, 3.0, 3.0); // 6 m: a piece that collides by its shape
  s.add(bx);
  // see through: the builder's translucent tree
  s.add(render(
    "glass-1",
    make_box("glass", glass),
    0,
    Vec3::new(30.0, 0.0, 0.0),
  ));
  // 2 m: a detail, without collision
  s.add(render(
    "lamp-1",
    make_box("lamp", mat),
    0,
    Vec3::new(20.0, 0.0, 0.0),
  ));
  let mut actor =
    |name: &str, etype: &str, aid: u32, mut lump: Value, types: Value, visible: bool| {
      lump["name"] = name.into();
      let mut a = Node {
        name: name.into(),
        kind: NodeKind::Actor,
        visible,
        extras: json!({"etype": etype, "aid": aid, "game_task": 7, "bsphere": [5, 1, 5, 2],
        "lump": lump, "lump_types": types}),
        ..Default::default()
      };
      a.local.t = Vec3::new(5.0, 1.0, 5.0);
      s.add(a);
    };
  actor(
    "crate-1",
    "crate",
    101,
    json!({"eco-info": [9, 5], "kill-mask": 16384, "task-actor": 3, "next-actor": 102,
      "visvol": [[0, 0, 0, 1], [1, 1, 1, 1]]}),
    json!({"eco-info": "int32", "kill-mask": "uint32", "task-actor": "uint8",
      "next-actor": "uint32", "visvol": "vector", "name": "string"}),
    true,
  );
  actor(
    "cty-door-1",
    "cty-door",
    102,
    json!({"on-activate": "(want-load 'x)"}),
    json!({"on-activate": "pair"}),
    true,
  );
  actor(
    "cty-fruit-stand-1",
    "cty-fruit-stand",
    103,
    json!({}),
    json!({}),
    true,
  );
  actor("crate-2", "crate", 104, json!({}), json!({}), false);
  actor(
    "switch-a",
    "sew-floor-switch",
    105,
    json!({}),
    json!({}),
    true,
  );
  actor(
    "vent-1",
    "industrial-board-vent",
    106,
    json!({"spring-height": 40960.0}),
    json!({"spring-height": "float"}),
    true,
  );
  actor("ghost-1", "crate", 107, json!({}), json!({}), true);
  actor(
    "plat-1",
    "plat",
    108,
    json!({"path": [[0, 0, 0, 1], [40960, 0, 0, 1]]}),
    json!({"path": "vector"}),
    true,
  );
  for a in &mut s.nodes {
    match a.name.as_str() {
      "cty-door-1" => {
        a.extras["og_behavior"] =
          json!({"open": "when", "when": {"when": "pressed", "arg": "switch-a"}, "distance": 12})
      }
      "vent-1" => {
        a.extras["og_behavior"] =
          json!({"active": {"when": "task", "arg": "arena-fight-1-resolution"}})
      }
      "ghost-1" => a.extras["og_behavior"] = json!({"present": {"when": "never"}}),
      "crate-1" => {
        a.extras["lump"]["alt-actor"] = "switch-a".into();
        a.extras["lump_types"]["alt-actor"] = "actor-name".into();
      }
      "plat-1" => {
        // found at (5, 1, 5) in the game, moved 10 m along x since
        a.extras["og_origin"] = json!([5, 1, 5, 0, 0, 0, 1]);
        a.local.t = Vec3::new(15.0, 1.0, 5.0);
      }
      _ => {}
    }
  }
  s.begin_frame();

  let out = tmp.join("export");
  let o = LevelExportOptions {
    name: "my-test".into(),
    nickname: default_nickname("my-test"),
    iso_name: default_iso_name("my-test"),
    folder: from_path(&out),
    start: Vec3::new(1.0, 2.0, 3.0),
    ..Default::default()
  };
  assert_eq!(check_export_names(&o, None), None);
  let r = export_level(&s, Some(&data), &o).expect("exported");
  // laid out like the jak-project checkout: the level, its code, the README at the top
  let dir = out.join("custom_assets/jak3/levels/my-test");
  let code = out.join("goal_src/jak3/levels/my-test/my-test-obs.gc");
  assert!(
    r.files.len() == 6
      && r.behaviors == 2
      && out.join("README.md").is_file()
      && code.is_file()
      && Path::new(&r.level_dir) == dir
      && r.code_file == from_path(&code),
    "export: the files ({:?})",
    r.files
  );
  for f in [
    "my-test.glb",
    "my-test.jsonc",
    "my-test.gd",
    "level-info.gc",
  ] {
    assert!(dir.join(f).is_file(), "{f}");
  }
  let level = read_jsonc(&dir.join("my-test.jsonc"));
  let by_name: HashMap<String, &Value> = level["actors"]
    .as_array()
    .expect("actors")
    .iter()
    .map(|a| {
      (
        a["lump"]["name"].as_str().unwrap_or_default().to_string(),
        a,
      )
    })
    .collect();
  let (crate_j, door_j, vent_j, plat_j) = (
    by_name["crate-1"],
    by_name["cty-door-1"],
    by_name["vent-1"],
    by_name["plat-1"],
  );
  assert_eq!(level["actors"].as_array().unwrap().len(), 5);
  assert!(!by_name.contains_key("ghost-1"));
  assert_eq!(crate_j["etype"], "crate");
  assert_eq!(crate_j["lump"]["eco-info"], json!(["int32", 9, 5]));
  assert_eq!(
    crate_j["lump"]["next-actor"],
    json!(["string", "cty-door-1"])
  );
  assert_eq!(crate_j["lump"]["alt-actor"], json!(["string", "switch-a"]));
  assert_eq!(crate_j["lump"]["task-actor"], json!(["uint32", 3]));
  assert_eq!(crate_j["game_task"], 7);
  assert!(crate_j["lump"].get("kill-mask").is_none() && crate_j["lump"].get("visvol").is_none());
  assert_eq!(door_j["etype"], "my-test-cty-door-1");
  assert!(door_j["lump"].get("on-activate").is_none());
  assert_eq!(vent_j["etype"], "my-test-vent-1");
  assert_eq!(vent_j["lump"]["spring-height"], json!(["float", 40960.0]));
  assert_eq!(plat_j["etype"], "plat");
  assert_eq!(
    plat_j["lump"]["path"],
    json!(["vector", [40960.0, 0.0, 0.0, 1.0], [81920.0, 0.0, 0.0, 1.0]]),
    "export: a path moved with its actor"
  );
  assert!(
    level["automatic_wall_detection"] == true
      && level["nickname"] == "mte"
      && level["base_id"] == K_DEFAULT_BASE_ID
  );
  // the level's code and the code of the game it needs, in its DGO
  let (gc, gd, install) = (
    read_text(&code),
    read_text(&dir.join("my-test.gd")),
    read_text(&out.join("README.md")),
  );
  let at = |s: &str| gd.find(s).unwrap_or(usize::MAX);
  let (at_part, at_obs, at_own, at_level) = (
    at("\"ctyinda-part.o\""),
    at("\"ctyinda-obs.o\""),
    at("\"my-test-obs.o\""),
    at("\"my-test.go\""),
  );
  assert!(
    gc.contains("(in-package goal)")
      && gc.contains("(deftype my-test-cty-door-1 (cty-door) ())")
      && gc.contains("(entity-status? \"switch-a\" subtask-complete)")
      && gc.contains("(deftype my-test-vent-1 (industrial-board-vent) ())")
      && gd.contains("\"sewer-obs.o\"")
      && at_part < at_obs
      && at_obs < at_own
      && at_own < at_level
      && at_level != usize::MAX
      && install.contains("(goal-src \"levels/my-test/my-test-obs.gc\" \"entity-debug\"")
      && install.contains("(get-continue-by-name *game-info* \"my-test-start\")"),
    "export: the behaviors as the level's code, its DGO with the game's code its objects need"
  );
  // without the sky flag the game draws no sky around a new level: a black void; with the default
  // mood its lights (palettes 5 to 7, lit in the editor) stay off: the pieces of indoor levels black
  let info = read_text(&dir.join("level-info.gc"));
  assert!(
    info.contains(":level-flags (level-flags sky)")
      && info.contains(":mood-func 'update-mood-ctyindb")
  );
  let glb = read_glb_json(&dir.join("my-test.glb"));
  let extras = glb_extras(&glb);
  let surfaces = extras.values().filter(|e| e["set_invisible"] == 1).count();
  let keys: BTreeSet<&str> = r.notes.iter().map(|n| n.key.as_str()).collect();
  for k in [
    "export.note.types_missing",
    "export.note.surfaces",
    "export.note.kill_masks",
    "export.note.hidden",
    "export.note.scripts_dropped",
    "export.note.lumps_widened",
    "export.note.absent",
    "export.note.collision_small",
  ] {
    assert!(keys.contains(k), "{k}");
  }
  // the box's collision written apart, invisible, from both sides; a face giving the builder's grid
  // a cell along the level's height (under 7.3 m)
  let shape = &extras["my-test-collision-shape-0"];
  assert!(
    surfaces == 4
      && extras["my-test-collision-span"]["set_collision"] == 1
      && shape["set_collision"] == 1
      && extras["testlvl-floor"]["ignore"] == 1
      && extras["box-1"]["ignore"] == 1
      && extras["lamp-1"]["ignore"] == 1
      && r.collision_triangles == 2
      && r.collision_from_decor == 1
      && r.dense_places == 0,
    "export: the game's collision one node per surface, the shell not colliding twice, a 6 m box \
     by its shape (written apart), a 2 m lamp without collision"
  );
  // a level's blended walls (their depth written) cut out in the builder's solid tree; the decor
  // faces either way, its collision holds from both sides (the game's own stays one-sided)
  let materials = glb["materials"].as_array().expect("materials");
  let blend = |m: &Value| m["alphaMode"] == "BLEND";
  let glass_blended = materials
    .iter()
    .any(|m| m["name"] == "glass" && blend(m) && m["extras"]["og_blend"] == "alpha");
  let walls_cut = materials
    .iter()
    .filter(|m| m["name"] != "glass")
    .all(|m| !blend(m));
  assert!(
    walls_cut && glass_blended && level["double_sided_collide"] == false,
    "export: a level's blended walls cut out, its glass in the builder's translucent tree \
     (og_blend), the decor's collision from both sides"
  );
  // the game's lighting: every mesh with the 8 palettes the builder reads, a node's own as it has
  // them (the floor's), the new geometry's made from its color
  let mut all_lit = glb.get("meshes").is_some();
  let mut floor_exact = false;
  for n in glb["nodes"].as_array().unwrap() {
    // (the game's collision is not drawn)
    let Some(mesh) = n["mesh"].as_u64() else {
      continue;
    };
    if n["extras"]["set_invisible"] == 1 {
      continue;
    }
    for p in glb["meshes"][mesh as usize]["primitives"]
      .as_array()
      .unwrap()
    {
      for k in [
        "_SUNRISE",
        "_MORNING",
        "_NOON",
        "_AFTERNOON",
        "_SUNSET",
        "_TWILIGHT",
        "_EVENING",
        "_GREENSUN",
      ] {
        all_lit &= p["attributes"].get(k).is_some();
      }
    }
    if n["name"] == "testlvl-floor" {
      let p = &glb["meshes"][mesh as usize]["primitives"][0];
      let noon = glb_accessor_bytes(
        &dir.join("my-test.glb"),
        &glb,
        p["attributes"]["_NOON"].as_u64().unwrap() as usize,
      );
      floor_exact = noon.len() >= 4 && noon[..4] == [12, 22, 32, 255];
    }
  }
  assert!(
    all_lit && floor_exact,
    "export: the 8 palettes of the game's lighting on every mesh, a piece's own exactly"
  );

  // the same level in place of ctyindb: a level of the game next to it and the original shown for
  // reference are left out; ground under ctyindb-start only
  let mut bad = o.clone();
  bad.name = "ctyindb".into();
  assert_eq!(
    check_export_names(&bad, Some(&data)),
    Some("export.bad.name_taken")
  );
  let mut bad = o.clone();
  bad.nickname = "cib".into();
  assert_eq!(
    check_export_names(&bad, Some(&data)),
    Some("export.bad.nickname_taken")
  );
  let mut bad = o.clone();
  bad.replaces = "no-such-level".into();
  assert_eq!(
    check_export_names(&bad, Some(&data)),
    Some("export.bad.replaces")
  );
  for (name, key) in [("ctyinda", None), ("ctyindb", Some("og_reference"))] {
    let mut g = group(name);
    g.extras = json!({ "og_level": name });
    if let Some(key) = key {
      g.extras[key] = true.into();
    }
    let gid = s.add(g);
    s.add(render(
      &format!("{name}-box"),
      make_box("box", mat),
      gid,
      Vec3::new(0.0, 0.0, 0.0),
    ));
  }
  s.add(render(
    "start-ground",
    make_floor(mat),
    0,
    Vec3::new(971.42, 7.0, 546.11),
  ));
  s.begin_frame();
  let checks = check_continues(&s, Some(&data), "ctyindb");
  let start_ok = checks
    .iter()
    .any(|c| c.name == "ctyindb-start" && c.ok() && (c.ground - 7.0).abs() < 1e-3);
  let falling = checks
    .iter()
    .filter(|c| c.name != "ctyindb-start" && !c.ok())
    .count();
  let ro = LevelExportOptions {
    name: "my-ctyb".into(),
    nickname: "mcy".into(),
    replaces: "ctyindb".into(),
    folder: from_path(&tmp.join("export-replace")),
    ..o.clone()
  };
  assert_eq!(check_export_names(&ro, Some(&data)), None);
  let rr = export_level(&s, Some(&data), &ro).expect("exported in place of ctyindb");
  let rdir = tmp.join("export-replace/custom_assets/jak3/levels/my-ctyb");
  let (info, rgd, rinstall) = (
    read_text(&rdir.join("level-info.gc")),
    read_text(&rdir.join("my-ctyb.gd")),
    read_text(&tmp.join("export-replace/README.md")),
  );
  let rextras = glb_extras(&read_glb_json(&rdir.join("my-ctyb.glb")));
  let counts: HashMap<&str, usize> = rr.notes.iter().map(|n| (n.key.as_str(), n.count)).collect();
  let (at_part, at_obs) = (
    rgd.find("\"ctyindb-part.o\"").unwrap_or(usize::MAX),
    rgd.find("\"ctyindb-obs.o\"").unwrap_or(usize::MAX),
  );
  // the floor of 100 m under ctyindb-start also holds ctyindb-hijack-vehicle; the three others fall
  assert!(start_ok && checks.len() == 5 && falling == 3, "{checks:?}");
  assert!(
    !rextras.contains_key("ctyinda-box")
      && !rextras.contains_key("ctyindb-box")
      && rextras.contains_key("start-ground")
      && !info.contains("level-load-info")
      && info.contains("(set! (-> ctyindb nickname) 'mcy)")
      && info.contains("its own nickname is 'cib")
      && at_part < at_obs
      && at_obs != usize::MAX
      && rinstall.contains("(get-continue-by-name *game-info* \"ctyindb-start\")")
      && counts.get("export.note.replace_left_out") == Some(&1)
      && counts.get("export.note.continue_no_ground") == Some(&falling)
      && counts.contains_key("export.note.regions_missing"),
    "export in place of a level of the game: its own level only, the replaced level's code in \
     its DGO, the nickname to change, the continue points without ground said ({:?})",
    rr.notes
  );
}

/// the decor's behaviors: a slab of deadly ice, a cable Jak goes through, a pad that bounces, a
/// ramp that launches
#[test]
fn the_decors_behaviors() {
  let data = real_data();
  let tmp = temp_dir("game-export-decor");
  let mut d = Scene::new();
  for (name, x, decor) in [
    (
      "ice-slab",
      0.0,
      json!({"collision": {"material": "ice", "event": "deadly", "noedge": true}}),
    ),
    ("cable", 5.0, json!({"collision": {"kind": "none"}})),
    (
      "statue",
      20.0,
      json!({"collision": {"kind": "box", "material": "metal"}}),
    ),
    ("pad", 10.0, json!({"bounce": {"height": 15}})),
    // a second pad of the same name (Jak 1's spring pads): a type of its own
    ("pad", 12.0, json!({"bounce": {"height": 15}})),
    (
      "ramp",
      15.0,
      json!({"launch": {"distance": 30, "height": 5, "yaw": 90, "time": 1.5}}),
    ),
  ] {
    let mut n = render(name, make_box(name, -1), 0, Vec3::new(x, 0.0, 0.0));
    n.extras = json!({ "og_decor": decor });
    d.add(n);
  }
  d.begin_frame();
  let o = LevelExportOptions {
    name: "my-decor".into(),
    nickname: "mdc".into(),
    iso_name: "MYDECOR".into(),
    folder: from_path(&tmp.join("export-decor")),
    ..Default::default()
  };
  let dr = export_level(&d, Some(&data), &o).expect("exported");
  let dd = tmp.join("export-decor/custom_assets/jak3/levels/my-decor");
  let extras = glb_extras(&read_glb_json(&dd.join("my-decor.glb")));
  let dlevel = read_jsonc(&dd.join("my-decor.jsonc"));
  let actors: HashMap<&str, &Value> = dlevel["actors"]
    .as_array()
    .expect("actors")
    .iter()
    .map(|a| (a["lump"]["name"].as_str().unwrap_or_default(), a))
    .collect();
  let dgc = read_text(&tmp.join("export-decor/goal_src/jak3/levels/my-decor/my-decor-obs.gc"));
  // the deadly ice drawn, its collision written apart with its surface
  assert_eq!(extras["ice-slab"]["ignore"], 1);
  assert!(extras.values().any(|e| e["set_invisible"] == 1
    && e["collide_material"] == 1
    && e["collide_event"] == 1
    && e["noedge"] == 1));
  assert_eq!(extras["cable"]["ignore"], 1);
  // collision by the box around it: none of its own, an invisible box of metal in its place
  assert_eq!(extras["statue"]["ignore"], 1);
  let b = &extras["statue-collision-box"];
  assert!(b["set_invisible"] == 1 && b["collide_material"] == 16);
  let pad = actors["pad-bounce"];
  assert!(
    pad["etype"] == "my-decor-pad-bounce"
      && pad["lump"]["spring-height"] == json!(["float", 15.0 * 4096.0])
      && (pad["trans"][1].as_f64().unwrap() - 2.0).abs() < 1e-3
  );
  assert_eq!(actors["ramp-launch"]["etype"], "my-decor-ramp-launch");
  assert_eq!(actors["pad-bounce-2"]["etype"], "my-decor-pad-bounce-2");
  assert_eq!(dgc.matches("(deftype my-decor-pad-bounce").count(), 2);
  // the ramp faces +z: turned 90 degrees, Jak lands toward +x, 30 m away, 5 m above its top
  assert!(dgc.contains("(set-vector! (-> this landing) 184320.0 28672.0 0.0 1.0)"));
  assert!(
    dgc.contains("(deftype my-decor-pad-bounce (bouncer) ())")
      && dgc.contains("(deftype my-decor-ramp-launch (process-drawable)")
      && dgc.contains("'launch-dir")
      && dgc.contains("450")
      && dr.behaviors == 3,
    "export: the decor's collision (deadly ice, none), a bounce and a launch as actors of the \
     level's code"
  );
}

/// a level colliding nowhere (a backdrop seen from afar): one hidden face far under its start, the
/// builder's collision never empty (the game crashed loading such a level)
#[test]
fn a_level_without_collision_keeps_one_face() {
  let data = real_data();
  let tmp = temp_dir("game-export-backdrop");
  let mut d = Scene::new();
  let mut n = render(
    "far-hills",
    make_box("hills", -1),
    0,
    Vec3::new(0.0, 0.0, 0.0),
  );
  n.local.s = Vec3::new(20.0, 20.0, 20.0);
  n.extras = json!({ "og_decor": {"collision": {"kind": "none"}} });
  d.add(n);
  d.begin_frame();
  let o = LevelExportOptions {
    name: "my-hills".into(),
    nickname: "mhl".into(),
    iso_name: "MYHILLS".into(),
    folder: from_path(&tmp.join("export-hills")),
    start: Vec3::new(5.0, 10.0, 5.0),
    ..Default::default()
  };
  export_level(&d, Some(&data), &o).expect("exported");
  let dir = tmp.join("export-hills/custom_assets/jak3/levels/my-hills");
  let extras = glb_extras(&read_glb_json(&dir.join("my-hills.glb")));
  assert_eq!(extras["far-hills"]["ignore"], 1);
  let under = &extras["my-hills-collision-under"];
  assert!(
    under["set_collision"] == 1 && under["set_invisible"] == 1,
    "{extras:?}"
  );
  // and one beyond it: the builder's grid a cell on each axis
  assert_eq!(extras["my-hills-collision-span"]["set_collision"], 1);
}

/// a part of a mesh with no material (a terrain's edge kept from an old stroke) is written with the
/// mesh's main one: the game would draw it as a checkerboard
#[test]
fn a_part_without_material_takes_its_meshs() {
  let data = real_data();
  let tmp = temp_dir("game-export-bare-part");
  let mut d = Scene::new();
  let mat = d.add_material(Material {
    name: "stone".into(),
    ..Default::default()
  });
  let mut mesh = (*make_box("ground", mat)).clone();
  let mut bare = mesh.prims[0].clone();
  bare.material = -1;
  for q in &mut bare.pos {
    q.x += 3.0;
  }
  mesh.prims.push(bare);
  d.add(render(
    "ground",
    Arc::new(mesh),
    0,
    Vec3::new(0.0, 0.0, 0.0),
  ));
  d.begin_frame();
  let o = LevelExportOptions {
    name: "my-bare".into(),
    nickname: "mbr".into(),
    iso_name: "MYBARE".into(),
    folder: from_path(&tmp.join("export-bare")),
    ..Default::default()
  };
  export_level(&d, Some(&data), &o).expect("exported");
  let glb = read_glb_json(&tmp.join("export-bare/custom_assets/jak3/levels/my-bare/my-bare.glb"));
  let node = glb["nodes"]
    .as_array()
    .unwrap()
    .iter()
    .find(|n| n["name"] == "ground")
    .unwrap();
  let prims = glb["meshes"][node["mesh"].as_u64().unwrap() as usize]["primitives"]
    .as_array()
    .unwrap();
  assert!(
    prims.len() == 2 && prims.iter().all(|p| p.get("material").is_some()),
    "{prims:?}"
  );
}

/// the collision made with the collision tool is written whatever the export's choice of collision
/// (here the decor's), by its surface
#[test]
fn the_collision_made_in_the_tool() {
  let data = real_data();
  let tmp = temp_dir("game-export-made-collision");
  let mut d = Scene::new();
  d.add(render(
    "slab",
    make_box("slab", -1),
    0,
    Vec3::new(0.0, 0.0, 0.0),
  ));
  let mut floor = (*make_floor(-1)).clone();
  for p in &mut floor.prims {
    p.tri_pat = vec![16 << 10; p.tri_count()]; // metal
  }
  d.add(Node {
    name: "collision-floor".into(),
    kind: NodeKind::Collision,
    mesh: Some(Arc::new(floor)),
    extras: json!({"og_collision": "made"}),
    ..Default::default()
  });
  d.begin_frame();
  let o = LevelExportOptions {
    name: "my-made".into(),
    nickname: "mmd".into(),
    iso_name: "MYMADE".into(),
    folder: from_path(&tmp.join("export-made")),
    game_collision: false,
    ..Default::default()
  };
  let r = export_level(&d, Some(&data), &o).expect("exported");
  let dd = tmp.join("export-made/custom_assets/jak3/levels/my-made");
  let extras = glb_extras(&read_glb_json(&dd.join("my-made.glb")));
  let c = &extras["my-made-collision-16-0-0"];
  assert!(
    c["collide_material"] == 16 && c["set_invisible"] == 1,
    "{extras:?}"
  );
  assert_eq!(r.collision_triangles, 2);
}

/// the game's collision follows its decor: a level as extracted (a floor, a wall, a block, their
/// collision), and the document made from it, the wall deleted and the block moved 30 m
#[test]
fn the_games_collision_follows_its_decor() {
  let data = real_data();
  let tmp = temp_dir("game-export-follow");
  let level_scene = |edited: bool| {
    let mut sc = Scene::new();
    let tfrag = sc.add(group("lvx-tfrag-normal"));
    let mut piece = |name: &str, mesh: Arc<Mesh>, at: Vec3, scale: Vec3| {
      let mut n = render(name, mesh, tfrag, at);
      n.local.s = scale;
      sc.add(n);
    };
    let one = Vec3::new(1.0, 1.0, 1.0);
    piece("lvx-floor", make_floor(-1), Vec3::new(0.0, 0.0, 0.0), one);
    if !edited {
      let (at, size) = (Vec3::new(-20.0, 0.0, 0.0), Vec3::new(5.0, 5.0, 0.5));
      piece("lvx-wall", make_box("wall", -1), at, size);
      // rubble, deleted: its collision is coarser than it (a box 1.5 to 3 m off its faces)
      let (at, size) = (Vec3::new(0.0, 10.0, 20.0), Vec3::new(2.0, 2.0, 2.0));
      piece("lvx-rubble", make_box("rubble", -1), at, size);
    }
    let block_at = Vec3::new(20.0, 0.0, if edited { 30.0 } else { 0.0 });
    piece(
      "lvx-block",
      make_box("block", -1),
      block_at,
      Vec3::new(3.0, 3.0, 3.0),
    );
    let colg = sc.add(group("lvx-collision"));
    // the game's collision: the floor, and the wall and the block as they were
    let mut cmesh = make_floor(-1);
    let cp = &mut Arc::make_mut(&mut cmesh).prims[0];
    cp.uv.clear();
    let b = make_box("c", -1).prims[0].clone();
    for (at, scale) in [
      (Vec3::new(-20.0, 0.0, 0.0), Vec3::new(5.0, 5.0, 0.5)),
      (Vec3::new(20.0, 0.0, 0.0), Vec3::new(3.0, 3.0, 3.0)),
      (Vec3::new(0.0, 10.0, 20.0), Vec3::new(5.0, 5.0, 5.0)),
    ] {
      let base = cp.pos.len() as u32;
      for (p, nrm) in b.pos.iter().zip(&b.nrm) {
        cp.pos
          .push(Vec3::new(p.x * scale.x, p.y * scale.y, p.z * scale.z) + at);
        cp.nrm.push(*nrm);
      }
      cp.idx.extend(b.idx.iter().map(|v| base + v));
    }
    cp.tri_pat = vec![0; cp.idx.len() / 3];
    sc.add(Node {
      name: "lvx-collision-0".into(),
      kind: NodeKind::Collision,
      parent: colg,
      mesh: Some(cmesh),
      ..Default::default()
    });
    sc.begin_frame();
    sc
  };
  let original = Arc::new(level_scene(false));
  let mut doc = level_scene(true);
  assert_eq!(collision_levels(&doc), ["lvx"]);
  let mut fo = LevelExportOptions {
    name: "my-follow".into(),
    nickname: "mfl".into(),
    iso_name: "MYFOLLOW".into(),
    folder: from_path(&tmp.join("export-follow")),
    ..Default::default()
  };
  fo.originals.insert("lvx".into(), original);
  let fr = export_level(&doc, Some(&data), &fo).expect("exported");
  let taken_out = fr
    .notes
    .iter()
    .find(|n| n.key == "export.note.collision_taken_out")
    .map_or(0, |n| n.count);
  let extras = glb_extras(&read_glb_json(
    &tmp.join("export-follow/custom_assets/jak3/levels/my-follow/my-follow.glb"),
  ));
  // the floor's collision kept (and the bottoms of the wall and the block, on it), the rest of
  // theirs taken out, and all of the rubble's though it lies off it; the floor still the game's,
  // the block colliding by its shape where it is
  assert!(
    (2..=8).contains(&fr.collision_triangles)
      && taken_out >= 16
      && extras["lvx-floor"]["ignore"] == 1
      && extras["lvx-block"]["ignore"] == 1
      && extras["my-follow-collision-shape-0"]["set_invisible"] == 1,
    "export: the game's collision taken out with the pieces deleted or moved (rubble's coarser \
     one too), a moved piece colliding by its shape: collision {}, taken out {taken_out}, block {}",
    fr.collision_triangles,
    extras["lvx-block"]
  );
  // and a dense piece (5 m, 3,200 triangles) on the floor: said as a place where Jak would fall
  let mut dp = Primitive::default();
  for z in 0..=40 {
    for x in 0..=40 {
      dp.pos.push(Vec3::new(
        x as f32 * 0.125 - 2.5,
        0.3 + 0.01 * ((x + z) % 2) as f32,
        z as f32 * 0.125 - 2.5,
      ));
    }
  }
  for z in 0..40u32 {
    for x in 0..40u32 {
      let a = z * 41 + x;
      dp.idx.extend([a, a + 41, a + 1, a + 1, a + 41, a + 42]);
    }
  }
  dp.compute_normals();
  let mut dense = Mesh::new();
  dense.prims.push(dp);
  doc.add(render(
    "grating",
    Arc::new(dense),
    0,
    Vec3::new(0.0, 0.0, -30.0),
  ));
  doc.begin_frame();
  fo.name = "my-dense".into();
  fo.nickname = "mdn".into();
  let fr2 = export_level(&doc, Some(&data), &fo).expect("exported");
  assert!(
    fr2.dense_places >= 1
      && fr2
        .notes
        .iter()
        .any(|n| n.key == "export.note.collision_dense"),
    "export: a place denser than Jak 3 gathers (461 triangles) said"
  );
}

/// a level moved and turned as a whole (its group, or each of its groups the same way, as a level of
/// Jak 1 without one): its pieces are still where the game has them in it, so its collision (moved
/// with them) holds for them: none taken out, none made from their shape
#[test]
fn a_level_moved_whole_keeps_the_games_collision() {
  let data = real_data();
  let tmp = temp_dir("game-export-moved-whole");
  // 0: as extracted, 1: its group moved, 2: its groups moved each, 3: its group moved and the
  // block's origin moved to its middle as the editor does to large pieces (its faces in place),
  // 4: its group moved and one corner of the block pulled out (the topology tool: a point in 24)
  let level_scene = |moved: u32| {
    let mut sc = Scene::new();
    let mut root = group("lvx");
    let to = |n: &mut Node| {
      n.local.t = Vec3::new(1206.0, -13.0, 210.0);
      n.local.r = Quat::from_euler_deg(Vec3::new(0.0, 90.0, 0.0));
    };
    if moved == 1 || moved >= 3 {
      to(&mut root);
    }
    let root = if moved == 2 { 0 } else { sc.add(root) };
    let mut tfrag = group("lvx-tfrag-normal");
    tfrag.parent = root;
    if moved == 2 {
      to(&mut tfrag);
    }
    let tfrag = sc.add(tfrag);
    sc.add(render("lvx-floor", make_floor(-1), tfrag, Vec3::default()));
    let mut block = render(
      "lvx-block",
      make_box("block", -1),
      tfrag,
      Vec3::new(20.0, 0.0, 0.0),
    );
    block.local.s = Vec3::new(5.0, 5.0, 5.0);
    if moved == 4 {
      let m = Arc::make_mut(block.mesh.as_mut().unwrap());
      m.prims[0].pos[0].y += 1.0;
    }
    if moved == 3 {
      block.local.t += Vec3::new(0.0, 2.5, 0.0);
      let m = Arc::make_mut(block.mesh.as_mut().unwrap());
      for p in &mut m.prims[0].pos {
        p.y -= 0.5;
      }
    }
    sc.add(block);
    let mut colg = group("lvx-collision");
    colg.parent = root;
    if moved == 2 {
      to(&mut colg);
    }
    let colg = sc.add(colg);
    let mut cmesh = make_box("c", -1);
    let cp = &mut Arc::make_mut(&mut cmesh).prims[0];
    cp.uv.clear();
    for p in &mut cp.pos {
      *p = Vec3::new(p.x * 5.0 + 20.0, p.y * 5.0, p.z * 5.0);
    }
    cp.tri_pat = vec![0; cp.idx.len() / 3];
    sc.add(Node {
      name: "lvx-collision-0".into(),
      kind: NodeKind::Collision,
      parent: colg,
      mesh: Some(cmesh),
      ..Default::default()
    });
    sc.begin_frame();
    sc
  };
  for moved in [1, 2, 3, 4] {
    let doc = level_scene(moved);
    let mut o = LevelExportOptions {
      name: "my-moved".into(),
      nickname: "mmv".into(),
      iso_name: "MYMOVED".into(),
      folder: from_path(&tmp.join(format!("export-moved-{moved}"))),
      ..Default::default()
    };
    o.originals.insert("lvx".into(), Arc::new(level_scene(0)));
    let r = export_level(&doc, Some(&data), &o).expect("exported");
    assert!(
      r.collision_from_decor == 0
        && r.collision_triangles == 12
        && !r
          .notes
          .iter()
          .any(|n| n.key == "export.note.collision_taken_out"),
      "export: a level moved whole ({moved}) keeps the game's collision of its pieces: {} from      their shape, {} triangles of the game's",
      r.collision_from_decor,
      r.collision_triangles
    );
  }
}

/// the game's collision cut to a band of heights: a wall from 0 to 60 m kept up to 44.5 m, a face
/// under the sea left out, a floor inside untouched
#[test]
fn the_collision_cut_to_heights() {
  let mut tris: Vec<[Vec3; 3]> = Vec::new();
  let (lo, hi) = (-3.0, 44.5);
  let wall = [
    Vec3::new(0.0, 0.0, 0.0),
    Vec3::new(10.0, 0.0, 0.0),
    Vec3::new(0.0, 60.0, 0.0),
  ];
  let sea = [
    Vec3::new(0.0, -40.0, 0.0),
    Vec3::new(10.0, -40.0, 0.0),
    Vec3::new(0.0, -10.0, 0.0),
  ];
  let floor = [
    Vec3::new(0.0, 8.0, 0.0),
    Vec3::new(10.0, 8.0, 0.0),
    Vec3::new(0.0, 8.0, 10.0),
  ];
  for [a, b, c] in [wall, sea, floor] {
    clip_band(a, b, c, lo, hi, &mut |a, b, c| tris.push([a, b, c]));
  }
  let area = |t: &[Vec3; 3]| length(cross(t[1] - t[0], t[2] - t[0])) * 0.5;
  let wall_area: f32 = tris
    .iter()
    .filter(|t| t[0].z == 0.0 && t[1].z == 0.0 && t[2].z == 0.0)
    .map(area)
    .sum();
  // the wall's part below 44.5 m: 300 m2 less the triangle above (10 x 15.5 / 60 wide... )
  let kept = 300.0 - 0.5 * (10.0 * 15.5 / 60.0) * 15.5;
  assert!(
    tris
      .iter()
      .all(|t| t.iter().all(|q| q.y >= lo - 1e-3 && q.y <= hi + 1e-3))
      && (wall_area - kept).abs() < 0.5
      && tris.iter().any(|t| t == &floor),
    "the collision cut to {lo}..{hi} m: {} triangles, the wall's part {wall_area} m2 (expected {kept})",
    tris.len()
  );
}

// --- the real game's data ----------------------------------------------------------------------

/// The options the C++ editor exported with, read back from its files: names, ids, start.
fn options_of_export(export: &Path, name: &str) -> LevelExportOptions {
  let dir = export.join("custom_assets/jak3/levels").join(name);
  let level = read_jsonc(&dir.join(format!("{name}.jsonc")));
  let readme = read_text(&export.join("README.md"));
  let replaces = readme
    .lines()
    .next()
    .and_then(|l| l.split(", in place of ").nth(1))
    .unwrap_or_default()
    .to_string();
  let info = read_text(&dir.join("level-info.gc"));
  let start = info
    .split(":trans (static-vectorm ")
    .nth(1)
    .and_then(|s| s.split(')').next())
    .map(|s| {
      let v: Vec<f32> = s.split(' ').filter_map(|x| x.parse().ok()).collect();
      Vec3::new(v[0], v[1], v[2])
    })
    .unwrap_or(Vec3::new(0.0, 0.0, 0.0));
  LevelExportOptions {
    name: name.into(),
    nickname: level["nickname"].as_str().unwrap_or_default().into(),
    iso_name: level["iso_name"].as_str().unwrap_or_default().into(),
    base_id: level["base_id"].as_u64().unwrap_or(0) as u32,
    start,
    replaces,
    ..Default::default()
  }
}

/// The text files of an export (README, .jsonc, .gd, level-info.gc, the level's code): path in
/// the export -> text
fn export_texts(export: &Path) -> BTreeMap<String, String> {
  fn walk(dir: &Path, top: &Path, out: &mut BTreeMap<String, String>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
      let p = e.path();
      if p.is_dir() {
        walk(&p, top, out);
      } else if p.extension().is_some_and(|x| x != "glb") {
        out.insert(from_path(p.strip_prefix(top).unwrap()), read_text(&p));
      }
    }
  }
  let mut out = BTreeMap::new();
  walk(export, export, &mut out);
  out
}

/// The first line two texts differ at, for a message
fn first_difference(a: &str, b: &str) -> Option<String> {
  if a == b {
    return None;
  }
  let (a, b): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
  // a line of JSON (the regions of the .jsonc): the same values, though nlohmann's numbers are
  // not always the shortest (-150.27688598632813 for -150.27688598632812, 4.6e-06 for 4.6e-6)
  fn value_of(line: &str) -> Option<Value> {
    let v = line.trim().trim_end_matches(',');
    let v = v.split_once("\": ").map_or(v, |(_, v)| v);
    serde_json::from_str(v).ok()
  }
  fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
      (Value::Number(x), Value::Number(y)) => {
        let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
        (x - y).abs() <= 1e-12 * x.abs().max(1.0)
      }
      (Value::Array(x), Value::Array(y)) => {
        x.len() == y.len() && x.iter().zip(y).all(|(x, y)| close(x, y))
      }
      (Value::Object(x), Value::Object(y)) => {
        x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| close(v, w)))
      }
      _ => a == b,
    }
  }
  let same = |x: &&str, y: &&str| {
    x == y || matches!((value_of(x), value_of(y)), (Some(v), Some(w)) if close(&v, &w))
  };
  if a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| same(x, y)) {
    return None;
  }
  let at = a
    .iter()
    .zip(&b)
    .position(|(x, y)| !same(x, y))
    .unwrap_or(a.len().min(b.len()));
  Some(format!(
    "line {}\n  C++:  {}\n  Rust: {}",
    at + 1,
    a.get(at).unwrap_or(&"<end>"),
    b.get(at).unwrap_or(&"<end>")
  ))
}

/// The user's projects exported by the C++ editor (library/export/<project>/, made from the
/// project as saved in library/projects/<project>/<project>.glb): exported again, the same text
/// files and the same nodes in the .glb.
#[test]
fn the_projects_exported_like_the_cpp_editor() {
  let Some(root) = real_library() else {
    return;
  };
  crate::i18n::i18n_init(&crate::i18n::lang_dir(), "en");
  let data = real_data();
  let mut library = AssetLibrary::default();
  library
    .scan(&from_path(&root.join("jak3")))
    .expect("library");
  let tmp = temp_dir("game-export-projects");
  let mut compared = 0;
  for project in ["demo-oasis", "wascitybis"] {
    let (export, file) = (
      root.join("export").join(project),
      root
        .join("projects")
        .join(project)
        .join(format!("{project}.glb")),
    );
    let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    // the export made from the project as saved
    if !file.is_file() || mtime(&export.join("README.md")) < mtime(&file) {
      continue;
    }
    let mut scene = Scene::new();
    let read = ImportOptions {
      read_settings: true,
      ..Default::default()
    };
    import_gltf(&mut scene, &file, &read).expect("project");
    apply_story(&mut scene, Some(&data), &StoryView::default());
    let mut o = options_of_export(&export, project);
    o.folder = from_path(&tmp.join(project));
    // what App::export_for_game adds: the nav meshes, the levels as extracted, the regions
    (o.navmeshes, o.navmesh_names) = crate::navmesh::world_navmeshes(&scene);
    for level in collision_levels(&scene) {
      if let Some(entry) = library.level(&level) {
        let original = read_original(Path::new(&entry.background)).expect("level");
        o.originals.insert(level, Arc::new(original));
      }
    }
    if let Some(entry) = library.level(&o.replaces) {
      o.region_trees = entry.region_trees.clone();
    }
    scene.begin_frame();
    export_level(&scene, Some(&data), &o).expect("exported");
    let (theirs, mut ours) = (export_texts(&export), export_texts(&tmp.join(project)));
    // the level's code for what OpenGOAL's builder does not write (level_login_code), called by the
    // level's definition: added since; a code file of nothing else, and its line in the DGO, when
    // theirs had none
    for text in ours.values_mut() {
      for start in [
        ";; its nav meshes, laid out",
        ";; What OpenGOAL's level builder does not write in the level",
      ] {
        if let Some(i) = text.find(start) {
          text.truncate(i);
        }
      }
    }
    let obs = format!("goal_src/jak3/levels/{project}/{project}-obs.gc");
    if !theirs.contains_key(&obs) {
      ours.remove(&obs);
      let gd = format!("custom_assets/jak3/levels/{project}/{project}.gd");
      if let Some(t) = ours.get_mut(&gd) {
        *t = t.replace(&format!("  \"{project}-obs.o\"\n"), "");
      }
    }
    assert_eq!(
      theirs.keys().collect::<Vec<_>>(),
      ours.keys().collect::<Vec<_>>(),
      "{project}: the files"
    );
    for (path, text) in &theirs {
      // the README: rewritten since (whozghiar/jak-project, the steps by hand); a level replacing
      // one of the game's: a line after the game's definition now, the definition left as it is
      if path == "README.md" || (path.ends_with("level-info.gc") && text.contains(" replaces ")) {
        continue;
      }
      // the editor's name in the comments: renamed since
      let text = text.replace("the OpenGOAL Level Editor", "Jak Level Editor");
      // the bounce on foot: Jak standing still goes up a hair, allowed since
      let text = text.replace("(>= 0.0 (vector-dot", "(>= 2048.0 (vector-dot");
      // the sky and the city's mood of a new level: added since
      let text = text.replace(
        ":mood-func 'update-mood-default",
        ":mood-func 'update-mood-ctyindb ;; the city's: the level's lights lit as the editor shows them",
      );
      // the level's code called when the game births it: added since
      let text = text.replace(
        ":callback-list '()",
        &format!(
          ":callback-list '((33 . {project}-login)) ;; what the level builder does not write (the level's code)"
        ),
      );
      // the textures of the actors' models, given to the level by name: added since
      let text = text.replace(
        "  \"textures\": [],
",
        "",
      );
      // the region that does nothing, which OpenGOAL's builder needs: added since
      let regions_added = !text.contains("region_trees");
      let ours: String = ours[path]
        .lines()
        .filter(|l| !l.contains(":level-flags (level-flags sky)"))
        .filter(|l| !l.starts_with("  \"textures\": ["))
        .filter(|l| {
          !(regions_added
            && (l.contains("no region of its own") || l.starts_with("  \"region_trees\": ")))
        })
        .map(|l| format!("{l}\n"))
        .collect();
      if let Some(d) = first_difference(&text, &ours) {
        panic!("{project}/{path}: {d}");
      }
    }
    // the .glb: the same nodes with the same extras
    let glb = |dir: &Path| {
      glb_extras(&read_glb_json(
        &dir.join(format!("custom_assets/jak3/levels/{project}/{project}.glb")),
      ))
    };
    let (theirs, mut ours) = (glb(&export), glb(&tmp.join(project)));
    // the collision of the decor colliding by its shape written apart since (the builder made it
    // from the decor, from both sides with double_sided): the element drawn without it
    ours
      .retain(|name, _| !name.contains("-collision-shape-") && !name.ends_with("-collision-span"));
    assert_eq!(theirs.len(), ours.len(), "{project}: the .glb's nodes");
    for (name, e) in &theirs {
      let mut e = e.clone();
      if e.get("double_sided").is_some() {
        let invisible = e["set_invisible"] == 1;
        e = json!({"set_collision": 1, "ignore": 1});
        if invisible {
          e["set_invisible"] = 1.into();
        }
      }
      assert_eq!(Some(&e), ours.get(name), "{project}: the extras of {name}");
    }
    compared += 1;
  }
  eprintln!("projects compared with the C++ editor's exports: {compared}");
}

#[test]
fn gameplay_markers_exported() {
  // a floor, Jak's start, a checkpoint facing +x with its flag (the editor's only), a death zone
  let tmp = temp_dir("game-export-gameplay");
  let mut s = Scene::new();
  s.add(render("floor", make_floor(-1), 0, Vec3::new(0.0, 0.0, 0.0)));
  let marker = |s: &mut Scene, name: &str, etype: &str, at: Vec3, yaw: f32| {
    let mut a = Node {
      name: name.into(),
      kind: NodeKind::Actor,
      extras: json!({"etype": etype}),
      ..Default::default()
    };
    a.local.t = at;
    a.local.r = Quat::axis_angle(Vec3::new(0.0, 1.0, 0.0), yaw);
    let id = s.add(a);
    s.add(render(
      &format!("{name}-flag"),
      make_box("flag", -1),
      id,
      Vec3::default(),
    ));
  };
  marker(&mut s, "jak-start", K_START, Vec3::new(3.0, 1.0, 4.0), 0.0);
  marker(
    &mut s,
    "checkpoint",
    K_CHECKPOINT,
    Vec3::new(20.0, 1.0, 0.0),
    std::f32::consts::FRAC_PI_2,
  );
  let mut zone = render(
    "death-zone",
    make_box("zone", -1),
    0,
    Vec3::new(0.0, -30.0, 0.0),
  );
  zone.extras = json!({"og_decor": {"collision": {"kind": "invisible", "event": "endlessfall"}}});
  s.add(zone);
  // the start the export proposes (its README, its answer): the flag's
  assert_eq!(export_start_point(&mut s, None), Vec3::new(3.0, 1.0, 4.0));
  s.begin_frame();
  let out = tmp.join("export");
  let o = LevelExportOptions {
    name: "my-cp".into(),
    nickname: default_nickname("my-cp"),
    iso_name: default_iso_name("my-cp"),
    folder: from_path(&out),
    start: Vec3::new(100.0, 100.0, 100.0),
    ..Default::default()
  };
  let r = export_level(&s, None, &o).expect("exported");
  let dir = out.join("custom_assets/jak3/levels/my-cp");
  let info = read_text(&dir.join("level-info.gc"));
  let code = read_text(&out.join("goal_src/jak3/levels/my-cp/my-cp-obs.gc"));
  let jsonc = read_text(&dir.join("my-cp.jsonc"));
  // the start where its flag is, a continue point for the checkpoint, Jak facing +x there
  assert!(
    info.contains(":name \"my-cp-start\"")
      && info.contains("(static-vectorm 3.0 1.0 4.0)")
      && info.contains(":name \"my-cp-checkpoint-1\"")
      && info.contains("(static-vectorm 20.0 1.5 0.0)")
      && info.contains("4 0 #x5a82 0 #x5a82"),
    "{info}"
  );
  // its actor makes it Jak's continue point when he passes by
  assert!(
    code.contains("(set-continue! *game-info* \"my-cp-checkpoint-1\" #f)")
      && jsonc.contains("my-cp-checkpoint-continue")
      && r.behaviors == 1,
    "{code}"
  );
  // what OpenGOAL's builder does not write, set by the level's code when the game births it: its
  // visibility (no translucent surface here, no nav mesh)
  assert!(
    info.contains(":callback-list '((33 . my-cp-login))")
      && code.contains("(defun my-cp-login ((lev level))")
      && code.contains("(set! (-> bsp visible-list-length) 2048)")
      && !code.contains("drawable-tree-tfrag-trans")
      && !code.contains("nav-words"),
    "{code}"
  );
  // the flags are not in the level; the death zone is, invisible, an endless fall (event 2)
  let extras = glb_extras(&read_glb_json(&dir.join("my-cp.glb")));
  assert!(
    !extras.keys().any(|k| k.contains("flag"))
      && extras["death-zone"]["set_invisible"] == 1
      && extras
        .values()
        .any(|e| e["collide_event"] == 2 && e["set_invisible"] == 1),
    "{extras:?}"
  );
  let _ = std::fs::remove_dir_all(&tmp);
}

/// `text`'s parentheses balanced (outside strings and `;` comments): the game's reader takes it
fn balanced(text: &str) -> bool {
  let mut depth = 0i32;
  for line in text.lines() {
    let mut in_string = false;
    for c in line.chars() {
      match c {
        '"' => in_string = !in_string,
        ';' if !in_string => break,
        '(' if !in_string => depth += 1,
        ')' if !in_string => depth -= 1,
        _ => {}
      }
      if depth < 0 {
        return false;
      }
    }
  }
  depth == 0
}

#[test]
fn a_level_for_jak1_and_jak2() {
  // a floor, Jak's start, a checkpoint, an object of the catalog (Jak 3's), a zone
  crate::i18n::i18n_init(&crate::i18n::lang_dir(), "en");
  let tmp = temp_dir("game-export-games");
  let mut s = Scene::new();
  s.add(render("floor", make_floor(-1), 0, Vec3::new(0.0, 0.0, 0.0)));
  for (name, etype, at) in [
    ("jak-start", K_START, Vec3::new(3.0, 1.0, 4.0)),
    ("checkpoint", K_CHECKPOINT, Vec3::new(20.0, 1.0, 0.0)),
    ("crate-1", "crate", Vec3::new(5.0, 1.0, 5.0)),
  ] {
    let mut a = Node {
      name: name.into(),
      kind: NodeKind::Actor,
      extras: json!({"etype": etype}),
      ..Default::default()
    };
    a.local.t = at;
    s.add(a);
  }
  let mut zone = render("zone", make_box("zone", -1), 0, Vec3::new(-20.0, 1.0, 0.0));
  zone.extras = json!({"og_zone": {"sound": "port-ambient"}});
  s.add(zone);
  s.begin_frame();
  for game in ["jak1", "jak2"] {
    let out = tmp.join(game);
    let o = LevelExportOptions {
      name: "my-lvl".into(),
      nickname: "mlv".into(),
      iso_name: "MYLVL".into(),
      folder: from_path(&out),
      game: game.into(),
      replaces: "ctyindb".into(), // Jak 3's: left out
      ..Default::default()
    };
    let r = export_level(&s, None, &o).expect("exported");
    // the game's own folders, no code: what the builder of that game reads
    let dir = out.join(format!("custom_assets/{game}/levels/my-lvl"));
    for f in ["my-lvl.glb", "my-lvl.jsonc", "my-lvl.gd", "level-info.gc"] {
      assert!(dir.join(f).is_file(), "{game}: {f}");
    }
    assert!(!out.join("goal_src").exists() && !out.join("custom_assets/jak3").exists());
    let jsonc = read_jsonc(&dir.join("my-lvl.jsonc"));
    assert_eq!(
      jsonc["gltf_file"],
      format!("custom_assets/{game}/levels/my-lvl/my-lvl.glb")
    );
    assert_eq!(jsonc["actors"], json!([]), "{game}: objects are Jak 3's");
    assert_eq!(jsonc["double_sided_collide"], false, "the builders read it");
    let gd = read_text(&dir.join("my-lvl.gd"));
    let info = read_text(&dir.join("level-info.gc"));
    assert!(
      gd.starts_with(";;")
        && gd.contains("(\"MLV.DGO\"")
        && gd.ends_with("  \"my-lvl.go\"\n  ))\n"),
      "{gd}"
    );
    assert!(balanced(&gd) && balanced(&info), "{info}");
    // the start where its flag is, the checkpoint a continue point; the try's part of it
    assert!(
      info.contains(&format!(
        ";; add this at the end of goal_src/{game}/engine/level/level-info.gc"
      )) && info.contains("(define my-lvl\n")
        && info.contains(":name \"my-lvl-start\"")
        && info.contains(
          ":trans (new 'static 'vector :x (meters 3.0) :y (meters 1.0) :z (meters 4.0) :w 1.0)"
        )
        && info.contains(":name \"my-lvl-checkpoint-1\"")
        && info.contains("(#when PC_PORT\n  (cons! *level-load-list* 'my-lvl)")
        && !info.contains("callback-list"),
      "{info}"
    );
    if game == "jak1" {
      // Jak 1's builder: ambients needed, no regions, Sandover's sky with village1's pages
      assert_eq!(jsonc["ambients"], json!([]));
      assert_eq!(jsonc["sky"], "village1");
      assert!(jsonc.get("region_trees").is_none() && jsonc.get("cameras").is_none());
      assert!(gd.contains("  \"tpage-398.go\"\n") && gd.contains("\"tpage-1470.go\""));
      assert!(info.contains(":lev0 'my-lvl") && info.contains(":mood '*village1-mood*"));
    } else {
      // Jak II's builder dies without a region: one that does nothing
      assert_eq!(
        jsonc["region_trees"]["target"]["regions"][0]["shape"],
        "sphere"
      );
      assert!(jsonc.get("ambients").is_none() && gd.matches(".go\"").count() == 1);
      assert!(
        info.contains("(new 'static 'level-buffer-state :name 'my-lvl :display? 'display")
          && info.contains(":memory-mode (load-buffer-mode large)")
      );
    }
    // what Jak 3 alone has: said, never written
    let keys: Vec<&str> = r.notes.iter().map(|n| n.key.as_str()).collect();
    for k in [
      "export.note.game_actors",
      "export.note.game_checkpoints",
      "export.note.game_zones",
      "export.note.game_replaces",
    ] {
      assert!(keys.contains(&k), "{game}: {k} in {keys:?}");
    }
    let readme = read_text(&out.join("README.md"));
    assert!(
      readme.contains("(custom-level-cgo \"MLV.DGO\" \"my-lvl/my-lvl.gd\")")
        && readme.contains(&format!("gk -g {game} -- -boot"))
        && readme.contains("objects of the game left out")
        // Jak 1's load boundaries crossed load the game's levels in place of this one
        && readme.contains("(set! *load-boundary-list* #f)") == (game == "jak1"),
      "{readme}"
    );
  }
  let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn zones_exported_as_regions() {
  // a floor, a pool Jak swims in, a zone with a voice line, an ambient loop and the camera
  let tmp = temp_dir("game-export-zones");
  let mut s = Scene::new();
  s.add(render("floor", make_floor(-1), 0, Vec3::new(0.0, 0.0, 0.0)));
  let mut pool = render(
    "water-zone",
    make_box("pool", -1),
    0,
    Vec3::new(5.0, 0.0, 5.0),
  );
  pool.extras = json!({"og_zone": {"water": "swim"}});
  s.add(pool);
  // the sea the game's ocean draws: swum, no surface of its own
  let mut sea = render(
    "sea-zone",
    make_box("sea", -1),
    0,
    Vec3::new(40.0, 0.0, 5.0),
  );
  sea.extras = json!({"og_zone": {"water": "swim", "look": "ocean"}});
  s.add(sea);
  let mut zone = render("zone", make_box("zone", -1), 0, Vec3::new(-20.0, 1.0, 0.0));
  zone.extras =
    json!({"og_zone": {"voice": "DSbop002", "sound": "port-ambient", "camera_distance": 12}});
  s.add(zone);
  s.begin_frame();
  let out = tmp.join("export");
  let o = LevelExportOptions {
    name: "my-zones".into(),
    nickname: default_nickname("my-zones"),
    iso_name: default_iso_name("my-zones"),
    folder: from_path(&out),
    ..Default::default()
  };
  let r = export_level(&s, None, &o).expect("exported");
  let dir = out.join("custom_assets/jak3/levels/my-zones");
  let jsonc = read_text(&dir.join("my-zones.jsonc"));
  let info = read_text(&dir.join("level-info.gc"));
  // the zones are regions of the level, never drawn
  assert_eq!(r.zones, 3);
  assert_eq!(jsonc.matches("(water height ").count(), 2, "{jsonc}");
  assert!(
    jsonc.contains("\"water\":{\"bsphere\"")
      && jsonc.contains("(water height ")
      && jsonc.contains("(talker-spawn \\\"DSbop002\\\")")
      && jsonc.contains("(sound-play-loop \\\"port-ambient\\\")")
      && jsonc.contains("string-max-length value (meters 12.0)")
      && !jsonc.contains("no region of its own"),
    "{jsonc}"
  );
  let extras = glb_extras(&read_glb_json(&dir.join("my-zones.glb")));
  assert!(
    !extras.contains_key("water-zone") && !extras.contains_key("zone"),
    "{extras:?}"
  );
  // the water seen: a surface at the pool's top, Jak going through it, drawn see-through
  assert_eq!(extras["water-zone-water"]["ignore"], 1, "{extras:?}");
  assert!(!extras.contains_key("sea-zone-water"), "{extras:?}");
  let code = read_text(&out.join("goal_src/jak3/levels/my-zones/my-zones-obs.gc"));
  assert!(code.contains("drawable-tree-tfrag-trans"), "{code}");
  assert!(
    info.contains(":fog-mult 1.0") && info.contains(":min-fog 0.5 "),
    "{info}"
  );
  // hazy: the fog nearer and never thin
  let mut hazy = s.clone();
  hazy.settings.haze = 0.8;
  hazy.begin_frame();
  export_level(&hazy, None, &o).expect("exported");
  let hazy_info = read_text(&dir.join("level-info.gc"));
  assert!(
    hazy_info.contains(":fog-mult 0.4") && hazy_info.contains(":min-fog 0.9 "),
    "{hazy_info}"
  );
  // the sound bank of its ambient loop loaded where Jak starts
  if !zone_choices().sounds.is_empty() {
    assert!(
      info.contains(":want-sound (new 'static 'array symbol 3 'ctyporth #f #f)"),
      "{info}"
    );
  }
  let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn creatures_on_their_nav_mesh() {
  // a grunt on the nav mesh of a floor, another off it: the first written with its nav mesh's id,
  // the second left out with a note
  let data = real_data();
  let tmp = temp_dir("game-export-creatures");
  let mut s = Scene::new();
  s.add(render("floor", make_floor(-1), 0, Vec3::new(0.0, 0.0, 0.0)));
  for (name, at) in [
    ("grunt-1", Vec3::new(0.0, 0.0, 0.0)),
    ("grunt-2", Vec3::new(50.0, 0.0, 0.0)),
  ] {
    let mut a = Node {
      name: name.into(),
      kind: NodeKind::Actor,
      extras: json!({"etype": "grunt", K_SPAWN: true}),
      ..Default::default()
    };
    a.local.t = at;
    s.add(a);
  }
  s.begin_frame();
  let mesh = crate::navmesh::NavMeshData {
    origin: Vec3::default(),
    verts: vec![
      Vec3::new(-5.0, 0.0, -5.0),
      Vec3::new(5.0, 0.0, -5.0),
      Vec3::new(5.0, 0.0, 5.0),
      Vec3::new(-5.0, 0.0, 5.0),
    ],
    polys: vec![crate::navmesh::NavPoly {
      count: 4,
      v: [0, 3, 2, 1],
      ..Default::default()
    }],
  };
  let out = tmp.join("export");
  let o = LevelExportOptions {
    name: "my-ai".into(),
    nickname: default_nickname("my-ai"),
    iso_name: default_iso_name("my-ai"),
    folder: from_path(&out),
    navmeshes: vec![mesh],
    ..Default::default()
  };
  let r = export_level(&s, Some(&data), &o).expect("exported");
  let jsonc = read_jsonc(&out.join("custom_assets/jak3/levels/my-ai/my-ai.jsonc"));
  let actors = jsonc["actors"].as_array().unwrap();
  let grunts: Vec<&Value> = actors.iter().filter(|a| a["etype"] == "grunt").collect();
  assert_eq!(grunts.len(), 1, "{actors:?}");

  let base = if o.base_id != 0 {
    o.base_id
  } else {
    K_DEFAULT_BASE_ID
  };

  assert_eq!(
    grunts[0]["lump"]["nav-mesh-actor"],
    json!(["uint32", base + 9000])
  );
  assert!(
    format!("{:?}", r.notes).contains("grunt-2"),
    "{:?}",
    r.notes
  );
  // its code and its model's art group in the level's DGO
  let gd = read_text(&out.join("custom_assets/jak3/levels/my-ai/my-ai.gd"));
  assert!(gd.contains("grunt-ag.go"), "{gd}");
  // its nav meshes initialized by the level's code once linked (the game's own step has passed
  // then: left alone, every creature dies as it is born)
  let code = read_text(&out.join("goal_src/jak3/levels/my-ai/my-ai-obs.gc"));
  let linked = code
    .find("(set! (-> bsp nav-meshes) meshes)")
    .expect("nav meshes linked");
  assert!(
    code[linked..].contains("(initialize-nav-mesh! (-> meshes i))"),
    "{code}"
  );
  let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn objects_needing_their_own_level() {
  // the volcano's breaking ground gets the level volcanoa by its name: in a level of its own it
  // is left out with a note (the game would die of it); a level replacing volcanoa keeps it
  let data = real_data();
  assert_eq!(data.needs_levels("vol-break-ground"), ["volcanoa"]);
  let tmp = temp_dir("game-export-needs-level");
  let mut s = Scene::new();
  s.add(render("floor", make_floor(-1), 0, Vec3::new(0.0, 0.0, 0.0)));
  s.add(Node {
    name: "vol-break-ground-1".into(),
    kind: NodeKind::Actor,
    extras: json!({"etype": "vol-break-ground"}),
    ..Default::default()
  });
  // and a battle (its creatures' models not in the level): always left out
  s.add(Node {
    name: "battle-92".into(),
    kind: NodeKind::Actor,
    extras: json!({"etype": "battle", "lump": {"extra-id": ["int32", 7]}}),
    ..Default::default()
  });
  s.begin_frame();
  for (replaces, kept) in [("", false), ("volcanoa", true)] {
    let out = tmp.join(format!("export-{kept}"));
    let o = LevelExportOptions {
      name: "my-lava".into(),
      nickname: default_nickname("my-lava"),
      iso_name: default_iso_name("my-lava"),
      folder: from_path(&out),
      replaces: replaces.into(),
      ..Default::default()
    };
    let r = export_level(&s, Some(&data), &o).expect("exported");
    let jsonc = read_jsonc(&out.join("custom_assets/jak3/levels/my-lava/my-lava.jsonc"));
    let there = jsonc["actors"]
      .as_array()
      .unwrap()
      .iter()
      .any(|a| a["etype"] == "vol-break-ground");
    assert_eq!(there, kept, "{:?}", r.notes);
    assert!(
      !jsonc["actors"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["etype"] == "battle")
        && format!("{:?}", r.notes).contains("battle-92"),
      "{:?}",
      r.notes
    );
    assert_eq!(
      format!("{:?}", r.notes).contains("export.note.needs_level"),
      !kept
    );
  }
  let _ = std::fs::remove_dir_all(&tmp);
}

// the decor's coordinates as the level builder packs them: within 4.4 km of the origin all kept;
// farther, the ones its check (in float) would stop the build on moved by a few units to ones it
// packs, never more than 2 mm within 25 km
#[test]
fn coordinates_the_builder_packs() {
  use crate::io::gltf::{packable, packs};
  let (mut far, mut moved) = (0, 0);
  for i in 0..400_000 {
    let x = -4000.0 + i as f32 * 0.0725;
    let y = packable(x);
    assert!(packs(y), "{x} m cannot be packed (moved to {y})");
    if x.abs() < 4380.0 {
      assert_eq!(x, y);
    }
    if x > 4400.0 {
      far += 1;
      moved += (x != y) as usize;
      assert!((y - x).abs() <= 8.0 / 4096.0 + 1e-3, "{x} moved to {y}");
    }
  }
  // the check fails often enough there that it matters (the temple of Jak 3 stopped its build)
  assert!(moved * 100 > far, "{moved} of {far}");
}

#[test]
fn a_continue_point_wants_the_levels_of_the_zone_loading_its_level() {
  let zone = |loads: &str, at: Vec3| {
    let b = ZoneBox::new(
      &Transform {
        t: at,
        ..Default::default()
      }
      .matrix(),
      &AABB {
        lo: Vec3::new(-10.0, -10.0, -10.0),
        hi: Vec3::new(10.0, 10.0, 10.0),
      },
    );
    let z = Zone {
      loads: loads.into(),
      ..Default::default()
    };
    (z, b)
  };
  let zones = [
    zone("ctywide-ff mydist mybeach", Vec3::new(0.0, 0.0, 0.0)),
    zone("ctywide-ff mydist myjungle", Vec3::new(100.0, 0.0, 0.0)),
    zone("ctywide-ff ctysluma", Vec3::new(60.0, 0.0, 0.0)),
  ];
  // inside the first; nearest the second (the third does not load the district)
  assert_eq!(
    super::write::levels_with(&zones, "mydist", Vec3::new(2.0, 0.0, 0.0)),
    ["ctywide-ff", "mydist", "mybeach"]
  );
  assert_eq!(
    super::write::levels_with(&zones, "mydist", Vec3::new(75.0, 0.0, 0.0)),
    ["ctywide-ff", "mydist", "myjungle"]
  );
  assert!(super::write::levels_with(&zones, "myjungleb", Vec3::default()).is_empty());
}

/// A piece of each game (a prefab of Jak 1, of Jak II, of Jak 3: their pictures named jak1-, jak2-
/// and plainly; Jak II's a vine, translucent) placed in a level of each game: in its export, every
/// picture they wear (the builders read them from the file), the collision of each with its
/// surface, the light of the game the level is for (Jak 1's palettes are its times of the day: noon
/// and the morning lit as the game view shows them, not dark), and the tree the game draws the
/// translucent surfaces through (Jak 3's and Jak II's builders write none: the level's code adds it)
#[test]
fn pieces_of_each_game_in_a_level_of_each_game() {
  crate::i18n::i18n_init(&crate::i18n::lang_dir(), "en");
  let tmp = temp_dir("game-export-every-game");
  let mut doc = Scene::new();
  doc.add(render("floor", make_floor(-1), 0, Vec3::new(0.0, 0.0, 0.0)));
  let pieces = [
    ("jak1-vil-wood", "wood"),
    ("jak2-city-metal", "metal"),
    ("city-grass", "grass"),
  ];
  for (k, (picture, surface)) in pieces.iter().enumerate() {
    let mut prefab = Scene::new();
    let t = prefab.add_texture(crate::scene::Texture {
      name: picture.to_string(),
      width: 4,
      height: 4,
      rgba: vec![200; 64],
      ..Default::default()
    });
    let m = prefab.add_material(Material {
      name: picture.to_string(),
      texture: t,
      alpha: if k == 1 {
        AlphaMode::Blend
      } else {
        AlphaMode::Opaque
      },
      ..Default::default()
    });
    let mut piece = render(
      &format!("piece-{k}"),
      make_box("piece", m),
      0,
      Vec3::new(0.0, 1.0, 0.0),
    );
    piece.extras = json!({"og_decor": {"collision": {"kind": "shape", "material": surface}}});
    prefab.add(piece);
    // its meshes merged once per prefab, as the editor does (Placing::prefab_meshes)
    let (at, mut merged) = (
      Mat4::translate(Vec3::new(10.0 * k as f32, 0.0, 10.0)),
      HashMap::new(),
    );
    assert!(!crate::io::prefabs::place_prefab(&mut doc, &prefab, &at, &mut merged).is_empty());
  }
  doc.begin_frame();
  let mut noon = HashMap::new();
  for game in ["jak3", "jak2", "jak1"] {
    let o = LevelExportOptions {
      name: "my-mix".into(),
      nickname: "mmx".into(),
      iso_name: "MYMIX".into(),
      folder: from_path(&tmp.join(game)),
      game: game.into(),
      ..Default::default()
    };
    export_level(&doc, None, &o).expect("exported");
    let path = tmp.join(format!(
      "{game}/custom_assets/{game}/levels/my-mix/my-mix.glb"
    ));
    let glb = read_glb_json(&path);
    // the pictures, each in the file
    let images: Vec<&str> = glb["images"]
      .as_array()
      .unwrap()
      .iter()
      .map(|i| i["name"].as_str().unwrap_or(""))
      .collect();
    for (picture, _) in pieces {
      assert!(images.contains(&picture), "{game}: {picture} in {images:?}");
    }
    let nodes = glb["nodes"].as_array().unwrap();
    for n in nodes
      .iter()
      .filter(|n| n["name"].as_str().unwrap().starts_with("piece-"))
    {
      for p in glb["meshes"][n["mesh"].as_u64().unwrap() as usize]["primitives"]
        .as_array()
        .unwrap()
      {
        let mat = &glb["materials"][p["material"].as_u64().unwrap() as usize];
        let tex = &glb["textures"][mat["pbrMetallicRoughness"]["baseColorTexture"]["index"]
          .as_u64()
          .unwrap() as usize];
        assert!(
          glb["images"][tex["source"].as_u64().unwrap() as usize]["bufferView"].is_u64(),
          "{game}: {mat}"
        );
      }
    }
    // their collision, by their surfaces (Jak 1's fields, which every builder takes)
    let surfaces: BTreeSet<i64> = nodes
      .iter()
      .filter_map(|n| n["extras"]["collide_material"].as_i64())
      .collect();
    // the translucent tree: Jak 3's and Jak II's levels add it when the game births them, Jak 1's
    // builder writes it
    let code = read_text(&tmp.join(format!(
      "{game}/goal_src/{game}/levels/my-mix/my-mix-obs.gc"
    )));
    let gd = read_text(&path.with_file_name("my-mix.gd"));
    let info = read_text(&path.with_file_name("level-info.gc"));
    let readme = read_text(&tmp.join(format!("{game}/README.md")));
    match game {
      "jak1" => assert!(code.is_empty() && !gd.contains("-obs.o") && !info.contains("-login")),
      _ => {
        assert!(
          code.contains("(defun my-mix-login ((lev level))")
            && code.contains("drawable-tree-tfrag-trans"),
          "{code}"
        );
        assert!(gd.contains("  \"my-mix-obs.o\"\n  \"my-mix.go\""), "{gd}");
      }
    }
    if game == "jak2" {
      // its login-func, compiled after Jak II's common code; nothing of Jak 3's
      assert!(
        info.contains(":login-func 'my-mix-login") && balanced(&code),
        "{info}"
      );
      assert!(
        !code.contains("all-visible-list") && !code.contains("slot 33"),
        "{code}"
      );
      assert!(
        readme.contains("(goal-src \"levels/my-mix/my-mix-obs.gc\" \"process-focusable\")"),
        "{readme}"
      );
    }
    for (_, surface) in pieces {
      let s = crate::io::decor_behaviors::builder_material(surface) as i64;
      assert!(
        surfaces.contains(&s),
        "{game}: {surface} ({s}) in {surfaces:?}"
      );
    }
    // the light of a piece: (its sunrise, its noon) palettes' red, as written
    let piece = nodes.iter().find(|n| n["name"] == "piece-0").unwrap();
    let prim = &glb["meshes"][piece["mesh"].as_u64().unwrap() as usize]["primitives"][0];
    let red = |k: &str| {
      glb_accessor_bytes(
        &path,
        &glb,
        prim["attributes"][k].as_u64().unwrap() as usize,
      )[0]
    };
    noon.insert(game, (red("_SUNRISE"), red("_NOON"), red("_MORNING")));
  }
  // Jak 3 and Jak II light the same way (the ambient light, palette 0, almost all of it); Jak 1 by
  // the hour: its noon and morning palettes as bright as the day the editor shows
  assert_eq!(noon["jak3"], noon["jak2"]);
  let (ambient, jak3_noon, _) = noon["jak3"];
  assert!(ambient > 100 && jak3_noon < 40, "{noon:?}");
  let (_, jak1_noon, jak1_morning) = noon["jak1"];
  assert!(
    jak1_noon as f32 > 0.6 * ambient as f32 && jak1_morning as f32 > 0.6 * ambient as f32,
    "{noon:?}"
  );
  let _ = std::fs::remove_dir_all(&tmp);
}

/// A level of `game` with creatures (`walker` on a 10 m nav mesh, another off it, `still` off it,
/// walking none) and a crate: its .jsonc, .gd, level code, level-info.gc and notes
fn creatures_of(game: &str, walker: &str, still: &str) -> (Value, String, String, String, String) {
  crate::i18n::i18n_init(&crate::i18n::lang_dir(), "en");
  let tmp = temp_dir(&format!("game-export-creatures-{game}"));
  let mut s = Scene::new();
  s.add(render("floor", make_floor(-1), 0, Vec3::new(0.0, 0.0, 0.0)));
  for (name, etype, at, spawn) in [
    ("walker-1", walker, Vec3::new(0.0, 0.0, 0.0), true),
    ("walker-2", walker, Vec3::new(50.0, 0.0, 0.0), true),
    ("still-1", still, Vec3::new(30.0, 0.0, 0.0), true),
    ("crate-1", "crate", Vec3::new(5.0, 0.0, 5.0), false),
  ] {
    let mut a = Node {
      name: name.into(),
      kind: NodeKind::Actor,
      extras: if spawn {
        json!({"etype": etype, K_SPAWN: true})
      } else {
        json!({"etype": etype})
      },
      ..Default::default()
    };
    a.local.t = at;
    s.add(a);
  }
  s.begin_frame();
  let square = |half: f32| crate::navmesh::NavMeshData {
    origin: Vec3::default(),
    verts: vec![
      Vec3::new(-half, 0.0, -half),
      Vec3::new(half, 0.0, -half),
      Vec3::new(half, 0.0, half),
      Vec3::new(-half, 0.0, half),
    ],
    polys: vec![crate::navmesh::NavPoly {
      count: 4,
      v: [0, 3, 2, 1],
      ..Default::default()
    }],
  };
  let out = tmp.join("export");
  let o = LevelExportOptions {
    name: "my-ai".into(),
    nickname: "mai".into(),
    iso_name: "MYAI".into(),
    folder: from_path(&out),
    game: game.into(),
    navmeshes: vec![square(10.0)],
    navmesh_names: vec!["street".into()],
    ..Default::default()
  };
  let r = export_level(&s, None, &o).expect("exported");
  let dir = out.join(format!("custom_assets/{game}/levels/my-ai"));
  let jsonc = read_jsonc(&dir.join("my-ai.jsonc"));
  let gd = read_text(&dir.join("my-ai.gd"));
  let info = read_text(&dir.join("level-info.gc"));
  let code = read_text(&out.join(format!("goal_src/{game}/levels/my-ai/my-ai-obs.gc")));
  let notes = format!("{:?}", r.notes);
  // the creature off its ground left out, the crate (Jak 3's) too
  assert!(
    notes.contains("walker-2") && notes.contains("export.note.game_actors"),
    "{notes}"
  );
  assert!(
    balanced(&code) && balanced(&gd) && balanced(&info),
    "{code}"
  );
  let _ = std::fs::remove_dir_all(&tmp);
  (jsonc, gd, code, info, notes)
}

#[test]
fn creatures_of_jak2() {
  // a juice goon on its nav mesh: its entity naming the mesh, a patrol on it, its code and model
  // in the DGO; the level's login (its login-func) links the nav mesh and makes everything visible
  let (jsonc, gd, code, info, _) = creatures_of("jak2", "juicer", "grunt");
  let actors = jsonc["actors"].as_array().unwrap();
  assert_eq!(actors.len(), 1, "{actors:?}");
  let juicer = &actors[0];
  assert_eq!(juicer["etype"], "juicer");
  assert_eq!(
    juicer["lump"]["nav-mesh-actor"],
    json!(["uint32", K_DEFAULT_BASE_ID + 9000])
  );
  let path = juicer["lump"]["path"].as_array().unwrap();
  assert!(path[0] == "vector3m" && path.len() >= 4, "{path:?}");
  assert!(
    jsonc["art_groups"]
      .as_array()
      .unwrap()
      .contains(&json!("juicer-ag"))
  );
  let at = |f: &str| gd.find(f).unwrap_or_else(|| panic!("{f} in {gd}"));
  assert!(
    at("\"juicer.o\"") < at("\"my-ai-obs.o\"") && at("\"my-ai-obs.o\"") < at("\"juicer-ag.go\"")
  );
  assert!(at("\"juicer-ag.go\"") < at("\"my-ai.go\""));
  assert!(info.contains(":login-func 'my-ai-login"), "{info}");
  assert!(
    code.contains("(set! (-> bsp nav-meshes) meshes)")
      && code.contains("(the-as (pointer uint16) vis)")
      && code.contains("(initialize-nav-mesh! (-> meshes i))"),
    "{code}"
  );
}

#[test]
fn creatures_of_jak1() {
  // a babak on its nav mesh (its code is the game's own): a patrol on it, its model in the DGO, its
  // entity given the nav mesh by the level's code (Jak 1's builder writes none), which the level's
  // mood function calls; a lurker snake, walking none, placed anywhere
  let (jsonc, gd, code, info, _) = creatures_of("jak1", "babak", "junglesnake");
  let actors = jsonc["actors"].as_array().unwrap();
  let types: Vec<&str> = actors.iter().filter_map(|a| a["etype"].as_str()).collect();
  assert_eq!(types, ["babak", "junglesnake"], "{actors:?}");
  assert!(actors[0]["lump"].get("nav-mesh-actor").is_none());
  assert_eq!(actors[0]["lump"]["path"][0], "vector3m");
  assert!(actors[1]["lump"].get("path").is_none());
  assert!(
    gd.contains("\"tpage-398.go\"")
      && gd.contains("\"junglesnake.o\"")
      && gd.contains("\"my-ai-obs.o\"")
      && gd.contains("\"babak-ag.go\"")
      && !gd.contains("\"babak.o\""),
    "{gd}"
  );
  assert!(info.contains(":mood-func 'update-mood-village1"), "{info}");
  assert!(
    code.contains("(define *my-ai-nav-0* (new 'static 'nav-mesh")
      && code.contains(":poly-count 2")
      && code.contains("((string= actor \"walker-1\") (set! (-> e nav-mesh) *my-ai-nav-0*))")
      && code.contains("(set! (-> lev mood-func) my-ai-mood)"),
    "{code}"
  );
  // the square's two triangles: facing up, each the other's neighbor, the route from one to the
  // other through that side
  let nav = other_games::Jak1Nav::new(&crate::navmesh::NavMeshData {
    origin: Vec3::new(100.0, 2.0, 0.0),
    verts: vec![
      Vec3::new(0.0, 0.0, 0.0),
      Vec3::new(0.0, 0.0, 4.0),
      Vec3::new(4.0, 0.0, 4.0),
      Vec3::new(4.0, 0.0, 0.0),
    ],
    polys: vec![crate::navmesh::NavPoly {
      count: 4,
      v: [0, 1, 2, 3],
      ..Default::default()
    }],
  })
  .expect("a nav mesh");
  let text = nav.code();
  assert!(
    text.contains(":poly-count 2") && text.contains(":vertex-count 4"),
    "{text}"
  );
  assert!(
    text.contains(":bounds (new 'static 'sphere :x (meters 102.0) :y (meters 2.0) :z (meters 2.0)")
  );
  // 2 triangles: 4 pairs of 2 bits; from 0 to 1 the side shared (its third, #x2), from 1 to 0 its first
  assert!(
    text.contains(":route (new 'static 'inline-array vector4ub 1"),
    "{text}"
  );
  assert!(
    text.contains(":adj-poly (new 'static 'array uint8 3 #xff #xff #x1)"),
    "{text}"
  );
  // over the game's 255 triangles: none
  let mut big = crate::navmesh::NavMeshData::default();
  for k in 0..130 {
    let x = k as f32;
    big.verts.extend([
      Vec3::new(x, 0.0, 0.0),
      Vec3::new(x, 0.0, 1.0),
      Vec3::new(x + 1.0, 0.0, 1.0),
      Vec3::new(x + 1.0, 0.0, 0.0),
    ]);
    big.polys.push(crate::navmesh::NavPoly {
      count: 4,
      v: [4 * k, 4 * k + 1, 4 * k + 2, 4 * k + 3],
      ..Default::default()
    });
  }
  assert!(other_games::Jak1Nav::new(&big).is_none());
}
