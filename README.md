# Jak Level Editor

Jak Level Editor lets you change the levels of the Jak and Daxter games, or build new ones, then
play them in the game. It works with [OpenGOAL](https://github.com/open-goal/jak-project), the
project that rebuilds the PlayStation 2 games so that they run natively on PC, from your own discs.
It comes in two parts that work together:

| | The Level Editor | The Blender add-ons |
|---|---|---|
| **Does** | opens the games' levels, places what they have, makes them playable, tries them in the game | models what the game lacks, with its textures and its collision |
| **For** | anyone, no 3D skills needed: click, drag, play | people who model in Blender |
| **Gives** | a level, tried with **F5**, exported for the game | a prefab, ready to place in the editor |
| **More** | [The Level Editor](docs/level-editor.md) | [The Blender add-ons](docs/blender-addon.md) |

New here? [Your first level, from A to Z](#your-first-level-from-a-to-z) uses both, step by step.

## The Level Editor

The editor reads the levels from **your own copy of the game** and shows them as the game draws
them, at any hour and in any weather. You place the game's buildings, objects and decor where you
want them, paint the ground, say where Jak starts, where he dies and which creatures appear, and
press **F5** to play it in the game.

![A building clicked: the whole prefab selected, dragged, turned with the rotate gizmo, then undone](docs/gifs/editing.gif)

- **Opens the games' levels**: Jak 3's 105 places, and the levels of Jak II and Jak and Daxter,
  several side by side.
- **Places what the game has**: its buildings as prefabs, those of the three games (each copy can
  be another variant of itself), its objects (doors, crates, elevators), its effects, and the grounds of Haven City's
  districts, painted with a brush.
- **Makes a level playable**: Jak's start, checkpoints, death zones, water, the creatures of the
  level's game (13 of Jak 3's, 21 of Jak II's and 18 of Jak and Daxter's)
  and the ground they walk on, drawn as a rectangle in the view (a level's own read from the game);
  a check lists what would break the level.
- **Sets zones** (music, sounds, voice lines, camera, levels loaded), each with its name and color,
  and **what objects do** (a door opening once a crate is broken, an airlock, an elevator).
- **Lights it**: light sources of any color, lit at night, always or flickering, turned to point
  their light, that light what is around them at once (a level's own, read from the game, listed
  apart); a sky for a level made from nothing; and the light of the sun and the sky computed with
  its shadows, as the game shows it at every hour.
- **Tries it in the game** with **F5** in seconds, and exports it for a jak-project.
- **Lets an AI assistant build for you** from your words or a picture ([MCP tutorial](docs/mcp.md)).
- Speaks **English and French**.

## The Blender add-ons

The editor places; it does not model. When a level calls for something the game never made (a
footbridge between two roofs, a market stall, stairs of your own), you model it in Blender with the
add-on of your game: **Jak 1**, **Jak II** or **Jak 3 Object Helper**.

![The Jak 3 add-on: a wall modeled in Blender gets the slums' plaster, then its base the slums' bricks, laid as the game lays them](docs/gifs/blender-texture.gif)

- **The game's textures**, listed from the levels you extracted and laid as the game lays them (how
  often they repeat, which way up), with UV tools to fit them.
- **Parts at the game's sizes** and the **levels' own pieces** (posts, beams, railings, doors,
  windows), placed on the floor or along a curve.
- **Collision** Jak walks on, with the game's surfaces (wood, metal, ice...) and events, made in one
  click.
- **A check of the prefab** before export: what would break or look wrong in the game.
- **Export as a prefab** into your library, its collision set, ready to place.

## How they work together

The two tools share your **library** (the folder of your extracted games, projects and prefabs) and
nothing else. Blender shapes what is missing, the editor places it among the game's own pieces,
lights it like the level and plays it:

```mermaid
flowchart LR
  A["Blender add-on<br/>model, game textures, collision"] -- "prefab (.glb)" --> B["Your library<br/>prefabricated/"]
  B --> C["Level Editor<br/>place, vary, make playable"]
  C -- "F5 or export" --> D["The game"]
```

| 1. Modeled in Blender | 2. Placed in the editor | 3. Walked on in the game |
|---|---|---|
| ![blender](docs/captures/blender/overview.png) | ![editor](docs/captures/blender/footbridge-street.png) | ![game](docs/captures/blender/jak-on-the-bridge.png) |

Example: a wooden footbridge for Haven's slums, modeled with the Jak 3 add-on from the slums' own
wood, given its collision and exported as `slum-footbridge`; placed in the editor between two
variants of the same slum building; tried with **F5**, Jak walks across it.
[The Blender add-ons](docs/blender-addon.md) goes through it step by step.

## Your first level, from A to Z

This tutorial builds a street of Haven's slums between two of the game's buildings, joins them with
a footbridge modeled in Blender, makes the street playable and plays it in Jak 3. It uses both
tools, and takes about half an hour.

![The ten steps of the tutorial, one after the other](docs/gifs/tutorial.gif)

You need the editor with Jak 3 extracted ([Get it](#get-it), then
[Install](docs/user-guide.md#2-install)), and for step 4 Blender 4.2 or later with the **Jak 3
Object Helper** add-on ([Install](docs/blender-addon.md#install)). Jak 3 installed with OpenGOAL
plays the level at step 11.

### 1. A new level for Jak 3

**File > New level** (**Ctrl+N**) asks which game the level is for: choose **Jak 3**, the game that
gets everything the editor makes. A new level has no sky: open the **Lighting** tab (the light bulb)
and click **Make a sky**, or the game rendering and the game show it on black.

![File > New level: Jak and Daxter, Jak II or Jak 3](docs/captures/tutorial/01-new-level.png)

### 2. The street

Open the **Terrain** tab (the mountain), unfold **Slums** and click **Slum flagstones**. Hold the
left button over the view and sweep: the slums' paving is laid where the brush goes. **Size**, under
the tools, widens the brush; **Shift** erases. Make a street about 110 m wide and 150 m long.

![The Terrain tab: the grounds of the slums, the street painted](docs/captures/tutorial/02-ground.png)

### 3. Two of the game's buildings

Open the **Prefabs** tab and type `slum building` in the search box. Click **Slum building (two
floors)**, then click on one side of the street: the building lands on the paving. Place a second
one on the other side, facing the first: while it follows the cursor, press **R** to turn it by 45
degrees (four times, half a turn) and **V** for another variant of it, so that the street does not
look copied. Leave **31 m** between the two facades, the footbridge's length.

![Two slum buildings facing each other across the street, two variants](docs/captures/tutorial/03-buildings.png)

### 4. A footbridge, modeled in Blender

The game has no footbridge to join the two buildings: Blender makes it, in the slums' own textures.
In Blender's sidebar (**N**), the **Jak 3** tab:

1. **Build**: set **Zone** to `ctysluma`, the slums. Put the 3D cursor 12 m up, set **Length** to
   31.2 m and **Width/Depth** to 3 m, then click **Floor slab**: the deck.
2. **Textures of the game**: search `city-dirtywood` and click **Apply to the selection**: the slums'
   wood, repeated as the game repeats it.
3. **Build** again: beams under the deck, a railing on its edge, then **Arrange > Copies along the
   curve** puts twelve railings along a curve drawn on each edge; two posts as pillars, **Set to
   floor** stands them on the ground.
4. **Collision and export**: **Make the collision** gives each piece the box Jak walks on, and
   **Check the prefab** says what would break in the game (nothing red here). Type `slum-footbridge`
   in **Name** and click **Export**: the prefab is in your library, ready to place.

| The slums' textures laid as the game lays them | The prefab checked before export |
|---|---|
| ![texture](docs/gifs/blender-texture.gif) | ![check](docs/gifs/blender-check.gif) |

[The Blender add-ons](docs/blender-addon.md#worked-example-a-footbridge-between-two-buildings-of-the-slums)
goes through this footbridge piece by piece.

### 5. The footbridge in the street

Back in the editor, **Prefabs > My prefabs** lists `slum-footbridge`. Click it, press **R** twice to
turn it across the street, then click in the middle of the street: its pillars stand on the paving
and its deck meets the two facades 12 m up. It takes the street's light by itself.

![The footbridge between the two buildings, from the street](docs/captures/tutorial/04-footbridge.png)

### 6. Make it playable

Open the **Gameplay** tab (the runner) and place, each with its button then a click in the view:

| Button | Where | In the game |
|---|---|---|
| **Create a start point** | on the deck (**R** turns the flag to face the other building) | Jak appears there |
| **Create a checkpoint** | in the street | where Jak comes back after a fall |
| the **Robo-goon**'s picture, under **Creatures** | in the street | a Krimzon Guard robot appears there |
| **Create a death zone** | in the street, then dragged down under it by its green arrow and widened by its orange arrows | Jak falling off the level comes back at the checkpoint |

**Check the level**, in the same tab, shows a red line: the robot has no ground to walk on yet.

![The Gameplay tab: the start, the checkpoint, the robot and the death zone placed; the check in red](docs/captures/tutorial/05-gameplay.png)

### 7. The ground creatures walk on

Open the **Nav-mesh** tab (the footprints) and click **Create a nav mesh**: its tools open at the
left of the view. Keep **Surface** and drag a rectangle over the street. The street turns color where
a creature can walk, around the buildings' walls. (**Path**, points clicked along the ground, makes a
strip a creature follows: [a worked example](docs/zones-navmesh-lighting.md) uses both.)

![The Nav-mesh tab and Create a nav mesh's palette: the walkable ground in color over the street](docs/captures/tutorial/06-navmesh.png)

### 8. A music

Open the **Zones** tab (the cube), click **Create a zone**, then click in the street. Drag its orange
arrows until it covers the street. In the inspector, name it `Slums music`, pick a color, and set
**Music** to **city1**, the music of the game's slums (the play button beside it plays it).

![The Zones tab: the zone over the street, its name written over it, its music set](docs/captures/tutorial/07-zone.png)

### 9. Light it

Open the **Lighting** tab (the light bulb). Choose a warm color and **At night**, click **Light
source**, then **Place it by hand**, and click at the foot of a building's door: a circle 2.5 m up
lights the street around it at once. Place a second one across the street, and a blue one set to
**Flickering**. Unfold **Compute the light**, check **Sun and sky** and **Light sources**, and click
**Compute the light**: the buildings cast their shadows on the street, darker under the footbridge.
Under **Hour and weather**, click **Night**: the light sources are lit, as the game will show them.

![The street at night: the light computed, two orange light sources and a blue one lit](docs/captures/lighting/night.png)

### 10. Check

Back in the **Gameplay** tab, **Check the level** now reads **Nothing missing: ready to try (F5)**.

![The check: nothing missing](docs/captures/tutorial/08-check.png)

### 11. Play it

Press **F5**. In a few seconds the editor builds the level and opens it in the Jak 3 you installed,
at the hour the editor shows: Jak stands on the footbridge, facing the other building, the robot
guards the street below, and the slums' music plays. Nothing of the game is installed or compiled; **F5** again tries the level as it
is now, and the game closes with the editor.

![Jak on the footbridge, in the game](docs/captures/tutorial/09-in-game.png)

### 12. Save it, export it

**File > Save** (**Ctrl+S**) keeps the level in a project of your library. **Level > Export for the
game...** writes its files for a jak-project, OpenGOAL's sources, with a README giving the exact lines
to add ([Export it](docs/user-guide.md#export-it)).

![The export window](docs/captures/tutorial/10-export.png)

From here: [the Level Editor](docs/level-editor.md) shows everything else the editor does, and
[the user guide](docs/user-guide.md) explains each feature step by step.

## Games

You build with the levels of all three games, shown as Jak 3 draws them. The export writes the
level for the game it is made for:

| A level made for | Gets |
|---|---|
| **Jak 3** | everything on this page |
| **Jak II** | its decor, lighting (its lamps too) and collision, where Jak starts and the checkpoints, its creatures and the nav meshes they walk on, for Jak II's level builder; tried in the game with **F5** |
| **Jak and Daxter** | the same, for Jak and Daxter's level builder; tried in the game with **F5** |

Each game's creatures go into that game's levels. The objects of the catalog, their behaviors and
the zones are Jak 3's: a level made for another game leaves them out, and its export says so. Pieces
of any game (prefabs, models, decor, what the Blender add-ons make) go into the levels of any game:
the export names their textures, converts their collision and writes their light the way that game
reads them. Jak II's and Jak and Daxter's levels also
come into Jak 3's levels as decor; Jak and Daxter's are converted on the way (their collision, their
light, their water, their props).

A window at the start asks which game your level is for. The **Game** menu, at the right of the
menu bar, changes it.

![The Game menu at the right of the menu bar: the game of the open level, Jak 3, checked](docs/captures/getting-started/games.png)

## How it works, in short

Nothing of the game is in this repository. Everything comes from the game you installed with
OpenGOAL. The editor reads its levels once, with OpenGOAL's own extractor, and writes them into
your **library**: the folder that holds your extracted games, your projects, your exports and your
prefabs. The prefabs it ships are recipes: it builds them there from the levels you extracted. It
never changes the game's installation: **F5** puts the level's files next to the game's while you
try it, and takes them out when it stops.

## Get it

- **With the OpenGOAL Launcher**: the
  [OpenGOAL Launcher](https://github.com/whozghiar/open-goal-launcher) installs and updates the
  editor's releases. Its *Level Editor* button opens the editor with the launcher's library and the
  games it installed.
- **Download it**: each [release](https://github.com/whozghiar/jak-level-editor/releases) has
  installers for Windows (`.exe`, `.msi`), Linux (`.deb`, `.AppImage`) and macOS (`.dmg`), and a
  portable zip that runs without installing. On its own too, it finds by itself the games the
  OpenGOAL Launcher installed; for games installed another way, *File > Settings* takes one folder
  for all of them.
- **Build it yourself**, with Rust and Node.js 22:
  [Build it yourself](docs/architecture.md#10-build-it-yourself-and-test-it) goes step by step.

The editor runs on Windows 10/11, Linux (64-bit) and macOS 12 or later (Apple Silicon and Intel).
It needs Jak 3 installed with OpenGOAL, from your own copy of the game, and about 4 GB of disk for
its levels; Jak II and Jak and Daxter, installed the same way, add their levels.
[Install and set up](docs/install.md) walks you through it, step by step.

## Documentation

| Page | What it tells |
|---|---|
| [Install and set up](docs/install.md) | from nothing to a level played in the game: getting the editor, the library, the games installed, the first check |
| [The Level Editor](docs/level-editor.md) | what the editor does, feature by feature, with GIFs and screenshots |
| [The Blender add-ons](docs/blender-addon.md) | what the three add-ons do, how to install them, and a complete example: a footbridge modeled in Blender, placed in the editor, walked on in the game |
| [User guide](docs/user-guide.md) | how to use the editor, step by step, and every feature it has (**F1** in the editor shows the same tutorials) |
| [Zones, nav meshes and light](docs/zones-navmesh-lighting.md) | a worked example: a street given its music, the ground two guards walk on and lamps lit at night; then the same on a level of the game, put back as the game has it |
| [What the decor can do in the game](docs/decor-in-the-game.md) | for the curious and for contributors: what the game's code allows a piece of decor to do once exported (collide, bounce, launch, move, break, bend) |
| [MCP tutorial](docs/mcp.md) | how to build with an AI assistant: setting it up, what to ask, every tool |
| [The AI pipeline](docs/ai_pipeline_context.md) | for an AI assistant: the tools it builds with, from the editor to Blender, and the rules it keeps |
| [How it is built](docs/architecture.md) | the architecture, explained for newcomers, then the technical reference |
| [Workflows](docs/workflows.md) | the GitHub Actions: lint, build, release |
| [Releasing](RELEASING.md) | how to make a release |
| [Screenshots](docs/captures/README.md) | how the documentation's pictures are made |

## License

ISC (see [`LICENSE`](LICENSE)), the license of OpenGOAL. Third-party code keeps its own license
(`third-party/README.md`).

This editor is built on the work of the [OpenGOAL](https://github.com/open-goal/jak-project) team.
It reads the levels that OpenGOAL's own extractor writes (its `.fr3` format, read as jak-project's
`Tfrag3Data` describes it). Its game rendering draws with the game's own shader (TFragment). Its
game data is generated from OpenGOAL's decompiled code. It is an independent project, neither
affiliated with the OpenGOAL team nor endorsed by it.

Jak and Daxter, Jak II and Jak 3 belong to Sony Interactive Entertainment and were developed by
Naughty Dog. No data of the games is in this repository: the screenshots show levels extracted from
a copy of the game.
