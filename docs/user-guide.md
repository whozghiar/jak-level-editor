# Jak Level Editor: user guide

This guide teaches you the editor from the start: what a level is made of, how to open one, select
and move its pieces, place the game's objects and buildings, build your own, see the level lit as
the game lights it, and play it in the game. You do not need to have used a level editor before.
Each idea is explained the first time it comes up, with an example, and each tool is shown in a
picture. In the editor, **F1** opens the same lessons as step-by-step tutorials with animations.

## Contents

1. [The ideas in five minutes](#1-the-ideas-in-five-minutes)
2. [Install](#2-install)
3. [First steps](#3-first-steps)
4. [Selecting and moving things](#4-selecting-and-moving-things)
5. [Groups](#5-groups)
6. [The catalog: everything you can place](#6-the-catalog-everything-you-can-place)
7. [Prefabs](#7-prefabs)
8. [Building your own pieces](#8-building-your-own-pieces)
9. [Building in Blender](#9-building-in-blender)
10. [Seeing it as the game does: sky, hour, weather](#10-seeing-it-as-the-game-does-sky-hour-weather)
11. [Levels side by side, and the story](#11-levels-side-by-side-and-the-story)
12. [What objects do](#12-what-objects-do)
13. [Where creatures walk: nav meshes](#13-where-creatures-walk-nav-meshes)
14. [Saving](#14-saving)
15. [Playing it in the game: try it, export it](#15-playing-it-in-the-game-try-it-export-it)
16. [Building with an AI assistant](#16-building-with-an-ai-assistant)
17. [Keys and mouse](#17-keys-and-mouse)
18. [Files and folders](#18-files-and-folders)

## 1. The ideas in five minutes

**The game.** At the start, the editor asks which game your level is for: **Jak and Daxter**,
**Jak II** or **Jak 3** ([The game of a level](#the-game-of-a-level)). You build with the levels
of all three, shown as Jak 3 draws them, and the export writes the level for the game you chose.
Jak 3 gets everything the editor makes; Jak and Daxter and Jak II get the decor, its collision, the
start and the checkpoints.

**A level** is a part of the game's world that the game loads as one piece: a district of Haven
City such as `ctyinda` (the industrial zone), the slums (`ctysluma`), Spargus (`wascitya`), a
stretch of desert. Jak 3's disc holds 272 level files; 105 are places you can open, the others
cutscenes and what missions add to a place. All the levels share **one world**, so two levels that
meet in the game also meet in the editor. The name next to each level in the list (`CIA.DGO`) is
the disc file it comes from: you can ignore it.

The **document** is what the editor has open: one level, perhaps with others added next to it, or
a new empty level of your own. It is made of **elements**, of two main kinds:

| | What it is | Examples | What it does in the game |
|---|---|---|---|
| **Decor** | something drawn: the level's scenery | a wall, a roof, a pipe, a lamp post, the ground | nothing by itself: Jak walks on it and bumps into it |
| **Objects** | something with its own code | a door, a crate, an elevator, a steam vent, a jump pad | they move, open, break, throw Jak up |

The inspector uses the game's words: it labels an object *Actor*, and a piece of decor *Object*. A
level opens without its creatures (enemies, characters, animals), since the editor builds places,
not missions; you can still make a few kinds appear
([Gameplay](#gameplay-start-checkpoints-creatures-death-zones-zones)).

**Collision** is the invisible shape Jak stands on and bumps into. It usually follows the decor:
without it, Jak would fall through the floor and walk through walls.

**The light** of a level is painted into its decor by the game's artists: every corner of every
piece stores colors for the sun from four directions, the ambient light and the lamps, which the
game mixes by the **hour of the day** and the **weather**. The editor's **game rendering** does the
same, so what you see is what the game will show
([10](#10-seeing-it-as-the-game-does-sky-hour-weather)).

**A prefab** is a set of elements saved together, to place again anywhere: a house, a fountain, a
market stall. **The game's prefabs** are the game's own buildings, towers and bridges; **Custom**
ones are new prefabs in the style of a zone. The editor makes both from your own extracted levels
([7](#7-prefabs)).

**A facade** is how most of the game's buildings are made: only a front, the side the player sees,
with nothing behind. The game never lets the player get behind it, but your level might. Put a
facade where its back can never be seen (against a wall, at the edge of the level, back to back
with another facade), and fly around it to check; where the player can walk all around, use solid
[structures](#structures-that-grow-walls-floors-houses) instead.

**The void** is what lies behind everything: nothing at all. A gap between two pieces shows it, and
it looks like a bug: make pieces touch or overlap a little, and look around what you build from the
height of Jak's eyes.

**Exporting** writes your level as the files OpenGOAL's level builder reads. **F5** tries it in the
game you installed, in a few seconds ([15](#15-playing-it-in-the-game-try-it-export-it)). In the
game, **continue points** are where Jak is put when he arrives in a level or starts again after a
fall.

## 2. Install

### What you need

- A 64-bit Windows 10/11 or Linux, or macOS 12 or later (Apple Silicon or Intel), with a graphics
  card that has WebGL2 (any card of the last ten years).
- On Windows, **WebView2**, the web view the interface is drawn in: Windows 11 has it, and Windows 10
  once Edge is up to date (else install the
  [Evergreen runtime](https://developer.microsoft.com/microsoft-edge/webview2/)).
- **Jak 3 installed with OpenGOAL** from your own copy of the game, with the
  [OpenGOAL Launcher](https://github.com/open-goal/launcher) or an
  [OpenGOAL release](https://github.com/open-goal/jak-project/releases) whose extractor installed
  your disc. The editor reads the levels with OpenGOAL's own extractor.
- About 4 GB of disk for the extracted levels, and 4 GB of free memory while they are extracted.
- Optional: **Jak II** and **Jak and Daxter** installed with OpenGOAL too, for their levels and
  buildings (Haven City as it was, the palace, Sandover), their musics and ambient sounds, and to
  try the levels you make for them.

### Download it

Each [release](https://github.com/whozghiar/jak-level-editor/releases) has files for Windows
(`windows-x64`), Linux (`linux-x64`) and macOS (`macos-universal`, Apple Silicon and Intel):

- an **installer**: on Windows, `..._x64-setup.exe` (for you alone, no administrator rights) or the
  `.msi` (for all users); on Linux, the `.deb` or the `.AppImage`; on macOS, the `.dmg` (drag the
  editor into Applications);
- a **portable** zip, `jak-level-editor-portable-<platform>.zip`: unzip it anywhere and run
  `jak-level-editor` (`.exe` on Windows). Nothing is installed;
- `jak-level-editor-mcp-<platform>.zip`, the MCP server for an AI assistant (optional,
  [16](#16-building-with-an-ai-assistant)): unzip it next to the editor's program.

Apple has not signed the editor, so macOS refuses to open it the first time. Open **System
Settings**, then **Privacy & Security**, and click **Open Anyway** next to its name (or run
`xattr -dr com.apple.quarantine "/Applications/Jak Level Editor.app"` in a Terminal). After that it
opens normally.

With the [OpenGOAL Launcher](https://github.com/whozghiar/open-goal-launcher), you download nothing
by hand: its **Settings > Level Editor** installs a release (the portable zip), its header tells you
when a newer one is out, and its **Level Editor** button opens the editor. To build the editor
yourself, see [Build it yourself](architecture.md#10-build-it-yourself-and-test-it).

### Your library

The first time you start the editor, it asks where to keep your **library**: the folder for
everything it makes from your game, from the extracted levels to your projects, exports and prefabs
([what is in it](#18-files-and-folders)). It suggests `Documents/Jak Level Editor`; started by the
OpenGOAL Launcher, `jak-level-editor/` in the Launcher's installation folder; built and started from
the repository, `library/` there (git ignores it). **Choose another folder...** picks any other
folder, and **Confirm** uses it. A folder dropped on the editor's window becomes the library too.

![The first start: what the library holds, the folder the editor offers](captures/getting-started/welcome.png)

To change it later, open **File > Settings...**. The editor then uses the new folder and leaves the
old one untouched: extract the game again in the new folder, or copy the old folder's content into
it by hand. The same window sets the language, the **Games installed** (the folder of each game you
installed with OpenGOAL, which the editor extracts from and tries your levels in), and whether an AI
assistant may control the editor ([16](#16-building-with-an-ai-assistant)).

![File > Settings: the library, the language, the games installed, the assistant](captures/getting-started/settings.png)

### Extract your game

Before you can open a level, the editor reads your game's levels, once, into your library: **File >
Extract game assets... > Jak 3** (the window opens by itself while the library holds no game).

1. **The game installed**: the game (Jak 3, Jak II or Jak and Daxter) and its folder. Started by the OpenGOAL Launcher, the editor knows it. On its own, click
   **Choose...** and pick the Launcher's installation folder (`.../OpenGoal - Jak (PC)`) or an
   OpenGOAL release's; **File > Settings...** keeps it under **Games installed**. The line under it
   says what it found, for example *OpenGOAL v0.3.9: 272 levels (disc SCES-52460)*, or what is
   missing.
2. **Where to write the levels**: your library.
3. **Extract all the levels**: about half a minute for Jak 3's 272 levels on an SSD, two minutes on
   a hard disk. OpenGOAL's own extractor reads them, and the editor writes each level into the
   library as it comes, its models with all their animations. Nothing is written in the game's
   installation ([how it works](architecture.md#20-the-extraction)).

![The extraction window after Jak 3's 272 levels were extracted](captures/getting-started/extraction.png)

Jak II is extracted the same way (**File > Extract game assets... > Jak II**, into `library/jak2/`):
its buildings and decor go into your levels, whichever game they are for. **Jak and Daxter** too
(into `library/jak1/`): choose the folder where OpenGOAL extracted its disc, a Launcher's, an
OpenGOAL release or a jak-project with `iso_data/jak1/`; its levels come into Jak 3 as decor (see [Levels side by side](#11-levels-side-by-side-and-the-story)).
The extracted files come from your game: keep them on your computer, and do not share them.

`python tools/check_levels.py` checks the library holds every version of the levels: each level
OpenGOAL's extractor lists, and for Jak 3 every layer the story lends a level (what a mission adds
to it): *jak3: 272 of 272 levels extracted*, *jak3 story: 62 of 62 layers lent by missions*.

## 3. First steps

### The window

![The editor: the bar of icons and the Levels tab on the left, the level in the middle as the game draws it](captures/getting-started/window.png)

- The **title bar** names the open level; an orange dot means unsaved changes.
- The **toolbar**, under the menus, holds the gizmo (**Move (W)**, **Rotate (E)**, **Scale (R)**),
  the **Eraser (X)**, **Snap** and its steps, **Try (F5)**, undo and redo. **Edit** has the rest:
  **Local**, **Topology (T)**, **Collision (C)**, **Groups...**, copy, paste, delete.
- The **Game** menu, at the right end of the menu bar, names the game the open level is made for
  (**Game: Jak II**), and changes it ([The game of a level](#the-game-of-a-level)). The
  **Projects** menu lists your projects ([Projects](#open-a-level)).
- The **View** menu shows or hides what the view draws: the effects, the actors and their names,
  the gameplay elements, the zones, the ocean, the fog, the nav meshes, the collision, a grid, the
  textures.
- The **bar of icons** on the left opens the tabs, one per step of the work: **Levels** (the map)
  to open a level and set it up, **Terrain** (the hill) to paint a level's ground and draw its
  walls, **Prefabs** (the package) and **Catalog** (the grid) to place things, then **Gameplay**
  (Jak running), **Zones** (a scanned box) and **Nav-mesh** (footprints) to make it playable. Hover
  an icon for its name; drag a panel's edge to widen it.
- The **inspector** (right) shows while something is selected: what it is, a few actions
  (duplicate, make a prefab, group, delete) and what matters for its kind (what an object does in
  the game, what a zone does). The rest, its exact position and its surfaces among them, is folded
  under **More settings**. A wall, a floor or a zone is resized in the view, with its
  [orange arrows](#resize-with-the-orange-arrows). **Light** (decor, prefabs, groups) makes the
  selection darker or brighter than the level lights it, in the editor and in the game (100 as lit,
  60 for a house in a wall's shade): the whole selection, kept when it is moved.
- The **story bar**, under the view, shows the level at a point of the story
  ([11](#11-levels-side-by-side-and-the-story)).
- The **status bar** says what the mouse does where it is, the last thing that happened (click it
  for the log) and the work going on (reading the levels, an export).

### The guide

**F1** (**Help > Tutorials**) opens the guide, which also opens by itself the first time. Its
tutorials go from *Getting started* (from your disc to the game) and *First start: library and
extraction* to one per tool, each with a short animation and a button that shows where the tool is;
its **Every tool** and **Keys** tabs list the rest. Hovering any tool also shows what it does, its
keys and an example.

![The guide: Getting started at its fifth step, the animations of the move, rotate and scale tools](captures/getting-started/guide.png)

### Open a level

In **Levels**, choose the game (**Jak 3**, **Jak II** or **Jak 1**: each level shows its game's mark,
**J3**, **J2** or **J1**), type part of a name (`cty` for Haven City's districts, `des` for the
desert), then click **Load the level** or double-click it. **With its actors** checked, its objects
come too (doors, effects; never its creatures); unchecked, you get its decor alone, with the
platforms and bridges needed to cross it. Its crates and precursor orbs are never drawn in the
editor (nor clicked): they stay in the level and work in the game.

**Custom** lists your own levels, marked **C** (their pictures show what the game draws: no zone,
no invisible wall), by project: each project is a folder of levels (`projects/my-world/`),
unfolded to show its levels, then come the **Levels in no project**. **New project** makes a
project's folder; on a project's row, the open icon opens the whole project, the new level icon
makes an empty level in it and opens it. Select a level to **Open the level** alone, or **Add to the
document** to link it into the document at its place. The exports of a project's levels go
together too (`exports/my-world/my-district/`).

**A level of the game changed becomes yours.** The first change to a level opened from the game's
list (Jak 3, Jak II, Jak 1) saves it at once as a level of yours named after it, `ctysluma_custom`
(then `ctysluma_custom-2`...), in no project: **Levels > Custom**, **Levels in no project**.

**Gathering levels into a project.** Open a level, add others to the document, then click the group
icon beside **Levels** (under the list): choose **A new project** (its name) or **One of your
projects**. The document is saved, your levels are moved into the project's folder (out of the
project they were in) and linked into it, the levels of the game added are left as they are, and
the project opens.

**Projects.** A project gathers one level or several: the levels of one world, yours and those
taking the place of the game's (`ctyrenew` replacing `ctysluma`: the project's level chooses the
level it replaces in the Gameplay tab, below). The **Projects** menu lists them by name (a project
`my-world` is `projects/my-world/my-world.glb`, linking its levels). **Projects > New project...**
names a new one; its levels
come from **Levels > Custom**, **Add to the document**. Each level stays a level of its own, which
opens alone too, and is listed with its **C** under **Added levels**:

| In the project of several levels | What happens |
|---|---|
| Edit any of its levels | directly in the project, as in its own |
| **Save** | writes each level back into its own project; the project's file keeps only the links |
| **Export** | exports each level with the options of its own last export, into its own folder |
| **F5** | tries them all together: the level of the selection (else the first one) is where Jak starts, the others are exported again into the try's folder and built with it, each in place of the level of the game it replaces |

The first level added is where F5 starts. Export each level once on its own first: its name, its
nickname and the level it replaces are kept with it.

![The Levels panel: the slums of Haven City loaded](captures/levels/levels-panel.png)

A level comes with its decor, its objects, its water (pools, fountains, dark eco and lava, each
drawn as such), the ocean where it has one, and the levels the game always shows with it. The ocean
stops where the neighboring levels stand in the game (behind the port, Haven City's ground).

### Move around

| To | Do |
|---|---|
| Fly | hold the **right button**, then **W A S D** (Z Q S D on an AZERTY keyboard) to go forward, left, back and right, and **Q / E** (A / E on AZERTY) or **C / Space** to go down and up. Without the right button, W, E and R choose the move, rotate and scale tools |
| Go faster or slower | hold **Shift** or **Ctrl** while flying; the **wheel** while flying sets the speed |
| Move forward | the **wheel** |
| Slide the view | hold the **middle button** |
| Turn around a point | **Alt + left button** |
| Frame | **F** frames the selection, **Home** the whole level |

### A new level

**File > New level** (Ctrl+N) asks which game the level is for, then starts an empty level, without
even a ground. Lay a ground first: the **Terrain** tab paints the ground of any level of the game
([Painting a level's ground](#painting-a-levels-ground-the-terrain-tab)); then build on it.

### The game of a level

Each level is made for one game, and its export follows it: the files its level builder reads, where
they go in jak-project (`custom_assets/jak2/...` for Jak II), the lines of its `README.md`, and the
game **Try in the game (F5)** starts.

- **At the start**, a window asks which game your level is for; your last choice is marked, and
  **Esc** keeps it. **File > New level** asks the same.
- The **Levels** tab opens on that game's levels.
- A level opened from the library, or made new, is for the game chosen last. A level saved before
  the choice existed is for Jak 3.
- The **Game** menu, at the right end of the menu bar, changes it for the open level (undone with
  Ctrl+Z); with no level open, for the next levels.

What each game gets:

| | Jak 3 | Jak II, Jak and Daxter |
|---|---|---|
| The decor, its lighting (the game's 8 palettes) and its collision | yes | yes |
| Where Jak starts, the checkpoints | continue points, taken as Jak passes by | continue points: the game starts Jak there, it does not take them as he passes by |
| Objects of the catalog, their behaviors, bouncing and launching decor | yes | left out (the decor stays) |
| Zones (water, sounds, musics, levels loaded), nav meshes | yes | left out |
| Replacing a level of the game, Haven's sea | yes | no: a level of its own |
| Sky | the city's mood | Jak II: the default mood; Jak and Daxter: Sandover's sky, as the game's test-zone |

The export's report and its `README.md` list what was left out, each with a note.

## 4. Selecting and moving things

### Select

- **Click** an element to select it. Each piece of decor is its own element: clicking a pipe
  selects that pipe, not every copy of it.
- **Before you click**, the element under the cursor is outlined, and after a moment a label gives
  its name and, when it has one, its prefab or group with how many elements it has.
- **Shift + click** or **Ctrl + click** adds an element to the selection, or takes it out.
- **Click again at the same place** to select the next element under the cursor, behind or under.
- The **ground** is locked, so that your clicks go to what stands on it (**View > Select the
  ground** unlocks it). The walls the game made one piece with it, roofs, ceilings, bridges, debris
  and water surfaces are not ground: they select like the rest
  ([how the editor tells them apart](architecture.md#ground-and-decor)). Any piece of decor can be
  locked the same way: **Locked**, under the inspector's **More settings**.

![The cursor over a building: its piece outlined, the whole prefab it belongs to outlined faintly, and the label](captures/selecting/hover.png)

### Select many at once

- **Drag a box** from an empty spot: what it would select is outlined while you drag, and counted
  next to the cursor. **Shift** while dragging adds it to the selection, **Ctrl** takes it out.
- **Double-click** an element, or **hold the left button still on it** until the ring around the
  cursor fills, to select its **whole prefab or group**. An element in no group gives its
  **assembly**: the whole structure it is part of, such as a house with its facades, roof and
  windows.
- **Ctrl+G** selects the assembly, **Ctrl+L** the whole level. Do not confuse them with
  **Ctrl+Shift+G** (make a group, [5](#5-groups)) and **G** alone (the game rendering on or off).

| A box being drawn: 156 elements, outlined | The button held on a prefab: in a moment, all of it |
|---|---|
| ![box](captures/selecting/box.png) | ![hold](captures/selecting/hold.png) |

Example: you placed a house made of 155 pieces. Click it once and you get one window frame;
double-click it and you have the whole house, ready to move.

### Move, turn, stretch

The **gizmo** is the handle that appears on the selection. Its colors are the axes: **red** is X,
**green** is up, **blue** is Z. Drag an **arrow** to move along its axis, a **small square** between
two arrows to slide on that plane (the ground, between red and blue), a **ring** to turn around its
axis. Scale shows the selection's orange arrows instead ([below](#resize-with-the-orange-arrows)).

- **W** chooses move, **E** rotate, **R** scale. While you drag, the value shows next to the cursor;
  **Shift** is ten times finer, **Ctrl** snaps.
- A moved selection stays **see-through where it was**, with a line from there (red along X, blue
  along Z, green up) and the distance: **Moved x +2.50 y +0.00 z +1.50 m (2.92 m)**.
- **Snap** (toolbar) moves by 0.5 m, turns by 15 degrees and scales by 0.1, so walls placed side by
  side meet exactly. The arrow next to it changes the steps.
- **Local** moves along the element's own axes: a catwalk set diagonally slides along its length.
- **Drag the selection itself**: press on a selected element (not on the gizmo) and move the mouse.
  Left and right slide it across the view, up and down raise or lower it (**Ctrl**: forward and back
  instead; **Shift**: finer). In a selection of several, a click on one keeps them all; click it
  again to keep it alone.
- **Hold the right button on the selection** and move the mouse to turn it every way.
- The inspector's **More settings** gives the exact position, rotation and scale.
- The **coordinates** button, at the top right of the view, shows next to it where the cursor
  points in the selected element's frame: from its origin, along its own axes, in meters; with
  nothing selected, in the world's. Select a house and point at its door:
  **In the frame of prefab-j3-ctyslum-house-hq**, **x +0.00 y +1.20 z +6.50 m**.

| Moving a selected prefab with the mouse: see-through where it was, how far it went | A catwalk of the industrial zone stretched along its length |
|---|---|
| ![moving](captures/selecting/moving.png) | ![scale](captures/selecting/scale.png) |

Example: to make a jump harder, select the platform, press **W** and drag its green arrow up by
2 m: the player now needs a double jump to reach it.

### Resize with the orange arrows

**Scale (R)** shows **orange arrows** on whatever is selected, as the editor of a life simulation or
a strategy game does: one on each end and side, one on top (its width, its depth, its height). The
gizmo is not drawn then: one way to resize, the same for everything.

- A **structure** (a wall, a floor, a house, stairs, a rampart or a walkway of a zone's kit, a floor
  of its tiles) is built again with more or fewer of its pieces.
- A **zone** (the death zone, water, a zone of sound or music) is made larger or smaller.
- **Anything else** (a piece of decor, a prefab, a model) is stretched along that side.
- **Keep the proportions** under **More settings** scales it the same in every direction.

- **Drag an arrow**: the structure shows at its new size while you drag, its box dashed and its
  size by the cursor (*Length 34.0 m*, *Floors: 2*). It goes by whole steps: 0.5 m for a wall, a
  module for a rampart, a tile for a floor of tiles, a storey for a house.
- **Let go**: a structure is built again with more or fewer of its pieces (more bays and pillars,
  more tiles, another floor), never stretched; whatever it is, the **other side stays where it was**. A rampart keeps
  its gates and watchtowers where they stood.
- **Esc** while dragging drops it; **Ctrl+Z** undoes it in one step. Hover an arrow to read the
  size it changes.

| A wall of the slums selected: an arrow on each end and one on top | Its right arrow dragged: the wall at its new length, before it is let go |
|---|---|
| ![arrows](captures/selecting/arrows.png) | ![arrow dragged](captures/selecting/arrow-drag.png) |

Example: a wall of the slums 24 m long: press **R**, drag its right arrow 10 m further and let go. It is 34 m
long, with more bays between more pillars, and its left end has not moved.

### Copy, delete, erase, undo

**Ctrl+C** and **Ctrl+V** copy and paste (the copies appear where the originals were, selected,
ready to move), **Ctrl+D** duplicates, **Del** deletes, **Ctrl+Z** and **Ctrl+Y** undo and redo.
Everything can be undone. **Edit > History...** lists every step: click one to go back to just
after it (the later steps stay, greyed, until you change something).

The toolbar's **Eraser** (**X**) deletes with a click, as a life simulation's sledgehammer does:
what the cursor points at is outlined red, its name and its number of elements by the cursor. It
takes away what you put whole (a prefab, such as a ground's pebbles, a structure, a group) and an
element in no group alone, never the ground itself: the Terrain tab's **Erase** takes painted
ground away. Hold the button and sweep over several things: they all go when you let go, in one step to
undo. **Esc** while holding keeps them; **Esc** again, or **Move (W)**, goes back to selecting.

![The eraser over a house of the slums: outlined red, its name by the cursor](captures/selecting/eraser.png)

### Arrange and repeat

**Edit > Arrange** puts the selection in order, in one step you can undo:

| Entry | What it does |
|---|---|
| Drop onto the ground | each element goes down until it rests on what is under it: nothing floats |
| Same height as the first | all at the height of the first element clicked |
| In a line, evenly spaced | from the first clicked to the farthest, the others evenly spaced between them (3 or more) |
| Facing the way of the first | all turned the way the first clicked is |

**Edit > Repeat the selection...** makes copies of it **in a row** (along X or Z, a spacing in
meters apart, 0: touching), **in a circle** (of the radius you give, each copy turned with it) or
**scattered** around it (on the ground, each turned and sized a little differently; **Other
places** draws again). The copies show in the view and follow the window's numbers; **Keep** makes
them one step to undo, **Cancel** takes them away.

| Repeat: a pillar of the slums in a row of 6, 6 m apart, shown before it is kept | The history: the last step undone, greyed |
|---|---|
| ![repeat](captures/selecting/repeat.png) | ![history](captures/selecting/history.png) |

Example: one lamp post repeated in a row of 8 along X, 6 m apart, then **Keep**: a lit street. A
rock scattered 20 times within 15 m: a rocky field.

## 5. Groups

A **group** keeps elements together under a name. Every prefab you place is a group, named after
the prefab, and you can make your own.

- **Make one**: select the elements, press **Ctrl+Shift+G** (**Edit > Group the selection...**) and
  name it.
- **Use it**: a double click (or the button held) on any of its elements selects it all. It moves,
  turns and copies as one; a copy is a new group.
- **Edit > Groups...** lists them ([P] a prefab placed, [G] a group of yours): click to select,
  double-click to frame, right-click to rename or **Ungroup**.
- The inspector shows the group of the selection, with **Select it all** and **Ungroup**.

| The Groups window, a group selected | Naming a new group |
|---|---|
| ![panel](captures/groups/panel.png) | ![new](captures/groups/new-group.png) |

Example: a little square made of a fountain and two trees, grouped as "Little square", copied to
the other end of the street in two clicks.

## 6. The catalog: everything you can place

The **Catalog** panel lists what you can put in a level. Click an entry, then click in the view to
place it, or drag the entry into the view. Hover an entry to see what it is.

- **Objects**: what makes up a place: props that just stand there (flags, windmills, a parked
  hellcat), doors and airlocks, water, dark eco and lava.
- **Interactive**: objects that do something: crates, platforms and elevators, jump pads and board
  vents, buttons, breakable walls and fences, hazards. You set what they do in the inspector, and
  its **Preview** shows them in motion ([12](#12-what-objects-do)).
- **Effects**: the game's visual effects, by kind: **fire and flames**, **smoke, steam and dust**,
  **lights and glows**, **sparks and electricity**, **water** (drips, splashes, falls), and the
  others (explosions, trails). Each runs in the view as the game makes it.
- **Models**: the game's other 3D models, not part of a level's scenery (a broken piece of a robot,
  a barrel, a sign). They are placed as decor and do nothing. Your own models, made in Blender, come
  first, under **My models** ([Your own models](#your-own-models-from-blender)).
- **Decor**: the pieces of the levels' scenery (a pillar, an arch, a catwalk of the industrial
  zone). Search them by name across every level, or by level.
- **Materials**: every texture of the levels. Select pieces, then click a texture to give it to
  them.

| Interactive objects | The visual effects and their kinds |
|---|---|
| ![interactive](captures/catalog/interactive.png) | ![effects](captures/catalog/effects.png) |

| The decor of every level searched for "catwalk" | Materials |
|---|---|
| ![decor](captures/catalog/decor-search.png) | ![materials](captures/catalog/materials.png) |

**Placing.** A click puts the entry where the cursor points, on what is under it. **Keep the left
button down** to move it before it lands, the way you [drag a selection](#move-turn-stretch); it
lands when you let go. **R** turns it by 45 degrees, **Ctrl + wheel** by 15 degrees a notch, and the
right button held turns it every way. Once placed, it **stays selected**, the gizmo on it (all of a
prefab), so you can adjust it at once. Hold **Shift** as you let go to keep placing copies; **Esc**
stops.

Example: steam over a vent of your industrial yard. Open **Catalog > Effects > *Smoke, steam and
dust***, click `ctyindb-steam-drift`, then click on the vent.

The catalog never offers creatures
([Gameplay](#gameplay-start-checkpoints-creatures-death-zones-zones) places some), collectibles
(orbs, gems, ammo) or technical objects (cameras, triggers).

## 7. Prefabs

### Place one

The **Prefabs** panel has three parts: **The game's prefabs**, **Custom** and **My prefabs**. Click
one, then click in the view: it sits on the surface you click.

**The game's prefabs** are the game's own assemblies of Jak 3 and Jak II, sorted by game, level and
type: houses, buildings, structures (walls, towers, gates, bridges), machines, furniture, nature
and miscellaneous. Nothing of the game comes with the editor: it comes with their recipes, and makes
the prefabs from your extracted levels, at start and once a game is extracted: those missing, or
made from an older recipe (the panel shows how far it is). A prefab of a game you have not
extracted waits: the panel names the game to extract. Where the game left a building hollow or a wall paper-thin, the prefab gives it a body in
its own materials: walls get a thickness, hollow buildings a roof, so that they look whole from
above too.

**Custom** holds new prefabs in the style of a zone of the games, made of that zone's own pieces as
the zone assembles them, sorted by zone and named after it: `prefab-j3-ctyind-...` for Jak 3's
Industrial Zone, `prefab-j2-ctyslum-...` for Jak II's slums, `prefab-j1-village1-...` for the
village of The Precursor Legacy. Newer ones name the game and the place in words,
`prefab-<game>-<place>-<what>`: `prefab-jak2-main-town-glass-arcade` (Main Town's glass arcade, a front only),
and the details of a ground (`prefab-jak3-old-slums-pebbles`, `prefab-jak3-port-crater`,
`prefab-jak1-sandover-grass`), listed in the zone of their level. They are made from your extracted
levels too.

**Stairs of every shape** are custom prefabs too, in five zones (the fortress's blue `j3-ctysluma`,
the rebuilt slums `j3-ctyslum`, Spargus `j3-wascity`, the industrial zone `j3-ctyind`, the port
`j3-ctyport`), each in the zone's own textures: `prefab-<zone>-stairs-straight` (between side walls,
4.9 m up), `-l-turn` and `-u-turn` (round a landing, 5.6 m), `-spiral` (round a pillar, 8.75 m),
`-fan` (steps fanning round a post, 5.25 m), `-imperial` (one wide flight splitting into two that
come back to a gallery on pillars) and `-pyramid` (a platform 4.2 m up, a flight on each side).
Their steps are 0.35 m high and 1 m deep, as Jak walks them (he must jump a 0.5 m step); their
flights 6 m wide; each one's origin is the foot of its first flight, going up
along +z. They are solid: every step stands on a block or on posts.

**Haven's fortress** (zone **Haven's fortress (Jak 3)**) comes in two prefabs that share one origin:
`custom_j3_fortress_exterior`, the Krimzon Guard's fortress as Jak 3 shows it, blue, at the game's
size (383 x 429 m, its wall 74 m high, its stepped tower 136 m), and `custom_j3_fortress_interior`,
its inside after Jak II's fortress levels: the gate's passage, an entrance hall with its guard post,
the ammunition dump with its pumps and the controls of its machine, the prison's cells and the
warden's console, a control room of the game's own control machines and desks. Place both at the
same position and turn: the inside is behind the gate, whole as Jak II shows it, whose door is the
fortress's own (`gungame-door`, part of the exterior prefab). In the game that door opens only when
told to; the export makes it open when Jak comes within 14 m (the **Behavior** section's door
settings change it). The inside carries its nav meshes: the game's creatures (a spawn point of the
Gameplay tab) walk its rooms.

Several zones also have a **modular kit** that fits together exactly: `...-kit-corner` (a pillar),
`...-kit-wall` and `...-kit-wall-double`. Turn **Snap** on at 0.5 m and 90 degrees, put a corner
every U meters and a wall between two corners (U, the corner's width and the wall's length are in
each piece's description): the walls meet the corners without a gap. A corner also ends a wall or
joins three or four; a double wall goes where a corner would, its middle being one.

A building of the game is often a [facade](#1-the-ideas-in-five-minutes): place it where its back
cannot be seen.

![The game's prefabs searched for "gate"](captures/prefabs/search.png)

![The custom prefabs, by zone](captures/prefabs/custom.png)

### The same building, never twice the same

A street made of one building placed five times looks copied and pasted. While you place a prefab,
click **Another variant** in the inspector (or press **V**): the editor changes the building the way
the game changes its own from one to the next. Some stains, vines, signs, lamps and awnings are left
out, the others move a little along their wall, the roof plates turn a few degrees. **Mirrored** (or
**Shift + V**) swaps its left and right. The preview shows the variant before you click.

Example: three **Slum building (two floors)** side by side, as variants 1, 2 and 3 with the middle
one mirrored, read as a street of the slums rather than as three copies.

![Placing variant 3 of a slums building: Another variant and Mirrored in the inspector, two other variants already placed behind it](captures/prefabs/variant.png)

### Make one

1. Select what goes together. For a building of the game, click one of its walls and press
   **Ctrl+G**: its whole assembly is selected.
2. Click **Create a prefab** (the inspector's package icon, or **Edit > Create a prefab from the
   selection...**) and name it.
3. **Leave out the pieces smaller than 0.5 m** is checked: a prefab is a structure, and loose bolts,
   debris, stains and tiny props would only clutter it. The window says how many it leaves out. The
   game's objects (a door, a crate) are always kept.

The prefab is saved in `library/prefabricated/` and appears under **My prefabs**.

| A tower of Spargus selected whole by its assembly (Ctrl+G) | Making it a prefab: the small pieces left out |
|---|---|
| ![assembly](captures/prefabs/assembly.png) | ![create](captures/prefabs/create.png) |

## 8. Building your own pieces

### Structures that grow: walls, floors, houses

Seen from behind, a [facade](#1-the-ideas-in-five-minutes) is as flat as a sheet of paper, and so
are the prefabs taken from the levels. The editor's **structures** are solid instead, made of the
chosen level's own pieces, and they grow when you resize them, the way the modular kits of game
studios do: more bays and more pieces, never a stretched texture.

An AI assistant builds them through the editor's MCP server
([16](#16-building-with-an-ai-assistant)): `build_structure` with a `kind` (`wall`, `floor`,
`house`) and the `level` it looks like. Example: `build_structure` with `kind: "wall"` and `level:
"ctyinda"` (the industrial zone) gives a wall of the zone's metal, pillars and joints standing out
of both faces, with its bulges, pipes and wear, as finished behind as in front.

| Structure | What it is made of |
|---|---|
| Wall | the level's buildings' texture on both faces and on top; pillars and a plinth standing out of both faces, bands between its floors, a coping; on each floor of each bay the level's own relief, a panel repeated as many times as it fits (the industrial zone's bulges and joints, Spargus' panels, the slums' beams), wear, pipes, lamps; windows in some bays if asked |
| Floor | a slab of the level's ground, closed on its sides and underneath; a curb around it, the seams of its paving, the level's dirt patches and vents in its cells |
| House | the walls, the level's windows and door, a pipe, wear and a roof of its plates ([below](#a-house-like-a-levels)) |

**Resize it** with its [orange arrows](#resize-with-the-orange-arrows) (**R**; a house's top arrow
adds floors): when you let go, it is made again at its new size, with more or fewer of its pieces.
Its first bays keep their details, so a longer wall only gets new bays. Under the inspector's **More settings**, **Another look** draws other details with the same rules,
and **Wear** and **Windows** change its look.

When a level's pieces have no telling name, its walls are dressed with the solid panels the editor
recognizes by their shape (the Precursor core's plates, the throne room's wall blocks), never a lit
window, a lamp or a sign. A level with no relief at all gets a raised panel on each floor of each
bay, on both faces.

| Walls and floors of the industrial zone, the slums, Spargus and Haven City | A wall seen from behind: as finished as its front |
|---|---|
| ![walls](captures/building/walls.png) | ![back](captures/building/wall-back.png) |

![The industrial wall made 60 m long and two floors high: more bays, joints and pipes](captures/building/wall-grown.png)

The MCP's `create_prefab_set` saves nine structures of a level with your prefabs, named after the
level: walls of two and four bays, a high wall, a wall with windows, floors of 16 m and 32 m, and
houses of one, two and three floors. Placed from the Prefabs tab, they grow the same way.

#### Building with a zone's kit: walls, gates, floors, stairs

A zone with walls has a kit of prefabs that fit together exactly (Prefabs tab, **Custom**:
`prefab-<zone>-kit-corner`, `-wall`, `-gate`, `-tower`, `-floor`, `-ceiling`, `-stairs`). Choosing
one of them in the Prefabs tab starts the **Build** tool with it (a corner or a wall: **Walls**;
`-tower`: **Watchtower**; the others: the tool of their name), which builds the way a strategy game
does: hold the left button in the view, drag, let go. The Terrain tab's
[Walls and Door](#walls-and-walkways-drawn-with-the-mouse) start it too. While it runs, the
inspector shows what it builds and, for stairs, their **Flight** and **Width**; **Stop placing**
ends it.

| Tool | Hold and drag | A click |
|---|---|---|
| **Walls** | a wall from where you pressed to the mouse, whole modules long, its way snapped by 15 degrees (the gizmo's rotation step when snap is on) | one bay (**R** turns its way) |
| **Gate** | | on a rampart's wall: the kit's gate takes its place; on the gate: the wall comes back; elsewhere: a gate on its own (**R** turns it) |
| **Watchtower** | | on a rampart's corner: the watchtower takes its place; on it again: the corner comes back; elsewhere: a watchtower on its own |
| **Floor** | a rectangle of floor tiles on the walls' grid, lined up with the rampart nearby, none where a tile already is | one tile |
| **Ceiling** | the same tiles on the walls' top: the next storey's floor | one tile |
| **Stairs** | stairs from where you pressed, going up the way you drag: the longer the drag, the more flights and the higher they climb | one flight, going the way **R** set |

![The Walls tool of the industrial zone wall: an L of walls, a new wall dragged see-through, its bays and length by the cursor, the tool in the inspector](captures/building/build-kit.png)

The corners go where you click. Start a wall on the end of a rampart: the rampart goes on from
there, a corner at the turn. End it on another rampart's corner: they join; on the rampart's own
first corner: the enclosure closes. A gate keeps the style of the rampart it is put on, whatever kit
the tool has. **Escape** drops a drag, then stops the tool.

With **Stairs**, the inspector shows what they are made of and how wide:

- **Flight**: the kit's own stairs (one storey high), or stairs of the game: the slums' road stairs
  (two kinds), Spargus' stadium steps, the arena stands' stairs, the temple's entrance steps.
- **Width**: whole flights side by side, each a little wider or narrower to fit; 0 is one flight's
  width.

Each flight is repeated up its own slope, the next one starting on the last one's top step, and a
block of the flight's own stone fills the space under each flight but the first: the stairs stand on
the ground, whatever their height. Their size shows by the cursor while you drag (`3 flights, 4.6 m
up, 22.0 m wide`).

Example, the industrial zone wall: **Walls**, drag 80 m east, then from its end 40 m north, west and
back to its start: an enclosure. **Gate**: click its first wall. **Floor**: drag across the inside.
**Stairs**: drag from inside a wall toward it, up to the wall walk. Each drag is one undo step.

Example, with the game's stairs: **Stairs**, **Flight** *The slums' road stairs*, **Width** 22 m,
then drag 15 m: two flights side by side, three up, 4.6 m high.

Select a rampart: its [orange arrows](#resize-with-the-orange-arrows) make it longer or shorter by
whole modules, its gates and watchtowers staying where they stood (a rampart drawn corner by corner
has an arrow at each end, along its last wall; an enclosure that closes has none). Click one of its
walls, then **Make this bay a gate** in the inspector (**Make this gate a wall again** on a gate;
**Make this watchtower a corner again** on a watchtower). Under **More settings**, the inspector
gives its module and its numbers of bays and corners, and **No watchtower** takes them all away. A
floor or a ceiling of tiles has an arrow on each side: drag one to add or take away rows of tiles.

Select stairs: their arrows make them wider (on their sides) or higher (on top), made again from
their foot with more or fewer flights, no flight stretched by more than a third; **More settings**
changes their **Flight**.

#### A house like a level's

The MCP's `build_house` builds a whole house from a level's own pieces: its `floors` (1 to 4), its
`roof` (`auto`: like the level, `gable`, `hip`, `flat`) and its `wear` (0 new to 1 run-down); its
door faces `yaw_deg`.

| What the house takes from the level | Where it comes from |
|---|---|
| Walls | the texture and light of the level's buildings (their facades), with a plinth, a band between the floors and pillars at the corners (relief) |
| Windows, door | the level's own window frames, glass, door and door frame, in openings their size |
| Pipe | the level's pipes and rings, down one side from the roof to the ground |
| Wear | the level's stains, streaks, bullet holes, scorch marks and broken plaster, between the openings |
| Roof | the level's roof texture under rows of its own plates, overlapping like tiles; flat with a low wall in Spargus, whose roofs are flat |
| Details | the level's chimney, awning over the door, lamp beside it, sign at the corner |

The game's buildings are large (a floor of the slums is about 11 m high), so the house is sized
from the level's windows and doors. It is one group (a double click selects it all) and one step to
undo, and each house you place is a little different. A level without windows of its own (the
industrial zone) borrows Haven City's and keeps its own walls.

| The same call in three levels: Spargus, the slums, Haven City | A house of the slums placed in the slums |
|---|---|
| ![houses](captures/building/houses.png) | ![house](captures/building/house.png) |

### Gameplay: start, checkpoints, creatures, death zones, zones

Three tabs of the bar of icons make a level playable. **Gameplay** and **Zones** each work on one
**Level** of the project, chosen at their top (what they create goes into that level and is
exported with it; their lists show its elements). While one of them is open, a click in the view
selects only what it is about:

| Tab | Selects | Places |
|---|---|---|
| **Gameplay** (Jak running) | the gameplay elements | **Jak** (start, checkpoints, death zones), **Creatures**, **Water**; **Replaces** chooses the level of the game a level of yours takes the place of |
| **Zones** (a scanned box) | the zones | **Create a zone**; the level's zones listed with their description (a click selects and frames one); what the zone selected does, right there; the game's own zones |
| **Nav-mesh** (footprints) | anything | **Where creatures walk** (the nav meshes, [13](#13-where-creatures-walk-nav-meshes)), and how to give a moving object its route |

**View > Gameplay elements** (or **Show the gameplay elements** in the Gameplay tab) shows or hides
the first (start, checkpoints, death zones, water, creatures), **View > Zones** the second (levels
loaded and let go, music, sounds, voice lines), **View > Ocean** Haven's sea and the water of its
look. Hidden, they all still work in the game.

With the gameplay elements, the continue points of every level of the document (the game's
included) show as flags with their name, as the start and checkpoints you place: blue where Jak
enters the level, green where he comes back. **Where the game loads levels** (Gameplay tab) shows
the game's regions that load levels, in green; your own zones that load or let go of levels say so
in their label (`zone-2: ... [loads ctysluma]`).

| Button | In the editor | In the game |
|---|---|---|
| Jak starts here | a blue flag (one per level of the project: placing another in it moves it) | Jak appears there, facing the way of the flag |
| Checkpoint | a green flag | once Jak passes by it, he comes back there when he dies or falls |
| Death zone | a red box (in Scale mode, R, its orange arrows make it larger) | not drawn: Jak touching it falls to his death and comes back at his last checkpoint |
| Creature | an orange flag, the creature chosen in the list beside it (a grunt, a guard, a flitter, a roboguard: those the game lets a level place) | the creature appears there when the level is loaded and walks the nav mesh under it |
| Zone | a purple box, seen through | not drawn: what you set in the inspector happens while Jak is in it (below) |
| Water | a box of water, the look of the level's | its surface drawn, see-through; Jak wades and swims in it up to its top |

**Airlocks.** Two airlock doors of the game (`com-airlock-inner`, `com-airlock-outer`) 50 m
apart at most make an airlock: the export lets each open only once the other is fully shut, the
game loading the levels behind meanwhile, as the game's own airlocks do (Jak never runs out of it
before they are there).

The flags and the red box show only in the editor. Put the death zone under the level, below every
edge Jak can fall from. The export writes the start and the checkpoints as the level's continue
points (a level replacing one of the game's keeps the game's), each checkpoint with a little code
that makes it Jak's when he passes by. When a zone of the level **Loads** it with other levels, the
continue point nearest that zone loads them too: Jak starting again in a district reached through
an airlock finds the levels around it loaded. A creature needs ground it can walk on under its flag
([13](#13-where-creatures-walk-nav-meshes)): the export links it to that ground, or leaves it out
and says so in its notes.

**Zones.** Select a zone and set in the inspector what it does; one zone can do several of these:

| Setting | In the game |
|---|---|
| Water | **Swimming**: Jak wades where it is shallow and swims where it is deep, up to the box's top (with a water of the game from the Catalog inside, up to its waves). **Wading**: never deeper, Jak walks through it. The game draws its surface, see-through, in the look chosen under it |
| Water of | the look of the water: a water texture of the game's levels in the color of the water there (Haven City, Sewers, Oasis, Palace, Forest, Ruins, Nest); the level's own is chosen when the water is placed, and marked. **Haven's sea**: the game's ocean draws it (the export's *Haven's sea around it*), the export none of its own: for the sea outside the city's walls. Put its top at the ocean's level (0 m): a board then rides from the ocean onto it without a step. Along the city's walls the game's ocean has holes (no sea drawn, no water): the export gives the level code that fills them under your zones of this look, so the sea is the same everywhere |
| Voice line | a line of the game, its hint on screen (Daxter: *press ✕ to jump*), when Jak walks in; most lines play once per save, as in the game. The play icon beside it plays it in the editor (pause while it plays, the repeat icon again and again), read from the game installed (**File > Settings, Games installed**) |
| Ambient sound | a loop of the game (wind, water, a fountain, a crowd) while Jak is inside; the export loads its sound bank where Jak starts and continues (3 banks a level). Its play icon plays it in the editor, read from the game's sound banks (one turn of the loop; the repeat icon loops it). The loops of Jak and Daxter (**J1**) and Jak II (**J2**) are listed after Jak 3's (**J3**): see below |
| Music | a music of the game while Jak is inside: a zone over the whole level gives the level its music. Its play icon plays it in the editor, read from the game installed. Jak and Daxter's and Jak II's musics (**J1**, **J2**) are listed too: see below |
| Camera behind, above | how far behind Jak and how high the camera follows him inside, in meters (0: as the game does) |
| Mission step | a task node of the story closed when Jak walks in: what an object waiting for it (*After a mission step*) then does |
| Loads, Unloads | the levels the game loads and shows when Jak walks in, and those it lets go: a chip each (its cross takes it out), **Add a level...** lists your exported levels first, then the game's. The levels the game holds already stay, but those of Unloads, as many as it holds (the city's center and two levels): the zone's first. The city's center is `ctywide-ff`; your exported levels go by their export's name. Example, in an airlock to a district of yours exported as `mydist`: Loads `mydist`, Unloads `ctysluma ctyindb` |

**Musics and sounds of Jak and Daxter and Jak II.** The lists of ambient sounds and musics also
hold those of the two other games, their mark before them (**J1**, **J2**): every music of their
disc (`village1`, `jungle`, Jak II's `city1`, `forest`...) and every loop of their sound banks
(Jak 1's `ocean-bg` and `waterfall`, Jak II's `forest-brook`...). The editor reads them on the
games' discs: those of their folders in **File > Settings, Games installed**, else of the OpenGOAL
Launcher's folder (which holds every game it installed); a game not found has none listed. Their
play icon plays them in the editor (a music: its first minute, as the game plays it).

The game Jak 3 cannot play their files itself (Jak 1's and Jak II's musics are sequences played by
the sound library, Jak 3's are recordings), so the export puts what the zones play in the level's
own sound bank, `JLE<5 letters>.SBK` next to the level: each music played once into a recording
that loops (a few seconds a music at the export, a few megabytes in the bank), the ambient loops
copied from their banks. Nothing of the game installed changes: the README says to copy that file
into the game's `out/jak3/iso/`, and **Try in the game** puts it there while the level is tried
(taken out when the editor closes). In the game, a music of theirs stops Jak 3's while Jak is in the
zone, heard alike everywhere in it on the game's music volume; leaving the zone, the level's music
comes back. The game loads the bank where Jak starts or continues in the level and when he enters
such a zone.

**What it is for.** The box at the top of a zone's settings takes a few words saying what the zone
does (*Loads the beach while Jak walks down from the village*): shown by its name in the view when
it is selected, kept with the project, never read by the game.

The export writes each zone as regions of the level, the game's own way of doing it: the water as a
water region (reaching 10 m above its surface, as the game's own: Jak and his board find the water
there from above), the rest as scripts run when Jak enters and while he is inside. Leaving the zone gives
the game its music and camera back. A voice line plays when Jak walks in, not when he starts in the
zone.

**Your zones and the game's.** **View > Zones**, or **Show my zones** in the Zones tab, shows or
hides the zones in the view: hidden, they can neither be seen nor clicked, and they still play in
the game. The water goes with **View > Gameplay elements**, and the water of the look **Haven's
sea** with **View > Ocean** (the game's sea and it). A zone is a box the export reads: it has no
assembly nor topology to edit, and rays (placing on the ground, the MCP's `raycast`) go through it.
**Show the game's zones** (the Zones tab, **The game's zones**) draws
the regions the game's levels of the document have, a color each: an ambient sound (violet), a voice
line (pink), water (blue), a fall to death (red), the loading of the levels around (green), the
camera (yellow), and the game's checkpoints as flags. The chips choose which kinds; the list finds one (a click frames it, the mouse over
it gives its script). Its **pencil** (ambient sounds, voice lines, water) makes it a zone of yours at
the same place doing the same, selected: change what it plays in the inspector. The game's own
region is then left out of the export of the level it replaces. Its **eye** leaves any region of the
game out of that export (struck through in the list; its **arrow** puts it back): where you took out
what it served, a hiding spot at a door you removed, a camera that no longer fits. **Other** lists
what the other kinds do not (a hiding spot, a mission's trigger).

Example: a canal dug along a street with a **Water** zone in it, deep enough to swim; a fountain's
basin with a shallow round water in it (the MCP's `place` with `shape: "cylinder"`), Jak wading
through it; a zone around the start with Daxter's *press ✕ to jump*, `city1` for music and the
camera 20 m behind. A district reached through an airlock: the outer door loads the district
(exported as `mydist`), a zone beyond the door loads `ctywide-ff mydist`, and a zone inside the
walls, past the inner door, loads `ctywide-ff ctysluma ctyindb` back when Jak comes home.

**Haze.** The **Levels** tab, under the list of the game's levels, shows the document's levels and
the level's **Haze**, 0 to 1: in the game its fog comes nearer and never thins, the far buildings
fading into it (0.6 to 0.8 for a smoggy slum; 0 is the game's usual). The export writes it into the
level's definition (`:fog-mult`, `:mood-range`).

**In this level** (Gameplay tab) lists the start, the checkpoints, the creatures, the death zones,
the water and the moving objects with a route: click one to select it and see it (the zones are
listed in the Zones tab). A creature with no ground in color under its flag says **no ground**,
before any export.

Example: a start on the first platform, a checkpoint halfway and a death zone of 200 m by 200 m
below everything make a jumping course that sends Jak back halfway when he misses a jump. The guide
(**F1**) has it as the tutorial **Make a level playable**, over the roofs of the slums.

![A jumping course: the start on the first platform, a checkpoint halfway, a death zone under it all](captures/building/gameplay.png)

**Routes of moving objects.** A moving platform or an elevator (Catalog, Interactive) goes along a
route. Select it, click **Draw its route** in the inspector, then click in the view, point after
point: the route starts where the object is and shows in yellow (**Esc** stops; each point is one
step to undo). In the game, the object goes along it and back. Moved, it takes its route with it;
**Clear the route** takes the route away.

![A moving platform between two steps of the course, its route in yellow](captures/building/route.png)

### Painting a level's ground: the Terrain tab

The **Terrain** tab (the hill in the bar of icons, or **B**) has three parts: **Ground**, the brush,
**Walls** and **Door** ([below](#walls-and-walkways-drawn-with-the-mouse)). **Ground** paints the
ground of a level of the game, as a strategy game's map editor paints its maps. The brush is on
while it is shown:

1. **Choose a ground**: open a zone (the slums, the desert, the forest...; type to filter), each of
   its levels shows its grounds, a picture and its texture's name each. A ground is one texture of
   a level's ground, never a mix: the port has three, three grounds.
2. **Hold the left button over the view and move**: that ground is laid under the square,
   see-through until you let go (**Esc** while holding: nothing is done). Its details (rocks,
   pebbles, a road's damage, craters, tufts of grass) are prefabs you place on it:
   **Prefabs > Custom**, in their level's zone, named after it and its game
   (`prefab-jak3-old-slums-pebbles`, `prefab-jak3-port-crater`, `prefab-jak1-sandover-grass`).

| Tool | Held down |
|---|---|
| **Paint** | lays the ground chosen at the height where the stroke started (over ground already there: gives it this ground); Shift erases |
| **Raise**, **Dig** | push the ground under the square up or down, faster in its middle (**Strength**) |
| **Smooth** | ridges and holes become gentle slopes |
| **Flatten** | a flat place at the height where the stroke started |
| **Erase** | takes the ground away, shown in red first |

Whatever the tool, the **right button** held and the mouse moved **up** raises the ground there,
**down** digs it; the new shape and its height show until you let go. **Size** (or Ctrl + wheel, or
**[** and **]**) is the square's side. Details strewn by earlier versions of the editor stay on
their ground when it is raised, dug, smoothed or flattened, and go with it when it is erased.

Example: **ctysluma**'s `slum-ground-01`, **Size** 16 m, a stroke across the view; then its
`city-slum-ground-2-ditch-03`, a stroke beside it: two grounds side by side, each its own texture.

![The Terrain tab: the slums' grounds, one chosen, two strokes painted](captures/building/terrain-paint.png)

**More options** holds the rest:

- **Relief of the level style**: the new ground goes up and down as the level's does (the slums'
  worn cobbles, the desert's dunes); off, flat.
- **Magnet brush** (**M**): the ground keeps the level of the ground beside the square, the terrain
  you are painting or else the top of the decor next to it (a platform, a quay: 2 cm under it); the
  free brush lays it at the height where the stroke starts. Example: beside a terrain laid 3 m up,
  the magnet brush paints at 3 m and makes that terrain larger.
- **Start a new terrain**: the next stroke makes another terrain element. Before the first stroke,
  **Cell size** sets the size of its cells instead: smaller for finer shapes, larger for wide
  grounds (fewer triangles).
- **Generate the ground**: hills of the **Area** and **Height** asked, of the ground chosen, made at
  once around the brush. Over the level's own ground (a street, a square), the new ground follows
  it, its edges just under it, and takes its light.

The ground is lit like the level's open ground, not like its tunnels and covered streets: the
industrial zone's paving as bright as where Jak walks on it, a new district generated beside the
slums as bright as their plaza.

| The brush over hills of the desert, a riverbed dug, a hill raised | The right button held and the mouse moved up: the hill it raises, before it is let go |
|---|---|
| ![terrain](captures/building/terrain.png) | ![raise](captures/building/terrain-raise.png) |

| The magnet brush next to a terrain laid 3 m up: the square at its level | Held from there: the terrain made larger at its level, shown before it is let go |
|---|---|
| ![magnet](captures/building/terrain-magnet.png) | ![magnet held](captures/building/terrain-magnet-held.png) |

### Walls and walkways drawn with the mouse

The **Terrain** tab's **Walls** lists the zones' **Walls and ramparts** and the **Raised
walkways**, each with its picture, marked with its game; the mouse over one gives its module and
height:

| Entry | Mark | What it is |
|---|---|---|
| **Wooden palisade** | J1 | Sandover's palisade |
| **Stone wall** | J2 | Main Town's stone wall |
| **Industrial zone wall** | J3 | the industrial zone's metal wall |
| **Port wall** | J3 | the port wall's great doors between buttresses; where it turns, its corner buttress stands on the turn's bisector |
| **Haven City rampart** | J3 | the city's rampart |
| **Industrial catwalk** (a raised walkway) | J3 | the industrial zone's catwalk on its red pillars |

Click one, then in the view:

1. **Hold the left button** where it starts and **move the mouse**: it gets longer by whole modules,
   shown see-through, its length by the cursor.
2. **Turn the mouse aside** (a module off its line): a corner there, and it goes on at a right
   angle; back over the corner undoes that turn.
3. **Let go**: it is built, corners and all, in one undo step.

Started on the end of a wall of the same kind it goes on with it; ended on a corner it joins it. A
walkway's pillars come with its length: drawn longer it gets more pillars and decks, and later,
**R** (Scale) and its orange arrows make it longer or shorter, with more or fewer of them. Example:
the industrial catwalk drawn in an L over a street, a pillar every 49.5 m.

The **Door** part lists the doors a rampart can take: the **Haven City rampart gate**, Jak II's
airlock through the rampart, its floor on the ground, its four doors placed with it (in the game,
one end opens once the other is shut). Click it, then a wall of a Haven City rampart: the door takes
its place; click it again, the wall comes back. Clicked elsewhere, it stands on its own (**R** turns
it).

### The shape of one piece: topology

**Topology** (**T**, **Edit > Topology**, or under the inspector's **More settings**) shows the
shape of one element as the game stores it: its **points** (the corners
of its triangles) and its **faces** (the triangles). Pick some (a click, Shift to add, or a box),
then move, turn or scale them with the gizmo (W, E, R). Use it to fit a piece to its place: a slab
whose corner floats above a slope, pushed down until it touches the ground, or a wall raised to
meet a roof. To give a piece new faces (pull a part out, cut a hole), model it in Blender
([9](#9-building-in-blender)).

![A floor whose top points on the left were picked and moved up 1 m: a slope](captures/building/topology.png)

### Jak II's buildings

Choose **Jak II** at the top of the Catalog or the Levels panel (not extracted yet, the panel offers
**Extract Jak II...**). You get its models, its decor (Haven City as it was), its prefabs, or a
whole Jak II level opened as a level of Jak 3, with its collision. The editor checks what comes in:
a texture whose name Jak 3 already uses is renamed `jak2-<name>`, and the light is compared with the
level's (**Match the lighting**, under the inspector's **More settings**, makes it as bright as the
level's Jak 3 decor).

![The atoll of Jak II opened as a level of Jak 3](captures/building/jak2-level.png)

### Your own models: from Blender

Model a market stall in Blender, bring it in once, then place it in any level as often as you like:

1. In Blender, **File > Export > glTF 2.0**, format **glTF Binary (.glb)**. Model in meters (1 unit
   is 1 meter; Jak is about 1.6 m tall), standing on the ground at the origin. Give its materials an
   image (Base Color) or a plain color, and apply its modifiers when exporting.
2. **Drop the `.glb` on the editor's window**, or use **File > Import a model (Blender: .glb,
   .gltf)...** (a `.gltf` with the files it names). It is copied into the library's `models/`
   folder and follows the cursor: click where it goes.
3. It is now in the Catalog's **Models**, under **My models**. Importing a file of the same name
   again (edited in Blender) replaces it; the copies already placed stay as they were.

Select it: under the inspector's **More settings**, **Imported model** says what was checked when it
came in.

| Check | What it tells |
|---|---|
| Mesh | its triangles; the pieces with an image but no UV map (they show one color: unwrap them) |
| Size | in meters: a model 100 times too big was made in centimeters |
| Images | how many, the largest (over 1024 pixels the level gets heavy) |
| Colors without an image | made into small images of that color: the game draws a material without an image as a checkerboard |
| Parts | Blender's objects, placed as one piece |
| Animations | made with an armature: the **Preview** plays them; in the game the model stays still (decor) |
| Collision | it always collides, unlike the game's small details: by its shape, or by **the box around it** (12 triangles, solid all around, not drawn) when its shape puts more triangles around Jak than the game gathers at once (about 460: past that, he falls through the floor). The **Collision** icon of **In the game** changes it, on any piece of decor ([12](#12-what-objects-do)) |

![A street lamp made in Blender: its smooth globe is too detailed, it collides by the box around it](captures/building/my-model.png)

To model it from the game's own pieces and textures, collision included, use the Blender add-on
([9](#9-building-in-blender)).

### The light of what you place

What you place, paste or move **takes the light of the level around it**: each of its corners
borrows the light of the nearby surfaces facing the same way, the ground and walls made in the
editor included. A piece from a dark cave placed in a sunny street does not stay dark; a piece lit
by the lamps of an indoor level (Onin's tent) placed on the ground of a new level gets that ground's
light. A prefab placed alone keeps the light its pieces had, rather than taking that of one of its
own parts. A new level is lit like Haven City: the sun of the hour, the lamps on at night.

## 9. Building in Blender

The editor builds with what the game has. For a shape the game has no piece for (a footbridge, a
market stall, a water tower), model it in Blender with the add-on **Jak Structure Creation Helper**.
It lays the levels' own textures the way the game lays them, gives you the levels' own pieces, makes
the collision, and exports a prefab into your library. You then place it like any other prefab.

**[The add-on's page](blender-addon.md)** explains how to install it, and walks through a complete
example: a wooden footbridge between two buildings of the slums, modeled in Blender, placed in the
editor, walked on in the game.

![A footbridge made in Blender between two variants of the same slums building](captures/blender/footbridge-street.png)

## 10. Seeing it as the game does: sky, hour, weather

**The game rendering** (**View > Game rendering**, key **G**), on from the start, draws the level
with the game's own renderer: its light at the hour and in the weather you choose, its fog, its
sky. **G** switches to the editor's own view, where every light is on (handy in dark corners).

**View > Sky, hour and weather...** opens a small window:

- **The sky**: half a turn around where the camera looks (a whole turn makes you lose your
  bearings), with its horizon and the four directions, the sun or the moon, the clouds, the stars.
- **The hour**: a slider, and **Dawn**, **Noon**, **Dusk**, **Night**. **Time passes** lets it run.
- **The weather**, as the game has them: clear sky, a few clouds (the game's start), haze, smog,
  overcast, overcast and foggy, rain, storm, storm with rain, storm and foggy; or your own with the
  **Clouds**, **Fog / rain** and **Rain** sliders. **Lightning in a storm** flashes the sky and the
  level.
- **What it changes**: under clouds the sun dims and the light greys, with haze or rain the fog
  closes in, at night the level's lamps light up. Some effects show only at some hours, and all of
  them fade in the fog far away. The window sums it up (*the sun is up, its light 0.92; the fog
  closes in at 1000 m; the lamps are off*).
- **The level's lights** shows or hides the lights baked in the level: its lamps at night, the
  lights always on, the flickering ones.
- **Signs**: the city's signs and posters (Hip Hog's, the Krimzon Guard's emblem) are effects laid
  flat on their black panels, both faces: **View > Effects** shows them.

| Noon, clear sky | Dusk, a few clouds: the lamps on |
|---|---|
| ![noon](captures/game-rendering/noon-clear.png) | ![dusk](captures/game-rendering/dusk.png) |

| Storm with rain | Night: the stars, the lamps of the houses lit |
|---|---|
| ![storm](captures/game-rendering/storm.png) | ![night](captures/game-rendering/night.png) |

The **effects** (steam, sparks, smoke, fire, lights) run in the view (**View > Effects**), and the
**ocean** moves, its waves catching the sun. **Level > Restore the particle effects** adds back the
game's effects of the document's levels where the document has none (a project made before the
editor kept them, or effects deleted).

![The effects of the industrial zone: the labels name the objects that make them (part-spawner is the game's name for an effect); their steam and sparks run around them](captures/game-rendering/effects.png)

## 11. Levels side by side, and the story

**Several levels.** To work where two levels meet, or to build a new level next to one of the
game's, open a level, choose another in **Levels** (**Level > Add a level next to it...** opens it)
and click **Add to the document**: it comes at its place in the world. Below the list, the Levels
tab lists the document's levels, each with its game's mark and a row of icons (the mouse over one
says what it does): the **eye** shows or hides it (the level you opened too: all its elements), the
**target** frames it, the **link** frames where it meets the level you opened, **select** takes it
whole (to move it), the **cross** takes it out. Then the levels **around it in the game** (click
one to add it), and those **Shown with this level** by the game (uncheck one to hide it).

**Levels of Jak II and Jak and Daxter** come in as decor of Jak 3: choose **Jak II** or **Jak 1**
above the list (each extracted once), then load or add one. It brings its decor (its textures
renamed `jak2-...`, `jak1-...`) and its collision (Jak 1's converted to Jak 3's surfaces), without
its actors. Example: Jak 1's jungle added to a level, selected whole, turned a quarter (**E**) and
moved where it goes, its pieces that would cross the level's walls erased.

A level of Jak 1 also keeps its colors under Jak 3's sun (its lighting converted to Jak 3's moods),
its waters (rivers and pools, in their own look) and what stands in it: bridges, lifts,
platforms and machines, as decor (Jak walks on the bridges and platforms, bumps into the barrels
and rocks; the jungle's spring pads throw him 11 m up, as Jak 1's do). In the game its windmills,
sails, water wheels and lamps turn and swing as in Jak 1, and Jak breaks its crates, barrels and
buckets, which give what they held (orbs, eco): the inspector's **Moves** and **Breaks** change
them ([Jak 1's props](decor-in-the-game.md#jak-1s-props)). Orbs, power cells, scout flies, eco and
every living being are left out. Platforms, bridges and doors stand still: for the jungle tower's
elevator, place an elevator of Jak 3 on its route (the Objects' `cty-elevator` fits its shaft) and
remove Jak 1's.

| The industrial zone with the next district and the city walls added | A level selected whole |
|---|---|
| ![several](captures/levels/several-levels.png) | ![selected](captures/levels/level-selected.png) |

**The story.** Some levels change during the game: Haven City's Metal Head tower is blasted, the
forest's statue falls. The bar under the view shows the level at a point of the story: drag its
slider, or click its arrows for the previous or next change. The text next to it names the last
step of the story done, by the game's own name (`tower-destroy-resolution`: the tower's
destruction). Uncheck **Story** to see every state at once. With several levels in the document,
each has its own point of the story: choose the level at the bar's left.

![The city walls at their last state: the step of the story after the Metal Head tower's destruction](captures/levels/story.png)

## 12. What objects do

Select an object: the inspector's **Behavior** says what it does, and lets you change it.

| Object | You choose |
|---|---|
| Doors and airlocks | when it opens: when Jak comes near, never (locked), always, or when Jak comes near **once a condition holds**; from how far; **Rooms behind it**: a level of yours (the rooms of a house, exported as a level of its own) the game loads when Jak comes to the door, the door opening once it is loaded |
| Jump pads, board vents | when they throw Jak up, how high |
| Elevators | when they leave, how fast |
| Crates | which crate (wood, iron, steel...) |
| Every object | whether it is there at all (always, never, once a condition holds) |

A **condition** is one of these: after a mission step, once an object is activated (a floor switch
pressed), or once an object is gone (a crate broken, an enemy killed). **Parameters** lists every
setting the object's code reads, with its default. Example: a door that opens only once the crate in front of it is
broken, so that the player has to find a way to break it first.

![An airlock that opens when Jak comes within 10 m, once a crate is broken](captures/behaviors/airlock.png)

**The decor** can do things too: the inspector's **In the game** is a row of icons (the mouse over
one says what it does, its small arrow opens its choices, each explained; orange: set):

| Icon | A click | Its arrow |
|---|---|---|
| Collision (a cube) | collides or not | its kind: its shape (exact), the box around it (a detailed model Jak would fall through), an invisible wall, none; the kind of surface and its flags |
| Steps (a footprint) | its choices | the sound of Jak's steps and their dust (stone, metal, wood, grass...), or how he moves (ice, quicksand) |
| Effect (a flame) | its choices | hurts, burns, kills Jak |
| Bounce | on or off | how high it throws Jak up |
| Launch (a rocket) | on or off | where it throws Jak along an arc |
| Moves (a prop of Jak 1) | still or moving | the axis it turns about, how fast, a swing and its period, the speed of its own animation |
| Breaks (a prop of Jak 1) | breaks or not | its strength (wood: any attack; iron: a dive or an uppercut; steel; dark eco: hurts Jak), what it holds and how many |

Example: a vent that sends Jak 20 m across a gap, onto the next roof; a windmill of Jak 1's
village turning twice as fast (**Moves**, Turns 45).

**Textures.** Under it, the inspector shows the pictures of the element's textures: a click on one
opens the games' textures for it; the **Textures** icon's arrow lists them all (an image file or a
texture of the games each); the **reset** icon puts back the textures it had before you changed them,
in one undo step. [What the
decor can do in the game](decor-in-the-game.md) explains what the game allows.

### See what an object does: the preview

The inspector's **Preview** plays an object's animation where it stands (a door opening: the list
chooses it), its movement (an elevator), or shows it **breaking** (the hammer: a fence of the factory
thrown apart), its pieces flying as the game's own code throws them. The play icon turns to **pause**
while it plays: paused, the object stays at that frame (the airlock's door half open), and play goes
on from there; the **restore** icon beside it stops it and puts the object back as it was. The
**repeat** icon plays it again and again (orange) or once
([Breakable](decor-in-the-game.md#breakable) gives the numbers).

![The preview of a breakable fence](captures/building/preview.png)

### The collision, face by face

The **In the game** settings work on whole pieces. The **Collision** tool (**C**, or **Edit >
Collision**) works on the collision itself, face by face, as the game stores it, like the
collision dock of OpenRAC's editor for Ratchet & Clank. Example: make the street under Jak's start
in the industrial zone ice, and add a box for him to climb on.

1. **See it.** Open the level and press **C**: its collision is drawn over it, a color per surface,
   and the **Collision** window opens. **Colors** chooses what the colors tell: the **material**
   (the sound of the steps; ice slides), the **effect on Jak** (hurts, burns, kills) or the
   **kind** (ground, wall, obstacle). The legend lists the surfaces and their faces. **View >
   Collision** shows it without the tool.
2. **Pick faces.** A click picks the face under the cursor; **Shift + click** adds one or takes it
   out; a **double click** picks the faces of its surface touching it (a whole floor); a **drag**
   draws a box (every face whose middle is in it, seen or not). A surface of the legend picks all
   its faces, and **Faces under the pieces selected** picks those under the pieces you selected
   before starting the tool.
3. **Change them.** Choose a surface (material, effect, kind, and More options), then click **Give
   it to the faces picked**. **Delete the faces picked** (**Del**) removes them, so Jak goes through
   there. To move them, set the distances (they are drawn where they will go), then **Move them**.
4. **Add some.** A click leaves a yellow cross where it lands: **A floor** or **A box** adds one
   there, of the surface chosen (a floor over a hole, an invisible wall at a cliff's edge).
   **Collision from the shape of the pieces selected** gives pieces faces of their shape to change
   one by one (their own collision becomes none).
5. **Check.** **Where Jak may fall through** marks in red the floors where Jak meets more triangles
   than the game gathers at once (460).

Every change is one step to undo, and is saved with the project. The export writes the faces the
tool added always, and the levels' own faces with **The game's collision** (its default).

| Colored by kind: ground green, walls blue, the street picked | The street made ice, a box of metal added |
|---|---|
| ![kind](captures/collision/kind.png) | ![painted](captures/collision/painted.png) |

## 13. Where creatures walk: nav meshes

The game's creatures walk on **nav meshes**: flat shapes laid over the ground that tell them where
they can go. You need one under each creature you place with the Gameplay tab's **Creature**
([Gameplay](#gameplay-start-checkpoints-creatures-death-zones-zones)); without creatures, skip this.

The quick way is the **Nav-mesh** tab (the footprints) and its **Where creatures walk**: choose
the creatures' size (**Small**, **Jak's size**, **Large**), then **Make it for the whole level**.
The ground they can walk on shows in color over the level (**Show it over the level**), around the
walls and the crates; death zones and decor Jak goes through are left out. **Clear it** takes it
away. **More settings...** (or **Level > Nav meshes...**) gives more control: a creature of the size
you set, the whole level or only around the selection, and **Export the nav meshes...** writes them
alone for the game. Each nav mesh is drawn in its own color, and is saved with the project and the
export. Select one: the inspector says whether it suits the game, and **Generate this area again**
makes it again.

Which surfaces count? On a level of the game, the editor uses its collision as the export gives it
to the game, not every roof drawn: a roof Jak could never reach has no collision, and a creature
there would fall through it. Only ground counts (not a flat top the game marks as a wall, nor a
deadly, burning or sliding surface), and only where the decor is still shown: a piece you deleted
or hid takes its collision with it, as in the export.

| The nav meshes of the slums | Made in one click around three crates (Jak's size) |
|---|---|
| ![slums](captures/nav-meshes/navmesh.png) | ![walk](captures/building/walk.png) |

## 14. Saving

**File > Save** (Ctrl+S) saves your work, only when you ask, in a folder of its own:
`library/projects/<name>/<name>.glb` (a standard 3D file that Blender opens too) and its nav
meshes. A level of a [project](#open-a-level) is saved in the project's folder
(`projects/my-world/my-district/`), and the project's own file keeps only the links to its levels.
**File > Open project...** (Ctrl+O), **Recent projects**, **Levels > Custom** (a project: the
**Projects** menu too) or its `.glb` dropped on the window open it again; **Save as...**
(Ctrl+Shift+S) saves it under another name.
Opening another level, or closing the editor, with unsaved changes asks first: **Save** or **Don't
save**.

## 15. Playing it in the game: try it, export it

### Try it in the game (F5)

**F5** (or **Try (F5)** in the toolbar, or **Level > Try in the game**) plays your level in the game
you installed, Jak at its start (the **Jak starts here** flag of the Gameplay tab, else a point of the
level), or at the checkpoint selected when one is: select a checkpoint, press F5, and Jak starts
there. Nothing of the game is installed, decompiled or compiled for it. It plays in the game the
level is made for ([The game of a level](#the-game-of-a-level)): a level for Jak II in Jak II.

It uses the game you [extract from](#extract-your-game): from the OpenGOAL Launcher, that game of
the Launcher's active version; on its own, the folder in **File > Settings...**, *Games installed*,
which can also be a jak-project you built. The line under it says `OpenGOAL v0.3.9, ready.`, or
what is missing (the game not compiled, `goalc` missing...); until then the button stays grey, its
tooltip saying why.

A try exports the level as `jle-test`, builds it and compiles its code (the behaviors you set) with
your game's own `goalc` (OpenGOAL's compiler), puts two files next to the game's
(`out/jak3/iso/JLT.DGO` and `out/jak3/fr3/jle-test.fr3` for Jak 3, `out/jak2/...` for Jak II, new
names that replace nothing), then
starts the game (`gk`) and brings Jak there. The status bar follows each step
([in detail](architecture.md#the-try-in-the-game-f5)). It takes a few seconds; the first try of a
session takes about 20 seconds more, while `goalc` learns the game's engine once.

After a change, press F5 again: the last try's game closes and the new one opens. Closing the
editor closes that game and takes the two files away.

What follows is Jak 3's: a level for Jak II or Jak and Daxter is tried alone.

**A level replacing one of the game's** (the Levels tab's *Replace a level of the game*, or the
Gameplay tab's **Replaces**) is tried in its place: the game loads your level where it loads that
one, and Jak starts at the game's continue point showing it nearest to your **Jak starts here**
flag. **The levels its doors load** (a door's **Rooms behind it**, set with its behavior) are tried
with it when they were exported before (a level of its own in `library/exports/`): they are built and declared too, and the door loads them as in the
game. **The levels added to the document** that a level of yours replaces (exported before, its
latest export) are tried in their place too. Example: Haven's wall (`ctywide`) replaced with an
airlock whose outer door loads a jungle exported as `hjungle`, and the old slums (`ctysluma`, added)
replaced by a project where a ground floor was taken out to open a passage: F5 builds the three, Jak
walks from the slums through the passage and the airlock, and the door opens once the jungle is
loaded.

The objects of a level made by OpenGOAL's level builder come in a try whatever the game's option
**PS2 actor visibility** says. Installed by hand, turn that option off: with it on, the game births
only the objects its visibility data shows, and the builder writes none.

The game of a try listens to the compiler on a port of its own, the first free one from 8130:
OpenGOAL's `gk` always takes 8114 for Jak 3 whatever its `--port` says, so the editor runs a copy of
your `gk` with that one number changed (kept in `game-test/jak3/gk-<port>/` of the settings folder;
your installed game is never changed). Other OpenGOAL games, yours or another tool's, can run
meanwhile. For a game started by hand, `tools/gk_on_port.py <gk.exe> <port>` makes the same copy.

When a try fails, its message is in the log; `goalc.log` and `gk.log`, in `game-test/jak3/` of the
settings folder, hold what the compiler and the game said.

### Export it

**Level > Export for the game...** writes the level as a **custom level of OpenGOAL** for the game
it is made for ([The game of a level](#the-game-of-a-level)) in `library/exports/<project>/`, laid
out like jak-project, with a `README.md` that gives the exact lines to add and how to build the
level and go there. For Jak II or Jak and Daxter the window shows only what that game takes: no
level replaced, no objects, no sea (and no memory mode for Jak and Daxter).

![The export window and its report](captures/export/export-window.png)

The window's fields:

- **Name**: your level's name in the game, 3 to 10 lower-case letters, digits or `-` (`my-ctyslum`).
- **Nickname**: 3 letters, the name of its file (`mct`). **ISO name**: the same in capitals, 8 at
  most. **First actor id**: the number its objects' ids start from (leave it).
- First, **what the level becomes in the game**: **a level of its own** (a new level, its own name)
  or **replace a level of the game** (then **In place of**: which one, below).
- **With the actors** exports its objects too.
- **Memory** (the MCP's `export_level` `memory`): how much of the game's level memory it takes.
  **Large (alone)** (the default) leaves room only for a small level beside it; a level loaded next
  to the city's levels (by a door) must be **Small, beside a district**, about 7 MB, as the slums'
  districts are (**Medium** and **Tiny** lie on either side). A level
  replacing `ctywide` keeps its slot, about 4 MB (the rest is the city's cars and passers-by). The
  report says when the collision alone takes more than 1 MB: the level builder lays a grid of 7.3 m
  cells over the whole collision, empty ones included, so a collision spanning the city and its
  mountains takes tens of MB.
- **Collision heights (m)**: keeps the game's collision between two heights only, cut there (all of
  it: the game's, the boxes', the shapes'). `ctywide`'s walls go under the sea and up to 60 m: from
  -1 to 42.9 its grid takes about 1 MB and every place Jak reaches keeps its collision. Kept with
  the document: the try in the game uses it too.
- A level moved or turned as a whole (its groups moved the same way, as a jungle of Jak 1 set
  elsewhere) keeps the game's collision of its pieces: it moves with them. So does a piece a few
  of whose points were moved (a tenth at most, the Topology tool: a ground lowered where it rose
  past a wall).
- **Haven's sea around it**: the game draws Jak 3's ocean (its surface at 0 m) wherever the level
  is shown, as the city's districts by the water do; a **Water** zone there lets Jak swim. For a
  level out at sea (an island in Haven's sea), or `ctywide` replaced with the sea beyond its
  wall. Kept with the document: the try in the game uses it too. The city's walls stop at the
  water's surface and the sea has no floor: close the sea along them with boxes whose collision is
  **Invisible** (from 4 m under the surface to 1 m above it), and keep the **Water** zone out of
  places under the surface, such as a building's cellar. Walls far out at sea belong to a level whose
  collision already spans that far (the builder's grid covers all of a level's collision, so one
  long wall can cost ctywide a megabyte), with a zone loading that level before Jak gets there.
- The collision: **The game's collision** (the default) keeps the game's own where its decor is
  still in place, and makes one from the shape of what you placed or moved; **Made from the decor**
  makes it all from the shapes, which is heavier.
- **Start (m)**: where the player starts. It is a continue point of the level by default, or the
  **Jak starts here** flag when there is one.
- **Folder**: where it is written.

The behaviors you set are written as the level's own code, and the code the objects need goes into
the level's DGO in an order the game can load: a type's parent first, even from the code of another
level loaded beside it in the game (the city's squads under Spargus' cars). [What the export
writes](architecture.md#24-the-export-for-the-game) lists every file.

The **report** says what changed, where the collision might be too dense for the game, and which
objects were left out because the game would crash on them:

- objects whose code needs a level of the game by its name (the volcano's breaking ground needs
  `volcanoa` loaded): replace that level to keep them;
- battles, whose creatures come from the game's own tables, with models the level does not have:
  place creatures with the Gameplay tab's **Creature** instead.

**Replace a level of the game.** A level made from one of the game's (say `ctyindb`) can take its
place: the game then loads yours wherever it loaded the original, with its continue points, music
and missions. Nothing of the game is written over: the export gives a line that, after the game's
own definition, has the game load your level under the original's name (take it out to play the
original again); a try in the game does the same in memory.

1. **Level > Replace a level of the game...**, then choose the level.
2. **Show the original, to compare**: the game's level appears as a blue ghost.
3. **Place it where the original is**, and check where the game starts the player (green: ground
   under it).
4. **Export in place of ...**.

![A level made the replacement of ctyindb: the Levels tab's section](captures/export/replace.png)

**Keep it in the game.** A try is for testing. To keep the level in your game, or to share it,
export it and add it to the game's sources by hand. The tutorial **Add your level to the game by
hand** (**Help > Tutorials**, or **Add it by hand...** in the export window) walks you through it,
and the export's `README.md` gives the exact lines for your level:

1. Get **jak-project** (OpenGOAL's source code) from
   [open-goal/jak-project](https://github.com/open-goal/jak-project) and build it as its README
   explains, with your Jak 3 extracted and decompiled in it. You get `goalc` (the compiler of the
   game's language) and `gk` (the game); the export makes up for what its level builder does not
   write.
2. Copy the export's two folders, `custom_assets` and `goal_src`, into the jak-project folder (they
   merge with the folders of the same names).
3. Add the lines the export's `README.md` gives to `goal_src/jak3/game.gp` and
   `goal_src/jak3/engine/level/level-info.gc` (for a replacement, its line at the end of that file:
   the game's definition stays as it is).
4. Start `goalc`, type `(mi)` and wait for *Successfully built all*.
5. Run `gk -g jak3 -- -boot -fakeiso -debug`, then type in `goalc` `(lt)` and
   `(start 'play (get-continue-by-name *game-info* "my-ctyslum-start"))`: Jak appears in your level.

![The export's report: open its folder, its README, or add it to the game by hand](captures/export/by-hand.png)

## 16. Building with an AI assistant

An AI assistant (Claude, or any program that speaks MCP) can build in the editor for you: you
describe the level, and it opens it, places the decor and the prefabs, looks at the result and
shows it to you, in your window, every change undoable. It needs your permission: **File >
Settings... > Assistant (MCP)**, **Let an assistant control the editor**. While one is connected,
the status bar says **Assistant connected**.

**[The MCP tutorial](mcp.md)** explains how to set it up, what to ask, and what it can do, such as
building what a picture shows from a level's own buildings
([Build what a picture shows](mcp.md#build-what-a-picture-shows)). With an MCP server for Blender
(Blender Lab's **MCP** extension), it can also model in your open Blender what the game lacks
([9](#9-building-in-blender)). [The AI pipeline](ai_pipeline_context.md) lists what it builds with
and the rules it keeps.

![What an assistant built and saw, at the height of the player's eyes: a street of Jak II's Main Town, a fountain, trees](captures/mcp/assistant-view.png)

## 17. Keys and mouse

| Key | Action |
|---|---|
| W, E, R | Move, rotate, scale |
| T, B, C | Topology tool, terrain brush, collision tool (again or Esc: done) |
| X | The eraser: a click takes away what you put (again or Esc: done) |
| Orange arrows of a structure or a zone, dragged | Longer, wider or higher, with more of its pieces (Esc: dropped) |
| M, [ and ], with the terrain brush | Free or magnet brush; the square smaller, larger |
| R, Shift + R, with the Build tool | Turn what a click builds (a bay, a gate on its own, stairs) by 90 degrees, the other way |
| Click, Shift / Ctrl + click | Select, add to (or take out of) the selection |
| Double click, left button held still | Select the whole prefab or group (else the assembly) |
| Drag from an empty spot | Box selection (Shift: add, Ctrl: take out) |
| Drag from a selected element | Move the selection (Ctrl: forward / back, Shift: finer) |
| Click again at the same place | The next element under the cursor |
| Right button held on the selection | Turn it every way |
| Ctrl+G, Ctrl+L | Select the assembly, the whole level |
| Ctrl+Shift+G | Group the selection |
| Ctrl+C, Ctrl+V, Ctrl+D, Del | Copy, paste, duplicate, delete |
| Ctrl+Z, Ctrl+Y (or Ctrl+Shift+Z) | Undo, redo |
| F, Home | Frame the selection, the level |
| G | Game rendering on / off |
| While placing: left button held, R / Ctrl + wheel, Shift on release | Move it before it lands; turn it (R: 45 degrees, Ctrl + wheel: 15); keep placing copies |
| While placing a prefab: V, Shift + V | Another variant of it; mirrored |
| Esc | Stop placing, then clear the selection |
| Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S | New level, open, save, save as |
| F1 | The guide |
| F5 | Try the level in the game |

## 18. Files and folders

Everything the editor makes from your game lives in your **library**, the folder you chose at the
first start ([Your library](#your-library)):

```text
<library>/
  jak3/                  the extracted levels of Jak 3 (jak2/: Jak II's, jak1/: Jak and Daxter's)
  prefabricated/         the prefabs: yours, the custom ones in prefabricated/custom/, the game's
                         in prefabricated/game/
  models/                your own models (My models): imported, or exported by the Blender add-on
  projects/<name>/       a level saved on its own: <name>.glb and its nav meshes
  projects/<project>/    a project: <project>.glb linking its levels, each in a folder of its own
                         (projects/<project>/<level>/)
  exports/<project>/     the levels exported for the game (exports/<project>/<level>/ for a level
                         of a project; older exports: export/<project>/)
  textures-index.json    the index of the game's textures the Blender add-on lists
  building-patterns.json how each level's buildings are made, measured by the add-on
  textures-cache/        the pictures of the textures the add-on showed
```

The prefabs, projects and exports hold the game's data: keep them on your computer. How the
repository itself is laid out is in [the architecture](architecture.md#3-the-map-of-the-repository).

**The editor's settings folder** is `%APPDATA%/OpenGOAL/level-editor` on Windows,
`~/.local/share/OpenGOAL/level-editor` on Linux and
`~/Library/Application Support/OpenGOAL/level-editor` on macOS, whether you open the editor on its
own or from the OpenGOAL Launcher. It holds your preferences (the library, the games installed, the
language, the recent projects, whether an assistant may control the editor), the pictures of the
panels, what the catalog read of the levels, and the work folders of the extraction (`extract/`)
and of F5 (`game-test/`). The settings of the editor's earlier versions are moved there once, and
their old folders deleted ([which ones](architecture.md#16-what-the-host-gives-the-editor)).
