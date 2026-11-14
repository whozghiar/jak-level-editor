//! Editing a mesh by its vertices and faces (the topology tool). A mesh keeps a vertex once per
//! face or piece that draws it (its texture coordinates, its colors differ): the vertices at the
//! same place make one point, which moves as one so that the surface never tears. Faces are the
//! triangles of its pieces, (piece << 32 | triangle).

use std::collections::{BTreeSet, HashMap};

use super::Mesh;
use crate::math::Vec3;

/// (primitive << 32) | vertex or triangle
pub type MeshRef = u64;

pub fn mesh_ref(prim: usize, index: usize) -> MeshRef {
  ((prim as u64) << 32) | index as u32 as u64
}

pub fn ref_prim(r: MeshRef) -> usize {
  (r >> 32) as usize
}

pub fn ref_index(r: MeshRef) -> u32 {
  r as u32
}

/// The points of a mesh: its vertices at the same place (within 0.1 mm) together
#[derive(Clone, Debug, Default)]
pub struct MeshPoints {
  /// per point
  pub pos: Vec<Vec3>,
  /// per point: its vertices
  pub verts: Vec<Vec<MeshRef>>,
}

/// a position to 0.1 mm
fn point_key(v: Vec3) -> (i64, i64, i64) {
  let r = |x: f32| (x as f64 * 10000.0).round() as i64;
  (r(v.x), r(v.y), r(v.z))
}

pub fn mesh_points(mesh: &Mesh) -> MeshPoints {
  let mut out = MeshPoints::default();
  let mut at: HashMap<(i64, i64, i64), usize> = HashMap::new(); // a position -> its point
  for (pi, p) in mesh.prims.iter().enumerate() {
    for (v, &pos) in p.pos.iter().enumerate() {
      let point = *at.entry(point_key(pos)).or_insert_with(|| {
        out.pos.push(pos);
        out.verts.push(Vec::new());
        out.pos.len() - 1
      });
      out.verts[point].push(mesh_ref(pi, v));
    }
  }
  out
}

/// triangle `f`'s three vertex indices, when it is one of the mesh's
fn triangle(mesh: &Mesh, f: MeshRef) -> Option<(usize, [u32; 3])> {
  let (pi, t) = (ref_prim(f), ref_index(f) as usize);
  let idx = &mesh.prims.get(pi)?.idx;
  (t * 3 + 2 < idx.len()).then(|| (pi, [idx[t * 3], idx[t * 3 + 1], idx[t * 3 + 2]]))
}

/// The vertices of the faces `faces`
pub fn face_vertices(mesh: &Mesh, faces: &BTreeSet<MeshRef>) -> BTreeSet<MeshRef> {
  let mut out = BTreeSet::new();
  for &f in faces {
    if let Some((pi, tri)) = triangle(mesh, f) {
      out.extend(tri.map(|v| mesh_ref(pi, v as usize)));
    }
  }
  out
}

/// The faces using one of the vertices `verts`
pub fn faces_of_vertices(mesh: &Mesh, verts: &BTreeSet<MeshRef>) -> BTreeSet<MeshRef> {
  let mut out = BTreeSet::new();
  for (pi, p) in mesh.prims.iter().enumerate() {
    for (t, tri) in p.idx.chunks_exact(3).enumerate() {
      if tri
        .iter()
        .any(|&v| verts.contains(&mesh_ref(pi, v as usize)))
      {
        out.insert(mesh_ref(pi, t));
      }
    }
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::scene::Primitive;

  #[test]
  fn faces_and_their_vertices() {
    // two triangles sharing an edge
    let mut m = Mesh::new();
    let mut p = Primitive {
      pos: vec![
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(1.0, 0.0, 1.0),
      ],
      idx: vec![0, 2, 1, 1, 2, 3],
      ..Default::default()
    };
    p.compute_normals();
    m.prims.push(p);
    let first: BTreeSet<MeshRef> = [mesh_ref(0, 0)].into();
    assert_eq!(
      face_vertices(&m, &first),
      [0, 1, 2].map(|v| mesh_ref(0, v)).into()
    );
    // the faces of the shared edge's vertices: both; of vertex 3: the second
    let shared: BTreeSet<MeshRef> = [mesh_ref(0, 1), mesh_ref(0, 2)].into();
    assert_eq!(faces_of_vertices(&m, &shared).len(), 2);
    assert_eq!(
      faces_of_vertices(&m, &[mesh_ref(0, 3)].into()),
      [mesh_ref(0, 1)].into()
    );
  }
}
