//! Projects of several levels (a world: Haven and the levels of Jak 1 beside it). The document
//! holds a group per level linked (`og_project`: that level's project file, relative to the
//! library; `og_level`: its name), each level read from its own project when the document opens
//! and written back into it when the document is saved: every level stays a project of its own,
//! which opens alone too. The document's own file keeps the groups without what they hold. Each
//! level is exported and tried in the game with the options of its last export
//! (LevelSettings::export).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::Editor;
use super::export::ExportResult;
use super::levels::{open_project, save_project};
use crate::i18n::tr;
use crate::io::game_export::LevelExportOptions;
use crate::io::nav_export::export_navmeshes;
use crate::math::Transform;
use crate::scene::{LevelSettings, NodeKind, Scene, Texture};
use crate::{log_info, log_warn, strf};

/// the group's link to a level's project
pub(crate) const K_LINK: &str = "og_project";
/// the linked level's own settings (its project's), kept on its group while the document is open
const K_SETTINGS: &str = "og_project_settings";

/// An export to run on a worker
pub(super) type ExportWork = Box<dyn FnOnce() -> ExportResult + Send>;

/// the project file of a link: relative to the library, else as written
pub(crate) fn linked_path(library: &str, link: &str) -> PathBuf {
  let p = Path::new(link);
  if p.is_absolute() {
    p.to_path_buf()
  } else {
    Path::new(library).join(p)
  }
}

/// the link to `path`: relative to the library when inside it
pub(crate) fn link_to(library: &str, path: &str) -> String {
  let rel = match (std::fs::canonicalize(library), std::fs::canonicalize(path)) {
    (Ok(root), Ok(full)) => full.strip_prefix(&root).ok().map(Path::to_path_buf),
    _ => None,
  };
  rel
    .map_or_else(|| path.to_string(), |r| r.to_string_lossy().into_owned())
    .replace('\\', "/")
}

/// the groups of the levels linked into `scene` (roots with a link)
pub(crate) fn linked_groups(scene: &Scene) -> Vec<u32> {
  scene
    .nodes
    .iter()
    .filter(|n| n.parent == 0 && n.kind == NodeKind::Group && n.extras[K_LINK].is_string())
    .map(|n| n.id)
    .collect()
}

/// A linked level's project read into its group (what the group held before replaced, the group
/// back at the origin: its moves were saved into the level), its settings kept on the group
pub(crate) fn read_linked_level(
  scene: &mut Scene,
  group: u32,
  library: &str,
) -> Result<(), String> {
  let link = scene
    .find(group)
    .and_then(|g| g.extras[K_LINK].as_str())
    .unwrap_or_default()
    .to_string();
  let mut level = Scene::new();
  open_project(&mut level, &linked_path(library, &link).to_string_lossy())?;
  let settings = level.settings.to_json();
  let held = scene.children(group);
  scene.remove(&held);
  let roots: HashSet<u32> = scene.append(level).into_iter().collect();
  for n in &mut scene.nodes {
    if roots.contains(&n.id) {
      n.parent = group;
    }
  }
  let g = scene.find_mut(group).ok_or("no group")?;
  g.local = Transform::default();
  g.extras[K_SETTINGS] = settings;
  Ok(())
}

/// The levels linked into `scene` read from their projects (projects/<world>/<world>.glb opened)
pub(crate) fn read_linked_levels(scene: &mut Scene, library: &str) {
  for g in linked_groups(scene) {
    if let Err(e) = read_linked_level(scene, g, library) {
      let name = scene.find(g).map(|n| n.name.clone()).unwrap_or_default();
      log_warn!(tr("log.linked_level_failed"), &name, &e);
    }
  }
}

/// A project's name (its settings' `project`) read from its file's header, "" for a level or a
/// file that cannot be read: the Projects menu lists the files that have one
pub(crate) fn project_title(glb: &Path) -> String {
  use std::io::Read;
  let read = || -> Option<String> {
    let mut f = std::fs::File::open(glb).ok()?;
    let mut head = [0u8; 20];
    f.read_exact(&mut head).ok()?;
    let len = u32::from_le_bytes(head[12..16].try_into().ok()?) as usize;
    let mut json = vec![0u8; len];
    f.read_exact(&mut json).ok()?;
    let j: Value = serde_json::from_slice(&json).ok()?;
    j["asset"]["extras"]["ogle"]["settings"]["project"]
      .as_str()
      .map(str::to_string)
  };
  read().unwrap_or_default()
}

/// the options of an export as a level keeps them (LevelSettings::export): not its folder nor its
/// start, found again each time
pub(crate) fn export_record(o: &LevelExportOptions) -> Value {
  let mut v = serde_json::to_value(o).unwrap_or_default();
  if let Some(m) = v.as_object_mut() {
    m.remove("folder");
    m.remove("start");
  }
  v
}

impl Editor {
  pub(crate) fn linked_groups(&self) -> Vec<u32> {
    linked_groups(&self.scene)
  }

  /// The level of the document a node is in: the group of the level added or linked holding it
  /// (its root group, og_level), else 0 (the document's own level)
  pub(crate) fn level_of(&self, id: u32) -> u32 {
    let mut n = self.scene.find(id);
    let mut guard = 0;
    while let Some(node) = n {
      if node.parent == 0 {
        return if node.id != id && node.extras.get("og_level").is_some() {
          node.id
        } else {
          0
        };
      }
      guard += 1;
      if guard > 10_000 {
        break;
      }
      n = self.scene.find(node.parent);
    }
    0
  }

  /// The level the Gameplay and Zones tabs place into: the one chosen while it is a level of the
  /// document, else 0 (the document's own)
  pub(crate) fn placing_level(&self) -> u32 {
    let g = self.target_level;
    let there = g != 0
      && self
        .scene
        .find(g)
        .is_some_and(|n| n.parent == 0 && n.extras.get("og_level").is_some());
    if there { g } else { 0 }
  }

  /// The level of the game a level of the document replaces: the document's own (group 0), a
  /// linked level's (its project's settings), else the one its last export replaced; "" for a
  /// level of the game added
  pub(crate) fn level_replaces(&self, group: u32) -> String {
    let (set, export) = if group == 0 {
      (
        Value::String(self.scene.settings.replaces.clone()),
        self.scene.settings.export["replaces"].clone(),
      )
    } else {
      match self.scene.find(group) {
        Some(g) => (
          g.extras[K_SETTINGS]["replaces"].clone(),
          g.extras[K_SETTINGS]["export"]["replaces"].clone(),
        ),
        None => (Value::Null, Value::Null),
      }
    };
    [set, export]
      .iter()
      .filter_map(Value::as_str)
      .find(|r| !r.is_empty())
      .unwrap_or_default()
      .to_string()
  }

  /// `set_level_replaces {group, level}`: the level of the game a level of the project replaces
  /// (ctyrenew in place of ctysluma), "" none: its settings and the options of its last export; a
  /// linked level's saved into its own project with the document. One undo step.
  pub fn set_level_replaces(&mut self, group: u32, level: &str) -> Result<(), String> {
    let linked = group == 0
      || self
        .scene
        .find(group)
        .is_some_and(|g| g.extras[K_LINK].is_string());
    if !linked {
      return Err(format!("{group}: not a level of the project's own"));
    }
    let before = self.level_replaces(group);
    if before == level {
      return Ok(());
    }
    let set = move |s: &mut Scene, to: &str| {
      let to = Value::String(to.to_string());
      if group == 0 {
        s.settings.replaces = to.as_str().unwrap_or_default().to_string();
        if s.settings.export.is_object() {
          s.settings.export["replaces"] = to;
        }
      } else if let Some(g) = s.find_mut(group) {
        if !g.extras[K_SETTINGS].is_object() {
          g.extras[K_SETTINGS] = serde_json::json!({});
        }
        let settings = &mut g.extras[K_SETTINGS];
        settings["replaces"] = to.clone();
        if settings["export"].is_object() {
          settings["export"]["replaces"] = to;
        }
      }
    };
    set(&mut self.scene, level);
    // the export's options made again for it (C++ m_export_level.clear())
    self.export.level.clear();
    let after = level.to_string();
    self.history.push(crate::history::HistoryEntry::new(
      tr("undo.replaces"),
      move |s| set(s, &before),
      move |s| set(s, &after),
    ));
    Ok(())
  }

  /// `new_project {name}`: a new document that is a project (the Projects menu), named `name`,
  /// saved at once in <library>/projects/<name>/; its levels added from Levels > Custom
  pub fn new_project(&mut self, name: &str) -> Result<String, String> {
    if name.trim().is_empty() {
      return Err(tr("save.bad_name").to_string());
    }
    self.new_level();
    self.scene.settings.project = name.trim().to_string();
    self.save_project_as(name.trim())
  }

  /// `create_project {name}`: a project's folder and file in <library>/projects/<name>/, its levels
  /// to come (Levels > Custom), the document left as it is. Its file's path.
  pub fn create_project(&self, name: &str) -> Result<String, String> {
    let folder = super::project::project_folder_name(name.trim());
    if folder.is_empty() {
      return Err(tr("save.bad_name").to_string());
    }
    let dir = Path::new(&self.projects_root()).join(&folder);
    let file = dir.join(format!("{folder}.glb"));
    if file.exists() {
      return Err(strf!(tr("project.exists"), &folder));
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut s = Scene::new();
    s.settings.level = "custom-level".into();
    s.settings.project = name.trim().to_string();
    // for the game chosen last (Prefs::game), as a new level
    s.settings.game = crate::scene::level_game(&crate::prefs::Prefs::get().game);
    let file = file.to_string_lossy().into_owned();
    save_project(&s, &file, &[])?;
    log_info!(tr("log.project_created"), name.trim(), &file);
    Ok(file)
  }

  /// The levels' files linked into the project's file (those not linked already), its file bare
  fn link_into_project(&self, project: &str, levels: &[String]) -> Result<(), String> {
    let library = self.library_dir();
    let mut s = Scene::new();
    open_project(&mut s, project)?;
    for file in levels {
      let link = link_to(&library, file);
      if s.nodes.iter().any(|n| n.extras[K_LINK] == link.as_str()) {
        continue;
      }
      let name = Path::new(file)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
      s.add(crate::scene::Node {
        name: name.clone(),
        extras: serde_json::json!({ "og_level": name, K_LINK: link }),
        ..Default::default()
      });
    }
    let bare = linked_groups(&s);
    save_project(&s, project, &bare)
  }

  /// `new_level_in_project {project, name}`: a new empty level of the project `project` (its file):
  /// saved in its folder, linked into it, opened
  pub fn new_level_in_project(&mut self, project: &str, name: &str) -> Result<String, String> {
    let folder = super::project::project_folder_name(name.trim());
    if folder.is_empty() {
      return Err(tr("save.bad_name").to_string());
    }
    let dir = Path::new(project)
      .parent()
      .ok_or("no folder")?
      .join(&folder);
    let file = dir.join(format!("{folder}.glb"));
    if file.exists() {
      return Err(strf!(tr("project.exists"), &folder));
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = file.to_string_lossy().into_owned();
    self.new_level();
    self.save_project_files(&file)?;
    self.link_into_project(project, std::slice::from_ref(&file))?;
    Ok(file)
  }

  /// `gather_into_project {project?, name?}`: the levels of the document (the one open and those
  /// linked into it; the game's left as they are) moved into a project, `project` (its file) or a
  /// new one named `name`, linked into it, the project opened. The document is saved first (a
  /// level of the game becomes <level>_custom).
  pub fn gather_into_project(&mut self, project: &str, name: &str) -> Result<String, String> {
    if !self.document_open() {
      return Err(tr("export.no_document").to_string());
    }
    if !self.scene.settings.project.is_empty() {
      return Err(tr("project.gather.is_project").to_string());
    }
    // saved: the level open and the levels linked into it written in their files
    if self.project_path.is_empty() {
      let name = self.custom_level_name();
      self.save_project_as(&name)?;
    } else {
      let path = self.project_path.clone();
      self.save_project_files(&path)?;
    }
    let target = if project.is_empty() {
      self.create_project(name)?
    } else {
      project.to_string()
    };
    let into = Path::new(&target)
      .parent()
      .ok_or("no folder")?
      .to_path_buf();
    let same = |a: &Path, b: &Path| {
      let a = std::fs::canonicalize(a).ok();
      a.is_some() && a == std::fs::canonicalize(b).ok()
    };
    let mut files = vec![self.project_path.clone()];
    files.extend(self.linked_groups().iter().map(|&g| self.linked_file(g)));
    let mut moved = Vec::new();
    for file in files {
      let p = Path::new(&file);
      let (Some(dir), Some(file_name)) = (p.parent(), p.file_name()) else {
        continue;
      };
      if dir.parent().is_some_and(|parent| same(parent, &into)) {
        moved.push(file.clone()); // in the project already
        continue;
      }
      if std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(format!("{}: a link, not moved", dir.display()));
      }
      let to_dir = into.join(dir.file_name().unwrap_or_default());
      if to_dir.exists() {
        return Err(strf!(
          tr("project.exists"),
          &to_dir.to_string_lossy().into_owned()
        ));
      }
      // out of the project it was in
      if let Some(old) = dir.parent()
        && let Some(old_name) = old.file_name()
      {
        let old_file = old.join(format!("{}.glb", old_name.to_string_lossy()));
        if !project_title(&old_file).is_empty() {
          let link = link_to(&self.library_dir(), &file);
          let old_file = old_file.to_string_lossy().into_owned();
          let mut s = Scene::new();
          open_project(&mut s, &old_file)?;
          let gone: Vec<u32> = s
            .nodes
            .iter()
            .filter(|n| n.extras[K_LINK] == link.as_str())
            .map(|n| n.id)
            .collect();
          s.remove(&gone);
          let bare = linked_groups(&s);
          save_project(&s, &old_file, &bare)?;
        }
      }
      std::fs::rename(dir, &to_dir).map_err(|e| format!("{}: {e}", dir.display()))?;
      moved.push(to_dir.join(file_name).to_string_lossy().into_owned());
    }
    self.link_into_project(&target, &moved)?;
    self.open_project_file(&target)?;
    Ok(target)
  }

  /// The name a level of the game becomes once changed: <level>_custom (then -2, -3... when taken)
  pub(crate) fn custom_level_name(&self) -> String {
    let base = format!("{}_custom", self.scene.settings.level);
    let root = PathBuf::from(self.projects_root());
    let taken = |n: &str| root.join(super::project::project_folder_name(n)).exists();
    let mut name = base.clone();
    let mut k = 2;
    while taken(&name) {
      name = format!("{base}-{k}");
      k += 1;
    }
    name
  }

  /// A level of the game changed (the first change of a level opened from the library): it becomes
  /// a level of yours at once, saved as <level>_custom with no project (Levels > Custom)
  pub(crate) fn keep_game_level_edits(&mut self) {
    let s = &self.scene.settings;
    if !self.write_prefs // the tests
      || !self.document_open()
      || !self.project_path.is_empty()
      || !s.project.is_empty()
      || s.level.is_empty()
      || s.level == "custom-level"
      || !self.unsaved()
    {
      return;
    }
    let level = s.level.clone();
    let name = self.custom_level_name();
    match self.save_project_as(&name) {
      Ok(path) => log_info!(tr("log.game_level_custom"), &level, &path),
      Err(e) => log_warn!("%s: %s", &name, &e),
    }
  }

  /// the linked level's project file
  fn linked_file(&self, group: u32) -> String {
    let link = self
      .scene
      .find(group)
      .and_then(|g| g.extras[K_LINK].as_str())
      .unwrap_or_default();
    linked_path(&self.library_dir(), link)
      .to_string_lossy()
      .into_owned()
  }

  /// A linked level as the document of its own project: its nodes at the root, where they are in
  /// the world, its settings; the other levels' textures left empty (none of its materials uses
  /// them). Its nodes keep their ids.
  pub(crate) fn linked_scene(&self, group: u32) -> Scene {
    let sc = &self.scene;
    let keep: HashSet<u32> = sc.descendants(group).into_iter().collect();
    let w = sc.world_of(group);
    let mut s = Scene::new();
    s.settings = LevelSettings::from_json(
      &sc
        .find(group)
        .map(|g| g.extras[K_SETTINGS].clone())
        .unwrap_or_default(),
    );
    s.materials = sc.materials.clone();
    let mut used = vec![false; sc.textures.len()];
    for n in sc.nodes.iter().filter(|n| keep.contains(&n.id)) {
      let mut n = n.clone();
      if n.parent == group {
        n.parent = 0;
        n.local = Transform::from_matrix(&(w * n.local.matrix()));
      }
      for p in n.mesh.iter().flat_map(|m| &m.prims) {
        let t = sc
          .materials
          .get(p.material as usize)
          .map_or(-1, |m| m.texture);
        if t >= 0
          && let Some(u) = used.get_mut(t as usize)
        {
          *u = true;
        }
      }
      s.add(n);
    }
    s.textures = sc
      .textures
      .iter()
      .zip(&used)
      .map(|(t, &u)| {
        if u {
          t.clone()
        } else {
          Texture {
            name: t.name.clone(),
            ..Default::default()
          }
        }
      })
      .collect();
    s
  }

  /// Each linked level written back into its own project (its .glb and its nav meshes); a level
  /// that could not be read (its group empty) is left as it is on disk
  pub(crate) fn save_linked_levels(&mut self) -> Result<(), String> {
    for g in self.linked_groups() {
      if self.scene.children(g).is_empty() {
        continue;
      }
      let path = self.linked_file(g);
      let level = self.linked_scene(g);
      save_project(&level, &path, &[]).map_err(|e| format!("{path}: {e}"))?;
      let p = Path::new(&path);
      let stem = p.file_stem().unwrap_or_default().to_string_lossy();
      let nav = p.with_file_name(format!("{stem}-nav.json"));
      if level.nodes.iter().any(|n| n.kind == NodeKind::NavMesh) {
        if let Err(e) = export_navmeshes(&level, &nav, self.nav.first_aid) {
          log_warn!(tr("log.navmesh_export_failed"), e);
        }
      } else if nav.exists() {
        let _ = std::fs::remove_file(&nav);
      }
      log_info!(tr("log.project_saved"), &path);
    }
    Ok(())
  }

  /// The export of a linked level with the options of its last export (its name, nickname, the
  /// level it replaces...), into `folder` ("": its own export folder, exports/<world>/<level>/), to
  /// run on a worker; its options kept as its last
  pub(super) fn linked_export_work(
    &mut self,
    group: u32,
    folder: &str,
  ) -> Result<(ExportWork, LevelExportOptions), String> {
    let name = self
      .scene
      .find(group)
      .map(|g| g.name.clone())
      .unwrap_or_default();
    let (level, file) = (self.linked_scene(group), self.linked_file(group));
    let kept_scene = std::mem::replace(&mut self.scene, level);
    let kept_path = std::mem::replace(&mut self.project_path, file);
    let kept_export = (self.export.options.clone(), self.export.level.clone());
    let made = (|| {
      let defaults = self.default_export_options();
      let mut v = serde_json::to_value(&defaults).map_err(|e| e.to_string())?;
      if let Some(record) = self.scene.settings.export.as_object() {
        for (k, x) in record {
          v[k] = x.clone();
        }
      }
      let mut o: LevelExportOptions = serde_json::from_value(v).map_err(|e| e.to_string())?;
      o.start = defaults.start;
      if !folder.is_empty() {
        o.folder = folder.to_string();
      }
      if let Some(why) = self.export_check(&o) {
        return Err(strf!(tr("log.linked_level_export"), &name, tr(why)));
      }
      let work = self.export_work(o.clone())?;
      Ok((Box::new(work) as ExportWork, o))
    })();
    self.scene = kept_scene;
    self.project_path = kept_path;
    (self.export.options, self.export.level) = kept_export;
    let (work, o) = made?;
    if let Some(g) = self.scene.find_mut(group) {
      g.extras[K_SETTINGS]["export"] = export_record(&o);
    }
    Ok((work, o))
  }
}

/// Exports one after the other, the last one's result given back (the others' failure stops them)
pub(super) fn export_all(works: Vec<ExportWork>) -> ExportResult {
  let mut read = Vec::new();
  let mut last = (Err(tr("export.no_document").to_string()), String::new());
  for w in works {
    let (r, name, more) = w();
    read.extend(more);
    let failed = r.is_err();
    if let Ok(rep) = &r {
      log_info!(
        tr("log.exported_for_game"),
        &name,
        &rep.dir,
        rep.meshes,
        rep.actors
      );
    }
    last = (r.map_err(|e| format!("{name}: {e}")), name);
    if failed {
      break;
    }
  }
  (last.0, last.1, read)
}

#[cfg(test)]
mod tests {
  use serde_json::json;

  use super::*;
  use crate::math::Vec3;
  use crate::scene::Node;

  #[test]
  fn a_linked_level_is_read_from_its_project_and_written_back() {
    let dir = std::env::temp_dir().join(format!("jle-assembly-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("projects/world/a")).unwrap();
    let lib = dir.to_string_lossy().into_owned();
    let file = dir.join("projects/world/a/a.glb");
    let file = file.to_str().unwrap();
    // the level's own project: a group holding a group, replacing ctysluma
    let mut level = Scene::new();
    level.settings.level = "ctysluma".into();
    level.settings.replaces = "ctysluma".into();
    let g = level.add(Node {
      name: "house".into(),
      ..Default::default()
    });
    level.add(Node {
      name: "door".into(),
      parent: g,
      ..Default::default()
    });
    save_project(&level, file, &[]).unwrap();

    // linked into a world, by a path relative to the library
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.new_document();
    ed.library_root = lib.clone();
    let link = link_to(&lib, file);
    assert_eq!(link, "projects/world/a/a.glb");
    let group = ed.scene.add(Node {
      name: "a".into(),
      extras: json!({"og_level": "a", K_LINK: link}),
      ..Default::default()
    });
    read_linked_level(&mut ed.scene, group, &lib).unwrap();
    assert_eq!(ed.scene.descendants(group).len(), 2);
    assert_eq!(ed.linked_groups(), vec![group]);

    // moved in the world, then as its own project again: where it is, with its settings
    ed.scene.find_mut(group).unwrap().local.t = Vec3::new(5.0, 0.0, 0.0);
    let back = ed.linked_scene(group);
    assert_eq!(back.settings.replaces, "ctysluma");
    let house = back.nodes.iter().find(|n| n.name == "house").unwrap();
    assert_eq!(house.parent, 0);
    assert_eq!(house.local.t.x, 5.0);
    assert_eq!(
      back.nodes.iter().find(|n| n.name == "door").unwrap().parent,
      house.id
    );

    // saved: the level into its project, the world's file keeps the group alone
    ed.save_linked_levels().unwrap();
    let mut again = Scene::new();
    open_project(&mut again, file).unwrap();
    assert_eq!(again.nodes.len(), 2);
    let world = dir.join("projects/world/world.glb");
    save_project(&ed.scene, world.to_str().unwrap(), &[group]).unwrap();
    let mut w = Scene::new();
    open_project(&mut w, world.to_str().unwrap()).unwrap();
    assert_eq!(w.nodes.len(), 1);
    read_linked_levels(&mut w, &lib);
    let g = linked_groups(&w)[0];
    assert_eq!(w.descendants(g).len(), 2);
    // the group back at the origin: its move is in the level now
    assert_eq!(w.find(g).unwrap().local.t.x, 0.0);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn projects_are_folders_of_levels() {
    let dir = std::env::temp_dir().join(format!("jle-projects-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("projects")).unwrap();
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.library_root = dir.to_string_lossy().into_owned();
    // a project made apart from the document, a level made in it
    let world = ed.create_project("My World").unwrap();
    assert!(world.ends_with("My-World.glb"));
    assert_eq!(project_title(Path::new(&world)), "My World");
    let a = ed.new_level_in_project(&world, "harbor").unwrap();
    assert!(Path::new(&a).ends_with("My-World/harbor/harbor.glb"));
    assert_eq!(ed.project_path, a);
    // a level of its own (no project), with another level added, gathered into the project
    ed.new_level();
    ed.save_project_as("lonely").unwrap();
    ed.gather_into_project(&world, "").unwrap();
    assert!(dir.join("projects/My-World/lonely/lonely.glb").is_file());
    assert!(!dir.join("projects/lonely").exists());
    // the project open, both of its levels linked
    assert_eq!(ed.scene.settings.project, "My World");
    let names: Vec<String> = ed
      .linked_groups()
      .iter()
      .map(|&g| ed.scene.find(g).unwrap().name.clone())
      .collect();
    assert_eq!(names, vec!["harbor".to_string(), "lonely".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn the_gameplay_tab_works_on_the_level_chosen() {
    let mut ed = Editor::new();
    ed.write_prefs = false;
    ed.new_document();
    // a level of the project (its file is not needed here)
    let g = ed.scene.add(Node {
      name: "ctyrenew".into(),
      extras: json!({"og_level": "ctyrenew", K_LINK: "projects/world/ctyrenew/ctyrenew.glb"}),
      ..Default::default()
    });
    // the document's own start, then one placed into the level chosen, where it was clicked: one
    // start a level, the document's stays
    assert!(ed.start_gameplay_placement("start", true));
    let own = ed.place_at(&crate::math::Mat4::translate(Vec3::new(1.0, 0.0, 0.0)));
    ed.target_level = g;
    assert_eq!(ed.placing_level(), g);
    assert!(ed.start_gameplay_placement("start", true));
    let roots = ed.place_at(&crate::math::Mat4::translate(Vec3::new(5.0, 2.0, 0.0)));
    let n = ed.scene.find(roots[0]).unwrap();
    assert_eq!(n.parent, g);
    assert_eq!(ed.level_of(roots[0]), g);
    assert_eq!(
      ed.scene.world_of(roots[0]).col3(3),
      Vec3::new(5.0, 2.0, 0.0)
    );
    assert!(ed.scene.find(own[0]).is_some(), "one start a level");
    // the level of the game it replaces, chosen and undone
    ed.set_level_replaces(g, "ctysluma").unwrap();
    assert_eq!(ed.level_replaces(g), "ctysluma");
    ed.undo_redo(true);
    assert_eq!(ed.level_replaces(g), "");
    // the Zones tab: a start is not selected, nor kept selected
    ed.set_selectable_only("zones");
    assert!(ed.selection.is_empty());
    ed.set_selectable_only("gameplay");
    ed.select_ids(&[roots[0]], super::super::selection::SelectMode::Replace);
    assert_eq!(ed.selection.len(), 1);
  }
}
