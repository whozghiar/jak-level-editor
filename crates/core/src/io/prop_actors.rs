//! Jak 1's props that move or break in the game (docs/decor-in-the-game.md, "Jak 1's props"), with
//! the level's own models and code only, never a change to the game: each prop is drawn by an actor
//! of the level's code, its model the library's model file made an art group of the level
//! (`custom_models` and OpenGOAL's `build-actor`, `custom_assets/jak3/models/custom_levels/`).
//!
//!   motion  turned about one of its axes, swung from its main joint, its own animation played, as
//!           Jak 1's code does it (goal_src/jak1: the windmills, the sails, the water wheels, the
//!           lamps): JAK1_MOTIONS
//!   break   a crate of Jak 3's (engine/common-obs/crates.gc, `crate` derived) wearing Jak 1's
//!           model: broken by Jak's attacks as its strength allows, what it holds Jak 3's pickups
//!
//! The settings are the decor's (og_decor's `motion` and `break`, io/decor_behaviors.rs); a prop of
//! Jak 1 without them gets its type's (`jak1_motion`, `jak1_break`).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::io::decor_behaviors::{DecorBreak, DecorMotion, decor_behavior_of};
use crate::math::{AABB, Mat4, Transform, Vec3, length};
use crate::scene::Scene;

/// What Jak 1's code does with a prop of its type, the motion it gets by default: (type, axis, turn
/// in degrees a second, sway in degrees, sway period in seconds, rate of its animation)
const JAK1_MOTIONS: [(&str, &str, f32, f32, f32, f32); 10] = [
  // levels/village1/village-obs.gc, windmill-sail-idle: a turn in 16 s (sync period 4800) about
  // its x once the sail is mended (300 s before)
  ("windmill-sail", "x", 22.5, 0.0, 0.0, 0.0),
  // sagesail-idle: a turn in 10 s (3000) about its z
  ("sagesail", "z", 36.0, 0.0, 0.0, 0.0),
  // windspinner-idle: 145.6 to 291.3 units a frame about its y, with the wind
  ("windspinner", "y", 60.0, 0.0, 0.0, 0.0),
  // hutlamp-idle: its joint swung 1820.44 units (10 degrees) about x, over 900 ticks (3 s)
  ("hutlamp", "x", 0.0, 10.0, 3.0, 0.0),
  // levels/beach/beach-obs.gc, bladeassm-idle: 3640.889 units a second about z
  ("bladeassm", "z", 20.0, 0.0, 0.0, 0.0),
  // windmill-one-idle at half its speed (seek! max 0.5): the water wheel, its belts and gears
  ("windmill-one", "y", 0.0, 0.0, 0.0, 0.5),
  // harvester-idle, once its task is done
  ("harvester", "y", 0.0, 0.0, 0.0, 1.0),
  // levels/jungle/jungle-obs.gc, lurkerm-tall-sail-idle: 12743.111 units a second about y, its
  // animation at half its speed; the short one the other way
  ("lurkerm-tall-sail", "y", 70.0, 0.0, 0.0, 0.5),
  ("lurkerm-short-sail", "y", -70.0, 0.0, 0.0, 0.5),
  // towertop-idle (seek! max 0.4)
  ("towertop", "y", 0.0, 0.0, 0.0, 0.4),
];

/// The crates of Jak 1 (engine/common-obs/crates.gc: crate, and barrel and bucket deriving it)
const JAK1_CRATES: [&str; 3] = ["crate", "barrel", "bucket"];

/// What a crate can hold, the names the editor offers, Jak 3's pickup-type of each
/// (engine/game/game-info-h.gc); "default" is Jak 3's crate's own (green eco pills at random)
pub const BREAK_CONTENTS: [(&str, i32); 9] = [
  ("default", -1),
  ("none", 0),
  ("orbs", 24),
  ("health", 20),
  ("eco-pills", 6),
  ("eco-yellow", 1),
  ("eco-red", 2),
  ("eco-blue", 3),
  ("eco-green", 5),
];

/// How strong a crate is: Jak 3's crate-type of each (init-skel!: what breaks it)
pub const BREAK_STRENGTHS: [&str; 5] = ["none", "wood", "iron", "steel", "darkeco"];

/// The motion of Jak 1's props of type `etype` (null when it stays still)
pub fn jak1_motion(etype: &str) -> Option<DecorMotion> {
  let (_, axis, turn, sway, period, animation) = JAK1_MOTIONS.iter().find(|m| m.0 == etype)?;
  Some(DecorMotion {
    set: true,
    axis: axis.to_string(),
    turn: *turn,
    sway: *sway,
    period: *period,
    animation: *animation,
  })
}

/// Jak 1's crates break: as wood, holding what Jak 3's crate holds (a prop converted before its
/// crate's settings were kept)
pub fn jak1_break(etype: &str) -> Option<DecorBreak> {
  JAK1_CRATES.contains(&etype).then(|| DecorBreak {
    set: true,
    ..Default::default()
  })
}

/// The look of a crate of Jak 1 from its actor's data, as Jak 1's crate makes it
/// (engine/common-obs/crates.gc, params-init): its crate-type, wood by default; one holding a scout
/// fly iron when it says wood, one holding anything else wood when it says iron
pub fn jak1_crate_look(lump: &Value) -> &'static str {
  let buzzer = lump["eco-info"][0].as_f64() == Some(8.0);
  match lump["crate-type"]
    .as_str()
    .unwrap_or("wood")
    .trim_start_matches('\'')
  {
    "steel" => "steel",
    "darkeco" => "darkeco",
    "iron" | "wood" if buzzer => "iron",
    _ => "wood",
  }
}

/// A crate of Jak 1 from its actor's data: its look (jak1_crate_look: iron, steel, what breaks it;
/// darkeco: hurts) and its eco-info (Jak 1's pickup-type and amount: scout flies and orbs become
/// orbs)
pub fn jak1_crate_break(lump: &Value) -> DecorBreak {
  // Jak 3's steel crates break only on the board, in a vehicle or as Dark Jak: Jak 1's broke with
  // yellow eco and the flut flut, made iron (a dive breaks it)
  let strength = match jak1_crate_look(lump) {
    "iron" | "steel" => "iron",
    "darkeco" => "darkeco",
    _ => "wood",
  };
  let info = lump["eco-info"].as_array();
  let n = |k: usize| info.and_then(|a| a.get(k)).and_then(Value::as_f64);
  // engine/game/fact-h.gc: none, eco-yellow, eco-red, eco-blue, eco-green, money, fuel-cell,
  // eco-pill, buzzer, eco-pill-random
  let (contents, count) = match n(0).map(|v| v as i32) {
    None | Some(9) => ("default", 1.0),
    Some(0) => ("none", 0.0),
    Some(1) => ("eco-yellow", n(1).unwrap_or(1.0)),
    Some(2) => ("eco-red", n(1).unwrap_or(1.0)),
    Some(3) => ("eco-blue", n(1).unwrap_or(1.0)),
    Some(4) => ("eco-green", n(1).unwrap_or(1.0)),
    Some(5) => ("orbs", n(1).unwrap_or(1.0)),
    Some(7) => ("eco-pills", n(1).unwrap_or(1.0)),
    // a power cell, a scout fly (its amount holds its task): an orb
    _ => ("orbs", 1.0),
  };
  DecorBreak {
    set: true,
    strength: strength.into(),
    contents: contents.into(),
    count: count as f32,
  }
}

/// The settings of a prop that the game moves or breaks: its motion (when it moves), its break
/// (when it breaks)
pub fn active(extras: &Value) -> (Option<DecorMotion>, Option<DecorBreak>) {
  let d = decor_behavior_of(extras);
  let m = d.motion;
  let b = d.breaks;
  (
    (m.set && (m.turn != 0.0 || m.sway != 0.0 || m.animation != 0.0)).then_some(m),
    (b.set && b.strength != "none").then_some(b),
  )
}

/// A prop of the scene the export makes an actor of: its model is a file of the library
pub fn is_prop_actor(extras: &Value, models: &BTreeMap<String, String>, name: &str) -> bool {
  let (m, b) = active(extras);
  (m.is_some() || b.is_some()) && models.contains_key(name)
}

/// The art group a model of the library becomes in the level (custom_models, build-actor): a name
/// of its own, never one of Jak 3's (a Jak 1 warp-gate is not Jak 3's)
pub fn art_group_of(model: &str) -> String {
  format!("j1-{model}")
}

// --- the model file ------------------------------------------------------------------------------

fn parse_glb(bytes: &[u8]) -> Result<(Value, Vec<u8>), String> {
  let u32_at = |o: usize| -> Result<usize, String> {
    bytes
      .get(o..o + 4)
      .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
      .ok_or_else(|| "not a glb".to_string())
  };
  if bytes.get(0..4) != Some(b"glTF") {
    return Err("not a glb".into());
  }
  let json_len = u32_at(12)?;
  let json: Value = serde_json::from_slice(bytes.get(20..20 + json_len).ok_or("not a glb")?)
    .map_err(|e| e.to_string())?;
  let at = 20 + json_len;
  let bin = if at + 8 <= bytes.len() {
    let len = u32_at(at)?;
    bytes.get(at + 8..at + 8 + len).unwrap_or_default().to_vec()
  } else {
    Vec::new()
  };
  Ok((json, bin))
}

fn write_glb(json: &Value, mut bin: Vec<u8>) -> Vec<u8> {
  let mut j = serde_json::to_vec(json).unwrap_or_default();
  while j.len() % 4 != 0 {
    j.push(b' ');
  }
  while bin.len() % 4 != 0 {
    bin.push(0);
  }
  let total = 12 + 8 + j.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
  let mut out = Vec::with_capacity(total);
  out.extend_from_slice(b"glTF");
  out.extend_from_slice(&2u32.to_le_bytes());
  out.extend_from_slice(&(total as u32).to_le_bytes());
  out.extend_from_slice(&(j.len() as u32).to_le_bytes());
  out.extend_from_slice(b"JSON");
  out.extend_from_slice(&j);
  if !bin.is_empty() {
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
  }
  out
}

/// the floats of a scalar accessor
fn floats(json: &Value, bin: &[u8], accessor: usize) -> Vec<f32> {
  let a = &json["accessors"][accessor];
  let count = a["count"].as_u64().unwrap_or(0) as usize;
  let Some(view) = a["bufferView"]
    .as_u64()
    .map(|v| &json["bufferViews"][v as usize])
  else {
    return Vec::new();
  };
  let start =
    (view["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0)) as usize;
  let stride = view["byteStride"].as_u64().unwrap_or(4) as usize;
  (0..count)
    .filter_map(|i| bin.get(start + i * stride..start + i * stride + 4))
    .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    .collect()
}

/// A model file of the library made ready for build-actor and the level builder: its skeleton, its
/// animation (the idle one, else the first one moving), the others dropped (build-actor of OpenGOAL
/// 0.3.9 dies on an animation of one key). The keys of the one kept
/// are spaced 1/60 s: build-actor samples it at 60 frames a second, one frame a key, and the last key
/// kept (the loop's end, the first pose again). Answers the file, the rate its animation plays at as
/// fast as Jak 1's (0 without one), and where its main joint is (meters, the model's space: what a
/// swing hangs from).
pub fn actor_glb(src: &[u8]) -> Result<(Vec<u8>, f32, Vec3), String> {
  let (mut json, mut bin) = parse_glb(src)?;
  // the main joint: the skin's third (align, prejoint, then the model's own)
  let mut pivot = Vec3::new(0.0, 0.0, 0.0);
  if let Some(mut node) = json["skins"][0]["joints"][2].as_u64() {
    let parent_of = |n: u64| {
      json["nodes"]
        .as_array()
        .and_then(|ns| {
          ns.iter().position(|p| {
            p["children"]
              .as_array()
              .is_some_and(|c| c.contains(&json!(n)))
          })
        })
        .map(|p| p as u64)
    };
    for _ in 0..16 {
      let nd = &json["nodes"][node as usize];
      let t = if let Some(m) = nd["matrix"].as_array().filter(|m| m.len() == 16) {
        [&m[12], &m[13], &m[14]]
      } else {
        let t = &nd["translation"];
        [&t[0], &t[1], &t[2]]
      };
      let f = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
      pivot = pivot + Vec3::new(f(t[0]), f(t[1]), f(t[2]));
      match parent_of(node) {
        Some(p) => node = p,
        None => break,
      }
    }
  }
  // the animation kept: two keys at least, over some time
  let mut rate = 0.0;
  let anims = json["animations"].as_array().cloned().unwrap_or_default();
  let usable = |a: &Value| {
    a["samplers"].as_array().is_some_and(|ss| {
      ss.iter().any(|s| {
        let t = floats(
          &json,
          &bin,
          s["input"].as_u64().unwrap_or(u64::MAX) as usize,
        );
        t.len() >= 2 && t.last().copied().unwrap_or(0.0) > 0.0
      })
    })
  };
  let kept = anims
    .iter()
    .find(|a| a["name"].as_str().is_some_and(|n| n.ends_with("-idle")) && usable(a))
    .or_else(|| anims.iter().find(|a| usable(a)))
    .cloned();
  let obj = json.as_object_mut().ok_or("not a glTF")?;
  obj.remove("animations");
  if let Some(mut anim) = kept {
    let mut retimed: BTreeMap<u64, u64> = BTreeMap::new();
    let samplers = anim["samplers"].as_array().cloned().unwrap_or_default();
    for (k, s) in samplers.iter().enumerate() {
      let input = s["input"].as_u64().unwrap_or(0);
      if let Some(&a) = retimed.get(&input) {
        anim["samplers"][k]["input"] = json!(a);
        continue;
      }
      let times = floats(&json, &bin, input as usize);
      let n = times.len();
      if n >= 2 && rate == 0.0 {
        // the keys' own rate, as fast as Jak 1 plays them at a rate of 1
        let fps = (n - 1) as f32 / times[n - 1].max(1e-3);
        rate = fps / 60.0;
      }
      while bin.len() % 4 != 0 {
        bin.push(0);
      }
      let offset = bin.len();
      let mut last = 0.0;
      for i in 0..n {
        last = i as f32 / 60.0 + if i + 1 == n && n > 1 { 1e-4 } else { 0.0 };
        bin.extend_from_slice(&last.to_le_bytes());
      }
      let views = json["bufferViews"].as_array_mut().ok_or("no bufferViews")?;
      views.push(json!({"buffer": 0, "byteOffset": offset, "byteLength": n * 4}));
      let view = views.len() - 1;
      let accessors = json["accessors"].as_array_mut().ok_or("no accessors")?;
      accessors.push(json!({
        "bufferView": view, "componentType": 5126, "count": n, "type": "SCALAR",
        "min": [0.0], "max": [last]
      }));
      let a = (accessors.len() - 1) as u64;
      retimed.insert(input, a);
      anim["samplers"][k]["input"] = json!(a);
    }
    json["animations"] = json!([anim]);
  }
  if let Some(b) = json["buffers"].get_mut(0) {
    b["byteLength"] = json!(bin.len().div_ceil(4) * 4);
  }
  Ok((write_glb(&json, bin), rate, pivot))
}

// --- the export -----------------------------------------------------------------------------------

/// What the props give the level: its code, its actors (lines of the .jsonc), its models (art
/// groups: custom_models, build-actor, the .gd), the files written
#[derive(Default)]
pub struct PropsExport {
  pub code: String,
  pub actor_lines: Vec<String>,
  pub models: Vec<String>,
  pub files: Vec<String>,
}

fn num(v: f32) -> String {
  let v = if v.abs() < 5e-5 { 0.0 } else { v };
  let mut s = format!("{v:.4}");
  while s.ends_with('0') {
    s.pop();
  }
  if s.ends_with('.') {
    s.push('0');
  }
  s
}

/// The props of `nodes` (scene indices: is_prop_actor) as actors of the level `level`, their
/// models (`models`: a node's name, its model file in the library) written into the export's
/// `folder`: custom_assets/jak3/models/custom_levels/<art group>.glb
pub fn export_props(
  scene: &Scene,
  worlds: &[Mat4],
  nodes: &[usize],
  level: &str,
  folder: &Path,
  models: &BTreeMap<String, String>,
) -> Result<PropsExport, String> {
  let mut out = PropsExport::default();
  let dir = folder.join("custom_assets/jak3/models/custom_levels");
  // the models of an export before: the props of this one only
  for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
    let name = e.file_name().to_string_lossy().into_owned();
    if name.starts_with("j1-") && name.ends_with(".glb") {
      let _ = std::fs::remove_file(e.path());
    }
  }
  if nodes.is_empty() {
    return Ok(out);
  }
  std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
  // each model once: its art group, its rate, its main joint, its bounds
  struct Model {
    ag: String,
    rate: f32,
    pivot: Vec3,
    bounds: AABB,
  }
  let mut used: Vec<Model> = Vec::new();
  let mut index_of: BTreeMap<String, usize> = BTreeMap::new();
  let mut crates = false;
  let mut props = false;
  let mut count: BTreeMap<String, usize> = BTreeMap::new();
  for &i in nodes {
    let n = &scene.nodes[i];
    let (motion, breaks) = active(&n.extras);
    let Some(src) = models.get(&n.name) else {
      continue;
    };
    let k = match index_of.get(&n.name) {
      Some(&k) => k,
      None => {
        let bytes = std::fs::read(src).map_err(|e| format!("{src}: {e}"))?;
        let (glb, rate, pivot) = actor_glb(&bytes).map_err(|e| format!("{src}: {e}"))?;
        let ag = art_group_of(&n.name);
        let path = dir.join(format!("{ag}.glb"));
        std::fs::write(&path, glb).map_err(|e| format!("{}: {e}", path.display()))?;
        out.files.push(path.to_string_lossy().replace('\\', "/"));
        out.models.push(ag.clone());
        used.push(Model {
          ag,
          rate,
          pivot,
          bounds: n.mesh.as_ref().map(|m| m.bounds()).unwrap_or_default(),
        });
        index_of.insert(n.name.clone(), used.len() - 1);
        used.len() - 1
      }
    };
    let m = &used[k];
    let w = Transform::from_matrix(&worlds[i]);
    let q = w.r.normalized();
    let center = worlds[i].point(if m.bounds.valid() {
      m.bounds.center()
    } else {
      Vec3::new(0.0, 0.0, 0.0)
    });
    let radius = if m.bounds.valid() {
      length(m.bounds.size()) * 0.5 * w.s.x.abs().max(w.s.y.abs()).max(w.s.z.abs())
    } else {
      2.0
    };
    let base = n.name.clone();
    let c = count.entry(base.clone()).or_insert(0);
    *c += 1;
    // named after the level too: the levels of Jak 1 loaded at once have the same props
    let name = format!("{level}-{base}-{c}");
    // model, axis, turn (degrees a second), sway (degrees), period (s), animation rate, scale, pivot
    let mm = motion.clone().unwrap_or_default();
    let axis = match mm.axis.as_str() {
      "x" => 0.0,
      "z" => 2.0,
      _ => 1.0,
    };
    let rate = if mm.animation != 0.0 {
      mm.animation * m.rate
    } else {
      0.0
    };
    let prop = [
      k as f32,
      axis,
      mm.turn,
      mm.sway,
      mm.period.max(0.1),
      rate,
      w.s.x,
      w.s.y,
      w.s.z,
      m.pivot.x,
      m.pivot.y,
      m.pivot.z,
    ];
    let mut lump = Map::new();
    lump.insert("name".into(), name.into());
    let mut floats = vec![Value::from("float")];
    floats.extend(prop.iter().map(|v| json!(v)));
    lump.insert("jle-prop".into(), Value::Array(floats));
    let ty = if let Some(b) = &breaks {
      crates = true;
      lump.insert("crate-type".into(), format!("'{}", b.strength).into());
      if let Some(&(_, pickup)) = BREAK_CONTENTS.iter().find(|c| c.0 == b.contents)
        && pickup >= 0
      {
        lump.insert(
          "eco-info".into(),
          json!([
            "int32",
            pickup,
            (b.count.round() as i32).max(i32::from(pickup != 0))
          ]),
        );
      }
      format!("{level}-j1-crate")
    } else {
      props = true;
      format!("{level}-j1-prop")
    };
    out.actor_lines.push(format!(
      "{{\"trans\": [{}, {}, {}], \"etype\": \"{ty}\", \"game_task\": 0, \"quat\": [{}, {}, {}, {}], \"bsphere\": [{}, {}, {}, {}], \"lump\": {}}}",
      num(w.t.x),
      num(w.t.y),
      num(w.t.z),
      num(q.x),
      num(q.y),
      num(q.z),
      num(q.w),
      num(center.x),
      num(center.y),
      num(center.z),
      num(radius.max(1.0)),
      Value::Object(lump)
    ));
  }
  // the code: a skeleton group a model, a type for what moves, one for what breaks
  let mut o = String::new();
  let _ = writeln!(
    o,
    ";; Jak 1's props: their models are the level's (custom_models, build-actor). The lump jle-prop of
;; each: its model, the axis it turns or swings about (0 x, 1 y, 2 z), its turn (degrees a second),
;; its swing (degrees) and the swing's period (seconds), the rate of its animation, its scale, where
;; its main joint is (meters: a swing hangs from it)
"
  );
  for (k, m) in used.iter().enumerate() {
    let b = m.bounds;
    let (c, r) = if b.valid() {
      (b.center(), length(b.size()) * 0.5)
    } else {
      (Vec3::new(0.0, 0.0, 0.0), 2.0)
    };
    let _ = writeln!(
      o,
      "(defskelgroup *{level}-prop-{k}-sg* {ag} 0 2
              ((1 (meters 999999)))
              :bounds (static-spherem {} {} {} {})
              )
",
      num(c.x),
      num(c.y),
      num(c.z),
      num(r.max(0.5)),
      ag = m.ag
    );
  }
  let skeleton = {
    let mut s = String::from("(case (the int (-> m 0))");
    for k in 1..used.len() {
      let _ = write!(s, "\n          (({k}) *{level}-prop-{k}-sg*)");
    }
    let _ = write!(s, "\n          (else *{level}-prop-0-sg*))");
    s
  };
  if props {
    let ty = format!("{level}-j1-prop");
    let _ = write!(
      o,
      "(deftype {ty} (process-drawable)
  ((axis       vector      :inline)
   (pivot      vector      :inline)
   (base       vector      :inline)
   (orig-quat  quaternion  :inline)
   (turn       float)
   (sway       float)
   (period     float)
   (rate       float)
   (angle      float)
   )
  (:state-methods
    idle
    )
  )

(defmethod init-from-entity! ((this {ty}) (arg0 entity-actor))
  (set! (-> this root) (new 'process 'trsqv))
  (process-drawable-from-entity! this arg0)
  (let ((m (res-lump-data arg0 'jle-prop (pointer float))))
    (initialize-skeleton
      this
      (the-as skeleton-group {skeleton})
      (the-as pair 0)
      )
    (set! (-> this turn) (* 182.04445 (-> m 2)))
    (set! (-> this sway) (* 182.04445 (-> m 3)))
    (set! (-> this period) (-> m 4))
    (set! (-> this rate) (-> m 5))
    (set-vector! (-> this root scale) (-> m 6) (-> m 7) (-> m 8) 1.0)
    (quaternion-copy! (-> this orig-quat) (-> this root quat))
    (vector-copy! (-> this base) (-> this root trans))
    (case (the int (-> m 1))
      ((0) (vector-x-quaternion! (-> this axis) (-> this root quat)))
      ((1) (vector-y-quaternion! (-> this axis) (-> this root quat)))
      (else (vector-z-quaternion! (-> this axis) (-> this root quat)))
      )
    (vector-normalize! (-> this axis) 1.0)
    (when (!= (-> this sway) 0.0)
      (set-vector! (-> this pivot) (* 4096.0 (-> m 9) (-> m 6)) (* 4096.0 (-> m 10) (-> m 7)) (* 4096.0 (-> m 11) (-> m 8)) 1.0)
      (vector-orient-by-quat! (-> this pivot) (-> this pivot) (-> this orig-quat))
      )
    )
  (logclear! (-> this mask) (process-mask actor-pause))
  (go (method-of-object this idle))
  )

(defstate idle ({ty})
  :virtual #t
  :trans (behavior ()
    (when (or (!= (-> self turn) 0.0) (!= (-> self sway) 0.0))
      (let ((q (new 'stack-no-clear 'quaternion))
            (v (new 'stack-no-clear 'vector))
            (a 0.0))
        (cond
          ((!= (-> self sway) 0.0)
           (set! a (* (-> self sway)
                      (sin (* 65536.0 (/ (* 0.0033333334 (the float (current-time))) (-> self period))))))
           )
          (else
            (+! (-> self angle) (* (-> self turn) (seconds-per-frame)))
            (if (< 65536.0 (-> self angle)) (+! (-> self angle) -65536.0))
            (if (< (-> self angle) -65536.0) (+! (-> self angle) 65536.0))
            (set! a (-> self angle))
            )
          )
        (quaternion-axis-angle! q (-> self axis x) (-> self axis y) (-> self axis z) a)
        (quaternion*! (-> self root quat) q (-> self orig-quat))
        (quaternion-normalize! (-> self root quat))
        ;; a swing hangs from its main joint: that point stays where it is
        (vector-orient-by-quat! v (-> self pivot) q)
        (vector-! v (-> self pivot) v)
        (vector+! (-> self root trans) (-> self base) v)
        )
      )
    )
  :code (behavior ()
    (until #f
      (if (!= (-> self rate) 0.0)
          (ja :num! (loop! (-> self rate)))
          )
      (suspend)
      )
    #f
    )
  :post ja-post
  )

"
    );
  }
  if crates {
    let ty = format!("{level}-j1-crate");
    let _ = write!(
      o,
      ";; Jak 1's crates: Jak 3's crate (its breaking, what it holds) wearing Jak 1's model, a sphere
;; for its collision (Jak 1's model has no collision mesh)
(deftype {ty} (crate)
  ((size  vector  :inline))
  )

(defmethod init-collision! ((this {ty}))
  (let ((s5-0 (new 'process 'collide-shape-moving this (collide-list-enum usually-hit-by-player))))
    (set! (-> s5-0 dynam) (copy *standard-dynamics* 'process))
    (set! (-> s5-0 reaction) cshape-reaction-default)
    (set! (-> s5-0 no-reaction)
          (the-as (function collide-shape-moving collide-query vector vector object) nothing)
          )
    (let ((v1-6 (new 'process 'collide-shape-prim-sphere s5-0 (the-as uint 0))))
      (set! (-> v1-6 prim-core collide-as) (collide-spec crate notice-blue-eco-powerup))
      (set! (-> v1-6 prim-core collide-with) (collide-spec jak player-list tobot))
      (set! (-> v1-6 prim-core action) (collide-action solid rideable))
      (set! (-> v1-6 transform-index) 3)
      (set-vector! (-> v1-6 local-sphere) 0.0 3072.0 0.0 (-> *CRATE-bank* COLLIDE_RADIUS))
      (set! (-> s5-0 total-prims) (the-as uint 1))
      (set! (-> s5-0 root-prim) v1-6)
      )
    (set! (-> s5-0 nav-radius) (* 0.75 (-> s5-0 root-prim local-sphere w)))
    (let ((v1-9 (-> s5-0 root-prim)))
      (set! (-> s5-0 backup-collide-as) (-> v1-9 prim-core collide-as))
      (set! (-> s5-0 backup-collide-with) (-> v1-9 prim-core collide-with))
      )
    (set! (-> s5-0 penetrated-by) (penetrate
                                    generic-attack
                                    lunge
                                    flop
                                    punch
                                    spin
                                    roll
                                    uppercut
                                    bonk
                                    tube
                                    flut-attack
                                    board
                                    mech
                                    mech-punch
                                    dark-skin
                                    dark-punch
                                    dark-smack
                                    flut
                                    knocked
                                    )
          )
    (set! (-> this root) s5-0)
    )
  0
  (none)
  )

(defmethod init-skel! ((this {ty}))
  (let ((m (res-lump-data (-> this entity) 'jle-prop (pointer float))))
    (initialize-skeleton
      this
      (the-as skeleton-group {skeleton})
      (the-as pair 0)
      )
    (set-vector! (-> this size) (-> m 6) (-> m 7) (-> m 8) 1.0)
    )
  (case (-> this look)
    (('iron)
     (set! (-> this root penetrated-by) (penetrate flop uppercut tube vehicle flut-attack board dark-skin explode))
     )
    (('steel)
     (set! (-> this root penetrated-by) (penetrate tube vehicle flut-attack board dark-skin explode))
     )
    (('darkeco)
     (when (= (-> this fact pickup-type) (pickup-type eco-pill-random))
       (set! (-> this fact pickup-type) (pickup-type none))
       (set! (-> this fact pickup-amount) 0.0)
       )
     )
    )
  (vector-copy! (-> this base) (-> this root trans))
  (crate-post)
  (nav-mesh-connect-from-ent this)
  (none)
  )

;; its size kept as Jak's landing squashes it
(defmethod smush-update! ((this {ty}))
  (let ((f0-0 (update! (-> this smush))))
    (set! (-> this root scale x) (* (-> this size x) (+ 1.0 (/ f0-0 -2))))
    (set! (-> this root scale y) (* (-> this size y) (+ 1.0 f0-0)))
    (set! (-> this root scale z) (* (-> this size z) (+ 1.0 (/ f0-0 -2))))
    )
  0
  (none)
  )

"
    );
  }
  out.code = o;
  Ok(out)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn jak1_props_move_and_break() {
    // the water wheels play their animation, the sails turn, the crates break
    let wheel = jak1_motion("windmill-one").unwrap();
    assert!(wheel.animation == 0.5 && wheel.turn == 0.0);
    let sail = jak1_motion("windmill-sail").unwrap();
    assert!(sail.axis == "x" && sail.turn == 22.5);
    assert!(jak1_motion("ropebridge").is_none());
    assert!(jak1_break("barrel").is_some() && jak1_break("windmill-one").is_none());
    // a crate's data: iron with a scout fly (an orb), steel with 3 orbs (iron), blue eco
    let fly = jak1_crate_break(&json!({"crate-type": "'iron", "eco-info": [8, 393291]}));
    assert!(fly.strength == "iron" && fly.contents == "orbs" && fly.count == 1.0);
    let orbs = jak1_crate_break(&json!({"crate-type": "'steel", "eco-info": [5, 3]}));
    assert!(orbs.strength == "iron" && orbs.count == 3.0);
    let blue = jak1_crate_break(&json!({"eco-info": [3, 1]}));
    assert!(blue.strength == "wood" && blue.contents == "eco-blue");
    // a scout fly in a crate saying nothing (the village's): iron, as Jak 1 makes it; an iron one
    // holding eco: wood
    assert_eq!(jak1_crate_look(&json!({"eco-info": [8, 75]})), "iron");
    assert_eq!(
      jak1_crate_look(&json!({"crate-type": "'iron", "eco-info": [3, 1]})),
      "wood"
    );
    // a prop's settings: its type's by default, the decor's once set (all zero: still)
    let p = json!({"og_prop_of": "windmill-sail", "og_decor": {"collision": {"kind": "none"}}});
    assert!(active(&p).0.is_some());
    let still = json!({"og_prop_of": "windmill-sail",
      "og_decor": {"motion": {"axis": "x", "turn": 0, "sway": 0, "animation": 0}}});
    assert!(active(&still).0.is_none());
    let unbreakable = json!({"og_prop_of": "barrel", "og_decor": {"break": {"strength": "none"}}});
    assert!(active(&unbreakable).1.is_none());
  }

  #[test]
  fn a_model_file_keeps_one_animation_retimed() {
    // an idle of two keys 6 s apart, an animation of one key: the idle kept, its keys 1/60 s
    // apart (the last a hair later), played at a sixth of a key a second as Jak 1 does
    let mut bin = Vec::new();
    for v in [0.0f32, 6.0, 0.0] {
      bin.extend_from_slice(&v.to_le_bytes());
    }
    let json = json!({
      "asset": {"version": "2.0"},
      "buffers": [{"byteLength": 12}],
      "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 8},
                      {"buffer": 0, "byteOffset": 8, "byteLength": 4}],
      "accessors": [{"bufferView": 0, "componentType": 5126, "count": 2, "type": "SCALAR"},
                    {"bufferView": 1, "componentType": 5126, "count": 1, "type": "SCALAR"}],
      "nodes": [{"name": "m"}, {"name": "align"}, {"name": "prejoint", "children": [3]},
                {"name": "main", "translation": [0.0, 1.5, 0.0]}],
      "skins": [{"joints": [1, 2, 3]}],
      "animations": [
        {"name": "m-still", "samplers": [{"input": 1, "output": 1}], "channels": []},
        {"name": "m-idle", "samplers": [{"input": 0, "output": 0}], "channels": []}
      ]
    });
    let src = write_glb(&json, bin);
    let (out, rate, pivot) = actor_glb(&src).unwrap();
    let (j, b) = parse_glb(&out).unwrap();
    assert_eq!(j["animations"].as_array().unwrap().len(), 1);
    assert_eq!(j["animations"][0]["name"], "m-idle");
    let input = j["animations"][0]["samplers"][0]["input"].as_u64().unwrap() as usize;
    let t = floats(&j, &b, input);
    assert!(t.len() == 2 && t[0] == 0.0 && (t[1] - (1.0 / 60.0 + 1e-4)).abs() < 1e-6);
    assert!((rate - (1.0 / 6.0) / 60.0).abs() < 1e-6);
    assert!((pivot.y - 1.5).abs() < 1e-6);
    // with no animation that moves: none left
    let mut j2 = json.clone();
    j2["animations"].as_array_mut().unwrap().remove(1);
    let (still, rate, _) = actor_glb(&write_glb(&j2, b.clone())).unwrap();
    assert!(parse_glb(&still).unwrap().0.get("animations").is_none() && rate == 0.0);
  }

  #[test]
  fn jak1_props_exported_as_actors() {
    use crate::io::game_export::{LevelExportOptions, export_level};
    use crate::io::test_library::{make_box, temp_dir};
    use crate::scene::{Node, NodeKind};
    let tmp = temp_dir("prop-actors");
    let model = tmp.join("model-lod0.glb");
    let json = json!({"asset": {"version": "2.0"}, "nodes": [{"name": "m"}]});
    std::fs::write(&model, write_glb(&json, Vec::new())).unwrap();
    let file = model.to_string_lossy().to_string();
    // two sails that turn, an iron crate holding two orbs, a rope bridge that stays decor
    let mut d = Scene::new();
    for (name, prop, x) in [
      ("windmill-sail", "windmill-sail", 0.0),
      ("windmill-sail", "windmill-sail", 30.0),
      ("crate-iron", "crate", 10.0),
      ("ropebridge", "ropebridge", 20.0),
    ] {
      let mut n = Node {
        name: name.into(),
        kind: NodeKind::Render,
        mesh: Some(make_box(name, -1)),
        ..Default::default()
      };
      n.local.t = Vec3::new(x, 0.0, 0.0);
      n.extras = json!({"og_prop_of": prop, "og_decor": {"collision": {"kind": "box"}}});
      if prop == "crate" {
        n.extras["og_decor"]["break"] = json!({"strength": "iron", "contents": "orbs", "count": 2});
      }
      d.add(n);
    }
    d.begin_frame();
    let o = LevelExportOptions {
      name: "my-props".into(),
      nickname: "mpr".into(),
      iso_name: "MYPROPS".into(),
      folder: tmp.join("export").to_string_lossy().into(),
      prop_models: ["windmill-sail", "crate-iron", "ropebridge"]
        .map(|m| (m.to_string(), file.clone()))
        .into_iter()
        .collect(),
      ..Default::default()
    };
    // a model of an export before, which this one has no prop of
    let models_dir = tmp.join("export/custom_assets/jak3/models/custom_levels");
    std::fs::create_dir_all(&models_dir).unwrap();
    std::fs::write(models_dir.join("j1-gone.glb"), b"old").unwrap();
    export_level(&d, None, &o).expect("exported");
    assert!(!models_dir.join("j1-gone.glb").exists());
    let level = tmp.join("export/custom_assets/jak3/levels/my-props");
    let text = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
    let jsonc = text(&level.join("my-props.jsonc"));
    assert!(jsonc.contains("\"custom_models\": [\"j1-windmill-sail\", \"j1-crate-iron\"]"));
    assert!(jsonc.contains("\"name\":\"my-props-windmill-sail-2\""));
    assert!(jsonc.contains("\"crate-type\":\"'iron\",\"eco-info\":[\"int32\",24,2]"));
    assert!(text(&level.join("my-props.gd")).contains("\"j1-windmill-sail-ag.go\""));
    assert!(
      tmp
        .join("export/custom_assets/jak3/models/custom_levels/j1-crate-iron.glb")
        .is_file()
    );
    let code = text(&tmp.join("export/goal_src/jak3/levels/my-props/my-props-obs.gc"));
    assert!(code.contains("(deftype my-props-j1-prop (process-drawable)"));
    assert!(code.contains("(deftype my-props-j1-crate (crate)"));
    assert!(code.contains("(defskelgroup *my-props-prop-1-sg* j1-crate-iron 0 2"));
    assert!(text(&tmp.join("export/README.md")).contains("(build-actor \"j1-windmill-sail\")"));
    // the decor keeps the bridge; the sails are actors, their boxes kept; the crate's is not
    let decor =
      String::from_utf8_lossy(&std::fs::read(level.join("my-props.glb")).unwrap_or_default())
        .to_string();
    assert!(decor.contains("ropebridge") && decor.contains("windmill-sail-collision-box"));
    assert!(!decor.contains("crate-iron"));
  }
}
