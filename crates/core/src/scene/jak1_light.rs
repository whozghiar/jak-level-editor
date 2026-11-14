//! The lighting of Jak 1's levels under Jak 3's moods. Jak 1's 8 palettes are times of the day
//! (sunrise, morning, noon, afternoon, sunset, two of the night, one unused: mood-tables.gc's
//! palette-interp tables), of which its mood mixes two at a time, their weights summing to 1. Jak
//! 3's are layers of light added together (the ambient light, the sun from 4 directions, the
//! lamps: game/mood.rs), which summed Jak 1's whole lightings: its levels showed 2 to 3 times too
//! bright, in the editor's game view and in Jak 3. Their palettes are made again as Jak 3's: each
//! of Jak 3's is a mix of Jak 1's, so that Jak 3's weights at each hour give back, near enough, Jak
//! 1's lighting at that hour (noon within 10%, the evening brighter: Jak 3's sun sets later).
//!
//! The mixes (`JAK1_TO_JAK3`) were fitted once, with non-negative coefficients (a palette has no
//! negative light), against the weights game/mood.rs gives every quarter of an hour in the game's
//! default weather and Jak 1's palette-interp table of village1 (the jungle's, the beach's...).

use std::collections::HashMap;
use std::sync::Arc;

use super::{NodeKind, Scene, TodColors, TodPalette};
use crate::math::Vec4;

/// Jak 3's palette k as a mix of Jak 1's palettes j, per channel: [channel][k][j]
const JAK1_TO_JAK3: [[[f32; 8]; 8]; 3] = [
  [
    [0.0; 8],
    [0.666, 0.150, 0.000, 0.000, 0.000, 0.000, 0.000, 0.085],
    [0.000, 0.377, 0.291, 0.000, 0.012, 0.000, 0.038, 0.000],
    [0.014, 0.000, 0.220, 0.408, 0.000, 0.000, 0.000, 0.044],
    [0.000, 0.000, 0.000, 0.144, 0.605, 0.000, 0.000, 0.000],
    [0.024, 0.000, 0.000, 0.000, 0.049, 0.000, 0.517, 0.335],
    [0.0; 8],
    [0.0; 8],
  ],
  [
    [0.0; 8],
    [0.763, 0.187, 0.000, 0.000, 0.000, 0.000, 0.000, 0.119],
    [0.000, 0.387, 0.305, 0.000, 0.001, 0.000, 0.080, 0.000],
    [0.013, 0.000, 0.218, 0.387, 0.000, 0.000, 0.000, 0.132],
    [0.000, 0.000, 0.000, 0.256, 0.751, 0.000, 0.000, 0.000],
    [0.013, 0.000, 0.000, 0.000, 0.053, 0.000, 0.506, 0.309],
    [0.0; 8],
    [0.0; 8],
  ],
  [
    [0.000, 0.000, 0.000, 0.000, 0.002, 0.000, 0.000, 0.000],
    [1.758, 2.164, 0.000, 0.000, 0.000, 0.000, 0.000, 0.507],
    [0.000, 0.232, 0.250, 0.000, 0.000, 0.000, 0.297, 0.000],
    [0.000, 0.000, 0.375, 0.423, 0.000, 0.000, 0.000, 0.170],
    [0.000, 0.000, 0.000, 1.639, 1.705, 0.000, 0.405, 0.000],
    [0.000, 0.000, 0.000, 0.000, 0.043, 0.000, 0.406, 0.308],
    [0.034, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000],
    [0.0; 8],
  ],
];

/// A palette of Jak 1 made again as Jak 3's (its alphas kept)
pub fn jak1_palette_for_jak3(p: &TodPalette) -> TodPalette {
  let mut rgba = p.rgba.clone();
  for c in 0..p.size() {
    let base = c * 32;
    for ch in 0..3 {
      for k in 0..8 {
        let v: f32 = (0..8)
          .map(|j| JAK1_TO_JAK3[ch][k][j] * p.rgba[base + j * 4 + ch] as f32)
          .sum();
        rgba[base + k * 4 + ch] = v.round().min(255.0) as u8;
      }
    }
  }
  TodPalette {
    rgba,
    local: p.local,
    jak3: true,
  }
}

/// Whether node `i` belongs to a level of Jak 1 (a group of its, `jak1-<level>-...`, above it)
fn of_jak1(scene: &Scene, i: usize) -> bool {
  let mut p = scene.nodes[i].parent;
  let mut guard = 0;
  while p != 0 && guard < 1000 {
    let Some(g) = scene.find(p) else { break };
    if g.kind == NodeKind::Group && g.name.starts_with("jak1-") {
      return true;
    }
    p = g.parent;
    guard += 1;
  }
  false
}

/// The pieces of Jak 1's levels in the scene lit for Jak 3's moods: their palettes made again once
/// (marked `jak3`, kept so by the project), the colors the editor draws them with (the brightest of
/// the 8, as the extraction gives them) from the new palettes. Answers how many nodes.
pub fn convert_jak1_lighting(scene: &mut Scene) -> usize {
  let mut palettes: HashMap<usize, Arc<TodPalette>> = HashMap::new();
  let mut meshes: HashMap<u64, Arc<super::Mesh>> = HashMap::new();
  let mut done = 0;
  for i in 0..scene.nodes.len() {
    let Some(tod) = scene.nodes[i].tod.clone() else {
      continue;
    };
    let Some(pal) = tod.palette.clone() else {
      continue;
    };
    if pal.jak3 || pal.local || !of_jak1(scene, i) {
      continue;
    }
    let key = Arc::as_ptr(&pal) as usize;
    let new = palettes
      .entry(key)
      .or_insert_with(|| Arc::new(jak1_palette_for_jak3(&pal)))
      .clone();
    // the colors drawn outside the game view: the brightest of the new palettes
    if let Some(mesh) = scene.nodes[i].mesh.clone()
      && tod.fits(&mesh)
    {
      let lit = meshes
        .entry(mesh.uid)
        .or_insert_with(|| {
          let mut m = (*mesh).clone();
          for (p, idx) in m.prims.iter_mut().zip(&tod.index) {
            if p.col.len() != idx.len() {
              continue;
            }
            for (c, &ci) in p.col.iter_mut().zip(idx) {
              let at = ci as usize * 32;
              let best = |ch: usize| {
                (0..8)
                  .map(|k| new.rgba.get(at + k * 4 + ch).copied().unwrap_or(0))
                  .max()
                  .unwrap_or(0) as f32
                  / 255.0
              };
              *c = Vec4::new(best(0), best(1), best(2), c.w);
            }
          }
          Arc::new(m)
        })
        .clone();
      scene.nodes[i].mesh = Some(lit);
    }
    scene.nodes[i].tod = Some(Arc::new(TodColors {
      palette: Some(new),
      index: tod.index.clone(),
    }));
    done += 1;
  }
  done
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::game::mood::{MoodSettings, game_mood};

  /// a color of Jak 1 lit at noon by Jak 3's mood as Jak 1's own does (its noon palette), within
  /// 15%; and made again once only
  #[test]
  fn jak1_noon_under_jak3s_mood() {
    // a color: dark at night, bright at noon (Jak 1's palettes: sunrise .. green sun)
    let jak1 = [60u8, 110, 150, 120, 70, 0, 40, 35];
    let mut rgba = Vec::new();
    for v in jak1 {
      rgba.extend_from_slice(&[v, v, v, 128]);
    }
    let p = TodPalette {
      rgba,
      ..Default::default()
    };
    let q = jak1_palette_for_jak3(&p);
    assert!(q.jak3);
    let m = game_mood(&MoodSettings {
      hour: 12.0,
      ..Default::default()
    });
    for ch in 0..3 {
      let lit: f32 = (0..8)
        .map(|k| m.times[k][ch] * m.times[k][3] * q.rgba[k * 4 + ch] as f32)
        .sum();
      assert!(
        (lit - 150.0).abs() < 150.0 * 0.15,
        "channel {ch}: {lit} at noon under Jak 3's mood, Jak 1's own noon is 150"
      );
    }
    assert_eq!(q.rgba[3], 128);
  }
}
