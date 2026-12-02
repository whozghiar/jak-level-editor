//! What the tools share: Escape (the Place tool: placement.rs, the terrain brush: terrain_tool.rs,
//! the eraser: eraser.rs).

use super::{Editor, ToolMode};

impl Editor {
  /// Escape: stop placing, else cancel a terrain stroke shown, else stop the brush, else select
  /// nothing (handle_shortcuts)
  pub fn escape(&mut self) {
    match self.tool {
      ToolMode::Place => self.stop_placement(),
      ToolMode::Terrain => {
        if !self.terrain_cancel_stroke() {
          self.stop_terrain_brush();
        }
      }
      ToolMode::Erase => self.stop_eraser(),
      ToolMode::Select => self.select_only(0),
    }
  }
}
