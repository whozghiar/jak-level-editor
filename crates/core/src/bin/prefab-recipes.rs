//! prefab-recipes: the recipes of the prefabs (crates/core/src/io/recipes.rs), on the author's
//! machine, from their extracted levels.
//!
//!   prefab-recipes update [--library <dir>] [--recipes <dir>] [--keep] [<filter>...]
//!       each prefab of <library>/prefabricated (whose path contains one of the filters, all
//!       without), told as its recipe in <recipes>/<its path>.json, then baked again from it into
//!       target/recipe-check/ and compared with it. A prefab whose recipe could carry the game's
//!       data (an element named as a piece of the game but not made of its triangles) or whose
//!       bake differs gets no recipe: the command says why and ends in failure.
//!   prefab-recipes bake [--library <dir>] [--recipes <dir>]
//!       the recipes baked into the library's prefabs that are missing or out of date (what the
//!       editor does for its users).
//!   prefab-recipes check [--library <dir>] [--recipes <dir>]
//!       every prefab of the library has its recipe, every recipe its prefab.
//!
//! Defaults: --library library, --recipes data/prefabs (run from the repository's root).

use std::path::{Path, PathBuf};
use std::time::Instant;

use jle_core::io::recipes::{
  DecomposeReport, Hints, Levels, Recipe, bake, compare, decompose, ensure_baked, list_recipes,
  write_texture,
};

fn main() {
  let args: Vec<String> = std::env::args().skip(1).collect();
  let mut library = PathBuf::from("library");
  let mut recipes = PathBuf::from("data/prefabs");
  let mut filters = Vec::new();
  let mut keep = false;
  let mut cmd = String::new();
  let mut i = 0;
  while i < args.len() {
    match args[i].as_str() {
      "--library" => {
        i += 1;
        library = PathBuf::from(&args[i]);
      }
      "--recipes" => {
        i += 1;
        recipes = PathBuf::from(&args[i]);
      }
      "--keep" => keep = true,
      a if cmd.is_empty() => cmd = a.to_string(),
      a => filters.push(a.replace('\\', "/")),
    }
    i += 1;
  }
  let code = match cmd.as_str() {
    "update" => update(&library, &recipes, &filters, keep),
    "bake" => bake_all(&library, &recipes),
    "check" => check(&library, &recipes),
    "names" => names(&library, &filters),
    "audit" => audit(&library, &recipes, &filters),
    _ => {
      eprintln!(
        "usage: prefab-recipes update|bake|check [--library <dir>] [--recipes <dir>] [<filter>...]"
      );
      2
    }
  };
  std::process::exit(code);
}

/// the prefab .glb files of the library, with their paths under prefabricated/
fn prefabs(prefab_dir: &Path) -> Vec<(PathBuf, String)> {
  let mut out = Vec::new();
  fn walk(d: &Path, root: &Path, out: &mut Vec<(PathBuf, String)>) {
    let Ok(rd) = std::fs::read_dir(d) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.path());
    for e in entries {
      let p = e.path();
      if p.is_dir() {
        walk(&p, root, out);
      } else if p.extension().is_some_and(|x| x == "glb") {
        let rel = p
          .strip_prefix(root)
          .unwrap()
          .to_string_lossy()
          .replace('\\', "/");
        out.push((p, rel));
      }
    }
  }
  walk(prefab_dir, prefab_dir, &mut out);
  out
}

fn recipe_path(recipes: &Path, rel: &str) -> PathBuf {
  recipes.join(rel.trim_end_matches(".glb").to_string() + ".json")
}

/// the levels the author's recipe sets and the game's prefab list take pieces from
fn hints(repo: &Path) -> Hints {
  let mut h = Hints::default();
  let mut add = |piece: &str, game: &str, level: &str| {
    let v = h
      .piece_levels
      .entry(jle_core::io::recipes::base_name(piece))
      .or_default();
    let s = [game.to_string(), level.to_string()];
    if !v.contains(&s) {
      v.push(s);
    }
  };
  // tools/level_prefabs/recipes_*.py's output
  if let Ok(rd) = std::fs::read_dir(repo.join(".cache").join("level-prefabs")) {
    for e in rd.flatten() {
      let p = e.path();
      if !p
        .file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with("recipes-"))
      {
        continue;
      }
      let Ok(text) = std::fs::read_to_string(&p) else {
        continue;
      };
      let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        continue;
      };
      let Some(o) = v.as_object() else { continue };
      for (_, r) in o {
        let game = r.get("game").and_then(|x| x.as_str()).unwrap_or("jak3");
        let level = r.get("level").and_then(|x| x.as_str()).unwrap_or("");
        for pc in r
          .get("pieces")
          .and_then(|x| x.as_array())
          .into_iter()
          .flatten()
        {
          let Some(a) = pc.as_array() else { continue };
          let name = a.first().and_then(|x| x.as_str()).unwrap_or("");
          let g = a.get(2).and_then(|x| x.as_str()).unwrap_or(game);
          let l = a.get(3).and_then(|x| x.as_str()).unwrap_or(level);
          if !name.is_empty() && !l.is_empty() {
            add(name, g, l);
          }
        }
      }
    }
  }
  // tools/level_prefabs/game_prefabs.json: the nodes of each game prefab, by level
  if let Ok(text) = std::fs::read_to_string(
    repo
      .join("tools")
      .join("level_prefabs")
      .join("game_prefabs.json"),
  ) && let Ok(v) = serde_json::from_str::<serde_json::Value>(&text)
  {
    for e in v
      .get("prefabs")
      .and_then(|x| x.as_array())
      .into_iter()
      .flatten()
    {
      let game = e.get("game").and_then(|x| x.as_str()).unwrap_or("jak3");
      if let Some(nodes) = e.get("nodes").and_then(|x| x.as_object()) {
        for (level, list) in nodes {
          for n in list.as_array().into_iter().flatten() {
            if let Some(s) = n.as_str() {
              add(s, game, level);
            }
          }
        }
      }
    }
  }
  h
}

/// Every level of the library: the names of its nodes with a mesh (their piece names) and of its
/// pictures, from the JSON of each level's decor file; kept in target/recipe-index.json while the
/// library's files are the same
fn library_index(library: &Path, h: &mut Hints) {
  #[derive(serde::Deserialize)]
  struct Named {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    mesh: Option<serde_json::Value>,
  }
  #[derive(serde::Deserialize)]
  struct Gltf {
    #[serde(default)]
    nodes: Vec<Named>,
    #[serde(default)]
    images: Vec<Named>,
  }
  let cache = PathBuf::from("target").join("recipe-index-2.json");
  // the decor files and their times: the cache's key
  let mut files = Vec::new();
  let time = |f: &Path| -> Option<u64> {
    std::fs::metadata(f)
      .ok()?
      .modified()
      .ok()?
      .duration_since(std::time::UNIX_EPOCH)
      .ok()
      .map(|d| d.as_secs())
  };
  for game in ["jak3", "jak2", "jak1"] {
    let Ok(rd) = std::fs::read_dir(library.join(game)) else {
      continue;
    };
    for e in rd.flatten() {
      let level = e.file_name().to_string_lossy().to_string();
      // its decor, and its actors' models ("<level>/models/<file>", a source of their own)
      let f = e
        .path()
        .join("decor")
        .join(format!("{level}-background.glb"));
      if let Some(t) = time(&f) {
        files.push((game.to_string(), level.clone(), f, t));
      }
      if let Ok(md) = std::fs::read_dir(e.path().join("models")) {
        for m in md.flatten() {
          let mp = m.path();
          if mp.extension().is_some_and(|x| x == "glb")
            && let Some(t) = time(&mp)
          {
            let stem = mp.file_stem().unwrap().to_string_lossy().to_string();
            files.push((game.to_string(), format!("{level}/models/{stem}"), mp, t));
          }
        }
      }
    }
  }
  files.sort();
  let key = format!("{}:{}", files.len(), files.iter().map(|f| f.3).sum::<u64>());
  let mut pieces: std::collections::HashMap<String, Vec<[String; 2]>> = Default::default();
  let mut textures: std::collections::HashMap<String, Vec<[String; 2]>> = Default::default();
  let cached = std::fs::read_to_string(&cache)
    .ok()
    .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
    .filter(|v| v.get("key").and_then(|k| k.as_str()) == Some(key.as_str()));
  if let Some(v) = cached {
    pieces = serde_json::from_value(v["pieces"].clone()).unwrap_or_default();
    textures = serde_json::from_value(v["textures"].clone()).unwrap_or_default();
  } else {
    println!("reading the {} levels' names (once)...", files.len());
    for (game, level, f, _) in &files {
      use std::io::Read;
      let Ok(mut fh) = std::fs::File::open(f) else {
        continue;
      };
      let mut head = [0u8; 20];
      if fh.read_exact(&mut head).is_err() {
        continue;
      }
      let jl = u32::from_le_bytes(head[12..16].try_into().unwrap()) as usize;
      let mut js = vec![0u8; jl];
      if fh.read_exact(&mut js).is_err() {
        continue;
      }
      let Ok(g) = serde_json::from_slice::<Gltf>(&js) else {
        continue;
      };
      let at = [game.clone(), level.clone()];
      let mut seen = std::collections::HashSet::new();
      for n in &g.nodes {
        if let (Some(name), Some(_)) = (&n.name, &n.mesh) {
          for b in [
            jle_core::io::recipes::base_name(name),
            jle_core::io::recipes::loose_name(name),
          ] {
            if seen.insert(b.clone()) {
              pieces.entry(b).or_default().push(at.clone());
            }
          }
        }
      }
      let mut seen_tex = std::collections::HashSet::new();
      for im in &g.images {
        if let Some(name) = &im.name
          && seen_tex.insert(name.clone())
        {
          textures.entry(name.clone()).or_default().push(at.clone());
        }
      }
    }
    let _ = std::fs::create_dir_all("target");
    let _ = std::fs::write(
      &cache,
      serde_json::json!({"key": key, "pieces": pieces, "textures": textures}).to_string(),
    );
  }
  for (k, v) in pieces {
    let e = h.piece_levels.entry(k).or_default();
    for s in v {
      if !e.contains(&s) {
        e.push(s);
      }
    }
  }
  h.texture_levels = textures;
}

fn update(library: &Path, recipes: &Path, filters: &[String], keep: bool) -> i32 {
  let prefab_dir = library.join("prefabricated");
  let repo = std::env::current_dir().unwrap();
  let mut h = hints(&repo);
  library_index(library, &mut h);
  let mut levels = Levels::new(library);
  levels.keep = 12;
  let check_dir = repo.join("target").join("recipe-check");
  let mut list: Vec<(PathBuf, String)> = prefabs(&prefab_dir)
    .into_iter()
    .filter(|(_, rel)| filters.is_empty() || filters.iter().any(|f| rel.contains(f.as_str())))
    .collect();
  // by folder, so that the levels of a folder are read once
  list.sort_by(|a, b| a.1.cmp(&b.1));
  let (mut ok, mut failed) = (0, 0);
  let t0 = Instant::now();
  for (k, (path, rel)) in list.iter().enumerate() {
    let mut rep = DecomposeReport::default();
    let r = match decompose(path, rel, &mut levels, &h, &mut rep) {
      Ok(r) => r,
      Err(e) => {
        println!("FAIL {rel}: {e}");
        failed += 1;
        continue;
      }
    };
    if !rep.suspects.is_empty() {
      println!(
        "FAIL {rel}: {} element(s) named as pieces of the game are not made of their triangles (they could carry the game's data): {}",
        rep.suspects.len(),
        rep
          .suspects
          .iter()
          .take(8)
          .cloned()
          .collect::<Vec<_>>()
          .join(", ")
      );
      failed += 1;
      continue;
    }
    // its own textures, files of the project; baked again, compared
    let textures = recipes.join("textures");
    if let Some(e) = rep
      .textures
      .iter()
      .find_map(|t| write_texture(&textures, t).err())
    {
      println!("FAIL {rel}: {e}");
      failed += 1;
      continue;
    }
    let out = check_dir.join(rel);
    if let Err(e) = bake(&r, &mut levels, &out, &textures) {
      println!("FAIL {rel}: its recipe does not bake: {e}");
      failed += 1;
      continue;
    }
    let diffs = match compare(path, &out) {
      Ok(d) => d,
      Err(e) => vec![e],
    };
    if !diffs.is_empty() {
      println!(
        "FAIL {rel}: baked from its recipe it differs: {}",
        diffs
          .iter()
          .take(6)
          .map(|s| s.as_str())
          .collect::<Vec<_>>()
          .join("; ")
      );
      failed += 1;
      continue;
    }
    let dest = recipe_path(recipes, rel);
    if let Some(d) = dest.parent() {
      let _ = std::fs::create_dir_all(d);
    }
    if let Err(e) = std::fs::write(&dest, r.to_text()) {
      println!("FAIL {rel}: {e}");
      failed += 1;
      continue;
    }
    ok += 1;
    let mut notes = Vec::new();
    if !rep.colors_kept.is_empty() {
      notes.push(format!("{} with listed colors", rep.colors_kept.len()));
    }
    println!(
      "ok   {rel}: {} pieces, {} own{}  [{}/{} {:.0}s]",
      rep.pieces,
      rep.own,
      if notes.is_empty() {
        String::new()
      } else {
        format!(" ({})", notes.join(", "))
      },
      k + 1,
      list.len(),
      t0.elapsed().as_secs_f32()
    );
    if !keep {
      let _ = std::fs::remove_file(&out);
    }
  }
  println!("{ok} recipe(s) written, {failed} prefab(s) without a recipe");
  if failed > 0 { 1 } else { 0 }
}

fn bake_all(library: &Path, recipes: &Path) -> i32 {
  let rep = ensure_baked(recipes, library, &library.join("prefabricated"), |d, t| {
    if d % 50 == 0 || d == t {
      println!("{d}/{t}");
    }
  });
  println!(
    "{} baked, {} up to date, {} waiting for a game's levels, {} failed",
    rep.baked.len(),
    rep.up_to_date,
    rep.missing_game.len(),
    rep.failed.len()
  );
  for (f, e) in &rep.failed {
    println!("FAIL {f}: {e}");
  }
  if rep.failed.is_empty() { 0 } else { 1 }
}

fn check(library: &Path, recipes: &Path) -> i32 {
  let prefab_dir = library.join("prefabricated");
  let mut missing = Vec::new();
  for (_, rel) in prefabs(&prefab_dir) {
    if !recipe_path(recipes, &rel).is_file() {
      missing.push(rel);
    }
  }
  let mut orphans = Vec::new();
  for p in list_recipes(recipes) {
    match Recipe::load(&p) {
      Ok(r) => {
        if !prefab_dir.join(&r.file).is_file() {
          orphans.push(r.file);
        }
      }
      Err(e) => orphans.push(e),
    }
  }
  for m in &missing {
    println!("no recipe: {m}");
  }
  for o in &orphans {
    println!("recipe without its prefab: {o}");
  }
  println!(
    "{} prefab(s) without a recipe, {} recipe(s) without a prefab",
    missing.len(),
    orphans.len()
  );
  if missing.is_empty() { 0 } else { 1 }
}

/// names <game> <level> <text>: the level's nodes as the editor reads them, whose name holds <text>
fn names(library: &Path, args: &[String]) -> i32 {
  let mut levels = Levels::new(library);
  let lvl = match levels.get(&args[0], &args[1]) {
    Ok(l) => l,
    Err(e) => {
      println!("{e}");
      return 1;
    }
  };
  for n in &lvl.scene.nodes {
    if n.name.contains(args[2].as_str()) {
      println!(
        "{} parent {} kind {:?} mesh {}",
        n.name,
        n.parent,
        n.kind,
        n.mesh.as_ref().map(|m| m.prims.len()).unwrap_or(0)
      );
    }
  }
  println!(
    "{} nodes, {} with a mesh",
    lvl.scene.nodes.len(),
    lvl.scene.nodes.iter().filter(|n| n.mesh.is_some()).count()
  );
  0
}

/// The recipes' elements told by their own triangles whose shapes are the game's (20% or more of
/// their distinctive triangles: audit_own): the game's geometry the recipe would carry
fn audit(library: &Path, recipes: &Path, filters: &[String]) -> i32 {
  let mut levels = Levels::new(library);
  levels.keep = 12;
  let mut found = 0;
  for path in list_recipes(recipes) {
    let rel = path
      .strip_prefix(recipes)
      .unwrap_or(&path)
      .to_string_lossy()
      .replace('\\', "/");
    if !filters.is_empty() && !filters.iter().any(|f| rel.contains(f.as_str())) {
      continue;
    }
    let r = match Recipe::load(&path) {
      Ok(r) => r,
      Err(e) => {
        println!("FAIL {rel}: {e}");
        continue;
      }
    };
    match jle_core::io::recipes::audit_own(&r, &mut levels) {
      Ok(list) => {
        for (name, big, game) in list {
          if big > 0 && game * 5 >= big {
            println!("GAME {rel}: {name}: {game} of {big} triangles");
            found += 1;
          }
        }
      }
      Err(e) => println!("FAIL {rel}: {e}"),
    }
  }
  println!("{found} element(s) with the game's shapes");
  if found > 0 { 1 } else { 0 }
}
