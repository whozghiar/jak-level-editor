# The Level Editor

This page presents Jak Level Editor, the program that opens the levels of the Jak and Daxter games,
places what you build in them and plays the result in the game. Each section shows one thing it
does, with a GIF or a screenshot; the [user guide](user-guide.md) is the full reference, step by
step. What the game has no piece for is modeled in Blender with the
[editor's add-ons](blender-addon.md), then placed here.

![The editor: the bar of icons and a tab on the left, the level in the middle as the game draws it, the inspector on the right](captures/getting-started/window.png)

| In the window | What it holds |
|---|---|
| The toolbar | **Move (W)**, **Rotate (E)**, the **Eraser (X)**, **Snap**, **Try (F5)**, undo and redo |
| The bar of icons, on the left | the tabs: Levels, Terrain, Catalog, Prefabs, Gameplay, Zones, Nav-mesh |
| The view, in the middle | the level as the game draws it; what you select shows its gizmo |
| The inspector, on the right | what is selected: its actions, what it does in the game, **More settings** |

## Open the game's levels

Pick any of Jak 3's 105 places, or a level of Jak II or Jak and Daxter, in the **Levels** tab. The
editor draws it with the game's own light at any hour, its fog, its sky and its weather, so what
you see is what the game will show.

![The port from morning into the night, then under clouds, rain and a storm](gifs/levels.gif)

| Noon | Night | Storm |
|---|---|---|
| ![noon](captures/game-rendering/noon-clear.png) | ![night](captures/game-rendering/night.png) | ![storm](captures/game-rendering/storm.png) |

Several levels can be open side by side, at any moment of Jak 3's story. A level of the game you
change becomes a level of your own, kept in a project with the others of its world.
[Open a level](user-guide.md#open-a-level) tells more.

## Select, move, turn

A click selects what the cursor points at. A **prefab** you placed (a building, a tree, anything
saved as a set of pieces) is selected whole, its models and their collision together; a click
again at the same place takes one piece alone. Drag the selection to move it, or use the gizmo:
**W** moves along its arrows, **E** turns it with rings drawn as an animation studio draws them (a
yellow ring turns it flat on the screen, the grey circle turns it freely). The orange dot is the
pivot.

![A building clicked: the whole prefab selected, dragged, turned with the green ring, then undone](gifs/editing.gif)

- **The eraser (X)** takes away what you put with a click: a prefab whole, any other piece alone.
- **Every change can be undone**, back to any step of **Edit > History**.
- **Snap** moves by 0.5 m and turns by 15 degrees, so that pieces meet exactly.

![The eraser: the building under the cursor outlined in red, taken away, trees swept, then undone](gifs/eraser.gif)

Objects and prefabs keep the size the game gives them: the editor places, it does not stretch.
[Selecting and moving things](user-guide.md#4-selecting-and-moving-things) has every key.

## Place what the game has

The **Prefabs** tab holds the game's buildings and props as prefabs, those of Jak 3, of Jak II's
Haven City and of Jak and Daxter's villages, and those you made in Blender. Click one, then click in the view. **V** gives a building
another variant of itself (its stains, vines and signs changed), **Shift+V** mirrors it, so that a
street of the same house does not look copied.

![A house placed where the cursor is, turned, then a slum building in three variants](gifs/prefabs.gif)

The **Catalog** tab holds the game's objects (doors, crates, elevators, jump pads), its visual
effects and its decor parts.

| The same building, another variant | Sandover's houses in a street of Jak 3 |
|---|---|
| ![variant](captures/prefabs/variant.png) | ![jak1](captures/prefabs/jak1.png) |

![The catalog's interactive objects](captures/catalog/interactive.png)

[Prefabs](user-guide.md#7-prefabs) and [the catalog](user-guide.md#6-the-catalog-everything-you-can-place)
tell more.

## Paint the ground

The **Terrain** tab paints a ground with one of the grounds of Haven City's districts (the slums'
flagstones, the port's paving, the farms' grass...), named and sorted by district. Hold the mouse
over the view: the ground is laid with the district's relief. The same brush raises, digs, smooths
and flattens it.

![The slums' flagstones painted, then the cracked ones beside them, then a hill raised with the right button](gifs/terrain.gif)

![The Terrain tab: the grounds of the slums, the tools, a hill being shaped](captures/building/terrain.png)

The rocks, pebbles and grass the game lays on its grounds are prefabs you place on it.
[Painting a level's ground](user-guide.md#painting-a-levels-ground-the-terrain-tab) tells more.

## Make it playable

The **Gameplay** tab places where Jak starts, the checkpoints he comes back to, the death zones he
falls into, the water he swims in, and the creatures of the level's game, named as the Jak and Daxter
wiki names them (in French when the editor is): 13 of Jak 3's and 21 of Jak II's, each played in the
game (grunts, robo-goons, stingers, roboguards, juicers, centurions...), and 18 of Jak and Daxter's
(babaks, lurker crabs, bone armor lurkers...), of which the babak, the lurker crab, the hopper and
the yakow were played in the game, the others built. Each patrols a few meters
around its flag and attacks Jak once he comes near. The water's surface is drawn as the game draws
it: the game keeps it still (only the sea of Haven, drawn by the game itself, moves).

![A course of platforms: where Jak starts, a checkpoint, a creature, a death zone; then the nav mesh made in one click](gifs/gameplay.gif)

Its **Check the level** lists, as you build, what would break the level in the game (in red: no
start, a creature with no ground to walk on) and what it lacks (in grey: no checkpoint, no death
zone). A click on a line shows what it is about.

![The Gameplay tab: the start, a checkpoint, a creature and a death zone placed, the check of the level](captures/building/gameplay.png)

A zone, water or the death zone is resized with its orange arrows, its other side staying where it
was.

![A death zone's orange arrows dragged: wider, then higher](gifs/arrows.gif)

[Gameplay](user-guide.md#gameplay-start-checkpoints-creatures-death-zones-zones) tells more.

## Where creatures walk: the Nav-mesh tab

Creatures walk only on the level's **nav meshes**: flat shapes over the ground telling them where
they can go. Choose their size and click **Make it for the whole level**:

| Size | Keeps from the walls | Room above | For |
|---|---|---|---|
| **Small** | 0.3 m | 1 m | a stinger: reaches narrow passages |
| **Medium** | 0.6 m | 2 m | Jak's size, most creatures |
| **Large** | 1.5 m | 4 m | a roboguard: leaves narrow streets out |

![A square of the slums with a building and a tree: the ground creatures walk on, in color, around them](captures/building/walk.png)

[Nav-mesh](user-guide.md#13-nav-mesh-where-creatures-walk) tells more.

## Zones

The **Zones** tab makes boxes that change the game while Jak is in them: a music, an ambient sound,
a voice line of the game, the camera, the levels loaded and let go. Give each a **name** and a
**color**: the view draws it in that color and writes its name over it, so that you know each zone
at a glance.

![A zone made with the button, colored green and named Market music; a second one in blue](gifs/zones.gif)

![Two zones, their names over them; the first selected, its music set in the inspector](captures/building/zones.png)

The game's own regions of the levels you opened show in the same tab, and their continue points
read in words: `ctyindb-bbush-2` is **Checkpoint · side mission 2**.

## Light it: the Lighting tab

The **Lighting** tab (the light bulb) lights the level as the game does. The game mixes eight layers
of light on every vertex by the hour: the sky, the sun from four directions, and three for the
level's lamps (lit at night, always, flickering). The tab fills them.

![A slum street with three lamps: the hour going round, the shadows turning with the sun, the lamps lit at night](gifs/lighting.gif)

- **Lamps**: choose a color, when it is lit and how far it reaches, click **Place a lamp**, then
  click where it stands: its bulb is 2.5 m above, and what is around it is lit at once. Move it,
  change it in the inspector or delete it: its light follows. The game draws no lamp: put it in a
  lamp of the decor, a window, a fire.
- **Compute the light**: the decor, the terrain and the shapes lit from the level around them, the
  whole level or the selection, in a fraction of a second. Each element keeps the light it had (the
  game's artists', a new ground's): the computation darkens it where the sun's four directions are
  in shadow and where the sky is hidden, and adds the lamps. **Sun** sets how dark the shadows are,
  **Dark corners** how dark the corners and what is under a roof get. Computing again never darkens
  it; undo puts the light back.
- **Brightness of the selection**, and the **hour and weather** the game rendering shows.

![The Lighting tab: the lamps of the street listed, a lamp selected, its settings in the inspector](captures/lighting/tab.png)

| Before | Computed, 9:00 | Computed, 16:00 | 22:00, three lamps |
|---|---|---|---|
| ![before](captures/lighting/before.png) | ![morning](captures/lighting/morning.png) | ![afternoon](captures/lighting/afternoon.png) | ![night](captures/lighting/night.png) |

The export takes the light to the game, the lamps included: Jak 3's levels light them as the city
does, Jak II's get a few lines of level code doing the same, and Jak and Daxter's palettes (times
of the day) get them at night. **F5** sets the game's clock to the hour the editor shows.

![The same street in Jak 3 at 22:00, tried with F5: the red lamp lit always, an orange one lit at night](captures/lighting/in-game-night.png)

[Lighting](user-guide.md#lighting-the-level-the-lighting-tab) tells more.

## What objects do

Select an object and set what it does: a door that opens once a crate is broken, an airlock whose
doors open one after the other, an elevator, decor Jak bounces on.

![An airlock of the game: its two doors and what opens them](captures/behaviors/airlock.png)

[What objects do](user-guide.md#12-what-objects-do) tells more.

## Try it in the game, export it

**F5** builds the level in a few seconds and opens it in the game you installed, Jak at its start;
nothing of the game is installed or compiled, and closing the editor takes the level's files out
again. **Level > Export for the game...** writes the files to copy into a jak-project, with a
README giving the exact lines to add.

![The export window](captures/export/export-window.png)

[Playing it in the game](user-guide.md#15-playing-it-in-the-game-try-it-export-it) tells more.

## Build with an AI assistant

An AI assistant (Claude Code, or any program that speaks MCP) builds in your window from your
words or a picture: it places prefabs, makes the level playable and looks at the result from the
player's height. The [MCP tutorial](mcp.md) sets it up.

![An assistant building a small square of Haven City call by call](gifs/assistant.gif)

## Next

- [User guide](user-guide.md): every feature, step by step, and every key.
- [The Blender add-ons](blender-addon.md): model what the game lacks, with its textures and
  collision, and export it as a prefab for this editor.
- [MCP tutorial](mcp.md): building with an AI assistant.
