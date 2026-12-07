//! The export itself: the level's files written (see the module's doc).

use super::*;

/// The pieces of a level's decor still where the game has them: its collision holds for them.
pub(super) struct Pieces {
  /// compared with the level as extracted
  known: bool,
  kept: HashSet<String>,
  /// 4 m cells: searched 8 m around
  kept_tris: TriGrid,
  removed_tris: TriGrid,
  removed: usize,
}

/// meters at most between the two ends of an airlock (the game's are 33 m apart)
const K_AIRLOCK_PAIR: f32 = 50.0;
/// meters at most between the doors of one end (Jak II's: an outer and an inner door, 4 m apart)
const K_AIRLOCK_END: f32 = 12.0;

pub(super) struct Exported {
  index: usize,
  ty: String,
  name: String,
}

/// the id of the level's first nav mesh entity, far after its actors' and regions'
fn nav_first_aid(base_id: u32) -> u32 {
  base_id + 9000
}

/// Writes the level (see the module's doc). `data`: the game's data (None: the actor types are not
/// checked). The scene's cache must be the current one (Scene::begin_frame after the last changes).
/// The error is a text to show (a translation, or "cannot write <file>").
pub fn export_level(
  scene: &Scene,
  data: Option<&GameData>,
  o: &LevelExportOptions,
) -> Result<LevelExportReport, String> {
  let mut rep = LevelExportReport::default();
  // the game the level is for: Jak 1 and Jak II get the decor, its collision and the continue
  // points (other_games.rs); the game's data (Jak 3's) and what is made from it are Jak 3's alone
  let game = o.game();
  let jak3 = game == "jak3";
  let data = data.filter(|_| jak3);
  if let Some(bad) = check_export_names(o, data) {
    return Err(tr(bad).to_string());
  }
  // a level replacing one of the game's: the document's own level alone (the levels added next to
  // it are the game's, loaded by the game as they are); never a level shown for reference
  let replacing = jak3 && !o.replaces.is_empty();
  let replaced = if replacing {
    data.and_then(|d| d.level(&o.replaces))
  } else {
    None
  };
  // the export's folder, laid out like the jak-project checkout it is copied into
  let install_dir = format!("custom_assets/{game}/levels/{}/", o.name);
  let code_dir = format!("goal_src/{game}/levels/{}/", o.name);
  let top = PathBuf::from(&o.folder);
  let dir = top
    .join("custom_assets")
    .join(game)
    .join("levels")
    .join(&o.name);
  let _ = std::fs::create_dir_all(&dir);
  if !dir.is_dir() {
    return Err(format!("cannot create {}", from_path(&dir)));
  }
  rep.dir = from_path(&top);
  rep.level_dir = from_path(&dir);
  let base_id = if o.base_id != 0 {
    o.base_id
  } else {
    K_DEFAULT_BASE_ID
  };
  let mut notes = Notes::default();
  if !jak3 {
    // what only Jak 3's levels can have (the export's settings)
    if !o.replaces.is_empty() {
      notes.add("export.note.game_replaces", &o.replaces, 1);
    }
    if o.ocean == "city" {
      notes.add("export.note.game_ocean", "", 1);
    }
  }

  let cache = scene.cache();
  let count = scene.nodes.len().min(cache.visible.len());
  let exported_part = |i: usize| {
    if replacing {
      own_level_node(scene, i)
    } else {
      !cache.reference.get(i).copied().unwrap_or(false)
    }
  };
  // the elements of the levels next to it (replacing)
  let left_out_one = |i: usize| (replacing && cache.visible[i] && !cache.reference[i]) as usize;
  let mut left_out = 0;
  let index: HashMap<u32, usize> = (0..count).map(|i| (scene.nodes[i].id, i)).collect();
  let parent_index = |n: &Node| index.get(&n.parent).copied();

  // the levels with the game's collision: the parent of their "<level>-collision" group, and <level>
  // (a level is told from another copy of it, a reference, by that parent)
  let mut with_collision: BTreeSet<(u32, String)> = BTreeSet::new();
  // their collision group: how the level was moved (with it, or its groups each the same way)
  let mut collision_group: HashMap<(u32, String), usize> = HashMap::new();
  for i in 0..count {
    let n = &scene.nodes[i];
    if n.kind != NodeKind::Collision || n.mesh.is_none() || !exported_part(i) {
      continue;
    }
    let Some(p) = parent_index(n) else { continue };
    let g = &scene.nodes[p];
    if let Some(level) = collision_group_level(&g.name) {
      with_collision.insert((g.parent, level.to_string()));
      collision_group.insert((g.parent, level.to_string()), p);
    }
  }
  // The pieces of a level's decor still where the game has them: its collision holds for them. The
  // game's collision of the others (deleted, moved, hidden, or given a collision of their own in
  // the editor) is taken out where they were: the level as extracted (o.originals) tells them apart.
  let mut pieces: BTreeMap<(u32, String), Pieces> = BTreeMap::new();
  if o.game_collision {
    for level in &with_collision {
      let Some(orig) = o.originals.get(&level.1) else {
        continue;
      };
      // a level moved or turned as a whole (its group, or each of its groups the same way): its
      // collision went with it, and so did its pieces still in place
      let to_doc = collision_group
        .get(level)
        .map(|&p| {
          let g = &scene.nodes[p];
          let was = orig
            .nodes
            .iter()
            .find(|n| n.kind == NodeKind::Group && n.name == g.name)
            .map(|n| orig.world(n))
            .unwrap_or_default();
          cache.worlds[p] * was.inverse()
        })
        .unwrap_or_default();
      // the document's pieces of that level, shown, where their faces are in the level's frame (the
      // editor moves the origin of some pieces to their middle: their faces stay where they were)
      let from_doc = to_doc.inverse();
      let mut here: HashMap<&str, (AABB, Mat4, &Mesh)> = HashMap::new();
      for i in 0..count {
        let n = &scene.nodes[i];
        if n.kind != NodeKind::Render
          || n.mesh.is_none()
          || cache.actor[i] != 0
          || !cache.visible[i]
        {
          continue;
        }
        if decor_behavior_of(&n.extras).collision.set {
          continue;
        }
        if piece_level(scene, n) == *level {
          let mesh = n.mesh.as_ref().unwrap();
          let m = from_doc * cache.worlds[i];
          here.insert(&n.name, (faces_bounds(&m, mesh), m, mesh));
        }
      }
      let ps = pieces.entry(level.clone()).or_insert_with(|| Pieces {
        known: false,
        kept: HashSet::new(),
        kept_tris: TriGrid::new(4.0),
        removed_tris: TriGrid::new(4.0),
        removed: 0,
      });
      ps.known = true;
      let (mut kept, mut removed) = (Vec::new(), Vec::new());
      for n in &orig.nodes {
        if n.kind != NodeKind::Render || n.mesh.is_none() || piece_level(orig, n).1 != level.1 {
          continue;
        }
        let mesh = n.mesh.as_ref().unwrap();
        let w = orig.world(n);
        let was = faces_bounds(&w, mesh);
        // in place, or its points moved for less than a tenth of them (the topology tool: a ground
        // lowered where it rose inside the city): the game's collision still holds for it
        let same = here.get(n.name.as_str()).is_some_and(|(h, m, now)| {
          (length(h.lo - was.lo) < 0.05 && length(h.hi - was.hi) < 0.05)
            || mostly_in_place(m, now, &w, mesh)
        });
        if same {
          ps.kept.insert(n.name.clone());
          kept.push(n);
        } else {
          removed.push(n);
        }
      }
      ps.removed = removed.len();
      if removed.is_empty() {
        continue; // nothing to take out
      }
      let add = |grid: &mut TriGrid, n: &Node| {
        let w = to_doc * orig.world(n);
        for prim in &n.mesh.as_ref().unwrap().prims {
          for [a, b, c] in triangles(prim) {
            grid.add(w.point(a), w.point(b), w.point(c));
          }
        }
      };
      for n in removed {
        add(&mut ps.removed_tris, n);
      }
      for n in kept {
        add(&mut ps.kept_tris, n);
      }
    }
  }
  // the game's collision holds for a piece of a level that has it, still in place
  let covered_by_game = |i: usize| {
    let n = &scene.nodes[i];
    let level = piece_level(scene, n);
    if level.1.is_empty() || !with_collision.contains(&level) {
      return false;
    }
    pieces
      .get(&level)
      .is_none_or(|p| !p.known || p.kept.contains(&n.name))
  };

  // --- the decor -------------------------------------------------------------------------------
  let mut eo = ExportOptions {
    mode: ExportMode::Builder,
    // Jak 1's palettes are times of the day, not Jak 3's (and Jak II's) layers of light
    jak1_light: game == "jak1",
    ..Default::default()
  };
  let mut hidden = 0;
  // the elements that bounce or launch Jak: actors of the level's code
  let mut decor_actions = Vec::new();
  // the elements colliding by their shape, with the settings of their collision: the export writes it
  // (shape_collision)
  let mut by_shape: Vec<(usize, Value)> = Vec::new();
  // the elements colliding by the box around them (their collision set to "box")
  let mut boxes = Vec::new();
  let mut bounds = AABB::default();
  // the zones: what they do, their box in the world
  let mut zones: Vec<(Zone, ZoneBox)> = Vec::new();
  let mut water_surfaces = 0;
  // the props of Jak 1 the game moves or breaks: actors drawing their models (io/prop_actors.rs)
  let mut prop_nodes = Vec::new();
  for i in 0..count {
    let n = &scene.nodes[i];
    let Some(mesh) = &n.mesh else { continue };
    if n.kind != NodeKind::Render || cache.actor[i] != 0 {
      continue;
    }
    if !exported_part(i) {
      left_out += left_out_one(i);
      continue;
    }
    if !cache.visible[i] {
      hidden += 1;
      continue;
    }
    // a zone: not drawn, no collision: regions of the level (io/zones); a water's surface drawn,
    // see-through, Jak going through it
    if let Some(z) = zone_of(&n.extras) {
      if !jak3 {
        // regions and the level's code: Jak 3's
        notes.add("export.note.game_zones", &n.name, 1);
        continue;
      }
      let b = ZoneBox::new(&cache.worlds[i], &mesh.bounds());
      if let Some(mut surface) = zone_water_surface(&n.extras, &cache.worlds[i], mesh) {
        surface.name = format!("{}-water", n.name);
        eo.extra_meshes
          .push((Arc::new(surface), json!({"set_collision": 1, "ignore": 1})));
        water_surfaces += 1;
      }
      zones.push((z, b));
      continue;
    }
    let prop = crate::io::prop_actors::is_prop_actor(&n.extras, &o.prop_models, &n.name);
    if prop && !jak3 {
      // its actor is Jak 3's code: still decor in another game
      notes.add("export.note.game_props", &n.name, 1);
    }
    if prop && jak3 {
      // one that moves keeps the box it collides by (Jak 1's harvesters); one that breaks, none
      let decor = decor_behavior_of(&n.extras);
      if decor.collision.kind == "box" && crate::io::prop_actors::active(&n.extras).1.is_none() {
        boxes.push((i, decor.collision.clone()));
      }
      prop_nodes.push(i);
      continue;
    }
    let covered = covered_by_game(i);
    eo.only.push(n.id);
    rep.meshes += 1;
    rep.triangles += mesh.tri_count();
    let b = cache.bounds.get(i).copied().unwrap_or_default();
    if b.valid() {
      bounds.add(b.lo);
      bounds.add(b.hi);
    }
    // the game's collision there, or none for see-through surfaces (water, glass): the builder
    // makes the collision of the others from their shape; a collision set in the editor (its
    // surface, an invisible wall, none) where the game's does not already hold it
    let decor = decor_behavior_of(&n.extras);
    if decor.collision.set && decor.collision.kind == "box" && !(o.game_collision && covered) {
      // none of its own: an invisible box around it collides in its place
      eo.node_extras
        .insert(n.id, json!({"set_collision": 1, "ignore": 1}));
      rep.collision_from_decor += 1;
      boxes.push((i, decor.collision.clone()));
    } else if decor.collision.set && !(o.game_collision && covered) {
      let mut e = collision_extras(&decor.collision);
      if decor.collision.kind != "none" {
        rep.collision_from_decor += 1;
        by_shape.push((i, e));
        // drawn (unless invisible), its collision written apart (shape_collision)
        e = json!({"set_collision": 1, "ignore": 1});
        if decor.collision.kind == "invisible" {
          e["set_invisible"] = 1.into();
        }
      }
      eo.node_extras.insert(n.id, e);
    } else if (o.game_collision && covered) || see_through(scene, mesh) {
      eo.node_extras
        .insert(n.id, json!({"set_collision": 1, "ignore": 1}));
      if decor.collision.set {
        notes.add("export.note.decor_collision_game", &n.name, 1);
      }
    } else if n.extras.get("og_shape").is_none() && b.valid() && max3(b.size()) < K_SMALL_PIECE {
      // a small piece (a pipe, a lamp, a window, a decal): the game gives most of its details no
      // collision, and theirs would fill the cache around Jak (he falls through the floor there)
      eo.node_extras
        .insert(n.id, json!({"set_collision": 1, "ignore": 1}));
      notes.add("export.note.collision_small", &n.name, 1);
    } else {
      rep.collision_from_decor += 1;
      by_shape.push((i, json!({"set_collision": 1})));
      // drawn, its collision written apart (shape_collision)
      eo.node_extras
        .insert(n.id, json!({"set_collision": 1, "ignore": 1}));
    }
    if (decor.bounce.set || decor.launch.set) && jak3 {
      decor_actions.push(i);
    } else if decor.bounce.set || decor.launch.set {
      // an actor of the level's code, Jak 3's
      notes.add("export.note.game_decor_actions", &n.name, 1);
    }
  }
  if rep.collision_from_decor > 0 {
    notes.add(
      "export.note.collision_from_decor",
      "",
      rep.collision_from_decor,
    );
  }

  // --- the game's collision: one mesh per surface, in the game's space; the collision made with
  // the collision tool (og_collision "made") whatever the choice ---------------------------------
  let mut game_collision: Vec<Arc<Mesh>> = Vec::new();
  {
    let mut surfaces: BTreeMap<BuilderSurface, Mesh> = BTreeMap::new();
    let mut taken_out = 0;
    for i in 0..count {
      let n = &scene.nodes[i];
      let Some(mesh) = &n.mesh else { continue };
      if n.kind != NodeKind::Collision || !exported_part(i) {
        continue;
      }
      if !o.game_collision && n.extras["og_collision"] != "made" {
        continue;
      }
      let p = parent_index(n);
      if p.is_some_and(|p| !cache.visible[p]) {
        continue; // its level is hidden
      }
      // the pieces of its level that were taken out: their collision with them
      let level_pieces = p
        .and_then(|p| {
          let g = &scene.nodes[p];
          collision_group_level(&g.name).and_then(|l| pieces.get(&(g.parent, l.to_string())))
        })
        .filter(|ps| !ps.removed_tris.is_empty());
      // nearer to a piece taken out than to the pieces in place, by 5 cm at least, and within 8 m of
      // it: the game's collision of a piece in place lies on it, so it stays; around rubble it is
      // coarser than its pieces (the fallen palace's in the port: 1 to 5 m off them, which a closer
      // limit left standing as invisible walls across the street)
      const K_NEAR: f32 = 8.0;
      let w = &cache.worlds[i];
      for prim in &mesh.prims {
        let normals = prim.nrm.len() == prim.pos.len();
        for (t, tri) in prim.idx.as_chunks::<3>().0.iter().enumerate() {
          if tri.iter().any(|&v| v as usize >= prim.pos.len()) {
            continue;
          }
          let pat = prim.tri_pat.get(t).copied().unwrap_or(0);
          let (s, loss) = builder_surface(pat);
          let out = &mut surfaces
            .entry(s)
            .or_insert_with(|| {
              let mut m = Mesh::new();
              m.name = format!(
                "{}-collision-{:02}-{}-{}",
                o.name, s.material, s.event, s.mode
              );
              m.prims.push(Primitive::default());
              m
            })
            .prims[0];
          let v = tri.map(|k| w.point(prim.pos[k as usize]));
          let mut nrm = Vec3::new(0.0, 0.0, 0.0);
          if normals {
            // the game's normals: the builder turns the triangles that face the other way
            for &k in tri {
              nrm += w.dir(prim.nrm[k as usize]);
            }
          }
          nrm = if normals && length2(nrm) > 0.0 {
            normalize(nrm)
          } else {
            Vec3::new(0.0, 1.0, 0.0)
          };
          let before = out.idx.len();
          let mut write = |a: Vec3, b: Vec3, c: Vec3| {
            for q in [a, b, c] {
              out.idx.push(out.pos.len() as u32);
              out.pos.push(q);
              out.nrm.push(nrm);
            }
          };
          if let Some(lp) = level_pieces {
            let gone = |at: Vec3| {
              let to_removed = lp.removed_tris.distance(at, K_NEAR);
              to_removed < K_NEAR && to_removed + 0.05 < lp.kept_tris.distance(at, K_NEAR)
            };
            keep_parts(v[0], v[1], v[2], 0, &gone, &mut write);
          } else {
            write(v[0], v[1], v[2]);
          }
          let written = (out.idx.len() - before) / 3;
          if written == 0 {
            taken_out += 1;
            continue;
          }
          rep.collision_triangles += written;
          if !loss.is_empty() {
            notes.add("export.note.surfaces", &loss, 1);
          }
        }
      }
    }
    for (s, mut mesh) in surfaces {
      let p = &mut mesh.prims[0];
      p.idx.truncate(p.idx.len() / 3 * 3);
      if p.idx.is_empty() {
        continue;
      }
      if p.nrm.iter().all(|n| n.x == 0.0 && n.y == 1.0 && n.z == 0.0) {
        p.compute_normals();
      }
      lift_flat(p);
      let mesh = Arc::new(mesh);
      game_collision.push(mesh.clone());
      eo.extra_meshes.push((
        mesh,
        json!({
          "set_collision": 1,
          "set_invisible": 1,
          "collide_material": s.material,
          "collide_event": s.event,
          "collide_mode": s.mode,
          "noentity": s.noentity as i32,
          "nocamera": s.nocamera as i32,
          "noedge": s.noedge as i32,
          "nolineofsight": s.nolineofsight as i32,
        }),
      ));
    }
    let pieces_out: usize = pieces.values().map(|ps| ps.removed).sum();
    if taken_out > 0 {
      notes.add(
        "export.note.collision_taken_out",
        &pieces_out.to_string(),
        1,
      );
      if taken_out > 1 {
        notes.add("export.note.collision_taken_out", "", taken_out - 1);
      }
    }
  }

  // the boxes of the elements colliding by them: invisible, with their collision's settings
  for (i, c) in boxes {
    let n = &scene.nodes[i];
    let mut mesh = box_around(&cache.worlds[i], &n.mesh.as_ref().unwrap().bounds());
    mesh.name = format!("{}-collision-box", n.name);
    let mesh = Arc::new(mesh);
    let e = collision_extras(&DecorCollision {
      kind: "invisible".into(),
      ..c
    });
    game_collision.push(mesh.clone());
    eo.extra_meshes.push((mesh, e));
  }

  // the collision of the elements colliding by their shape, written here rather than made by the
  // builder from their mesh: from both sides (the decor faces either way: the game draws both, its
  // ground often faces down), the game's own collision staying one-sided; invisible meshes, one per
  // setting of collision
  {
    let mut shapes: BTreeMap<String, (Value, Mesh)> = BTreeMap::new();
    for (i, extras) in &by_shape {
      let mut e = extras.clone();
      e["set_invisible"] = 1.into();
      let named = shapes.len();
      let (_, mesh) = shapes.entry(e.to_string()).or_insert_with(|| {
        let mut m = Mesh::new();
        m.name = format!("{}-collision-shape-{named}", o.name);
        m.prims.push(Primitive::default());
        (e, m)
      });
      let out = &mut mesh.prims[0];
      let w = &cache.worlds[*i];
      for prim in &scene.nodes[*i].mesh.as_ref().unwrap().prims {
        for [a, b, c] in triangles(prim) {
          let (a, b, c) = (w.point(a), w.point(b), w.point(c));
          let face = cross(b - a, c - a);
          if length2(face) == 0.0 {
            continue;
          }
          let face = normalize(face);
          for (tri, nrm) in [([a, b, c], face), ([a, c, b], -face)] {
            for q in tri {
              out.idx.push(out.pos.len() as u32);
              out.pos.push(q);
              out.nrm.push(nrm);
            }
          }
        }
      }
    }
    for (_, (e, mut mesh)) in shapes {
      if mesh.prims[0].idx.is_empty() {
        continue;
      }
      lift_flat(&mut mesh.prims[0]);
      eo.extra_meshes.push((Arc::new(mesh), e));
    }
  }

  // the builder's grid of the level's collision has no cell along an axis where the collision
  // spans less than one (7.3 m): a small invisible face beyond gives it one. A level colliding
  // nowhere (a backdrop seen from afar) gets one far under its start too: the builder writes an
  // empty collision then, which the game crashes on when the level loads
  {
    let mut span = AABB::default();
    for (mesh, _) in &eo.extra_meshes {
      for prim in &mesh.prims {
        for &q in &prim.pos {
          span.add(q);
        }
      }
    }
    let mut faces: Vec<(Vec3, &str)> = Vec::new();
    if !span.valid() {
      let mut under = o.start - Vec3::new(0.0, 200.0, 0.0);
      if let Some([lo, _]) = o.collision_heights {
        under.y = lo + 0.1; // kept by the cut below
      }
      faces.push((under, "under"));
      span.add(under);
      span.add(under + Vec3::new(0.5, 0.5, 0.5));
    }
    {
      let size = span.size();
      let mut at = span.lo;
      let mut needed = false;
      for axis in 0..3 {
        if size[axis] < K_HASH_CELL + 0.2 {
          at[axis] -= K_HASH_CELL + 0.5;
          needed = true;
        }
      }
      if needed {
        faces.push((at, "span"));
      }
      for (at, what) in faces {
        let mut p = Primitive {
          pos: vec![
            at,
            at + Vec3::new(0.5, 0.0, 0.0),
            at + Vec3::new(0.0, 0.5, 0.5),
          ],
          idx: vec![0, 1, 2],
          ..Default::default()
        };
        p.compute_normals();
        let mut m = Mesh::new();
        m.name = format!("{}-collision-{what}", o.name);
        m.prims.push(p);
        eo.extra_meshes
          .push((Arc::new(m), json!({"set_collision": 1, "set_invisible": 1})));
      }
    }
  }

  // --- the collision kept between the heights set (o.collision_heights): the game's, the boxes'
  // and the shapes', cut there
  if let Some([lo, hi]) = o.collision_heights {
    let mut cut = 0;
    for (mesh, e) in &mut eo.extra_meshes {
      if e["ignore"] == 1 {
        continue; // drawn only (water)
      }
      let m = Arc::make_mut(mesh);
      for p in &mut m.prims {
        let normals = p.nrm.len() == p.pos.len();
        let (pos, nrm, idx) = (
          std::mem::take(&mut p.pos),
          std::mem::take(&mut p.nrm),
          std::mem::take(&mut p.idx),
        );
        let tri_pat = std::mem::take(&mut p.tri_pat);
        for (t, tri) in idx.as_chunks::<3>().0.iter().enumerate() {
          if tri.iter().any(|&k| k as usize >= pos.len()) {
            continue;
          }
          let v = tri.map(|k| pos[k as usize]);
          if v.iter().any(|q| q.y < lo || q.y > hi) {
            cut += 1;
          }
          let n = if normals {
            nrm[tri[0] as usize]
          } else {
            Vec3::new(0.0, 1.0, 0.0)
          };
          let pat = tri_pat.get(t).copied();
          clip_band(v[0], v[1], v[2], lo, hi, &mut |a, b, c| {
            for q in [a, b, c] {
              p.idx.push(p.pos.len() as u32);
              p.pos.push(q);
              p.nrm.push(n);
            }
            if let Some(pat) = pat {
              p.tri_pat.push(pat);
            }
          });
        }
      }
    }
    if cut > 0 {
      notes.add(
        "export.note.collision_cut",
        &format!("{lo:.1} .. {hi:.1} m"),
        cut,
      );
    }
  }

  // --- where Jak would meet more collision than the game gathers at once -----------------------
  {
    let mut all = TriGrid::new(2.0);
    for mesh in &game_collision {
      for prim in &mesh.prims {
        for [a, b, c] in triangles(prim) {
          all.add(a, b, c);
        }
      }
    }
    // the faces made from the decor's shape twice: both sides
    for &(i, _) in &by_shape {
      let w = &cache.worlds[i];
      for prim in &scene.nodes[i].mesh.as_ref().unwrap().prims {
        for [a, b, c] in triangles(prim) {
          for _side in 0..2 {
            all.add(w.point(a), w.point(b), w.point(c));
          }
        }
      }
    }
    let dense = collision_hot_spots(&all, 1);
    for (n, at) in dense.iter().take(3) {
      notes.add(
        "export.note.collision_dense",
        &format!("({:.0}, {:.0}, {:.0}): {n}", at.x, at.y, at.z),
        1,
      );
    }
    if dense.len() > 3 {
      notes.add("export.note.collision_dense", "", dense.len() - 3);
    }
    rep.dense_places = dense.len();
    rep.densest = dense.into_iter().take(100).collect();
    // the builder's grid of it: a level whose collision spans the city (its far mountains) takes
    // tens of MB, where a level of the city holds about 4
    let mut span = AABB::default();
    for (mesh, e) in &eo.extra_meshes {
      if e["ignore"] == 1 {
        continue;
      }
      for prim in &mesh.prims {
        for &q in &prim.pos {
          span.add(q);
        }
      }
    }
    if span.valid() {
      let size = span.size();
      rep.collision_grid_bytes = collision_grid_bytes(size);
      let mb = rep.collision_grid_bytes as f32 / 1048576.0;
      if mb >= 1.0 {
        notes.add(
          "export.note.collision_grid",
          &format!(
            "{:.0} x {:.0} x {:.0} m, from ({:.0}, {:.0}, {:.0}) to ({:.0}, {:.0}, {:.0})",
            size.x,
            size.y,
            size.z,
            span.lo.x,
            span.lo.y,
            span.lo.z,
            span.hi.x,
            span.hi.y,
            span.hi.z
          ),
          mb.ceil() as usize,
        );
      }
    }
  }

  // --- the actors ------------------------------------------------------------------------------
  // Jak 1's nav meshes: triangles, 255 at most (other_games::Jak1Nav); a creature on a larger one
  // walks none (left out)
  let jak1_navs: Vec<Option<other_games::Jak1Nav>> = if game == "jak1" {
    o.navmeshes.iter().map(other_games::Jak1Nav::new).collect()
  } else {
    Vec::new()
  };
  let nav_under =
    |p: Vec3| navmesh_under(&o.navmeshes, p).filter(|&k| game != "jak1" || jak1_navs[k].is_some());
  // first the actors exported and their names (no other actor of the level has it), by their id
  // in the game: the links between actors by id become links by name (the builder numbers the
  // actors again)
  let mut exported: Vec<Exported> = Vec::new();
  let mut name_of_aid: HashMap<u32, String> = HashMap::new();
  // the name in the editor -> in the level
  let mut name_of_node: HashMap<String, String> = HashMap::new();
  let mut absent = 0;
  // the gameplay markers placed in the editor (editor/arrange): where Jak starts, the checkpoints
  // (their name, where, their yaw)
  let mut start_marker: Option<(Vec3, f32)> = None;
  let mut checkpoints: Vec<(String, Vec3, f32)> = Vec::new();
  {
    let mut names = HashSet::new();
    for i in 0..count {
      let n = &scene.nodes[i];
      if n.kind != NodeKind::Actor {
        continue;
      }
      let etype = n
        .extras
        .get("etype")
        .and_then(Value::as_str)
        .unwrap_or_default();
      // a lamp: its light is in the palettes of what it lights (scene/light_bake), no actor
      if etype == crate::scene::light_bake::K_LAMP {
        continue;
      }
      if etype == K_START || etype == K_CHECKPOINT {
        if exported_part(i) && cache.visible[i] {
          let t = Transform::from_matrix(&cache.worlds[i]);
          let f = t.r.rotate(Vec3::new(0.0, 0.0, 1.0));
          if etype == K_START {
            start_marker = Some((t.t, f.x.atan2(f.z)));
          } else {
            checkpoints.push((n.name.clone(), t.t, f.x.atan2(f.z)));
          }
        }
        continue;
      }
      // the objects of the catalog are Jak 3's; Jak 1's and Jak II's levels get their creatures
      // (data/creatures.json)
      let spawn = n.extras.get(K_SPAWN).and_then(|_| spawn_of(game, etype));
      if !jak3 && spawn.is_none() {
        if exported_part(i) && cache.visible[i] && !etype.is_empty() {
          notes.add("export.note.game_actors", etype, 1);
        }
        continue;
      }
      // without actors: decor alone, but the platforms and bridges needed to get around stay
      // (the same rule the document itself loads a level by)
      if !o.actors && !data.is_some_and(|d| d.object_family(etype) == "platform") {
        continue;
      }
      if !exported_part(i) {
        left_out += left_out_one(i);
        continue;
      }
      if !cache.visible[i] {
        hidden += 1;
        continue;
      }
      if etype.is_empty() {
        continue;
      }
      if data.is_some_and(|d| !d.has_type(etype)) {
        notes.add("export.note.types_missing", etype, 1);
        continue;
      }
      // never there (its behavior): not in the level
      let present = n
        .extras
        .get("og_behavior")
        .and_then(|b| b.get("present"))
        .unwrap_or(&Value::Null);
      if condition_of(present, Condition::default()).kind == ConditionKind::Never {
        absent += 1;
        continue;
      }
      let base = if n.name.is_empty() { etype } else { &n.name };
      let mut name = base.to_string();
      let mut k = 2;
      while names.contains(&name) {
        name = format!("{base}-{k}");
        k += 1;
      }
      names.insert(name.clone());
      // a battle: its creatures come from a table of the game's code (by its extra-id), their
      // models with the levels that have them; spawned in a level of its own, the first one kills
      // the game (left out: "A creature appears here" places them)
      if etype == "battle" {
        notes.add("export.note.battle", &n.name, 1);
        continue;
      }
      // an object whose code gets a level of the game by its name (its own): in a level of another
      // name, that one not loaded, the game dies of it (left out)
      if let Some(level) = data.and_then(|d| {
        d.needs_levels(etype)
          .iter()
          .find(|l| **l != o.name && **l != o.replaces)
      }) {
        notes.add(
          "export.note.needs_level",
          &format!("{} ({level})", n.name),
          1,
        );
        continue;
      }
      // a creature's spawn point: on a nav mesh, or the creature could not walk (left out)
      if n.extras.get(K_SPAWN).is_some()
        && spawn.is_none_or(|s| s.nav)
        && nav_under(cache.worlds[i].col3(3)).is_none()
      {
        notes.add("export.note.spawn_no_navmesh", &n.name, 1);
        continue;
      }
      if !n.name.is_empty() {
        name_of_node
          .entry(n.name.clone())
          .or_insert_with(|| name.clone());
      }
      if let Some(aid) = n.extras.get("aid").filter(|a| is_integer(a)) {
        let aid = aid
          .as_i64()
          .map_or_else(|| aid.as_u64().unwrap_or(0) as u32, |a| a as u32);
        name_of_aid.insert(aid, name.clone());
      }
      exported.push(Exported {
        index: i,
        ty: etype.to_string(),
        name,
      });
    }
  }
  let mut actor_lines: Vec<String> = Vec::new();
  // Jak 1's creatures on a nav mesh: (their name, the mesh)
  let mut jak1_links: Vec<(String, usize)> = Vec::new();
  let mut art_groups: BTreeSet<String> = BTreeSet::new();
  let mut model_textures: BTreeSet<String> = BTreeSet::new();
  let mut kill_masks = 0;
  // the code of the level (<name>-obs.gc)
  let mut generated = String::new();
  // the code of the game the level needs, in order
  let mut code_files: Vec<String> = Vec::new();
  // the lists it is made of, each in its DGO's order (ordered together at the end)
  let mut code_lists: Vec<Vec<String>> = Vec::new();
  // The code the game already has around the level replaced: the levels it shows with it (its
  // neighbors, the levels of its continue points; an alias of a level, as ctywide-kg, is that
  // level, ctywide). The DGO does not bring it again (the effects of the city draw particle
  // groups of ctywide-part, which needs the code of the whole city).
  let mut loaded_around: HashSet<String> = HashSet::new();
  if let (Some(replaced), Some(data)) = (replaced, data) {
    let mut around: BTreeSet<String> = replaced.neighbors.iter().cloned().collect();
    for c in &replaced.continues {
      around.extend(c.shows.iter().cloned());
    }
    around.remove(&o.replaces);
    for mut name in around {
      let mut l = data.level(&name);
      while l.is_none_or(|l| l.code.is_empty())
        && let Some(dash) = name.rfind('-')
      {
        name.truncate(dash);
        l = data.level(&name);
      }
      if let Some(l) = l
        && name != o.replaces
      {
        loaded_around.extend(l.code.iter().cloned());
      }
    }
  }
  let mut need = |files: &[String]| {
    code_lists.push(files.to_vec());
    for f in files {
      if !loaded_around.contains(f) && !code_files.contains(f) {
        code_files.push(f.clone());
      }
    }
  };
  // the level replaced: its own code (its particles, its objects, what its missions spawn there)
  if let Some(r) = replaced {
    need(&r.code);
  }
  // an airlock: doors of the game (com-airlock) at its two ends, 12 to 50 m apart (one door an end,
  // or Jak II's two); each opens only once those of the other end are shut, the game loading the
  // levels behind meanwhile
  let partner_of: HashMap<usize, String> = {
    let doors: Vec<(usize, &str, Vec3)> = exported
      .iter()
      .filter(|e| {
        data.is_some_and(|d| d.derives_from(&e.ty, "com-airlock"))
          && behavior_kind(data, &e.ty) == BehaviorKind::Door
      })
      .map(|e| (e.index, e.name.as_str(), cache.worlds[e.index].col3(3)))
      .collect();
    let mut out = HashMap::new();
    for &(i, _, p) in &doors {
      let other_end: Vec<&str> = doors
        .iter()
        .filter(|d| d.0 != i)
        .filter(|d| (K_AIRLOCK_END..K_AIRLOCK_PAIR).contains(&crate::math::length(d.2 - p)))
        .map(|d| d.1)
        .collect();
      if !other_end.is_empty() {
        out.insert(i, other_end.join(" "));
      }
    }
    out
  };
  for e in &exported {
    let n = &scene.nodes[e.index];
    // the code of its type, and of the particle group it draws (a part-spawner's art-name)
    if let Some(data) = data {
      need(&data.code_files(&e.ty));
      if let Some(art) = n
        .extras
        .get("lump")
        .and_then(|l| l.get("art-name"))
        .and_then(Value::as_str)
      {
        need(&data.effect_code_files(strip_quote(art)));
      }
    }
    // a creature of Jak 1 or Jak II: its code and models, from data/creatures.json
    let spawn = n.extras.get(K_SPAWN).and_then(|_| spawn_of(game, &e.ty));
    if let Some(s) = spawn.filter(|_| !jak3) {
      need(&s.code);
      art_groups.extend(s.art.iter().cloned());
    }
    // its behavior, as a type of the level deriving its own, the actors it names by their names in
    // the level
    let mut etype = e.ty.clone();
    if let Value::Object(mut behavior) = n
      .extras
      .get("og_behavior")
      .cloned()
      .unwrap_or_else(|| json!({}))
    {
      for c in behavior.values_mut() {
        let renamed = c
          .get("arg")
          .and_then(Value::as_str)
          .and_then(|a| name_of_node.get(a))
          .cloned();
        if let Some(name) = renamed {
          c["arg"] = name.into();
        }
      }
      if let Some(other) = partner_of.get(&e.index) {
        behavior.insert("partner".into(), Value::String(other.clone()));
      }
      let own = behavior_type_name(&o.name, &e.name);
      let code = behavior_code(
        data,
        &e.ty,
        &Value::Object(behavior),
        &own,
        &format!("{} ({})", e.name, e.ty),
      );
      if !code.is_empty() {
        generated += &code;
        generated.push('\n');
        etype = own;
        rep.behaviors += 1;
      }
    }
    // where it was in the game: the positions inside its data move with it
    let mut moved = Mat4::identity();
    let mut has_origin = false;
    if let Some(og) = n
      .extras
      .get("og_origin")
      .and_then(Value::as_array)
      .filter(|a| a.len() == 7)
    {
      let f = |k: usize| og[k].as_f64().unwrap_or(0.0) as f32;
      let t0 = Transform {
        t: Vec3::new(f(0), f(1), f(2)),
        r: Quat::new(f(3), f(4), f(5), f(6)),
        ..Default::default()
      };
      let mut t1 = Transform::from_matrix(&cache.worlds[e.index]);
      t1.s = Vec3::new(1.0, 1.0, 1.0);
      moved = t1.matrix() * t0.matrix().inverse();
      has_origin = true;
    }
    let path_tags: HashSet<&str> = data
      .and_then(|d| d.params(&e.ty))
      .map(|ps| {
        ps.iter()
          .filter(|p| p.kind == "path")
          .map(|p| p.tag.as_str())
          .collect()
      })
      .unwrap_or_default();

    let w = &cache.worlds[e.index];
    let pos = w.point(Vec3::new(0.0, 0.0, 0.0));
    let q = Transform::from_matrix(w).r.normalized();
    let mut radius = n
      .extras
      .get("bsphere")
      .and_then(Value::as_array)
      .filter(|b| b.len() == 4)
      .and_then(|b| b[3].as_f64())
      .unwrap_or(0.0) as f32;
    if radius <= 0.0 {
      // a placed one: its model's
      for c in scene.children(n.id) {
        if let Some(mesh) = scene.find(c).and_then(|m| m.mesh.as_ref()) {
          radius = radius.max(mesh.bounds().radius());
        }
      }
      if radius <= 0.0 {
        radius = 5.0;
      }
    }

    // its data (res lumps)
    let mut lump = Map::new();
    lump.insert("name".into(), e.name.clone().into());
    // a creature: the nav mesh it walks on (its entity's id, written with the nav meshes; Jak 1's
    // set by the level's code), Jak 1's and Jak II's a patrol on it; none for one walking none
    if n.extras.get(K_SPAWN).is_some()
      && spawn.is_none_or(|s| s.nav)
      && let Some(k) = nav_under(pos)
    {
      if game == "jak1" {
        jak1_links.push((e.name.clone(), k));
      } else {
        lump.insert(
          "nav-mesh-actor".into(),
          json!(["uint32", nav_first_aid(base_id) + k as u32]),
        );
      }
      if !jak3 {
        lump.insert(
          "path".into(),
          other_games::patrol_path(&o.navmeshes[k], pos),
        );
      }
    }
    for (tag, v) in spawn.iter().flat_map(|s| &s.lump) {
      lump.insert(tag.clone(), v.clone());
    }
    let types = n.extras.get("lump_types").filter(|t| t.is_object());
    if let Some(Value::Object(lj)) = n.extras.get("lump") {
      for (tag, v) in lj {
        if tag == "name" || tag == "visvol" {
          continue; // its name is set, its visibility box is the game's
        }
        let ltype = types
          .and_then(|t| t.get(tag))
          .and_then(Value::as_str)
          .unwrap_or_default();
        if tag == "kill-mask" {
          // when the actor is there along the story of its level: the new level has its own
          if v.as_f64() != Some(0.0) {
            kill_masks += 1;
          }
          continue;
        }
        if ltype == "actor-name" {
          // a link set in the editor: another actor by its name in the editor, then in the level
          match v.as_str().and_then(|s| name_of_node.get(s)) {
            Some(name) => {
              lump.insert(tag.clone(), json!(["string", name]));
            }
            None => notes.add("export.note.links_dropped", tag, 1),
          }
          continue;
        }
        if (ltype == "uint32" || ltype == "int32" || ltype.is_empty())
          && tag.len() > 6
          && tag.ends_with("-actor")
          && tag != "task-actor"
        {
          // other actors by their ids: by their names, when they are in the level
          let mut ids = Vec::new();
          numbers(v, &mut ids);
          let mut linked = vec![Value::from("string")];
          for id in &ids {
            let aid = id.as_f64().unwrap_or(0.0) as i64 as u32;
            let Some(name) = name_of_aid.get(&aid) else {
              break;
            };
            linked.push(name.clone().into());
          }
          if ids.is_empty() || linked.len() != ids.len() + 1 {
            notes.add("export.note.links_dropped", tag, 1);
            continue;
          }
          lump.insert(tag.clone(), Value::Array(linked));
          continue;
        }
        if ltype == "pair" {
          // a script of the game: the level builder cannot write them (the behavior set in the
          // editor is the level's code instead)
          notes.add("export.note.scripts_dropped", tag, 1);
          continue;
        }
        if matches!(ltype, "int8" | "int16" | "uint8" | "uint16") {
          notes.add("export.note.lumps_widened", tag, 1);
        }
        let mut bv = builder_lump_value(v, ltype);
        if has_origin
          && path_tags.contains(tag.as_str())
          && let Some(points) = bv.as_array_mut()
          && points.len() > 1
          && points[0] == "vector"
        {
          // a path, in game units: moved as the actor was
          for pt in &mut points[1..] {
            let c = |k: usize| pt[k].as_f64().unwrap_or(0.0) as f32;
            let p = moved.point(Vec3::new(c(0), c(1), c(2)) / 4096.0) * 4096.0;
            pt[0] = p.x.into();
            pt[1] = p.y.into();
            pt[2] = p.z.into();
          }
        }
        if bv.is_null() {
          let what = if ltype.is_empty() {
            tag.clone()
          } else {
            format!("{tag} ({ltype})")
          };
          notes.add("export.note.lumps_dropped", &what, 1);
          continue;
        }
        lump.insert(tag.clone(), bv);
      }
    }
    let game_task = n
      .extras
      .get("game_task")
      .and_then(Value::as_i64)
      .unwrap_or(0) as i32;
    actor_lines.push(format!(
      "{{\"trans\": [{}, {}, {}], \"etype\": \"{etype}\", \"game_task\": {game_task}, \"quat\": [{}, {}, {}, {}], \"bsphere\": [{}, {}, {}, {}], \"lump\": {}}}",
      num(pos.x as f64),
      num(pos.y as f64),
      num(pos.z as f64),
      num(q.x as f64),
      num(q.y as f64),
      num(q.z as f64),
      num(q.w as f64),
      num(pos.x as f64),
      num(pos.y as f64),
      num(pos.z as f64),
      num(radius as f64),
      Value::Object(lump)
    ));
    rep.actors += 1;
    // the models its type draws: their art groups, from the game's DGOs
    if let Some(data) = data
      && let Some(models) = data.type_models(&e.ty)
    {
      for m in models {
        let ag = data.level_art_group(m);
        if !ag.is_empty() {
          art_groups.insert(format!("{ag}-ag"));
        }
      }
    }
    // the textures its model wears (its visual's materials): given to the level by name, the
    // builder's art group alone leaving some out (the bottom of the airlock door's frame drawn as
    // a checkerboard)
    for c in scene.children(n.id) {
      let Some(m) = scene
        .find(c)
        .filter(|m| m.extras.get("og_actor_visual").is_some())
      else {
        continue;
      };
      for p in m.mesh.iter().flat_map(|mesh| &mesh.prims) {
        if let Some(t) = usize::try_from(p.material)
          .ok()
          .and_then(|i| scene.materials.get(i))
          .and_then(|mat| usize::try_from(mat.texture).ok())
          .and_then(|t| scene.textures.get(t))
          .filter(|t| !t.name.is_empty())
        {
          model_textures.insert(t.name.clone());
        }
      }
    }
  }
  // the decor that bounces or launches Jak: an actor of the level's code on its top, its type
  // named after it (elements of the same name: Jak 1's spring pads, a type each)
  {
    let mut taken: HashSet<String> = exported.iter().map(|e| e.name.clone()).collect();
    let mut unique = |base: String| {
      let mut name = base.clone();
      let mut k = 2;
      while taken.contains(&name) {
        name = format!("{base}-{k}");
        k += 1;
      }
      taken.insert(name.clone());
      name
    };
    for &i in &decor_actions {
      let n = &scene.nodes[i];
      let decor = decor_behavior_of(&n.extras);
      let b = cache.bounds[i];
      if !b.valid() {
        continue;
      }
      let top = Vec3::new(b.center().x, b.hi.y, b.center().z);
      let radius = (b.size().x.max(b.size().z) * 0.5).clamp(1.0, 20.0);
      let mut add_actor = |name: String, code_of_type: String, mut lump: Value, ty: &str| {
        generated += &code_of_type;
        generated.push('\n');
        rep.behaviors += 1;
        lump["name"] = name.into();
        actor_lines.push(format!(
          "{{\"trans\": [{}, {}, {}], \"etype\": \"{ty}\", \"game_task\": 0, \"quat\": [0.0, 0.0, 0.0, 1.0], \"bsphere\": [{}, {}, {}, {}], \"lump\": {lump}}}",
          num(top.x as f64),
          num(top.y as f64),
          num(top.z as f64),
          num(top.x as f64),
          num(top.y as f64),
          num(top.z as f64),
          num(radius as f64)
        ));
        rep.actors += 1;
      };
      if decor.bounce.set {
        let name = unique(format!("{}-bounce", n.name));
        let ty = behavior_type_name(&o.name, &name);
        let comment = format!(
          "{}: throws Jak up {} m",
          n.name,
          num(decor.bounce.height as f64)
        );
        add_actor(
          name,
          bounce_code(&ty, radius, &comment),
          json!({"spring-height": ["float", decor.bounce.height * 4096.0]}),
          &ty,
        );
      }
      if decor.launch.set {
        // where Jak lands: `distance` along the element's facing turned by `yaw`, `height` above
        let t = Transform::from_matrix(&cache.worlds[i]);
        let mut facing = t.r.rotate(Vec3::new(0.0, 0.0, 1.0));
        facing.y = 0.0;
        facing = if length2(facing) > 1e-6 {
          normalize(facing)
        } else {
          Vec3::new(0.0, 0.0, 1.0)
        };
        let dir =
          Quat::axis_angle(Vec3::new(0.0, 1.0, 0.0), radians(decor.launch.yaw)).rotate(facing);
        let to = top + dir * decor.launch.distance + Vec3::new(0.0, decor.launch.height, 0.0);
        let to_units = [to.x * 4096.0, to.y * 4096.0, to.z * 4096.0];
        let name = unique(format!("{}-launch", n.name));
        let ty = behavior_type_name(&o.name, &name);
        let comment = format!(
          "{}: throws Jak {} m away, {} m up",
          n.name,
          num(decor.launch.distance as f64),
          num(decor.launch.height as f64)
        );
        add_actor(
          name,
          launch_code(&ty, radius, to_units, decor.launch.time, &comment),
          json!({}),
          &ty,
        );
      }
    }
  }
  let props = crate::io::prop_actors::export_props(
    scene,
    &cache.worlds,
    &prop_nodes,
    &o.name,
    &top,
    &o.prop_models,
  )?;
  generated += &props.code;
  rep.actors += props.actor_lines.len();
  rep.behaviors += props.actor_lines.len();
  actor_lines.extend(props.actor_lines);
  rep.files.extend(props.files);
  // the checkpoints: a continue point each (level-info.gc) and an actor that makes it Jak's when
  // he passes by; a level replacing one of the game's keeps the game's continue points
  if replacing && !checkpoints.is_empty() {
    notes.add("export.note.checkpoints_replaced", "", checkpoints.len());
  } else if !jak3 {
    // continue points alone: the actor taking them as Jak passes is Jak 3's code
    if !checkpoints.is_empty() {
      notes.add("export.note.game_checkpoints", "", checkpoints.len());
    }
  } else {
    let mut taken: HashSet<String> = exported.iter().map(|e| e.name.clone()).collect();
    for (k, (name, p, _)) in checkpoints.iter().enumerate() {
      let cp = format!("{}-checkpoint-{}", o.name, k + 1);
      let ty = behavior_type_name(&o.name, &format!("{name}-continue"));
      let comment = format!("{name}: Jak passing by continues from here ({cp})");
      generated += &checkpoint_code(&ty, &cp, 4.0, &comment);
      generated.push('\n');
      let mut actor = format!("{name}-continue");
      let mut i = 2;
      while taken.contains(&actor) {
        actor = format!("{name}-continue-{i}");
        i += 1;
      }
      taken.insert(actor.clone());
      actor_lines.push(format!(
        "{{\"trans\": [{x}, {y}, {z}], \"etype\": \"{ty}\", \"game_task\": 0, \"quat\": [0.0, 0.0, 0.0, 1.0], \"bsphere\": [{x}, {y}, {z}, 16.0], \"lump\": {{\"name\": \"{actor}\"}}}}",
        x = num(p.x as f64),
        y = num(p.y as f64),
        z = num(p.z as f64),
      ));
      rep.actors += 1;
      rep.behaviors += 1;
    }
  }
  if kill_masks > 0 {
    notes.add("export.note.kill_masks", "", kill_masks);
  }
  if left_out > 0 {
    notes.add("export.note.replace_left_out", "", left_out);
  }
  // where the game starts the player in the level replaced: on the ground of the new one?
  if replaced.is_some() {
    for c in check_continues(scene, data, &o.replaces) {
      if !c.ok() {
        notes.add("export.note.continue_no_ground", &c.name, 1);
      }
    }
  }
  if absent > 0 {
    notes.add("export.note.absent", "", absent);
  }
  if hidden > 0 {
    notes.add("export.note.hidden", "", hidden);
  }
  rep.art_groups = art_groups.len();

  // --- the files -------------------------------------------------------------------------------
  let glb = dir.join(format!("{}.glb", o.name));
  export_glb(scene, &glb, &eo)?;
  rep.files.push(from_path(&glb));

  let mut nav_line = String::new();
  let mut nav_blob = None;
  if game == "jak1" {
    // Jak 1's: those its creatures walk on, in the level's code
  } else if !o.navmeshes.is_empty() {
    // their ids far after the actors' (a creature names its nav mesh by it)
    let first = nav_first_aid(base_id);
    let entries: Vec<NavExportEntry> = o
      .navmeshes
      .iter()
      .enumerate()
      .map(|(i, mesh)| NavExportEntry {
        mesh,
        aid: first + i as u32,
        name: o
          .navmesh_names
          .get(i)
          .cloned()
          .unwrap_or_else(|| format!("nav-mesh-{i}")),
      })
      .collect();
    if jak3 {
      let nav = dir.join(format!("{}-nav.json", o.name));
      write_navmesh_blob(&entries, &nav)?;
      rep.files.push(from_path(&nav));
      nav_line = format!("  \"nav_data\": \"{install_dir}{}-nav.json\",\n", o.name);
    } else if let Some((e, problem)) = entries
      .iter()
      .find_map(|e| Some((e, crate::navmesh::navmesh_problem(e.mesh)?)))
    {
      return Err(format!("{}: {problem}", e.name));
    }
    nav_blob = Some(navmesh_blob(&entries));
    rep.navmeshes = entries.len();
  }

  // the regions of the level replaced (the levels the game loads and shows around it), the zones'
  let mut trees = json!({});
  if replacing && o.region_trees.as_object().is_some_and(|t| !t.is_empty()) {
    trees = builder_regions(&o.region_trees, base_id + 2000, &mut rep.regions);
  } else if replacing && !o.region_trees.is_object() {
    // unknown (extracted before the regions were): {} is a level that has none (ctywide)
    notes.add("export.note.regions_missing", &o.replaces, 1);
  }
  if !zones.is_empty() {
    // their ids after every other region's
    let mut next = trees
      .as_object()
      .into_iter()
      .flat_map(|t| t.values())
      .flat_map(|t| t["regions"].as_array().into_iter().flatten())
      .map(|r| region_id(r) + 1)
      .max()
      .unwrap_or(0)
      .max(base_id + 2000);
    // a water of the game in a zone: Jak swims in its waves
    let waters: Vec<(Vec3, &str)> = exported
      .iter()
      .filter(|e| data.is_some_and(|d| d.is_water(&e.ty)))
      .map(|e| (cache.worlds[e.index].col3(3), e.name.as_str()))
      .collect();
    for (z, b) in &zones {
      let water = waters.iter().find(|(p, _)| b.contains(*p)).map(|w| w.1);
      let regions = zone_regions(z, b, water, &mut next, &o.name, &mut generated);
      rep.zones += usize::from(!regions.is_empty());
      for (tree, region) in regions {
        add_region(&mut trees, tree, region);
      }
    }
    // Haven's sea under the zones of its look, where the city's ocean map has none
    if o.ocean == "city" {
      let seas: Vec<(f32, f32, f32, f32)> = zones
        .iter()
        .filter(|(z, _)| !z.water.is_empty() && z.look == K_OCEAN_LOOK)
        .map(|(_, b)| b.xz_bounds())
        .collect();
      generated += &ocean_fill_code(&o.name, &seas);
    }
  }
  let mut regions_line = String::new();
  if trees.as_object().is_some_and(|t| !t.is_empty()) {
    let what = match (rep.regions > 0, rep.zones > 0) {
      (true, false) => {
        "where the game loads and shows the levels around this one (the level replaced's)"
      }
      (true, true) => {
        "where the game loads and shows the levels around this one (the level replaced's), its zones"
      }
      _ => "its zones: what they do while Jak is in them",
    };
    regions_line = format!("  // {what}\n  \"region_trees\": {trees},\n");
  }
  if regions_line.is_empty() {
    // OpenGOAL's builder dies on a level without regions (it writes their array without its actors):
    // one region, 100 m under the level, that does nothing
    let at = if bounds.valid() {
      let c = (bounds.lo + bounds.hi) * 0.5;
      Vec3::new(c.x, bounds.lo.y - 100.0, c.z)
    } else {
      o.start - Vec3::new(0.0, 100.0, 0.0)
    };
    let sphere = json!([at.x, at.y, at.z, 1.0]);
    let tree = json!({"target": {"bsphere": sphere, "regions": [
      {"id": base_id + 2000, "shape": "sphere", "bsphere": sphere}
    ]}});
    regions_line = format!(
      "  // no region of its own: one that does nothing (OpenGOAL's builder needs one)\n  \"region_trees\": {tree},\n"
    );
  }

  // the level for the builder
  let from = if scene.settings.level.is_empty() {
    "a new level"
  } else {
    &scene.settings.level
  };
  let auto_walls = rep.collision_from_decor > 0 || !o.game_collision;
  let art_list: Vec<String> = art_groups.iter().map(|ag| format!("\"{ag}\"")).collect();
  let texture_list: Vec<String> = model_textures.iter().map(|t| format!("\"{t}\"")).collect();
  let mut j = format!(
    "// {name}: exported by Jak Level Editor for Jak 3 from {from}.
// To add it to the game: README.md, at the top of the export's folder.
{{
  \"long_name\": \"{name}\",
  \"iso_name\": \"{iso}\",
  \"nickname\": \"{nick}\",
  \"gltf_file\": \"{install_dir}{name}.glb\",
  // the game's collision is in the file; the builder makes the rest from the decor's shape
  \"automatic_wall_detection\": {auto_walls},
  \"automatic_wall_angle\": 45.0,
  \"double_sided_collide\": false,
  \"base_id\": {base_id},
  \"base_region_id\": {base_id},
  \"cameras\": [],
{regions_line}{nav_line}  \"custom_models\": [{models}],
  \"textures\": [{textures}],
  \"art_groups\": [{arts}],
  \"actors\": [
",
    name = o.name,
    iso = o.iso_name,
    nick = o.nickname,
    arts = art_list.join(", "),
    textures = texture_list.join(", "),
    models = props
      .models
      .iter()
      .map(|m| format!("\"{m}\""))
      .collect::<Vec<_>>()
      .join(", "),
  );
  for (i, line) in actor_lines.iter().enumerate() {
    j += &format!(
      "    {line}{}",
      if i + 1 < actor_lines.len() {
        ",\n"
      } else {
        "\n"
      }
    );
  }
  j += "  ]\n}\n";
  if !jak3 {
    let arts: Vec<String> = art_groups.iter().cloned().collect();
    j = other_games::jsonc(
      game,
      o,
      from,
      auto_walls,
      base_id,
      &regions_line,
      &arts,
      &actor_lines,
    );
  }
  let jsonc = dir.join(format!("{}.jsonc", o.name));
  write_text(&jsonc, &j)?;
  rep.files.push(from_path(&jsonc));

  // what OpenGOAL's level builder does not write in a level of its own, set by the level's code when
  // the game births it (its definition calls it): its visibility, the tree of its translucent
  // surfaces (when some exported material is), its nav meshes (Jak 3's game, slot 33)
  // Jak II's builder writes no tree for them either: its level gets the same code, for them alone
  // (its login-func)
  let mut login = false;
  if (jak3 && !replacing) || game == "jak2" {
    let only: HashSet<u32> = eo.only.iter().copied().collect();
    let translucent = water_surfaces > 0
      || scene.nodes.iter().any(|n| {
        only.contains(&n.id)
          && n.mesh.as_ref().is_some_and(|m| {
            m.prims.iter().any(|p| {
              usize::try_from(p.material)
                .ok()
                .and_then(|i| scene.materials.get(i))
                .is_some_and(translucent_in_game)
            })
          })
      });
    // Jak II's creatures: everything visible (they are born) and their nav meshes
    let creatures = !jak3 && !actor_lines.is_empty();
    // Jak II's lamps: a mood lighting them (Jak 3's city's does)
    let lamps = !jak3
      && (0..count).any(|i| {
        cache.visible[i] && crate::scene::light_bake::lamp_of(&scene.nodes[i].extras).is_some()
      });
    if jak3 || translucent || creatures || lamps {
      generated += &level_login_code(
        &o.name,
        jak3,
        jak3 || creatures,
        translucent,
        nav_blob.as_ref(),
        lamps,
      );
      login = true;
    }
  } else if game == "jak1" && !actor_lines.is_empty() {
    // Jak 1's creatures: the nav meshes they walk on, everything visible
    let mut navs: Vec<(String, &other_games::Jak1Nav)> = Vec::new();
    let mut links = Vec::new();
    let mut used: Vec<usize> = Vec::new();
    for (actor, k) in &jak1_links {
      let at = used.iter().position(|u| u == k).unwrap_or_else(|| {
        used.push(*k);
        // named by its number: the editor's names may repeat or not suit the game's symbols
        navs.push((format!("nav-{k}"), jak1_navs[*k].as_ref().unwrap()));
        used.len() - 1
      });
      links.push((actor.clone(), at));
    }
    rep.navmeshes = navs.len();
    generated += &other_games::jak1_creature_code(&o.name, &navs, &links);
    login = true;
  }

  // the level's code: the behaviors set in the editor
  let code_stem = format!("{}-obs", o.name);
  if !generated.is_empty() {
    let gc = format!(
      ";;-*-Lisp-*-
(in-package goal)

;; {}: the behaviors of its objects, set in Jak Level Editor. Each object
;; whose behavior differs from the game's has a type of its own deriving the game's.

{generated}",
      o.name
    );
    let gc_dir = top.join("goal_src").join(game).join("levels").join(&o.name);
    let _ = std::fs::create_dir_all(&gc_dir);
    let gc_path = gc_dir.join(format!("{code_stem}.gc"));
    write_text(&gc_path, &gc)?;
    rep.files.push(from_path(&gc_path));
    rep.code_file = from_path(&gc_path);
  }

  // the DGO
  // in an order the game can load: the parents of the types first, from whichever DGO
  if let Some(data) = data {
    code_files = data.order_code(&code_files, &code_lists, &loaded_around);
  }
  let nick_upper = o.nickname.to_ascii_uppercase();
  let mut gd = format!(
    ";; DGO definition file for {}, exported by Jak Level Editor for Jak 3.\n(\"{nick_upper}.DGO\"\n (\n",
    o.name
  );
  // the code of the game its objects need beyond the common code, then its own
  for f in &code_files {
    gd += &format!("  \"{f}.o\"\n");
  }
  if !generated.is_empty() {
    gd += &format!("  \"{code_stem}.o\"\n");
  }
  for ag in art_groups
    .iter()
    .cloned()
    .chain(props.models.iter().map(|m| format!("{m}-ag")))
  {
    gd += &format!("  \"{ag}.go\"\n");
  }
  gd += &format!("  \"{}.go\"\n  ))\n", o.name);
  if !jak3 {
    let arts: Vec<String> = art_groups.iter().cloned().collect();
    gd = other_games::gd(
      game,
      o,
      &code_files,
      login.then_some(code_stem.as_str()),
      &arts,
    );
  }
  let gd_path = dir.join(format!("{}.gd", o.name));
  write_text(&gd_path, &gd)?;
  rep.files.push(from_path(&gd_path));

  // the level's definition in the game's code
  let (start, start_yaw) = start_marker.unwrap_or((o.start, 0.0));
  let bottom = if bounds.valid() {
    bounds.lo.y.min(start.y)
  } else {
    start.y
  } - 20.0;
  // the sound banks of its zones' ambient loops, loaded where Jak starts and continues (the game's
  // own continue points for a level replacing one)
  let loops: Vec<String> = zones
    .iter()
    .map(|z| z.0.sound.clone())
    .filter(|s| !s.is_empty() && crate::io::game_audio::other_game(s).is_none())
    .collect();
  let banks = zone_choices().banks_for(&loops);
  // Jak 1's and Jak II's musics and ambient loops of its zones: the level's own sound bank, wanted
  // first (io/game_audio)
  let banks = crate::io::game_audio::with_level_bank(&o.name, zones.iter().map(|z| &z.0), banks);
  for (what, why) in crate::io::game_audio::write_level_bank(
    &o.name,
    zones.iter().map(|z| &z.0),
    &dir,
    &mut rep.files,
  ) {
    notes.add(
      "export.note.zone_audio_missing",
      &format!("{what}: {why}"),
      1,
    );
  }
  if replacing && !loops.is_empty() {
    notes.add(
      "export.note.zone_sounds_replaced",
      &loops.join(", "),
      loops.len(),
    );
  }
  let info_path = dir.join("level-info.gc");
  let info_text = if !jak3 {
    other_games::level_info(
      game,
      o,
      (start, start_yaw),
      bottom,
      &checkpoints,
      scene.settings.haze,
      !scene.settings.no_sky,
      login,
    )
  } else if let Some(r) = replaced {
    // the game's own definition stays as it is (continue points, music, missions...): a line after
    // it gives its nickname, the DGO the game loads for it, this level's, as the try does
    let ocean = if o.ocean == "city" {
      format!(
        "
(set! (-> {} ocean) '*ocean-map-city*)",
        o.replaces
      )
    } else {
      String::new()
    };
    format!(
      ";; {name} replaces {rep_name} in the game, the game's own definition of {rep_name} left as it is:
;; add these lines at the end of goal_src/jak3/engine/level/level-info.gc, after (define {rep_name} ...).
;; The game loads <nickname>.DGO for a level: wherever it loads {rep_name}, it then loads
;; {nick_upper}.DGO, this level (its own nickname is '{old}). Take them out to play the game's {rep_name} again.

(set! (-> {rep_name} nickname) '{nick}){ocean}
",
      name = o.name,
      rep_name = o.replaces,
      old = r.nickname,
      nick = o.nickname
    )
  } else {
    format!(
      ";; add this to goal_src/jak3/engine/level/level-info.gc\n\n{}",
      level_info(
        o,
        (start, start_yaw),
        bottom,
        &checkpoints,
        &banks,
        scene.settings.haze,
        !scene.settings.no_sky,
        &|p| levels_with(&zones, &o.name, p)
      )
    )
  };
  write_text(&info_path, &info_text)?;
  rep.files.push(from_path(&info_path));

  rep.notes = notes.list();

  // the lines of game.gp: the level, its code (after the common code and the code of the game it
  // derives from), its DGO
  let mut game_gp = vec![format!("(build-custom-level \"{}\")", o.name)];
  if !generated.is_empty() {
    let mut line = format!(
      "(goal-src \"levels/{}/{code_stem}.gc\" \"{}\"",
      o.name,
      other_games::code_dependency(game)
    );
    for f in &code_files {
      line += &format!(" \"{f}\"");
    }
    game_gp.push(line + ")");
  }
  // the models of its props (custom_assets/jak3/models/custom_levels/): their art groups
  for m in &props.models {
    game_gp.push(format!("(build-actor \"{m}\")"));
  }
  game_gp.push(format!(
    "(custom-level-cgo \"{nick_upper}.DGO\" \"{0}/{0}.gd\")",
    o.name
  ));

  // how to add it to the game
  let readme = if jak3 {
    readme(
      scene,
      o,
      &rep,
      replaced,
      &install_dir,
      &code_dir,
      &code_stem,
      &generated,
      &game_gp,
    )
  } else {
    other_games::readme(game, scene, o, &rep, &game_gp)
  };
  let md_path = top.join("README.md");
  write_text(&md_path, &readme)?;

  rep.files.push(from_path(&md_path));
  Ok(rep)
}

/// The levels a continue point of `level` at `p` wants with it: those of the zone loading `level`
/// that holds `p`, else of the nearest one (the ways into the level: a district beyond an airlock
/// comes back with the city's center and what its airlock loads); none without such a zone
pub(super) fn levels_with(zones: &[(Zone, ZoneBox)], level: &str, p: Vec3) -> Vec<String> {
  let loading = |z: &Zone| z.loads.split(' ').any(|l| l == level);
  let near = |b: &ZoneBox| {
    if b.contains(p) {
      0.0
    } else {
      length(p - b.center) - b.radius
    }
  };
  zones
    .iter()
    .filter(|(z, _)| loading(z))
    .min_by(|a, b| near(&a.1).total_cmp(&near(&b.1)))
    .map(|(z, _)| z.loads.split(' ').map(str::to_string).collect())
    .unwrap_or_default()
}

/// `region` added to the tree `tree` of `trees` (made when missing), the tree's sphere around it
fn add_region(trees: &mut Value, tree: &str, region: Value) {
  let s = |v: &Value| {
    let f = |k: usize| v[k].as_f64().unwrap_or(0.0) as f32;
    (Vec3::new(f(0), f(1), f(2)), f(3))
  };
  let (c, r) = s(&region["bsphere"]);
  let t = &mut trees[tree];
  if !t.is_object() {
    *t = json!({"bsphere": region["bsphere"], "regions": []});
  }
  let (c0, r0) = s(&t["bsphere"]);
  let r1 = r0.max(length(c - c0) + r);
  t["bsphere"] = json!([c0.x, c0.y, c0.z, r1]);
  if let Some(a) = t["regions"].as_array_mut() {
    a.push(region);
  }
}

/// OpenGOAL's builder groups the collision in fragments, each with a grid over its box: a fragment
/// of flat triangles (a floor, a wall square to an axis) has a box without thickness, and some of
/// its triangles are lost there (Jak falls through). Each triangle flat along an axis (thinner than
/// 1/64 m: the world's matrices leave a floor's heights a hair apart) gets that thickness, its
/// vertices set at its lowest or 1/64 m above: the same ones for every triangle at that place (by
/// where they are), one more when that left it flat. `p` is not indexed (no vertex shared).
fn lift_flat(p: &mut Primitive) {
  const K_LIFT: f32 = 1.0 / 64.0;
  let odd = |v: Vec3| {
    let q = |x: f32| (x * 64.0).round() as i64;
    (q(v.x).wrapping_mul(73_856_093)
      ^ q(v.y).wrapping_mul(19_349_663)
      ^ q(v.z).wrapping_mul(83_492_791))
      & 1
      == 1
  };
  for t in 0..p.idx.len() / 3 {
    let k = [0, 1, 2].map(|j| p.idx[t * 3 + j] as usize);
    if k.iter().any(|&v| v >= p.pos.len()) {
      continue;
    }
    let v = k.map(|v| p.pos[v]);
    for axis in 0..3 {
      let lo = v[0][axis].min(v[1][axis]).min(v[2][axis]);
      let hi = v[0][axis].max(v[1][axis]).max(v[2][axis]);
      if hi - lo >= K_LIFT {
        continue;
      }
      let mut lift = v.map(odd);
      if lift[0] == lift[1] && lift[1] == lift[2] {
        lift[0] = !lift[0];
      }
      for j in 0..3 {
        p.pos[k[j]][axis] = if lift[j] { lo + K_LIFT } else { lo };
      }
    }
  }
}

/// The box `local` (a mesh's own bounds) where `world` puts it: 12 triangles facing out
fn box_around(world: &Mat4, local: &AABB) -> Mesh {
  let (l, h) = (local.lo, local.hi);
  let c = |x: f32, y: f32, z: f32| world.point(Vec3::new(x, y, z));
  let mut p = Primitive {
    pos: vec![
      c(l.x, l.y, l.z),
      c(h.x, l.y, l.z),
      c(h.x, l.y, h.z),
      c(l.x, l.y, h.z),
      c(l.x, h.y, l.z),
      c(h.x, h.y, l.z),
      c(h.x, h.y, h.z),
      c(l.x, h.y, h.z),
    ],
    // counter-clockwise seen from outside: bottom, top, front, right, back, left
    idx: vec![
      0, 1, 2, 0, 2, 3, 4, 7, 6, 4, 6, 5, 0, 4, 5, 0, 5, 1, 1, 5, 6, 1, 6, 2, 2, 6, 7, 2, 7, 3, 3,
      7, 4, 3, 4, 0,
    ],
    ..Default::default()
  };
  p.compute_normals();
  let mut m = Mesh::new();
  m.prims.push(p);
  m
}
