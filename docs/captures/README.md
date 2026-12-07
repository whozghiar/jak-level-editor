# Screenshots of the documentation

This page lists the pictures of the [user guide](../user-guide.md), [the Level Editor's
page](../level-editor.md), the [MCP tutorial](../mcp.md), [the Blender add-ons' page](../blender-addon.md)
and the [README](../../README.md), and tells how
to make them again, with the animated pictures of `docs/gifs/`. Each feature has its own folder:

| Folder | What it shows |
|---|---|
| `getting-started/` | the editor's window, the Game menu, the guide (F1), the first-run assistant, the settings, the extraction of the game |
| `levels/` | the Levels panel, the story, several levels side by side, a level selected whole |
| `selecting/` | what the cursor tells, a box being drawn, the button held on a prefab, a prefab dragged, a repeat being shown, the history, the orange arrows and one dragged, the eraser |
| `groups/` | the Groups window (Edit > Groups...), a group being named |
| `catalog/` | the interactive objects, the visual effects and their kinds, the decor searched, the materials |
| `prefabs/` | the game's prefabs searched, the custom ones, a tower selected by its assembly, a prefab being made (the small pieces left out), a variant being placed, Sandover's houses (Jak 1's game prefabs) in a street |
| `building/` | the gameplay markers, a platform's route, where creatures walk, two zones with their name and color, the Terrain tab with two of the slums' grounds painted side by side, the terrain brush over hills, the ground it raises, the magnet brush, the preview of an object, a level of Jak II, a street lamp made in Blender |
| `game-rendering/` | the Sky, hour and weather window: noon, dusk, storm, night; the effects |
| `behaviors/` | an airlock that opens once a crate is broken |
| `nav-meshes/` | the nav meshes of a level |
| `howto/` | the worked example of zones, nav meshes and light sources: the music zone, a surface, a path, two guards, light sources by night, a light source of the game changed, the Levels tab's reset |
| `export/` | the export window and its report, its end (the tutorial on adding the level by hand), a level made the replacement of one of the game's |
| `mcp/` | what an assistant built and saw; a facade from the street and from behind; a picture and the street made from it with variants of the slums' buildings |
| `lighting/` | the Lighting tab with a lamp selected; a slum street before its light was computed, computed at 9:00 and 16:00, at 22:00 with three lamps; the same street in Jak 3 at night |
| `tutorial/` | the README's tutorial, a picture a step: a new level for Jak 3, the street painted, two buildings, the footbridge, the gameplay elements, the nav mesh, the music zone, the check, the game, the export |
| `blender/` | the Blender add-ons' page: the footbridge in Blender, its textures, its Build, UV and Arrange panels, its collision and the prefab check; the footbridge placed between two variants in the editor, and Jak on it in the game |

## Making them again

`tools/capture_docs.py` makes almost all of them. It starts the editor you built (`target/release`,
else `target/debug`, or the program given with `--editor`), in English, with preferences of its
own, never yours: the library given, the guide already seen. These preferences live in a work
folder (`--work`, by default `jle-captures` in the temporary folder).

The script drives the editor two ways:

- Its **remote control**, the MCP server's tools, sets up each scene: open a level, place prefabs,
  draw a terrain, set the camera, the hour and the weather. Its `capture_view` gives the
  pictures of the 3D view alone, the ones an assistant sees.
- The **DevTools protocol** of its web view (the browser engine the interface runs in: WebView2, so
  Windows only) gives the pictures of the whole window, at 1600 x 900. Through it, the script clicks
  tabs, menus and buttons by their English labels, types in fields, presses keys, and moves the
  mouse over the 3D view (`Input.dispatchMouseEvent`): a box being drawn, a prefab dragged, the
  brushes.

From the repository root, after building the editor and extracting Jak 3 (and Jak II for its
pictures):

```bash
python tools/capture_docs.py                                 # all of them
python tools/capture_docs.py --only groups,catalog           # some folders only
python tools/capture_docs.py --out <folder>                  # somewhere else, to compare first
```

`--only` takes the folders' names, with three differences: `first-start` makes the first start's
pictures of `getting-started/`, `my-model` makes the street lamp of `building/`, and `nav-meshes/`
comes with `export`. `tutorial` needs the footbridge in the
library's prefabs: `python tools/capture_blender.py --export` writes it (delete it afterwards).

What else to know:

- **The first start** (`first-start`) runs a second editor with no preferences at all: any left by
  an earlier run are deleted first. It shows the first-run assistant, then extracts the Jak 3
  installed with OpenGOAL into the work folder (`--game` gives the game's folder; by default, the
  OpenGOAL Launcher's installation). The levels it extracted are deleted afterwards. The settings'
  picture shows that game too.
- **The library** (`--library`, by default `library/` of the repository) is only read. What the
  script writes, an export or an extraction, goes to the work folder.
- **Your paths stay private.** The paths of your computer that the windows show are replaced in the
  pictures. The library appears as `C:/Users/you/Documents/Jak Level Editor`, the folder the editor
  proposes (when the first start creates that folder and it stays empty, the script deletes it
  again). The installed game appears as `C:/Program Files/OpenGOAL`.
- Some pictures use prefabs the editor ships as recipes (`main-town-building-a` to `-d`,
  `small-fountain`, `haven-tree`, `ind-facade-60`: **Prefabs > My prefabs**). The editor bakes them
  into `library/prefabricated/` from the extracted levels of Jak II and Jak 3.

### From Blender, and by hand

Most of `blender/` and the `blender-*.gif` of `docs/gifs/` come from Blender, not from the editor.
`tools/capture_blender.py` builds the three add-ons, installs the Jak 3 one into a Blender
configuration of its own (never yours), opens Blender, builds the footbridge of [the add-ons'
page](../blender-addon.md) with the add-on's buttons, captures its panels, then crops, captions and
assembles the GIFs with Pillow. The library must have the game's prefabs (the editor bakes them from
its recipes) and the texture index; the measures and the pictures' cache go to a temporary folder.
`--export` also writes the footbridge into the library as `slum-footbridge`.

```bash
python tools/capture_blender.py [--library <library>] [--out <folder>] [--gifs <folder>] [--export]
```

Five pictures were made by hand:

- `footbridge-street.png` and `jak-on-the-bridge.png`, with an editor of their own. Two **Slum
  building (two floors)** were placed as variants 1 and 2 (mirrored), 31 m apart, with the
  footbridge between them. Then **F5**, with Jak's start on its deck, and the game's window was
  captured. The prefab was deleted from the library afterwards.
- `tutorial/09-in-game.png`: the tutorial's level (`capture_docs.py`'s `tutorial_level`, with the
  footbridge `capture_blender.py --export` writes) tried with **F5** by a private editor whose
  preferences name the installed Jak 3; the game's window set to 1600 x 900 and captured once Jak
  stood on the deck (goalc read his position, 12.5 m up, and the robot's state).
- `lighting/in-game-night.png`: the street of `capture_docs.py`'s `lighting_level`, Jak's start in
  it and four lamps around it (two orange lit at night, a blue one flickering, a red one lit
  always), the light computed, tried with **F5** at 22:00 by a private editor whose preferences
  name the installed Jak 3 (**F5** sets the game's clock to the editor's hour); the game's window
  set to 1600 x 900 and captured.
- `mcp/picture-rebuilt.png`, a run of the picture route of the MCP tutorial
  ([Build what a picture shows](../mcp.md#build-what-a-picture-shows)).

### Animated pictures

`tools/feature_gifs.py` makes one GIF per main feature of the editor in `docs/gifs/`: `levels`,
`editing`, `prefabs`, `terrain`, `arrows`, `eraser`, `gameplay`, `zones`, `assistant`, `lighting` (`--only`
takes these names); [the Level Editor's page](../level-editor.md) and the README show them.
`tutorial` does not drive the editor: it puts the pictures of `tutorial/` one after the other, a
caption each, for the README's tutorial. It drives the editor as `capture_docs.py` does, captures the window frame by frame at
800 x 450 with the cursor drawn where the script moved it, then `ffmpeg` (on the PATH) makes each
GIF.

```bash
python tools/feature_gifs.py [--only levels,editing] [--out <folder>] [--editor <program>]
```

### Before you use a picture

Look at every picture before you put it in the docs; a contact sheet of several helps. Keep them
small: write them to a folder with `--out`, then optimise the PNG files with `oxipng`, `optipng` or
Pillow's `optimize`.

The pictures show levels of Jak 3 (and Jak II) extracted from a copy of the game. Who owns the game,
and what the editor owes OpenGOAL, is in the README's [License](../../README.md#license).
