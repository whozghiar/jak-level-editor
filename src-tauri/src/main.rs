#![cfg_attr(
  all(not(debug_assertions), target_os = "windows"),
  windows_subsystem = "windows"
)]

// Jak Level Editor (crates/tauri-plugin, ui/), with its command line:
//   jak-level-editor [project.glb] [--library <folder>] [--lang <code>] [--remote-port <port>]
//                    [--hidden] [--open-level <name>]
//                    [--default-library=<folder>] [--game-install=<game>=<folder>]...
// The OpenGOAL Launcher's Level Editor button starts this program (its portable build) with the
// last two, its library and the games it installed.

use tauri_plugin_jak_level_editor::Host;

// what this app gives the editor (docs/architecture.md §16): on a computer with the OpenGOAL
// Launcher, the library the Launcher gives it (its folder's jak-level-editor/, taken without
// asking, as when the Launcher starts the editor); else Documents/Jak Level Editor, offered by the
// first-run assistant; the command line may give another. The games installed are the Launcher's,
// or chosen in the settings.
fn host() -> Host {
  let launcher = tauri_plugin_jak_level_editor::jle_core::io::game_install::launcher_library();
  Host {
    name: "standalone".into(),
    library_given: launcher.is_some(),
    default_library: launcher.or_else(|| dirs::document_dir().map(|d| d.join("Jak Level Editor"))),
    ..Default::default()
  }
}

fn main() {
  tauri::Builder::default()
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_dialog::init())
    .plugin(
      tauri_plugin_jak_level_editor::Builder::new()
        .args(std::env::args())
        .host(host())
        .build(),
    )
    .run(tauri::generate_context!())
    .expect("Jak Level Editor could not start");
}
