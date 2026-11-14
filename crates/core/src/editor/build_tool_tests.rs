use super::*;
use crate::editor::ramparts::tests::write_kit;
use crate::math::Vec3;

/// a ray straight down onto (x, z)
fn down(x: f32, z: f32) -> Value {
  json!({"origin": [x, 50.0, z], "dir": [0.0, -1.0, 0.0]})
}

fn call(ed: &mut Editor, name: &str, a: Value) -> Value {
  ed.build_call(name, &a).unwrap().unwrap()
}

/// pressed at a, let go at b: what was built
fn drag(ed: &mut Editor, a: (f32, f32), b: (f32, f32)) -> Vec<u32> {
  call(ed, "build_press", down(a.0, a.1));
  call(ed, "build_hover", down(b.0, b.1));
  let r = call(ed, "build_release", down(b.0, b.1));
  serde_json::from_value(r["roots"].clone()).unwrap()
}

fn rampart(ed: &mut Editor, id: u32) -> (StructureParams, crate::editor::ramparts::RampartPlan) {
  let (_, p, _) = ed.structure_of(id).unwrap();
  let kit = ed.rampart_kit(&p.kit).unwrap();
  let plan = plan_rampart(&kit, &p);
  (p, plan)
}

#[test]
fn walls_drawn_grown_from_their_ends_and_closed() {
  let tmp = crate::io::test_library::temp_dir("editor-build-walls");
  write_kit(&tmp);
  let mut ed = Editor::new();
  ed.placing.prefab_dir_override = tmp.to_string_lossy().into();
  // the Prefabs panel's wall of the kit starts the Build tool
  let wall = tmp.join("custom/prefab-j3-test-kit-wall.glb");
  ed.placement_call(
    "start_prefab_placement",
    &json!({"path": wall.to_str().unwrap()}),
  )
  .unwrap()
  .unwrap();
  assert_eq!((ed.tool, ed.build.what), (ToolMode::Build, BuildWhat::Wall));

  // dragged 40 m along x: 3 bays of 13 m (a module is 13 m), its corners where clicked
  let roots = drag(&mut ed, (0.0, 0.0), (40.0, 0.3));
  let (p, plan) = rampart(&mut ed, roots[0]);
  assert_eq!((plan.bays, plan.corners, roots.len()), (3, 4, 14));
  assert_eq!(p.path, vec![[0.0, 0.0], [39.0, 0.0]]);

  // from its end, 26 m along z: the same rampart turns there (one corner at the turn)
  let roots = drag(&mut ed, (39.0, 0.0), (39.0, 25.0));
  let (p, plan) = rampart(&mut ed, roots[0]);
  assert_eq!((plan.bays, plan.corners), (5, 6));
  assert_eq!(p.path.len(), 3);
  // six corners, two roots each: none twice where it turns
  let corners = ed
    .scene
    .nodes
    .iter()
    .filter(|n| {
      n.extras
        .get(K_RAMPART)
        .is_some_and(|r| r["piece"] == "corner")
    })
    .count();
  assert_eq!(corners, 12, "one corner where it turns");

  // on to x 0, then back to its first corner: an enclosure, its last corner its first
  drag(&mut ed, (39.0, 26.0), (0.0, 26.0));
  let roots = drag(&mut ed, (0.0, 26.0), (0.0, 1.0));
  let (_, plan) = rampart(&mut ed, roots[0]);
  assert!(plan.closed);
  assert_eq!((plan.bays, plan.corners), (10, 10));
  let groups: std::collections::BTreeSet<u32> = ed
    .scene
    .nodes
    .iter()
    .filter(|n| n.extras.get(K_RAMPART).is_some())
    .map(group_tag)
    .collect();
  assert_eq!(groups.len(), 1, "one rampart");

  // grown from its first end too: its gates stay where they were
  let mut ed2 = Editor::new();
  ed2.placing.prefab_dir_override = tmp.to_string_lossy().into();
  ed2.start_build(BuildWhat::Wall, "j3-test", false).unwrap();
  let roots = drag(&mut ed2, (0.0, 0.0), (26.0, 0.0));
  let (p, _) = rampart(&mut ed2, roots[0]);
  let gid = ed2.group_of(roots[0]);
  let (_, frame) = ed2.rampart_of_group(gid).unwrap();
  let mut q = p.clone();
  q.gates = vec![1];
  ed2.rebuild_rampart(gid, &q, &frame).unwrap();
  let roots = drag(&mut ed2, (0.0, 0.0), (-13.0, 0.0));
  let (p, plan) = rampart(&mut ed2, roots[0]);
  assert_eq!(plan.bays, 3);
  // the gate was the bay from 13 to 26: now the first, counted from the new end
  assert_eq!(p.gates, vec![0]);
  let gate = plan
    .pieces
    .iter()
    .find(|q| q.0 == RampartPiece::Gate)
    .unwrap();
  let (_, frame) = ed2.rampart_of_group(gid).unwrap();
  assert!(((frame * gate.1).col3(3).x - 19.5).abs() < 1e-3);
  let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn a_gate_and_a_watchtower_take_a_wall_and_a_corner() {
  let tmp = crate::io::test_library::temp_dir("editor-build-gate");
  write_kit(&tmp);
  let mut ed = Editor::new();
  ed.placing.prefab_dir_override = tmp.to_string_lossy().into();
  ed.start_build(BuildWhat::Wall, "j3-test", false).unwrap();
  let roots = drag(&mut ed, (0.0, 0.0), (39.0, 0.0));
  // where a piece's first box is (the test kit's prefabs are two boxes)
  let first_box = |ed: &Editor, piece: &str, index: i64| {
    let n = ed
      .scene
      .nodes
      .iter()
      .find(|n| {
        n.extras
          .get(K_RAMPART)
          .is_some_and(|r| r["piece"] == piece && r["index"] == index)
      })
      .unwrap();
    ed.scene.world_of(n.id).col3(3)
  };
  let _ = roots;
  // the gate tool over the first wall: it would replace it
  ed.start_build(BuildWhat::Gate, "j3-test", false).unwrap();
  let w = first_box(&ed, "wall", 0);
  let h = call(&mut ed, "build_hover", down(w.x, w.z));
  assert_eq!(h["label"], tr("build.gate.here"));
  let r = call(&mut ed, "build_release", down(w.x, w.z));
  let id = r["roots"][0].as_u64().unwrap() as u32;
  let (p, _) = rampart(&mut ed, id);
  assert_eq!(p.gates, vec![0]);
  // clicked again: the wall is back
  let w = first_box(&ed, "gate", 0);
  let h = call(&mut ed, "build_hover", down(w.x, w.z));
  assert_eq!(h["label"], tr("build.gate.back"));
  let r = call(&mut ed, "build_release", down(w.x, w.z));
  let id = r["roots"][0].as_u64().unwrap() as u32;
  let (p, _) = rampart(&mut ed, id);
  assert!(p.gates.is_empty());
  // the watchtower on the second corner
  ed.start_build(BuildWhat::Tower, "j3-test", false).unwrap();
  let c = first_box(&ed, "corner", 1);
  call(&mut ed, "build_release", down(c.x, c.z));
  let any = ed
    .scene
    .nodes
    .iter()
    .find(|n| n.extras.get(K_STRUCTURE).is_some())
    .unwrap()
    .id;
  let (p, _) = rampart(&mut ed, any);
  assert_eq!(p.towers, vec![1]);
  // away from any rampart: a gate on its own
  ed.start_build(BuildWhat::Gate, "j3-test", false).unwrap();
  let r = call(&mut ed, "build_release", down(100.0, 100.0));
  let id = r["roots"][0].as_u64().unwrap() as u32;
  assert_eq!(ed.scene.find(id).unwrap().extras[K_BUILD]["what"], "gate");
  let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn floors_on_the_walls_grid_ceilings_on_their_top_and_stairs() {
  let tmp = crate::io::test_library::temp_dir("editor-build-floors");
  write_kit(&tmp);
  let mut ed = Editor::new();
  ed.placing.prefab_dir_override = tmp.to_string_lossy().into();
  ed.start_build(BuildWhat::Wall, "j3-test", false).unwrap();
  drag(&mut ed, (0.5, 0.5), (39.0, 0.0));
  // a floor dragged from near the rampart's first corner: 3 by 2 tiles of 13 m, lined up with it
  ed.start_build(BuildWhat::Floor, "j3-test", false).unwrap();
  let roots = drag(&mut ed, (2.0, 2.0), (30.0, 20.0));
  let tiles: Vec<Vec3> = roots
    .iter()
    .filter(|&&id| ed.scene.find(id).unwrap().extras[K_BUILD]["what"] == "floor")
    .map(|&id| ed.scene.world_of(id).col3(3))
    .collect();
  // two roots a tile (the test kit's prefabs are two boxes)
  assert_eq!(tiles.len(), 12);
  // the tiles' middles 6.5 m and 19.5 m from the corner (0.5, 0.5) along x and z: their first
  // boxes as far from the corner's first box
  let corner = ed
    .scene
    .nodes
    .iter()
    .find(|n| {
      n.extras
        .get(K_RAMPART)
        .is_some_and(|r| r["piece"] == "corner" && r["index"] == 0)
    })
    .map(|n| ed.scene.world_of(n.id).col3(3))
    .unwrap();
  for (dx, dz) in [(6.5, 6.5), (32.5, 19.5)] {
    let want = Vec3::new(corner.x + dx, 0.05, corner.z + dz);
    assert!(
      tiles.iter().any(|t| flat(*t, want) < 0.01),
      "{want:?} in {tiles:?}"
    );
  }
  // the same drag again: nothing more where tiles are
  assert!(drag(&mut ed, (2.0, 2.0), (30.0, 20.0)).is_empty());
  // the ceiling on the walls' top (the kit's walls are 14 m high)
  ed.start_build(BuildWhat::Ceiling, "j3-test", false)
    .unwrap();
  let roots = drag(&mut ed, (2.0, 2.0), (2.0, 2.0));
  assert_eq!(roots.len(), 2);
  assert!((ed.scene.world_of(roots[0]).col3(3).y - 14.0).abs() < 1e-3);
  // stairs at their foot, going up along +x
  ed.start_build(BuildWhat::Stairs, "j3-test", false).unwrap();
  let roots = drag(&mut ed, (5.0, 5.0), (15.0, 5.0));
  // turned to go up along +x: its local z is the world's x
  let m = ed.scene.world_of(roots[0]);
  assert!(
    (m.dir(Vec3::new(0.0, 0.0, 1.0)) - Vec3::new(1.0, 0.0, 0.0))
      .x
      .abs()
      < 1e-3
  );
  assert!(m.dir(Vec3::new(0.0, 0.0, 1.0)).z.abs() < 1e-3);
  // undone: one step a drag
  ed.undo_redo(true);
  assert!(ed.scene.find(roots[0]).is_none());
  let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn stairs_dragged_longer_and_set_wider_grow() {
  let tmp = crate::io::test_library::temp_dir("editor-build-stairs");
  write_kit(&tmp);
  let mut ed = Editor::new();
  ed.placing.prefab_dir_override = tmp.to_string_lossy().into();
  ed.start_build(BuildWhat::Stairs, "j3-test", false).unwrap();
  // the test kit's stairs: one storey (14 m) up, about 5.4 m wide and 2.4 m deep
  let p = StructureParams::from_json(&json!({"kind": "stairs", "kit": "j3-test"}));
  let f = ed.stair_flight(&p).unwrap().flight;
  assert!(
    (f.rise - 14.0).abs() < 1e-3 && f.w > 5.0 && f.run > 2.0,
    "{f:?}"
  );
  // two flights wide, dragged three flights long up along +x
  call(&mut ed, "set_build", json!({"stairs_width": f.w * 2.0}));
  call(&mut ed, "build_press", down(5.0, 5.0));
  // shown before it is let go: 6 flights (once their prefab is read) and 2 blocks
  let mut hover = Value::Null;
  for _ in 0..500 {
    hover = call(&mut ed, "build_hover", down(5.0 + f.run * 3.0, 5.0));
    if hover["pieces"].as_array().map(Vec::len) == Some(8) {
      break;
    }
    ed.poll_library_work();
    std::thread::sleep(std::time::Duration::from_millis(10));
  }
  assert_eq!(hover["pieces"].as_array().map(Vec::len), Some(8), "{hover}");
  let r = call(&mut ed, "build_release", down(5.0 + f.run * 3.0, 5.0));
  let roots: Vec<u32> = serde_json::from_value(r["roots"].clone()).unwrap();
  let info = ed.structure_info(roots[0]);
  assert_eq!(
    (
      info["kind"].as_str(),
      info["flights"].as_i64(),
      info["across"].as_i64()
    ),
    (Some("stairs"), Some(3), Some(2)),
    "{info}"
  );
  assert!(
    (info["size"][1].as_f64().unwrap() - 42.0).abs() < 0.01,
    "{info}"
  );
  // their foot where pressed, going up along +x
  let (_, _, frame) = ed.structure_of(roots[0]).unwrap();
  assert!(flat(frame.col3(3), Vec3::new(5.0, 0.0, 5.0)) < 0.01);
  assert!((frame.dir(Vec3::new(0.0, 0.0, 1.0)).x - 1.0).abs() < 1e-3);
  // made lower in the inspector: one flight, still two across, still at their foot
  let roots = ed
    .set_structure(
      roots[0],
      &StructureParams::from_json(&json!({"height": 14})),
    )
    .unwrap();
  let info = ed.structure_info(roots[0]);
  assert_eq!(
    (info["flights"].as_i64(), info["across"].as_i64()),
    (Some(1), Some(2)),
    "{info}"
  );
  let (_, _, again) = ed.structure_of(roots[0]).unwrap();
  assert!(flat(again.col3(3), frame.col3(3)) < 0.01);
  // one undo step: three flights again
  ed.undo_redo(true);
  let any = ed
    .scene
    .nodes
    .iter()
    .find(|n| n.extras.get(K_STRUCTURE).is_some())
    .unwrap()
    .id;
  assert_eq!(ed.structure_info(any)["flights"].as_i64(), Some(3));
  let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn a_kit_piece_names_its_tool() {
  assert_eq!(
    BuildWhat::of_prefab("prefab-j3-ctysluma-kit-wall-double"),
    Some(("j3-ctysluma".into(), BuildWhat::Wall))
  );
  assert_eq!(
    BuildWhat::of_prefab("prefab-j1-village1-kit-stairs"),
    Some(("j1-village1".into(), BuildWhat::Stairs))
  );
  assert_eq!(BuildWhat::of_prefab("prefab-j3-ctyind-wall"), None);
}
