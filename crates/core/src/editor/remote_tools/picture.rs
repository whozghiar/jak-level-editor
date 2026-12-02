//! From a picture to the level: reference_image shows the assistant the picture (any MCP client
//! sees it then) with its main colors, and says what to do next: choose the level by what the
//! picture shows, then place the level's own buildings, each a variant of the game's
//! (editor/variant), where the picture has them.

use std::io::Cursor;

use serde_json::{Value, json};

use super::super::Editor;
use super::super::remote::Reply;
use super::{int, str_arg};
use crate::editor::preview::base64;

/// The colors of a picture (pixels as RGB 0..1): `k` of them by k-means, with the share of the
/// picture each covers, the most covering first.
pub(crate) fn palette(pixels: &[[f32; 3]], k: usize) -> Vec<([f32; 3], f32)> {
  if pixels.is_empty() {
    return Vec::new();
  }
  // first centers: spread over the pixels sorted by brightness (the same picture, the same colors)
  let mut sorted: Vec<[f32; 3]> = pixels.to_vec();
  sorted.sort_by(|a, b| (a[0] + a[1] + a[2]).total_cmp(&(b[0] + b[1] + b[2])));
  let k = k.min(sorted.len()).max(1);
  let mut centers: Vec<[f32; 3]> = (0..k)
    .map(|i| sorted[(2 * i + 1) * sorted.len() / (2 * k)])
    .collect();
  let mut of = vec![0usize; pixels.len()];
  for _ in 0..12 {
    for (p, o) in pixels.iter().zip(of.iter_mut()) {
      *o = (0..k)
        .min_by(|&a, &b| dist(p, &centers[a]).total_cmp(&dist(p, &centers[b])))
        .unwrap();
    }
    for (c, center) in centers.iter_mut().enumerate() {
      let mine: Vec<&[f32; 3]> = pixels
        .iter()
        .zip(&of)
        .filter(|(_, o)| **o == c)
        .map(|(p, _)| p)
        .collect();
      if !mine.is_empty() {
        let n = mine.len() as f32;
        *center = [0, 1, 2].map(|i| mine.iter().map(|p| p[i]).sum::<f32>() / n);
      }
    }
  }
  let mut out: Vec<([f32; 3], f32)> = (0..k)
    .map(|c| {
      (
        centers[c],
        of.iter().filter(|o| **o == c).count() as f32 / pixels.len() as f32,
      )
    })
    .filter(|(_, share)| *share > 0.0)
    .collect();
  out.sort_by(|a, b| b.1.total_cmp(&a.1));
  out
}

fn dist(a: &[f32; 3], b: &[f32; 3]) -> f32 {
  ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn hex(c: &[f32; 3]) -> String {
  let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
  format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

impl Editor {
  /// `reference_image {path, colors?}`: the picture, its main colors
  pub(super) fn tool_reference_image(&mut self, a: &Value) -> Reply {
    let path = str_arg(a, "path");
    let picture = match image::open(path) {
      Ok(p) => p,
      Err(e) => {
        return Err::<Value, String>(format!("path: cannot read the picture {path}: {e}")).into();
      }
    };
    let shown = picture.thumbnail(768, 768);
    let mut png = Vec::new();
    if let Err(e) = shown.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png) {
      return Err::<Value, String>(format!("cannot encode the picture: {e}")).into();
    }
    let small = picture.thumbnail(64, 64).to_rgb8();
    let pixels: Vec<[f32; 3]> = small
      .pixels()
      .map(|p| [0, 1, 2].map(|i| p[i] as f32 / 255.0))
      .collect();
    let pal = palette(&pixels, int(a, "colors", 6).clamp(2, 12) as usize);
    let out = json!({
      "width": picture.width(),
      "height": picture.height(),
      "colors": pal
        .iter()
        .map(|(c, s)| json!({"color": hex(c), "share": (f64::from(*s) * 100.0).round() / 100.0}))
        .collect::<Vec<_>>(),
      "next": "choose the level by what the picture shows (its architecture: skill-zone-design's entries)         and the user's words; list_prefabs gives the level's own buildings: place each one the picture         shows with a variant (and mirror) so that no two look alike, where the picture has it;         what the level has no prefab for is modeled in Blender (the editor's add-on); then set_camera at the picture's viewpoint         and capture_view to compare",
    });
    Reply::Now(json!({"ok": true, "result": out, "image": base64(&png)}))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_pictures_colors() {
    // three quarters red, a quarter blue: two colors, the red first
    let mut px = vec![[0.9, 0.1, 0.1]; 300];
    px.extend(vec![[0.1, 0.1, 0.9]; 100]);
    let pal = palette(&px, 2);
    assert_eq!(pal.len(), 2);
    assert!((pal[0].1 - 0.75).abs() < 0.01 && pal[0].0[0] > 0.8);
    assert_eq!(hex(&[1.0, 0.0, 0.5]), "#ff0080");
  }
}
