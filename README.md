# Jak Level Editor

Jak Level Editor lets you change the levels of the Jak and Daxter games, or build new ones, then
play them in the game. It works with [OpenGOAL](https://github.com/open-goal/jak-project), the
project that rebuilds the PlayStation 2 games so that they run natively on PC, from your own discs.
A level is made for **Jak 3**, **Jak II** or **Jak and Daxter**: Jak 3 gets everything the editor
makes, the two others the decor, its collision, the start and the checkpoints (see [Games](#games)).

The editor reads the levels from **your own copy of the game** and shows them as the game draws
them. You can move a wall, add a bridge, put houses of Haven City in the desert, or make a door that
opens only once a crate is broken. Then you export the result for the game.

![The editor: the bar of icons and the Levels tab on the left, the level in the middle as the game draws it](docs/captures/getting-started/window.png)

## What it does

- **Opens the games' levels**: any of Jak 3's 105 places, and the levels of Jak II and Jak and
  Daxter, one at a time or several side by side, at any moment of Jak 3's story. It draws them with
  the game's own light at every hour, its fog, its sky and its weather.
- **Keeps your levels in projects**: a level of the game you change becomes a level of your own,
  and a project gathers several (the levels of one world), saved, exported and tried together.
- **Changes them**: select, move, turn, scale, copy, delete and group anything, from a single crate
  to a whole district; the eraser takes away what you put with a click. Drop things onto the
  ground, put them in a line, repeat them in a row, a circle or scattered. Make a piece brighter or
  darker. Every change can be undone, back to any step of the history.
- **Places what the game has**: its objects (doors, crates, elevators, jump pads), its visual
  effects, its models and decor parts, and whole buildings as prefabs (a prefab is a set of pieces
  saved together, to place again anywhere), Jak II's Haven City among them. Each copy of a building
  can be another variant of it (its stains, vines and signs changed, or mirrored), so a street of
  the same building does not look copied.
- **Paints a level's ground**: choose one of a level's grounds (one of its textures: its cobbles,
  its sand, its dirt), hold the mouse over the view, and it is laid with the level's relief. Raise,
  dig, smooth or flatten it with the same brush. The rocks, pebbles, craters and grass the game lays
  on its grounds are prefabs you place on it.
- **Builds new pieces**: walls, raised walkways, gates and doors, floors and stairs drawn with the
  mouse from a zone's kit (Haven City's rampart, the port's wall, Main Town's stone wall, the
  industrial zone's wall and catwalk, Sandover's palisade), and your own prefabs. Select a wall or a
  floor and drag its orange arrows, as in a life simulation's editor: it grows with more of its
  pieces instead of stretching. An AI assistant also builds solid walls, floors and houses made of a
  level's own pieces.
- **Works with Blender** for what the game lacks: the add-on Jak Structure Creation Helper models
  it with the levels' own textures and pieces, gives it collision and exports a prefab ready to
  place.
- **Makes a level playable**: where Jak starts, checkpoints he comes back to, death zones he falls
  into, water he swims in, the routes of moving platforms, the creatures that appear, and the nav
  meshes they walk on (the map of where a creature can go), made in one click.
- **Sets zones**: boxes that change the game while Jak is in them: the levels loaded and let go, a
  music, an ambient sound or a voice line of the game (Jak II's and Jak and Daxter's musics and
  sounds too, heard in the editor first), the camera.
- **Sets what objects do**: a door that opens once a crate is broken, an airlock, an elevator, decor
  Jak bounces on; the windmills of Jak and Daxter's levels turn and their crates break.
- **Tries it in the game, and exports it**: **F5** builds the level in seconds and opens it in the
  game you installed, without installing or compiling anything of the game. The export writes the
  files to copy into a jak-project (OpenGOAL's sources), with a README giving the exact lines to add.
- **Lets an AI assistant build for you** (Claude Code, or any program that speaks MCP): describe the
  level in your own words, or give it a picture, and it builds it in your window.
- Speaks **English and French**.

## Games

You build with the levels of all three games, shown as Jak 3 draws them. The export writes the
level for the game it is made for:

| A level made for | Gets |
|---|---|
| **Jak 3** | everything on this page |
| **Jak II** | its decor, lighting and collision, where Jak starts and the checkpoints, for Jak II's level builder; tried in the game with **F5** |
| **Jak and Daxter** | the same, for Jak and Daxter's level builder (built, not yet played) |

The objects of the catalog, their behaviors, the zones and the nav meshes are Jak 3's: a level made
for another game leaves them out, and its export says so. Jak II's and Jak and Daxter's levels also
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
  portable zip that runs without installing.
- **Build it yourself**, with Rust and Node.js 22:
  [Build it yourself](docs/architecture.md#10-build-it-yourself-and-test-it) goes step by step.

The editor runs on Windows 10/11, Linux (64-bit) and macOS 12 or later (Apple Silicon and Intel).
It needs Jak 3 installed with OpenGOAL, from your own copy of the game, and about 4 GB of disk for
its levels; Jak II and Jak and Daxter, installed the same way, add their levels.
[Install](docs/user-guide.md#2-install), in the user guide, walks you through it.

## Documentation

| Page | What it tells |
|---|---|
| [User guide](docs/user-guide.md) | how to use the editor, step by step, and every feature it has (**F1** in the editor shows the same tutorials) |
| [The Blender add-on](docs/blender-addon.md) | what Blender is for next to the editor, how to install the add-on, and a complete example: a footbridge modeled in Blender, placed in the editor, walked on in the game |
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
