fn main() {
  // the interface (dist/, built by vite) is embedded in the program: built again when it changes,
  // else a program keeps the interface it was first built with
  println!("cargo:rerun-if-changed=../dist");
  tauri_build::build()
}
