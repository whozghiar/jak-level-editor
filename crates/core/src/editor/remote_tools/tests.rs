use std::sync::Mutex;

use super::*;
use crate::editor::remote::run_tool;
use crate::io::test_library::real_library;
use crate::scene::Node;
use crate::scene::shapes::{make_shape, shape_preset};

fn editor() -> Mutex<Editor> {
  let mut ed = Editor::new();
  ed.write_prefs = false;
  Mutex::new(ed)
}

fn ok(ed: &Mutex<Editor>, tool: &str, args: Value) -> Value {
  let a = run_tool(ed, tool, &args);
  assert_eq!(a["ok"], true, "{tool}: {a}");
  a["result"].clone()
}

fn fail(ed: &Mutex<Editor>, tool: &str, args: Value) -> String {
  let a = run_tool(ed, tool, &args);
  assert_eq!(a["ok"], false, "{tool}: {a}");
  a["error"].as_str().unwrap().to_string()
}

/// a new level holding a floor shape and a box shape on it
fn test_document(ed: &Mutex<Editor>) -> (u32, u32) {
  ok(ed, "new_level", json!({}));
  let mut e = ed.lock().unwrap();
  let material = crate::scene::shapes::shape_default_material(&mut e.scene);
  let mut add = |name: &str, preset: &str, size: Vec3, at: Vec3| {
    let mut p = shape_preset(preset).unwrap().params.clone();
    p.size = size;
    let mut n = Node {
      name: name.into(),
      kind: NodeKind::Render,
      mesh: Some(make_shape(&p, material)),
      ..Default::default()
    };
    n.local.t = at;
    n.extras["og_shape"] = p.to_json();
    e.scene.add(n)
  };
  let floor = add(
    "floor-1",
    "floor",
    Vec3::new(20.0, 0.5, 20.0),
    Vec3::default(),
  );
  let crate_box = add(
    "box-1",
    "box",
    Vec3::new(2.0, 2.0, 2.0),
    Vec3::new(3.0, 0.5, 4.0),
  );
  e.scene.begin_frame();
  (floor, crate_box)
}

#[test]
fn a_group_moves_whole() {
  let ed = editor();
  let (floor, b) = test_document(&ed);
  let g = ok(&ed, "group", json!({"ids": [floor, b], "name": "pair"}))["group"].clone();
  // its bottom middle (the floor's top, x 0, z 0) taken 50 m east: the box keeps its place on it
  let moved = ok(
    &ed,
    "transform_nodes",
    json!({"group": g, "position": [50, 0, 0]}),
  );
  assert_eq!(moved["nodes"].as_array().unwrap().len(), 2);
  let at = |id: u32| {
    let n = ok(&ed, "get_node", json!({"id": id}));
    n["position"].clone()
  };
  assert_eq!(at(floor), json!([50.0, 0.0, 0.0]));
  assert_eq!(at(b), json!([53.0, 0.5, 4.0]));
  // turned a quarter around that point: the box's offset (3, 4) becomes (4, -3)
  ok(
    &ed,
    "transform_nodes",
    json!({"group": g, "rotate_y_deg": 90}),
  );
  assert_eq!(at(b), json!([54.0, 0.5, -3.0]));
  assert!(fail(&ed, "transform_nodes", json!({"group": g, "scale_by": 2})).starts_with("group:"));
  ok(&ed, "undo", json!({}));
  assert_eq!(at(b), json!([53.0, 0.5, 4.0]));
}

#[test]
fn find_transform_undo_on_a_test_document() {
  let ed = editor();
  let (floor, b) = test_document(&ed);
  let status = ok(&ed, "get_status", json!({}));
  assert_eq!(status["document"]["open"], true);
  assert_eq!(status["document"]["elements"], 2);
  assert_eq!(status["document"]["levels"][0]["role"], "opened");

  // by name, near a point
  let found = ok(&ed, "find_nodes", json!({"name": "BOX"}));
  assert_eq!(found["total"], 1);
  assert_eq!(found["nodes"][0]["id"], b);
  assert_eq!(found["nodes"][0]["kind"], "render");
  assert_eq!(found["nodes"][0]["size"], json!([2.0, 2.0, 2.0]));
  let near = ok(&ed, "find_nodes", json!({"near": [3, 1.5, 4], "radius": 1}));
  assert_eq!(near["nodes"].as_array().unwrap().len(), 1);
  let boxed = ok(
    &ed,
    "find_nodes",
    json!({"box": [[-1, -1, -1], [1, 1, 1]], "outside": true}),
  );
  assert_eq!(boxed["nodes"][0]["id"], b);

  // the floor under a point
  let hit = ok(&ed, "raycast", json!({"origin": [-5, 10, -5]}));
  assert_eq!(hit["hit"], true);
  assert_eq!(hit["node"]["id"], floor);
  assert_eq!(hit["point"][1], 0.5);

  // moved, turned, scaled: one undo step each
  let moved = ok(
    &ed,
    "transform_nodes",
    json!({"ids": [b], "position": [10, 0.5, 0], "scale_by": 2}),
  );
  assert_eq!(moved["nodes"][0]["position"], json!([10.0, 0.5, 0.0]));
  assert_eq!(moved["nodes"][0]["size"], json!([4.0, 4.0, 4.0]));
  // a ray finds it where it was moved, in the next request
  let hit = ok(&ed, "raycast", json!({"origin": [9, 10, 0]}));
  assert_eq!(hit["node"]["id"], b);
  let undone = ok(&ed, "undo", json!({}));
  assert_eq!(undone["done"], true);
  assert_eq!(undone["change"], tr("undo.scale"));
  let back = ok(&ed, "get_node", json!({"id": b}));
  assert_eq!(back["position"], json!([3.0, 0.5, 4.0]));
  assert_eq!(back["shape"]["kind"], "box");
  ok(&ed, "redo", json!({}));
  assert_eq!(
    ok(&ed, "get_node", json!({"id": b}))["position"],
    json!([10.0, 0.5, 0.0])
  );

  // a shape resized, copied, deleted, grouped
  let resized = ok(&ed, "set_shape", json!({"id": b, "size": [1, 3, 1]}));
  assert_eq!(resized["size"][1], 6.0); // scaled by 2
  let copies = ok(
    &ed,
    "duplicate_nodes",
    json!({"ids": [b], "offset": [0, 0, 5]}),
  );
  let copy = copies["nodes"][0]["id"].as_u64().unwrap() as u32;
  assert_eq!(copies["nodes"][0]["position"], json!([10.0, 0.5, 5.0]));
  let g = ok(&ed, "group", json!({"ids": [b, copy], "name": "pair"}));
  let groups = ok(&ed, "list_groups", json!({}));
  assert_eq!(groups["groups"][0]["group"], g["group"]);
  assert_eq!(groups["groups"][0]["ids"].as_array().unwrap().len(), 2);
  let sel = ok(&ed, "select", json!({"group": g["group"]}));
  assert_eq!(sel["selection"].as_array().unwrap().len(), 2);
  assert_eq!(
    ok(&ed, "delete_nodes", json!({"ids": [copy]}))["deleted"],
    1
  );
  assert!(fail(&ed, "get_node", json!({"id": copy})).contains("no element"));
  ok(&ed, "undo", json!({}));
  assert_eq!(ok(&ed, "get_node", json!({"id": copy}))["id"], copy);

  // hidden, then shown back
  assert_eq!(
    ok(
      &ed,
      "set_visibility",
      json!({"ids": [floor], "visible": false})
    )["changed"],
    1
  );
  assert_eq!(
    ok(&ed, "find_nodes", json!({"name": "floor"}))["nodes"][0]["hidden"],
    true
  );

  // the camera computed here, given to the viewport
  let cam = ok(
    &ed,
    "set_camera",
    json!({"position": [0, 10, 10], "look_at": [0, 0, 0]}),
  );
  assert_eq!(cam["position"], json!([0.0, 10.0, 10.0]));
  assert_eq!(cam["pitch_deg"], -45.0);
  assert!(fail(&ed, "set_view", json!({"weather": "snow"})).starts_with("weather: one of clear"));
  assert_eq!(ok(&ed, "set_view", json!({"hour": 30}))["hour"], 24.0);
  // the gameplay elements hidden at start, shown on request
  assert_eq!(ok(&ed, "set_view", json!({}))["gameplay"], false);
  assert_eq!(
    ok(&ed, "set_view", json!({"gameplay": true}))["gameplay"],
    true
  );

  // the arguments checked as the C++ did
  assert_eq!(
    fail(&ed, "transform_nodes", json!({})),
    "ids: the elements to move"
  );
  assert_eq!(fail(&ed, "raycast", json!({})), "origin: [x, y, z]");
  assert_eq!(
    fail(&ed, "set_shape", json!({"id": floor + 100})),
    "id: a box made in the editor (a zone, water, the death zone)"
  );
  assert_eq!(
    fail(
      &ed,
      "place",
      json!({"kind": "gameplay", "name": "checkpoint"})
    ),
    "position: [x, y, z] in meters"
  );
}

// what was opened is framed at once (app.cpp frame_all): the answer gives the camera the C++
// gave, not the one before the viewport framed it
#[test]
fn a_project_opened_is_framed() {
  let ed = editor();
  test_document(&ed);
  let dir = crate::io::test_library::temp_dir("remote-framed");
  let path = dir.join("framed.glb").to_string_lossy().replace('\\', "/");
  ok(&ed, "save_project", json!({ "path": path }));
  let status = ok(&ed, "open_project", json!({ "path": path }));
  let cam = &status["camera"];
  assert_eq!(cam["yaw_deg"], json!(round3(0.6f32.to_degrees())));
  assert_eq!(cam["pitch_deg"], json!(round3((-0.45f32).to_degrees())));
  // the middle of what is open straight ahead
  let f = |v: &Value, k: usize| v[k].as_f64().unwrap();
  let b = &status["document"]["bounds"];
  let to: Vec<f64> = (0..3)
    .map(|k| (f(&b["min"], k) + f(&b["max"], k)) / 2.0 - f(&cam["position"], k))
    .collect();
  let d = to.iter().map(|x| x * x).sum::<f64>().sqrt();
  let along: f64 = (0..3).map(|k| to[k] / d * f(&cam["forward"], k)).sum();
  assert!(along > 0.999, "{along}");
  let _ = std::fs::remove_dir_all(dir);
}

// the land around the ocean still being made: the document is loading (the C++ waited on it)
#[test]
fn loading_while_the_ocean_land_is_made() {
  let ed = editor();
  test_document(&ed);
  assert_eq!(
    ok(&ed, "get_status", json!({}))["document"]["loading"],
    false
  );
  let job = Default::default();
  ed.lock().unwrap().jobs.insert("ocean_land".into(), job);
  assert_eq!(
    ok(&ed, "get_status", json!({}))["document"]["loading"],
    true
  );
}

// the export writes the models as they are: an animation preview going on is stopped first
// (App::export_for_game's stop_preview)
#[test]
fn export_stops_the_animation_preview() {
  let ed = editor();
  test_document(&ed);
  let model = {
    let mut e = ed.lock().unwrap();
    let a = e.scene.add(Node {
      name: "fac-elevator".into(),
      kind: NodeKind::Actor,
      extras: json!({"etype": "fac-elevator"}),
      ..Default::default()
    });
    let m = e.scene.add(Node {
      name: "fac-elevator-model".into(),
      parent: a,
      kind: NodeKind::Render,
      mesh: Some(crate::io::test_library::make_box("fac-elevator", -1)),
      extras: json!({"og_actor_visual": "fac-elevator"}),
      ..Default::default()
    });
    e.scene.begin_frame();
    e.call("start_preview", &json!({"id": a, "what": "motion"}))
      .unwrap();
    m
  };
  assert_eq!(ed.lock().unwrap().get_state()["preview"]["node"], model);
  let dir = crate::io::test_library::temp_dir("remote-export-preview");
  let folder = dir.to_string_lossy().replace('\\', "/");
  run_tool(
    &ed,
    "export_level",
    &json!({"name": "qatest", "folder": folder}),
  );
  assert_eq!(ed.lock().unwrap().get_state()["preview"]["node"], 0);
  let _ = std::fs::remove_dir_all(dir);
}

// every actor's vis-dist is set (an elevator riding far from its start), a tag its type does not
// read is refused
#[test]
fn an_actors_vis_dist_set() {
  let ed = editor();
  test_document(&ed);
  let a = ed.lock().unwrap().scene.add(Node {
    name: "lift".into(),
    kind: NodeKind::Actor,
    extras: json!({"etype": "cty-elevator"}),
    ..Default::default()
  });
  let r = ok(
    &ed,
    "set_actor",
    json!({"id": a, "params": {"vis-dist": 4096000.0}}),
  );
  assert_eq!(r["lump"]["vis-dist"], 4096000.0, "{r}");
  let e = ed.lock().unwrap();
  let n = e.scene.find(a).unwrap();
  assert_eq!(n.extras["lump_types"]["vis-dist"], "float");
}

// the region's error names the keys the tool's description gives (the C++ text)
#[test]
fn navmesh_region_error_says_min_max() {
  let ed = editor();
  test_document(&ed);
  assert_eq!(
    fail(
      &ed,
      "generate_navmesh",
      json!({"region": {"min": [0, 0, 0]}})
    ),
    "region: \"all\", \"selection\" or {\"min\": [x, y, z], \"max\": [x, y, z]}"
  );
}

// the game's numbers read as the C++ read them (strtod, correctly rounded): an actor's bsphere of
// hiphog was one ulp off in the projects saved (serde_json's float_roundtrip)
#[test]
fn numbers_read_correctly_rounded() {
  let text = "13.193374633789063";
  let v: Value = serde_json::from_str(text).unwrap();
  assert_eq!(v.as_f64(), text.parse::<f64>().ok());
}

#[test]
fn capture_view_answers_the_viewports_picture() {
  let ed = std::sync::Arc::new(editor());
  test_document(&ed);
  assert_eq!(ok(&ed, "get_status", json!({}))["interface_ready"], false);
  // the viewport: ready a moment later (the capture waits for it), then answers the request it
  // was sent (jle:request {kind: "capture", id: 1})
  let viewport = {
    let ed = ed.clone();
    std::thread::spawn(move || {
      std::thread::sleep(Duration::from_millis(100));
      assert_eq!(ed.lock().unwrap().next_request, 1);
      ed.lock()
        .unwrap()
        .call("frontend_ready", &Value::Null)
        .unwrap();
      for _ in 0..2000 {
        {
          let mut e = ed.lock().unwrap();
          if e.next_request > 1 {
            let id = e.next_request - 1;
            let camera = json!({"pos": [1, 2, 3], "yaw": 0.0, "pitch": 0.0, "fov": 60.0});
            e.call(
              "frontend_reply",
              &json!({"id": id, "png": "iVBORw0KGgo=", "width": 320, "height": 200, "camera": camera}),
            )
            .unwrap();
            return;
          }
        }
        std::thread::sleep(Duration::from_millis(2));
      }
    })
  };
  let a = run_tool(&ed, "capture_view", &json!({"width": 320, "height": 200}));
  viewport.join().unwrap();
  assert_eq!(a["ok"], true, "{a}");
  assert_eq!(a["image"], "iVBORw0KGgo=");
  assert_eq!(a["result"]["width"], 320);
  assert_eq!(a["result"]["camera"]["position"], json!([1.0, 2.0, 3.0]));
  assert_eq!(ok(&ed, "get_status", json!({}))["interface_ready"], true);
}

#[test]
fn levels_of_the_real_library() {
  let Some(root) = real_library() else {
    return;
  };
  let ed = editor();
  ed.lock().unwrap().set_library(&root.to_string_lossy());
  let levels = ok(&ed, "list_levels", json!({"filter": "ctyinda"}));
  assert_eq!(levels["levels"][0]["name"], "ctyinda");
  assert!(fail(&ed, "open_level", json!({"name": "nowhere"})).starts_with("no level 'nowhere'"));
  let status = ok(
    &ed,
    "open_level",
    json!({"name": "ctyinda", "actors": true}),
  );
  assert_eq!(status["document"]["level"], "ctyinda");
  assert!(status["document"]["actors"].as_u64().unwrap() > 0);
  assert!(status["document"]["bounds"]["min"].is_array());
  let info = ok(&ed, "get_level_info", json!({}));
  assert_eq!(info["in_document"], "opened");
  let crates = ok(&ed, "find_nodes", json!({"kind": "actor", "limit": 5}));
  assert!(crates["total"].as_u64().unwrap() > 0);
  let id = crates["nodes"][0]["id"].clone();
  let node = ok(&ed, "get_node", json!({"id": id}));
  assert!(node["game_data"]["etype"].is_string());
  let asm = ok(&ed, "list_assemblies", json!({"limit": 3}));
  assert!(asm["count"].as_u64().unwrap() > 0);
  // an object of the catalog on the ground, a level's decor (read by the store's workers)
  // above an actor of the level: something is under it
  let at = &crates["nodes"][0]["position"];
  let c = |k: usize| at[k].as_f64().unwrap();
  let p = [c(0), c(1) + 30.0, c(2)];
  let placed = ok(
    &ed,
    "place",
    json!({"kind": "object", "name": "crate", "position": p, "on_ground": true}),
  );
  assert_eq!(placed["nodes"][0]["etype"], "crate");
  assert!(placed["nodes"][0]["position"][1].as_f64().unwrap() < p[1]);
  let decor = ok(&ed, "list_decor", json!({"level": "ctyinda", "limit": 3}));
  assert!(decor["total"].as_u64().unwrap() > 0);
  let part = decor["parts"][0]["name"].clone();
  let placed = ok(
    &ed,
    "place",
    json!({"kind": "decor", "name": part, "level": "ctyinda", "position": p}),
  );
  assert_eq!(placed["nodes"][0]["kind"], "render");
}

#[test]
fn placed_one_and_many() {
  let ed = editor();
  let (floor, crate_box) = test_document(&ed);
  // dropped onto the floor (its top at 0.5 m)
  let one = ok(
    &ed,
    "place",
    json!({"kind": "gameplay", "name": "checkpoint", "position": [-5, 8, -5], "on_ground": true}),
  );
  assert_eq!(one["nodes"][0]["position"], json!([-5.0, 0.5, -5.0]));
  assert_eq!(
    fail(
      &ed,
      "place",
      json!({"kind": "thing", "name": "x", "position": [0, 0, 0]})
    ),
    "kind: object, model, decor, prefab or gameplay"
  );
  // many at once, one undo step; an item refused says why
  let before = ok(&ed, "get_status", json!({}))["document"]["elements"]
    .as_u64()
    .unwrap();
  let items = json!([
    {"kind": "gameplay", "name": "checkpoint", "position": [1, 0.5, 1]},
    {"kind": "gameplay", "name": "death_zone", "position": [6, -20, 1], "size": [10, 1, 10]},
    {"kind": "object", "name": "nothing-of-the-sort", "position": [0, 0.5, 0]},
  ]);
  let many = ok(&ed, "place_many", json!({ "items": items }));
  assert_eq!(many["placed"], 2);
  assert_eq!(many["nodes"][2]["index"], 2);
  assert!(
    many["nodes"][2]["error"]
      .as_str()
      .unwrap()
      .starts_with("no object")
  );
  // (a checkpoint is its marker and the place Jak continues from)
  assert!(
    ok(&ed, "get_status", json!({}))["document"]["elements"]
      .as_u64()
      .unwrap()
      > before
  );
  let undone = ok(&ed, "undo", json!({}));
  assert_eq!(undone["change"], strf!(tr("undo.place_many"), 2));
  assert_eq!(
    ok(&ed, "get_status", json!({}))["document"]["elements"],
    before
  );
  assert_eq!(ok(&ed, "get_node", json!({"id": floor}))["id"], floor);
  // what makes it playable: a checkpoint, a death zone of the size asked
  let cp = ok(
    &ed,
    "place",
    json!({"kind": "gameplay", "name": "checkpoint", "position": [3, 0, 3]}),
  );
  assert_eq!(cp["nodes"][0]["kind"], "actor");
  let zone = ok(
    &ed,
    "place",
    json!({"kind": "gameplay", "name": "death_zone", "position": [0, -20, 0], "size": [50, 1, 50]}),
  );
  assert_eq!(zone["nodes"][0]["size"], json!([50.0, 1.0, 50.0]));
  // a zone: a music and the camera set by name, the game's names only
  let z = ok(
    &ed,
    "place",
    json!({"kind": "gameplay", "name": "zone", "position": [0, 0, 20], "size": [30, 8, 30]}),
  );
  let zid = z["nodes"][0]["id"].clone();
  let set = ok(
    &ed,
    "set_zone",
    json!({"id": zid, "music": "city1", "camera_distance": 15}),
  );
  assert!(set["music"] == "city1" && set["camera_distance"] == 15.0);
  assert!(fail(&ed, "set_zone", json!({"id": zid, "music": "nope"})).contains("music"));
  // its color, to know it in the view: drawn in it; not a color: its default
  let set = ok(&ed, "set_zone", json!({"id": zid, "color": "#33CC66"}));
  assert_eq!(set["color"], "33cc66");
  let shape = ok(&ed, "get_node", json!({"id": zid}))["shape"].clone();
  assert!(
    (shape["color"][1].as_f64().unwrap() - 0.8).abs() < 0.01,
    "{shape}"
  );
  let set = ok(&ed, "set_zone", json!({"id": zid, "color": "green"}));
  assert_eq!(set["color"], "", "{set}");
  // a round water: a cylinder
  let pool = ok(
    &ed,
    "place",
    json!({"kind": "gameplay", "name": "water", "position": [40, 0, 0], "size": [10, 1, 10], "shape": "cylinder"}),
  );
  let pool = ok(&ed, "get_node", json!({"id": pool["nodes"][0]["id"]}));
  assert_eq!(pool["shape"]["kind"], "cylinder", "{pool}");
  let daxter = ok(&ed, "zone_choices", json!({"filter": "press-to-jump"}));
  assert!(
    daxter["voices"]
      .as_array()
      .is_some_and(|v| !v.is_empty() && v.iter().all(|v| v["text"] == "press-to-jump"))
  );
  // the box repeated in a row of 3, the copies dropped onto the ground
  let id = json!(crate_box);
  let rep = ok(
    &ed,
    "repeat",
    json!({"ids": [id], "mode": "row", "count": 3, "spacing": 4}),
  );
  assert_eq!(rep["copies"], 3);
  let moved = ok(&ed, "arrange", json!({"ids": rep["ids"], "how": "face"}));
  assert_eq!(moved["moved"], 0);
}

#[test]
fn lamps_and_the_light_computed() {
  let ed = editor();
  let (floor, _) = test_document(&ed);
  // a lamp: placed with its settings, its light on the floor at once
  let lamp = ok(
    &ed,
    "place",
    json!({"kind": "gameplay", "name": "lamp", "position": [-5, 0.5, -5],
           "lamp": {"color": "ff8800", "radius": 12, "when": "always"}}),
  );
  let id = lamp["nodes"][0]["id"].clone();
  let set = ok(
    &ed,
    "set_lamp",
    json!({"id": id, "radius": 300, "when": "flicker"}),
  );
  assert!(
    set["radius"] == 100.0 && set["when"] == "flicker" && set["color"] == "ff8800",
    "{set}"
  );
  assert!(fail(&ed, "set_lamp", json!({"id": floor})).contains("not a lamp"));
  // the whole level's light: one undo step
  let r = ok(&ed, "bake_light", json!({"sun": 0.6}));
  assert!(r["nodes"].as_u64().unwrap() >= 2 && r["lamps"] == 1, "{r}");
  let undone = ok(&ed, "undo", json!({}));
  assert!(
    undone["change"]
      .as_str()
      .unwrap()
      .contains(&strf!(tr("undo.bake_light"), 2)),
    "{undone}"
  );
}
