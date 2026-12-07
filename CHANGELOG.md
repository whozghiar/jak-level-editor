# Changelog

What each release of Jak Level Editor changes for its users. Every change adds its line under
`## Unreleased`; the Release workflow names that section after the version and makes it the
release's notes ([RELEASING.md](RELEASING.md)).

## Unreleased

### Added

- Check boxes on the 3D view: the gameplay elements, the story bar, the game rendering, the nav meshes, the zones and the light sources, shown or hidden in one click (only the game rendering at start).
- Toolbar: Select (Q), to point at an element and see what it is in the inspector without moving it.
- A tab of the left panel shows what it works on (gameplay elements, zones, nav meshes, light sources) while it is open, and starts with nothing selected.
- An element chosen in a list (the Gameplay, Lighting, Zones, Nav meshes and Groups lists) is framed in the view and shines for a moment.
- Gameplay tab: one button per line to create a start point, a checkpoint, a death zone or a water zone; the creatures shown by their picture (English names); the level's start points, checkpoints, death zones, water zones, creatures and routes listed by kind.
- Nav meshes tab: Create a nav mesh, a palette in the view with three tools: Surface (drag a rectangle over the ground), Path (click points along the ground: a strip a creature walks along) and Eraser; the nav meshes of a level of Jak II or Jak 3 read from the game installed as the level opens; the level's nav meshes and yours listed apart.
- Lighting tab: light sources, a circle that lights toward where it faces, placed by hand or made of a selected element; the light sources of a level of Jak II or Jak 3 read from the game installed as the level opens, listed apart from yours and marked once changed.
- Lighting tab: Reset as in the game, in the inspector of a light source of the game's level, puts back its color, reach, strength and place.
- Levels tab: Reset the level (the round arrow on the row of a level of the game) puts it back as the game has it, in one step Ctrl+Z undoes.
- A worked example of zones, nav meshes and light sources: [docs/zones-navmesh-lighting.md](docs/zones-navmesh-lighting.md).
- Lighting tab: Make a sky, for a level made from nothing (a new level has no sky until then).
- File > Settings: one folder for all the games; the games the OpenGOAL Launcher installed are found by themselves, standalone too.
- MCP: `transform_nodes` with `group` moves or turns a prefab placed whole, its models with their collision.
- An installation and setup guide: [docs/install.md](docs/install.md).
- Since v1.1.0: the editor places what Blender makes (one Blender add-on per game), a Lighting tab, the creatures of the three games, named zones, walls and doors, one-texture grounds, prefab recipes, a new icon, one settings folder.

### Changed

- Lighting tab: lamps are now light sources; the light computation is folded, nothing checked until asked; the game rendering's check box and the "What the game shows now" section left it.
- Gameplay tab: the level picker and the level replaced left it (the Zones tab keeps the picker, Level > Replace a level of the game the level replaced).
- Terrain tab: More settings removed.
- Nav meshes tab: Make it for the whole level, Make it around the selection and Get the level's nav meshes removed (Create a nav mesh replaces them), and the Nav meshes window's own generate buttons; Clear yours leaves the level's own. A nav mesh has no Duplicate nor Create a prefab button, and Regenerate shows only for a surface you made in a new level.
- Zones tab: the game's zones listed as the level opens, without a check box.
- The story bar is hidden at start (its check box on the view).
- With the OpenGOAL Launcher installed, the editor keeps its library in the Launcher's folder (`jak-level-editor`) without asking, whether the Launcher starts it or you do.
- The pictures of the panels and the files of Try in the game (F5) are kept in the library's `cache/` folder, on the disk of your games, instead of the settings folder (the old ones are deleted).

### Fixed

- Try in the game (F5) of a level that replaces one of the game's starts Jak at the nearest continue point standing on the new level's ground, instead of one over the void.
- The effects of a level that never end (posters, flags) leave the view with their level, when it is removed or another document opens.
- The try's `goalc.log` and `gk.log` are written as the compiler and the game print, readable while the game runs.
- A nav mesh made over a level's own nav mesh no longer deletes it.
- The Zones tab no longer stops when a level has several continue points.
- Jak and Daxter and Jak II installed with the OpenGOAL Launcher are found like Jak 3, without choosing their folder.
