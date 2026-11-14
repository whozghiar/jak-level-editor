//! A variant of one of the game's buildings (the Place tool's Another variant, the MCP's place
//! with `variant`): its structure as the game made it, its details varied as the game varies them
//! from one building to the next. Stains, vines, awnings, signs and lamps are left out (one in
//! five), moved along their wall, resized and turned a little; roof plates and beams are turned a
//! few degrees; the whole is mirrored if asked. A stain moved past the end of its wall goes back
//! where the game put it; one lying over another in the same plane (they would flicker) is left
//! out. Variant 0 is the building as the game made it.

use std::collections::HashSet;

use super::structures::{Role, role_of};
use crate::math::{Mat4, Quat, Ray, Transform, Vec3, cross, dot, length, normalize, radians};
use crate::scene::Scene;
use crate::scene::pick::{PickFilter, pick};

/// the details a variant moves, leaves out, resizes
const MOVED: [Role; 6] = [
  Role::Wear,
  Role::GroundDecal,
  Role::Vine,
  Role::Awning,
  Role::Sign,
  Role::Lamp,
];

/// xorshift64*: the same variant for the same seed, on every computer
struct Rng(u64);

impl Rng {
  fn new(seed: u32) -> Self {
    Rng(0x9E37_79B9_7F4A_7C15 ^ (seed as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9) | 1)
  }
  /// in [a, b)
  fn range(&mut self, a: f32, b: f32) -> f32 {
    self.0 ^= self.0 >> 12;
    self.0 ^= self.0 << 25;
    self.0 ^= self.0 >> 27;
    let u = (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32;
    a + (b - a) * u
  }
}

/// `m` moved `along` its own x (along its wall), turned around its own up, resized
fn nudge(m: &Mat4, along: f32, turn: f32, size: f32) -> Mat4 {
  let up = Vec3::new(0.0, 1.0, 0.0);
  let mut r =
    *m * Mat4::rotate(Quat::axis_angle(up, turn)) * Mat4::scale(Vec3::new(size, size, size));
  r.set_col3(3, m.col3(3) + normalize(m.col3(0)) * along);
  r
}

/// A flat piece (a stain) where it lies: its middle, the normal of its plane, its corners
struct Flat {
  mid: Vec3,
  normal: Vec3,
  corners: [Vec3; 4],
}

fn flat(scene: &Scene, id: u32) -> Option<Flat> {
  let n = scene.find(id)?;
  let b = n.mesh.as_ref()?.bounds();
  let s = b.size();
  // its thinnest side is across its plane
  let thin = if s.x <= s.y && s.x <= s.z {
    0
  } else if s.y <= s.z {
    1
  } else {
    2
  };
  let (u, v) = ((thin + 1) % 3, (thin + 2) % 3);
  let m = scene.world(n);
  let c = b.center();
  let at = |du: f32, dv: f32| {
    let mut p = [c.x, c.y, c.z];
    p[u] += du * [s.x, s.y, s.z][u] / 2.0;
    p[v] += dv * [s.x, s.y, s.z][v] / 2.0;
    m.point(Vec3::new(p[0], p[1], p[2]))
  };
  let corners = [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)];
  let normal = normalize(cross(corners[1] - corners[0], corners[3] - corners[0]));
  (length(normal) > 0.5).then(|| Flat {
    mid: m.point(c),
    normal,
    corners,
  })
}

/// `b` lies over `a`: the same plane (2 mm), `b`'s corners spread over `a`'s rectangle
fn over(a: &Flat, b: &Flat) -> bool {
  if dot(a.normal, b.normal).abs() < 0.999 || dot(a.normal, b.mid - a.mid).abs() > 0.002 {
    return false;
  }
  let (o, eu, ev) = (
    a.corners[0],
    a.corners[1] - a.corners[0],
    a.corners[3] - a.corners[0],
  );
  let (lu, lv) = (dot(eu, eu).max(1e-6), dot(ev, ev).max(1e-6));
  let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
  for p in &b.corners {
    let q = [dot(*p - o, eu) / lu, dot(*p - o, ev) / lv];
    for i in 0..2 {
      lo[i] = lo[i].min(q[i]);
      hi[i] = hi[i].max(q[i]);
    }
  }
  // a little overlap at the edges is the game's own way of laying them
  (0..2).all(|i| hi[i] > 0.05 && lo[i] < 0.95)
}

/// a stain on the building: a piece of it (not a stain) behind or in front of its middle, within
/// a meter (the game's stains lie up to 0.8 m from their wall, across it)
fn on_building(scene: &Scene, f: &Flat, stains: &[u32]) -> bool {
  let filter = PickFilter {
    actors: false,
    include_locked: true,
    exclude_list: stains.to_vec(),
    ..Default::default()
  };
  let hit = pick(scene, &Ray::new(f.mid - f.normal, f.normal), &filter);
  hit.hit() && hit.t <= 2.0
}

/// A variant of `prefab` (a building of the game: its pieces at its root); 0 and not mirrored: the
/// building itself
pub fn vary(prefab: &Scene, seed: u32, mirror: bool) -> Scene {
  let mut out = prefab.clone();
  if seed == 0 && !mirror {
    return out;
  }
  let mut rng = Rng::new(seed);
  let pieces: Vec<u32> = out
    .nodes
    .iter()
    .filter(|n| n.parent == 0 && n.mesh.is_some())
    .map(|n| n.id)
    .filter(|&id| out.children(id).is_empty())
    .collect();
  let mut gone: Vec<u32> = Vec::new();
  // the stains moved, with where the game put them
  let mut moved: Vec<(u32, Mat4)> = Vec::new();
  let mut stains: Vec<u32> = Vec::new();
  if seed != 0 {
    for &id in &pieces {
      let n = out.find_mut(id).unwrap();
      let m = n.local.matrix();
      match role_of(&n.name) {
        Some(r) if MOVED.contains(&r) => {
          // the draws happen in the same order whatever is left out: a seed is a variant
          let (keep, along, turn, size) = (
            rng.range(0.0, 1.0) < 0.8,
            rng.range(-1.0, 1.0),
            radians(rng.range(-6.0, 6.0)),
            rng.range(0.85, 1.15),
          );
          if !keep {
            gone.push(id);
            continue;
          }
          n.local = Transform::from_matrix(&nudge(&m, along, turn, size));
          if matches!(r, Role::Wear | Role::GroundDecal) {
            moved.push((id, m));
          }
        }
        // turned only: raised, a plate would meet the height of the one it overlaps
        Some(Role::Roof | Role::Beam) => {
          n.local = Transform::from_matrix(&nudge(&m, 0.0, radians(rng.range(-4.0, 4.0)), 1.0));
        }
        _ => {}
      }
      if matches!(role_of(&n.name), Some(Role::Wear | Role::GroundDecal)) {
        stains.push(id);
      }
    }
    out.remove(&gone);
    out.begin_frame();
    // a stain moved off its wall goes back where the game put it
    let gone: HashSet<u32> = gone.into_iter().collect();
    stains.retain(|id| !gone.contains(id));
    let mut back = false;
    for (id, game) in &moved {
      if gone.contains(id) {
        continue;
      }
      if flat(&out, *id).is_some_and(|f| !on_building(&out, &f, &stains)) {
        out.find_mut(*id).unwrap().local = Transform::from_matrix(game);
        back = true;
      }
    }
    if back {
      out.begin_frame();
    }
    // a stain over another in its plane: left out
    let mut laid: Vec<Flat> = Vec::new();
    let mut over_another: Vec<u32> = Vec::new();
    for &id in &stains {
      let Some(f) = flat(&out, id) else { continue };
      if laid.iter().any(|l| over(l, &f) || over(&f, l)) {
        over_another.push(id);
      } else {
        laid.push(f);
      }
    }
    out.remove(&over_another);
  }
  if mirror {
    let flip = Mat4::scale(Vec3::new(-1.0, 1.0, 1.0));
    for n in out.nodes.iter_mut().filter(|n| n.parent == 0) {
      n.local = Transform::from_matrix(&(flip * n.local.matrix()));
    }
  }
  out.begin_frame();
  out
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::scene::{Mesh, Node, NodeKind, Primitive};
  use std::sync::Arc;

  fn quad(w: f32, h: f32) -> Arc<Mesh> {
    let mut m = Mesh::new();
    m.prims.push(Primitive {
      pos: vec![
        Vec3::new(-w / 2.0, 0.0, 0.0),
        Vec3::new(w / 2.0, 0.0, 0.0),
        Vec3::new(w / 2.0, h, 0.0),
        Vec3::new(-w / 2.0, h, 0.0),
      ],
      nrm: vec![Vec3::new(0.0, 0.0, 1.0); 4],
      idx: vec![0, 1, 2, 0, 2, 3],
      ..Default::default()
    });
    Arc::new(m)
  }

  fn piece(s: &mut Scene, name: &str, mesh: &Arc<Mesh>, at: Vec3) -> u32 {
    s.add(Node {
      name: name.into(),
      kind: NodeKind::Render,
      mesh: Some(mesh.clone()),
      local: Transform::from_matrix(&Mat4::translate(at)),
      ..Default::default()
    })
  }

  #[test]
  fn a_variant_keeps_its_stains_on_the_walls_and_apart() {
    // a wall 10 m long, 6 high; ten stains on its face (z = 0.05), side by side
    let mut s = Scene::new();
    piece(
      &mut s,
      "city-slum-facade-01.mb",
      &quad(10.0, 6.0),
      Vec3::new(0.0, 0.0, 0.0),
    );
    let stain = quad(0.9, 1.0);
    for i in 0..10 {
      let x = -4.5 + i as f32;
      piece(
        &mut s,
        "city-slum-wall-stain-01.mb",
        &stain,
        Vec3::new(x, 2.0, 0.05),
      );
    }
    s.begin_frame();
    assert_eq!(vary(&s, 0, false).nodes.len(), 11);
    for seed in 1..40 {
      let v = vary(&s, seed, false);
      let ids: Vec<u32> = v.nodes.iter().skip(1).map(|n| n.id).collect();
      // every stain left lies on the wall (x within its 10 m), none over another
      let flats: Vec<Flat> = ids.iter().filter_map(|&id| flat(&v, id)).collect();
      assert_eq!(flats.len(), ids.len());
      for (i, f) in flats.iter().enumerate() {
        assert!(
          f.mid.x.abs() <= 5.0,
          "seed {seed}: a stain off the wall at {}",
          f.mid.x
        );
        for g in &flats[i + 1..] {
          assert!(
            !over(f, g) && !over(g, f),
            "seed {seed}: two stains one over the other"
          );
        }
      }
      // details are left out, never added
      assert!(v.nodes.len() <= 11);
    }
    // stains are left out and moved
    let v = vary(&s, 5, false);
    assert!((1..40).any(|seed| vary(&s, seed, false).nodes.len() < 11));
    let moved = v.nodes.iter().skip(1).filter(|n| {
      let x = v.world(n).col3(3).x;
      (x + 4.5 - (x + 4.5).round()).abs() > 1e-3
    });
    assert!(moved.count() > 0);
    // mirrored: the wall's stains on the other side of the middle
    let a = vary(&s, 3, false);
    let b = vary(&s, 3, true);
    let xs = |v: &Scene| -> Vec<f32> { v.nodes.iter().map(|n| v.world(n).col3(3).x).collect() };
    for (p, q) in xs(&a).iter().zip(xs(&b)) {
      assert!((p + q).abs() < 1e-4);
    }
  }
}
