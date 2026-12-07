//! The engine's API: every call of the interface (and of the plugin's protocol) by name. A call
//! changing something is followed by one `jle:changed` saying what (Editor::after_change). A new
//! call is one line of `dispatch`, its work in the file of its area.

use serde_json::{Value, json};

use super::levels::{game_of, story_view_from};
use super::selection::SelectMode;
use super::{Editor, GizmoState, ViewSettings};
use crate::game::mood::{MoodSettings, game_mood, weather_presets};
use crate::i18n::{i18n_languages, tr};
use crate::log_info;
use crate::math::{AABB, Mat4, Ray};
use crate::prefs::Prefs;

// the calls that only read: no change to look for after them (a pick at each mouse move)
const QUERIES: &[&str] = &[
  "ping",
  "get_state",
  "pick",
  "pick_all",
  "labels",
  "node",
  "list_levels",
  "get_level_info",
  "get_prefs",
  "remote_state",
  "weather_presets",
  "extract_state",
  "box_nodes",
  "list_groups",
  "level_bounds",
  "document_junction",
  "effect_emitters",
  "languages",
  "inspector",
  "actor_behavior",
  "decor_behavior",
  "zone",
  "zone_choices",
  "shape",
  "materials",
  "export_state",
  "export_check",
  "navmesh_state",
  "navmesh_data",
  "replace_info",
  "project_save_path",
  "catalog",
  "prefabs",
  "placement_preview",
  "prefab_dialog",
  "texture_list",
  "selection_meshes",
  "thumb_store",
  "level_textures",
  "terrain_ground",
  "stretch_handles",
  "erase_target",
  "preview_options",
  "library_setup",
];

fn u(a: &Value, k: &str) -> u32 {
  a.get(k).and_then(Value::as_u64).unwrap_or(0) as u32
}

fn s<'a>(a: &'a Value, k: &str) -> &'a str {
  a.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn b(a: &Value, k: &str) -> Option<bool> {
  a.get(k).and_then(Value::as_bool)
}

fn f(a: &Value, k: &str) -> Option<f32> {
  a.get(k).and_then(Value::as_f64).map(|v| v as f32)
}

fn get<T: serde::de::DeserializeOwned>(a: &Value, k: &str) -> Option<T> {
  serde_json::from_value(a.get(k)?.clone()).ok()
}

fn ids(a: &Value, k: &str) -> Vec<u32> {
  get(a, k).unwrap_or_default()
}

/// `{lo, hi}`, null when invalid
fn box_json(b: AABB) -> Value {
  if b.valid() {
    json!({"lo": b.lo, "hi": b.hi})
  } else {
    Value::Null
  }
}

/// an object merged into a serializable value (set_view, set_gizmo, set_prefs, set_weather): the
/// keys it has, of the right type
fn merged<T: serde::Serialize + serde::de::DeserializeOwned>(base: &T, args: &Value) -> T {
  fn merge(base: &mut Value, over: &Value) {
    if let (Some(b), Some(o)) = (base.as_object_mut(), over.as_object()) {
      for (k, v) in o {
        if let Some(slot) = b.get_mut(k) {
          if slot.is_object() {
            merge(slot, v);
          } else if std::mem::discriminant(slot) == std::mem::discriminant(v) {
            *slot = v.clone();
          }
        }
      }
    }
  }
  let mut v = serde_json::to_value(base).unwrap_or_default();
  merge(&mut v, args);
  serde_json::from_value(v).unwrap_or_else(|_| {
    serde_json::from_value(serde_json::to_value(base).unwrap_or_default()).unwrap()
  })
}

impl Editor {
  pub fn call(&mut self, name: &str, args: &Value) -> Result<Value, String> {
    if QUERIES.contains(&name) {
      return self.dispatch(name, args);
    }
    let before = self.watch();
    let r = self.dispatch(name, args);
    self.after_change(&before);
    r
  }

  fn dispatch(&mut self, name: &str, a: &Value) -> Result<Value, String> {
    let done = Ok(Value::Null);
    match name {
      "ping" => {
        Ok(json!({ "engine": "jak-level-editor-core", "version": env!("CARGO_PKG_VERSION") }))
      }
      "get_state" => Ok(self.get_state()),
      "languages" => Ok(json!(i18n_languages())),
      "set_language" => match self.set_language(s(a, "code"), b(a, "keep").unwrap_or(true)) {
        true => done,
        false => Err(format!("no language '{}'", s(a, "code"))),
      },
      "get_prefs" => Ok(json!(*Prefs::get())),
      // an assistant's remote control (remote.rs): File > Settings
      "remote_state" => Ok(self.remote_state()),
      "set_remote_control" => Ok(self.set_remote_control(b(a, "on").unwrap_or(false))),
      "set_prefs" => {
        let p = merged(&*Prefs::get(), a);
        self.save_prefs(|old| *old = p.clone());
        Ok(json!(p))
      }
      "set_library" => {
        self.set_library(s(a, "path"));
        done
      }
      // the first-run assistant, the settings (library.rs)
      "library_setup" => Ok(self.library_setup()),
      "choose_library" => self.choose_library(s(a, "path")),
      // the window closed without saving where the engine outlives it (the launcher): nothing
      // open, as at the start
      "close_document" => {
        self.new_document();
        done
      }
      // a path dropped on the window (process_event): a folder is taken as the library ("library"),
      // a file is a project the interface opens ("file")
      "drop_path" => {
        let path = s(a, "path");
        if !std::path::Path::new(path).is_dir() {
          // a model made elsewhere (Blender...) is imported; the editor's own files open
          let made_elsewhere = crate::io::gltf::file_summary(path).is_ok_and(|f| !f.editor);
          return Ok(json!(if made_elsewhere { "model" } else { "file" }));
        }
        self.set_library(path);
        Ok(json!("library"))
      }

      // ---- documents, projects, levels
      "new_level" => {
        // the game it is for (the window asking it), kept as the default
        if let Some(game) = a.get("game").and_then(Value::as_str) {
          self.save_prefs(|p| p.game = crate::scene::level_game(game));
        }
        self.new_level();
        done
      }
      "open_project_file" => self.open_project_file(s(a, "path")).map(|_| Value::Null),
      "save" => self.save(b(a, "save_as").unwrap_or(false)),
      "save_project_as" => self
        .save_project_as(s(a, "name"))
        .map(|path| json!({"saved": true, "path": path})),
      "open_level" => {
        if let Some(actors) = b(a, "actors") {
          self.load_actors = actors;
        }
        self
          .load_level(s(a, "name"), game_of(a))
          .map(|_| Value::Null)
      }
      "add_level" => {
        let reference = b(a, "reference").unwrap_or(false);
        self
          .add_level_to_document(s(a, "name"), reference, game_of(a))
          .map(|_| Value::Null)
      }
      "remove_level" => self
        .remove_document_level(u(a, "group"))
        .map(|_| Value::Null),
      "reset_level" => self.reset_level(u(a, "group")).map(|_| Value::Null),
      "set_load_actors" => {
        self.load_actors = b(a, "actors").unwrap_or(false);
        done
      }
      "list_levels" => Ok(self.list_levels(game_of(a))),
      "list_projects" => Ok(self.list_projects()),
      "add_project" => self
        .add_project_to_document(s(a, "path"))
        .map(|_| Value::Null),
      "get_level_info" => Ok(self.level_info(s(a, "name"))),
      "level_bounds" => Ok(box_json(self.document_level_bounds(u(a, "group")))),
      "document_junction" => Ok(box_json(self.document_junction(u(a, "a"), u(a, "b")))),
      "align_to_replaced" => self.align_to_replaced().map(|_| Value::Null),
      "turn_own_level" => {
        self.turn_own_level(f(a, "degrees").unwrap_or(90.0));
        done
      }
      "set_sky" => {
        self.set_sky(a.get("on").and_then(Value::as_bool).unwrap_or(true));
        Ok(json!({"sky": !self.scene.settings.no_sky}))
      }
      "set_haze" => {
        self.set_haze(f(a, "haze").unwrap_or(0.0));
        done
      }
      "set_game" => {
        self.set_level_game(s(a, "game"));
        done
      }
      "set_replaces" => {
        self.set_replaces(s(a, "level"));
        done
      }
      "set_level_replaces" => self
        .set_level_replaces(u(a, "group"), s(a, "level"))
        .map(|_| Value::Null),
      // the left tab open: what a click selects, the level its markers and zones go into
      "set_selectable_only" => {
        self.set_selectable_only(s(a, "what"));
        done
      }
      "set_target_level" => {
        self.target_level = u(a, "group");
        done
      }
      "new_project" => self.new_project(s(a, "name")).map(|p| json!({ "path": p })),
      // Levels > Custom: projects (folders of levels), a level made in one, the document's levels
      // moved into one
      "create_project" => self
        .create_project(s(a, "name"))
        .map(|p| json!({ "path": p })),
      "new_level_in_project" => self
        .new_level_in_project(s(a, "project"), s(a, "name"))
        .map(|p| json!({ "path": p })),
      "gather_into_project" => self
        .gather_into_project(s(a, "project"), s(a, "name"))
        .map(|p| json!({ "path": p })),
      // the Replace section and the Save window (panels.rs)
      "replace_info" => Ok(self.replace_info()),
      "project_save_path" => Ok(self.project_save_path(s(a, "name"))),
      "restore_level_effects" => {
        let (added, left_out) = self.restore_level_effects();
        log_info!(tr("log.effects_restored"), added, left_out);
        Ok(json!({"added": added, "left_out": left_out}))
      }
      "restore_level_lighting" => {
        let lit = self.restore_level_lighting();
        if lit > 0 {
          log_info!(tr("log.lighting_restored"), lit);
        }
        Ok(json!({"restored": lit}))
      }
      "set_story" => {
        if let Some(level) = a.get("level").and_then(Value::as_str) {
          self.set_story_level(level);
        }
        let mut v = story_view_from(self.story_view(), a);
        if let Some(state) = a.get("state").and_then(Value::as_i64) {
          v = self.story_view_at_state(state as i32);
          v.enabled = b(a, "enabled").unwrap_or(v.enabled);
        }
        self.set_story_view(v);
        done
      }

      // ---- history, clipboard
      "undo" => {
        self.undo_redo(true);
        done
      }
      "redo" => {
        self.undo_redo(false);
        done
      }
      "copy_selection" => {
        self.copy_selection();
        done
      }
      "paste" => {
        self.paste();
        done
      }
      "duplicate_selection" => {
        self.duplicate_selection();
        done
      }
      "delete_selection" => {
        self.delete_selection();
        done
      }

      // ---- the selection
      // {id, prefab}: prefab true, an element of a prefab placed takes the whole prefab (its
      // models and their collision move together)
      "select_only" => {
        let id = u(a, "id");
        let g = self.group_of(id);
        if a.get("prefab").and_then(Value::as_bool) == Some(true)
          && g != 0
          && self.group_info(g).is_some_and(|g| g.prefab)
        {
          self.select_group(g);
        } else {
          self.select_only(id);
        }
        done
      }
      "select" => {
        self.select_ids(&ids(a, "ids"), SelectMode::from_name(s(a, "mode")));
        done
      }
      "toggle_select" => {
        self.toggle_select(u(a, "id"));
        done
      }
      "select_level" => {
        self.select_level(u(a, "group"));
        done
      }
      "select_assembly" => {
        self.select_assembly(u(a, "id"));
        done
      }
      "select_group" => {
        self.select_group(u(a, "id"));
        done
      }
      "select_whole" => Ok(json!(self.select_whole(u(a, "id")))),
      "hover" => {
        self.hovered = u(a, "id");
        done
      }
      "box_nodes" => Ok(json!({ "ids": self.box_nodes_call(a)? })),
      "select_box" => {
        let found = self.box_nodes_call(a)?;
        self.select_ids(&found, SelectMode::from_name(s(a, "mode")));
        Ok(json!({ "ids": found }))
      }
      "pick" => {
        let ray = Ray::new(
          get(a, "origin").unwrap_or_default(),
          get(a, "dir").unwrap_or_default(),
        );
        Ok(self.pick_ray(&ray, a))
      }
      "pick_all" => Ok(self.pick_all_call(a)),
      "labels" => Ok(self.labels_call()),
      "node" => Ok(self.node_info(u(a, "id")).unwrap_or(Value::Null)),
      "set_node" => self.set_node(a).map(|_| Value::Null),
      "set_brightness" => self.set_brightness(a),
      "edit_begin" => {
        self.edit_begin(u(a, "id"));
        done
      }
      "edit_end" => {
        self.edit_end(
          a.get("label")
            .and_then(Value::as_str)
            .unwrap_or("undo.param"),
        );
        done
      }
      "transform_nodes" => {
        let worlds: Vec<Mat4> = get(a, "worlds").unwrap_or_default();
        let label = a
          .get("label")
          .and_then(Value::as_str)
          .unwrap_or("undo.move");
        self.transform_nodes(&ids(a, "ids"), &worlds, label);
        done
      }

      // ---- the inspector (inspector.rs, behaviors.rs, surfaces.rs)
      "inspector" => Ok(self.inspector_info(u(a, "id"))),
      "actor_behavior" => Ok(self.actor_behavior(u(a, "id")).unwrap_or(Value::Null)),
      "set_actor_behavior" => self.set_actor_behavior(a).map(|_| Value::Null),
      "set_actor_param" => self.set_actor_param(a).map(|_| Value::Null),
      "decor_behavior" => Ok(self.decor_behavior(u(a, "id")).unwrap_or(Value::Null)),
      "set_decor_behavior" => self.set_decor_behavior(a).map(|_| Value::Null),
      "zone" => Ok(self.zone_info(u(a, "id")).unwrap_or(Value::Null)),
      "zone_choices" => Ok(self.zone_choices_json()),
      "zone_level_choices" => Ok(self.zone_level_choices()),
      "set_zone" => self.set_zone(a).map(|_| Value::Null),
      "shape" => Ok(self.shape_info(u(a, "id")).unwrap_or(Value::Null)),
      "set_shape" => self.set_shape(a).map(|_| Value::Null),
      "materials" => Ok(self.materials_info(a).unwrap_or(Value::Null)),
      "set_material" => self.set_material(a),
      "material_image" => Ok(self.material_image(a)),
      "reset_textures" => Ok(self.reset_textures(a)),
      "level_regions" => Ok(self.level_regions()),
      "set_level_shown" => {
        self.set_level_shown(u(a, "group"), b(a, "visible").unwrap_or(true));
        done
      }
      "region_to_zone" => self.region_to_zone(a),
      "set_region_left_out" => self.set_region_left_out(a),
      "import_match_lighting" => {
        self.import_match_lighting(u(a, "id"));
        done
      }

      // ---- groups
      "list_groups" => Ok(json!(*self.document_groups())),
      "group_selection" => Ok(json!({"group": self.group_selection(s(a, "name"))})),
      "ungroup" => {
        self.ungroup(u(a, "id"));
        done
      }
      "rename_group" => {
        self.rename_group(u(a, "id"), s(a, "name"));
        done
      }

      // ---- the view, the tools
      "set_view" => {
        let shown = self.shown();
        self.view = merged::<ViewSettings>(&self.view, a);
        if self.shown() != shown {
          self.scene_changed(); // the gameplay elements and the zones drawn or not
          self.game_chunks.set_shown(self.shown());
        }
        done
      }
      "set_gizmo" => {
        self.gizmo = merged::<GizmoState>(&self.gizmo, a);
        // a mode of the gizmo picked: back to selecting from the eraser
        if a.get("mode").is_some() {
          self.stop_eraser();
        }
        done
      }
      "set_camera_state" => {
        self.camera = merged(&self.camera, a);
        done
      }
      "frontend_reply" => {
        self.replies.insert(u(a, "id") as u64, a.clone());
        done
      }
      // the viewport listens to the engine's requests (the MCP server's captures can be made)
      "frontend_ready" => {
        self.interface_ready = true;
        done
      }
      "escape" => {
        self.escape();
        done
      }
      "game_mood" => {
        if let Some(dt) = f(a, "dt") {
          self.tick(dt);
        }
        let mood = merged::<MoodSettings>(&self.weather.mood, a);
        Ok(json!(game_mood(&mood)))
      }
      "weather_presets" => Ok(json!(weather_presets())),
      "set_weather" => {
        if let Some(id) = a.get("preset").and_then(Value::as_str)
          && !self.weather.set_weather(id)
        {
          return Err(format!("no weather '{id}'"));
        }
        // what the call gives, the lightning's clock kept (not serialized)
        let w = merged(&self.weather, a);
        self.weather.mood = w.mood;
        self.weather.time = w.time;
        self.weather.time_passes = w.time_passes;
        self.weather.time_speed = w.time_speed;
        self.weather.lightning = w.lightning;
        done
      }
      "effect_emitters" => Ok(self.effect_emitters_call()),
      // nodes left out of the game view's chunks for a while: {hide: ids} (a drag's pieces),
      // {only: ids} (a capture of these alone), {} everything again
      "game_view_filter" => {
        let filter = match (a.get("only"), a.get("hide")) {
          (Some(_), _) => Some((true, ids(a, "only").into_iter().collect())),
          (_, Some(_)) => Some((false, ids(a, "hide").into_iter().collect())),
          _ => None,
        };
        self.game_chunks.set_filter(filter);
        done
      }

      // ---- File > Extract game assets (extract.rs)
      "extract_defaults" => Ok(self.extract_defaults()),
      "extract_detect" => Ok(self.extract_detect(s(a, "game"))),
      "extract_start" => Ok(self.extract_start(s(a, "game"), s(a, "output"))),
      "extract_stop" => {
        self.extraction.cancel();
        Ok(self.extraction.snapshot())
      }
      "extract_state" => Ok(self.extraction.snapshot()),

      // ---- the terrain brush, the topology tool, the animation preview (terrain_tool.rs,
      // topology_tool.rs, preview.rs)
      "start_terrain_brush"
      | "stop_terrain_brush"
      | "set_brush"
      | "brush_hover"
      | "brush_press"
      | "brush_drag"
      | "brush_release"
      | "brush_cancel"
      | "brush_sculpt"
      | "terrain_generate"
      | "terrain_apply_style"
      | "terrain_start_new"
      | "terrain_ground"
      | "level_textures" => self.terrain_call(name, a),
      "game_installs" => Ok(self.game_installs()),
      "set_game_install" => self.set_game_install(s(a, "game"), s(a, "folder")),
      "test_in_game" => self.test_in_game().map(|()| self.game_test_state()),
      "game_test_state" => Ok(self.game_test_state()),
      "add_jak1_crates" => Ok(json!(self.add_missing_jak1_crates())),
      "stop_game_test" => {
        self.stop_game_test();
        Ok(self.game_test_state())
      }
      "preview_options" | "start_preview" | "stop_preview" | "preview_frame" => {
        self.preview_call(name, a)
      }
      // ---- the export for the game, nav meshes (export.rs)
      "export_defaults" => Ok(self.export_defaults()),
      "export_check" => {
        let o = get(a, "options").ok_or("options: the export's")?;
        Ok(json!(self.export_check(&o)))
      }
      "export_start_point" => Ok(json!(self.export_start_point())),
      "check_continues" => Ok(self.check_continues(s(a, "level"))),
      "export_for_game" => {
        let o = get(a, "options").ok_or("options: the export's")?;
        self.export_for_game(o, b(a, "wait").unwrap_or(false))?;
        Ok(self.export_state())
      }
      "export_state" => Ok(self.export_state()),
      "generate_navmesh" => {
        self.generate_navmesh_call(a)?;
        Ok(self.navmesh_state())
      }
      "set_navmesh" => {
        self.set_navmesh(a);
        Ok(self.navmesh_state())
      }
      "navmesh_state" => Ok(self.navmesh_state()),
      "navmesh_path" => self.navmesh_path_call(a),
      "navmesh_data" => Ok(self.navmesh_data(get(a, "ids"))),
      "export_navmeshes" => {
        let first = a.get("first_aid").and_then(Value::as_u64).map(|v| v as u32);
        self.export_navmeshes_call(s(a, "path"), first)
      }
      // ---- the Place tool, prefabs, the catalog, the textures of the games (placement.rs,
      // catalog.rs, thumbs.rs)
      "start_shape_placement"
      | "start_model_placement"
      | "start_object_placement"
      | "start_part_placement"
      | "start_prefab_placement"
      | "import_model"
      | "stop_placement"
      | "turn_placement"
      | "vary_placement"
      | "set_placement"
      | "placement_preview"
      | "place_at"
      | "place_here"
      | "create_prefab"
      | "prefab_dialog"
      | "delete_prefab"
      | "level_style" => self
        .placement_call(name, a)
        .unwrap_or_else(|| Err(format!("unknown call: {name}"))),
      // arrange.rs
      "arrange_selection"
      | "repeat_preview"
      | "repeat_finish"
      | "history_list"
      | "history_goto"
      | "start_gameplay_placement"
      | "actor_route"
      | "start_route_placement"
      | "set_route"
      | "gameplay_list" => self
        .arrange_call(name, a)
        .unwrap_or_else(|| Err(format!("unknown call: {name}"))),
      // stretch.rs, eraser.rs
      "stretch_handles" | "stretch" => self
        .stretch_call(name, a)
        .unwrap_or_else(|| Err(format!("unknown call: {name}"))),
      "start_eraser" | "stop_eraser" | "erase_target" | "erase" => self
        .eraser_call(name, a)
        .unwrap_or_else(|| Err(format!("unknown call: {name}"))),
      "catalog" | "creature_models" | "prefabs" | "texture_list" | "palette_texture"
      | "selection_meshes" => self
        .catalog_call(name, a)
        .unwrap_or_else(|| Err(format!("unknown call: {name}"))),
      "thumb_store" => super::thumbs::store_thumb(s(a, "name"), s(a, "png")).map(|_| Value::Null),
      // lighting.rs
      "bake_light" | "set_lamp" | "reset_lamp" | "make_light_source" => self
        .lighting_call(name, a)
        .unwrap_or_else(|| Err(format!("unknown call: {name}"))),
      // game_level.rs
      "import_game_lights" | "import_game_navmeshes" => self
        .game_level_call(name, a)
        .unwrap_or_else(|| Err(format!("unknown call: {name}"))),
      _ => Err(format!("unknown call: {name}")),
    }
  }

  // undo / redo: the levels of the document come and go with them (the C++ after-apply hooks of
  // the levels added and removed: story_document_changed)
  pub(crate) fn undo_redo(&mut self, undo: bool) {
    let names = |ed: &Editor| -> Vec<String> {
      ed.document_levels()
        .iter()
        .map(|l| l.name.clone())
        .collect()
    };
    let before = names(self);
    if undo {
      self.history.undo(&mut self.scene);
    } else {
      self.history.redo(&mut self.scene);
    }
    self.scene.begin_frame();
    let gone: Vec<u32> = self
      .selection
      .iter()
      .copied()
      .filter(|&id| self.scene.find(id).is_none())
      .collect();
    for id in gone {
      self.selection.remove(&id);
    }
    self.fix_primary();
    if names(self) != before {
      self.story_document_changed();
    }
  }

  // box_nodes {view_proj: 16 floats (column-major), width, height, a: [x, y], b: [x, y]}
  fn box_nodes_call(&self, a: &Value) -> Result<Vec<u32>, String> {
    let vp: Mat4 = get(a, "view_proj").ok_or("view_proj: the view's 16 floats")?;
    let size = [f(a, "width").unwrap_or(1.0), f(a, "height").unwrap_or(1.0)];
    let corner = |k: &str| get::<[f32; 2]>(a, k).unwrap_or_default();
    Ok(self.box_nodes(&vp, size, corner("a"), corner("b")))
  }

  /// whether the level has the game's sky (LevelSettings::no_sky: the Lighting tab's Make a sky),
  /// undoable; made, the game view shows it
  pub fn set_sky(&mut self, on: bool) {
    let before = self.scene.settings.no_sky;
    if before == !on {
      return;
    }
    self.scene.settings.no_sky = !on;
    if on {
      self.view.game_view = self.view.game_view_ready;
    }
    self.history.push(crate::history::HistoryEntry::new(
      tr(if on { "undo.sky" } else { "undo.no_sky" }),
      move |s| s.settings.no_sky = before,
      move |s| s.settings.no_sky = !on,
    ));
  }

  /// how hazy the level is in the game (0..1, LevelSettings::haze), undoable
  pub fn set_haze(&mut self, haze: f32) {
    let before = self.scene.settings.haze;
    let after = haze.clamp(0.0, 1.0);
    if (before - after).abs() < 1e-4 {
      return;
    }
    self.scene.settings.haze = after;
    self.history.push(crate::history::HistoryEntry::new(
      tr("undo.haze"),
      move |s| s.settings.haze = before,
      move |s| s.settings.haze = after,
    ));
  }

  /// The game the level is made for (the Game menu, set_game: "jak1", "jak2", "jak3"), which its
  /// export and its try in the game follow; undoable. Without a document: the game of the levels
  /// made next (the preferences, the window at the start).
  pub fn set_level_game(&mut self, game: &str) {
    let after = crate::scene::level_game(game);
    if !self.document_open() {
      self.save_prefs(|p| p.game = after);
      return;
    }
    let before = self.scene.settings.game.clone();
    if before == after {
      return;
    }
    self.scene.settings.game = after.clone();
    // the export's options made again for it (its folders are the game's)
    self.export.level.clear();
    self.history.push(crate::history::HistoryEntry::new(
      tr("undo.game"),
      move |s| s.settings.game = before.clone(),
      move |s| s.settings.game = after.clone(),
    ));
  }

  /// the level of the game the document replaces (Level > Replace), undoable
  pub fn set_replaces(&mut self, level: &str) {
    let before = self.scene.settings.replaces.clone();
    if before == level {
      return;
    }
    self.scene.settings.replaces = level.to_string();
    // the export's options made again for it (C++ m_export_level.clear())
    self.export.level.clear();
    let after = level.to_string();
    self.history.push(crate::history::HistoryEntry::new(
      tr("undo.replaces"),
      move |s| s.settings.replaces = before.clone(),
      move |s| s.settings.replaces = after.clone(),
    ));
  }
}

#[cfg(test)]
mod tests {
  use std::path::Path;

  /// the names of the calls: the patterns of `dispatch`'s arms (one level of indentation in its
  /// `match`)
  fn call_names() -> Vec<String> {
    let src = include_str!("api.rs").replace("\r\n", "\n");
    let body = &src[src.find("  fn dispatch(").unwrap()..];
    let body = &body[..body.find("\n  }\n").unwrap()];
    let mut names = Vec::new();
    for line in body.lines() {
      let Some(arm) = line
        .strip_prefix("      ")
        .filter(|l| l.starts_with('"') || l.starts_with("| \""))
      else {
        continue;
      };
      let pattern = arm.split("=>").next().unwrap_or_default();
      names.extend(pattern.split('"').skip(1).step_by(2).map(str::to_string));
    }
    names
  }

  // the interface calls the engine by these names only: ui/lib/api.ts's type CallName, which
  // svelte-check holds every call of ui/ to (`JLE_WRITE_API=1` writes it again)
  #[test]
  fn the_interfaces_calls_are_the_engines() {
    let names = call_names();
    assert!(names.len() > 100 && names.contains(&"ping".to_string()));
    let mut ts = String::from(
      "// The names of the engine's calls (crates/core/src/editor/api.rs), written by its test\n\
       // the_interfaces_calls_are_the_engines (JLE_WRITE_API=1 cargo test -p jak-level-editor-core\n\
       // the_interfaces_calls): rpc.ts's call() takes only these.\nexport type CallName =\n",
    );
    for (i, n) in names.iter().enumerate() {
      let end = if i + 1 == names.len() { ";" } else { "" };
      ts += &format!("  | \"{n}\"{end}\n");
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/lib/api.ts");
    if std::env::var_os("JLE_WRITE_API").is_some() {
      std::fs::write(&path, &ts).unwrap();
    }
    let written = std::fs::read_to_string(&path)
      .unwrap_or_default()
      .replace("\r\n", "\n");
    assert!(
      written == ts,
      "ui/lib/api.ts is not api.rs's calls: JLE_WRITE_API=1 cargo test -p jak-level-editor-core \
       the_interfaces_calls"
    );
  }
}
