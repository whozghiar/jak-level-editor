# Jak Level Editor: how it is built

This page explains how the editor works inside, for someone who has never opened its code: a young
developer, a curious player, someone who has never written a program or used a 3D tool.

- **[Part 1, the ideas](#part-1-the-ideas)** shows how the editor is made with examples you can
  picture: a crate moved, a level read from the disc, an assistant building a street. You can follow
  it without reading code. When it names a file, it only shows you where the idea lives.
- **[Part 2, the technical reference](#part-2-the-technical-reference)** gives the details you need
  once you change the code: the formats, the paths, the command line, the limits.

Other pages cover the rest. How to use the editor is in the [user guide](user-guide.md), how an AI
assistant uses it in the [MCP tutorial](mcp.md), the Blender add-on in
[blender-addon.md](blender-addon.md), and the checks GitHub runs on the code in
[workflows.md](workflows.md).

## Contents

- [Part 1, the ideas](#part-1-the-ideas)
  1. [The editor in one example](#1-the-editor-in-one-example)
  2. [Words you will meet](#2-words-you-will-meet)
  3. [The map of the repository](#3-the-map-of-the-repository)
  4. [The engine: the document and its history](#4-the-engine-the-document-and-its-history)
  5. [The interface: what you see and touch](#5-the-interface-what-you-see-and-touch)
  6. [How the two talk](#6-how-the-two-talk)
  7. [On its own, or from the OpenGOAL Launcher](#7-on-its-own-or-from-the-opengoal-launcher)
  8. [Long work, and the assistant's remote control](#8-long-work-and-the-assistants-remote-control)
  9. [From your disc to the game](#9-from-your-disc-to-the-game)
  10. [Build it yourself, and test it](#10-build-it-yourself-and-test-it)
- [Part 2, the technical reference](#part-2-the-technical-reference)
  11. [Layout](#11-layout)
  12. [Who does what](#12-who-does-what)
  13. [The engine's API](#13-the-engines-api)
  14. [The `jle://` protocol](#14-the-jle-protocol-binary-data-for-the-viewport)
  15. [Threads](#15-threads)
  16. [What the host gives the editor](#16-what-the-host-gives-the-editor)
  17. [In the launcher](#17-in-the-launcher)
  18. [Conventions](#18-conventions)
  19. [Command line](#19-command-line)
  20. [The extraction](#20-the-extraction)
  21. [Files](#21-files)
  22. [Game data](#22-game-data)
  23. [The game rendering](#23-the-game-rendering)
  24. [The export for the game](#24-the-export-for-the-game)
  25. [The remote control and the MCP server](#25-the-remote-control-and-the-mcp-server)
  26. [Known limitations](#26-known-limitations)
  27. [The Blender add-on and the editor](#27-the-blender-add-on-and-the-editor)

# Part 1, the ideas

## 1. The editor in one example

The editor is made of two halves that talk to each other:

- **The engine** knows the level: every wall, crate and tree, where it is, what it looks like, what
  it does. It decides what happens when you change something, and remembers how to undo it. It
  never draws anything. It is written in **Rust**.
- **The interface** is what you see and touch: the menus, the panels, the 3D view. It draws what
  the engine tells it and passes on what you do. It is a web page (**Svelte** and **TypeScript**)
  shown in a desktop window.

They exchange two kinds of messages. A **call** is the interface asking the engine to do or tell
something (`open_level`, `select_only`, `transform_nodes`). An **event** is the engine telling the
interface that something changed (`jle:changed`).

Let's follow one action from beginning to end. In the industrial zone of Haven City (the level
`ctyinda`), you click a crate, then drag the red arrow of the gizmo to move it 2 meters to the left:

```mermaid
sequenceDiagram
  actor You
  participant UI as Interface (ui/)
  participant Engine as Engine (crates/core)
  You->>UI: click on the crate
  UI->>Engine: pick: what is under the mouse?
  Engine-->>UI: the crate (node 1532)
  UI->>Engine: select_only {id: 1532}
  Engine-->>UI: jle:changed {selection}
  You->>UI: drag the red arrow 2 m to the left
  Note over UI: moves the crate on screen by itself
  You->>UI: release the button
  UI->>Engine: transform_nodes {ids: [1532], worlds, label}
  Note over Engine: moves the node, writes an undo step
  Engine-->>UI: jle:changed {scene, revision: 13}
  UI->>Engine: scene: what changed?
  Engine-->>UI: node 1532 and its new place
  Note over UI: draws the crate there
```

1. **The click.** The interface knows where the camera is and where the mouse points. Together they
   make a line going into the screen, a **ray**. The interface asks the engine what this ray meets
   first, with the call `pick`. The engine answers "the crate, node 1532", and the interface selects
   it with a second call, `select_only`.
2. **The drag.** While you hold the button, the interface moves the crate on the screen by itself,
   at every frame, without asking the engine. Asking 60 times a second would be slow, and you have
   not decided yet.
3. **The release.** Now the move is decided. The interface sends one call, `transform_nodes`, with
   the crate's new place. The engine moves the crate and writes in its **history** how to put it
   back. **Ctrl+Z** undoes the whole move in one step, not the hundreds of small moves of the drag.
4. **The event.** The engine sends the event `jle:changed`, which says what changed (here, the
   scene). Every part of the interface that cares is listening. The 3D view asks what moved (only
   the crate, not the whole level), the inspector shows the crate's new position, and the Edit menu
   now offers *Undo Move*.

That is the whole editor, over and over: **the interface asks, the engine decides, the engine says
what changed, the interface draws.** Placing a prefab, painting the terrain and an AI assistant
building a street all take that path.

Why split it in two?

- **The engine can be tested without a window.** Its tests (`cargo test -p jak-level-editor-core`,
  more than a hundred) open levels, move things, undo and export with nothing on screen.
- **The same engine serves two users.** The editor's window (opened on its own or from the OpenGOAL
  Launcher) and an AI assistant (through the MCP server) send it the same calls.
- **Each half does what its language is good at.** Rust does the heavy work: reading gigabytes of
  levels, casting rays, making nav meshes. The web does windows, buttons and drawing.

## 2. Words you will meet

You don't need to learn these by heart. Come back here when a word stops you.

**3D words**

| Word | What it is | Example |
|---|---|---|
| **Vertex** | a point in space: three numbers, x, y (up) and z | a corner of the crate: (120.0, 4.0, -35.5) |
| **Triangle** | three vertices; the only shape a graphics card draws, so everything is made of them | a crate is 12 triangles (2 per face) |
| **Mesh** | the triangles that make the shape of one thing | the crate's 12 triangles |
| **Normal** | the direction a surface faces, used to light it | the top of the crate faces up: (0, 1, 0) |
| **Texture** | a picture wrapped on triangles | the wooden planks of the crate |
| **UV** | where each vertex sits on the texture | the corners of a face on the corners of the picture |
| **Material** | how a surface is drawn: its texture, its color, see-through or not, seen from both sides or not | a fence: the gaps of its texture are cut out |
| **Node** | one thing of the scene: a mesh placed somewhere, a group, an object of the game | the crate is a node; a group of houses is a node whose children are the houses |
| **Matrix** | 16 numbers telling where a node is, how it is turned and how big it is | moving the crate 2 m to the left changes one of them, its x: from 120.0 to 118.0 |
| **Scene, document** | the tree of all the nodes the editor has open | a level and the houses you added to it |
| **Ray** | a half-line from a point, in a direction | from the camera through the mouse |
| **glTF, `.glb`** | a common file format for 3D scenes, as `.jpg` is for pictures | the projects, the prefabs and the extracted levels are `.glb` files; Blender opens them |
| **Shader** | a small program the graphics card runs for every vertex and every pixel | the game rendering uses the game's own shader, translated |

**Game words**

| Word | What it is | Example |
|---|---|---|
| **Level** | a part of the world the game loads as one piece | `ctyinda`, the industrial zone; `wascitya`, Spargus |
| **DGO** | the file of the disc a level comes from | `CIA.DGO` holds `ctyinda` |
| **Background, shell** | the level's ground, walls and buildings, which never move | the streets and houses of the slums |
| **Actor** | an object with code of its own | a door, a crate, an elevator, an enemy |
| **Collision** | the invisible surfaces Jak walks on and bumps into, simpler than what you see | a staircase's collision can be a ramp |
| **Time-of-day palette** | each vertex has 8 colors, one per light of the day; the game mixes them by the hour | at night the palette of the lamps lights the streets |
| **Nav mesh** | the floor plan creatures walk on | the paths of the guards in a yard |
| **Game units** | the game counts 4096 units per meter | 2 m are 8192 units |

**Program words**

| Word | What it is | Example |
|---|---|---|
| **Rust** | the engine's language: fast, and its compiler refuses many mistakes before the program runs | two threads writing the same data at once |
| **TypeScript** | JavaScript with types: the interface's language | `call("opne_level")` is refused before the program runs |
| **Svelte** | writes the interface as components (a button, a panel) that update themselves when their data changes | the Levels panel lists the levels again when the document changes |
| **Tauri** | puts a web page in a desktop window and lets it call Rust code; the OpenGOAL Launcher is made with it too | |
| **WebGL2** | how a web page asks the graphics card to draw triangles | the 3D view |
| **JSON** | a text format for data | `{"name": "ctyinda"}` |
| **API, call** | the list of what a program can be asked; one request | `open_level` with `{"name": "ctyinda"}` |
| **Event** | a message sent to whoever listens | `jle:changed` |
| **Thread** | a line of work running at the same time as others | the extraction runs on a thread while you keep working |
| **Lock** | lets one thread at a time touch something | the document: an assistant's change and yours never mix |
| **Test** | a small program checking that another does what it should | "undo after a move puts the crate back" |
| **CI** | computers that run the checks at every push ([workflows.md](workflows.md)) | the tests, the build, the formatting |
| **MCP** | the protocol that lets an AI assistant use a program's tools ([mcp.md](mcp.md)) | the assistant calls `place` |

## 3. The map of the repository

| Folder | What lives there | You go there to... |
|---|---|---|
| `crates/core/` | **the engine** (Rust): the document, the history, the tools, reading and writing files, the export | change what a tool does, add a call |
| `crates/tauri-plugin/` | the engine inside a Tauri window: it passes the calls and the events, serves the 3D data, starts the remote control | rarely: it only connects |
| `src-tauri/` | **the standalone app**: a window, the plugin, the command line, the icons (made from `app-icon.svg` by `npx tauri icon src-tauri/app-icon.svg`) | change the app's name, icon or version |
| `crates/mcp/` | **the MCP server**: a separate program that passes an assistant's requests to the editor | add a tool for assistants (with `crates/core/src/editor/remote_tools/`) |
| `ui/` | **the interface** (Svelte, TypeScript): `LevelEditor.svelte`, `components/` (menus, panels, inspector, windows), `render/` (the 3D view) | change a panel, a window, how the 3D view draws |
| `src/`, `index.html` | the standalone app's page: it only shows `ui/LevelEditor.svelte` | rarely |
| `lang/` | the interface's texts: `en.json`, `fr.json` | change the text of a button |
| `data/` | what the editor knows of the games, read from OpenGOAL's decompiled code (`data/<game>/`); the recipes of the prefabs it ships (`data/prefabs/`, [21](#prefab-recipes-dataprefabsjson)) | nothing by hand: `tools/` and `prefab-recipes` make it |
| `tools/` | Python scripts that make `data/` again, check a library, measure the levels and make the documentation's pictures; the prefabs' generator in Blender (`level_prefabs/`); the Blender add-on (`blender/`, [27](#27-the-blender-add-on-and-the-editor)) | make prefabs, change the add-on |
| `docs/` | this documentation and its pictures | |
| `.github/workflows/` | the checks GitHub runs ([workflows.md](workflows.md)) | |
| `.agents/skills/` | the knowledge base for AI agents, [opengoal-modding-kb](https://github.com/whozghiar/opengoal-modding-kb) (a git submodule); the editor's own skills are in its `jak-level-editor-skills/` ([10](#10-build-it-yourself-and-test-it) links them for Claude Code) | change a skill of the editor (commit it in the submodule, on `main`) |

Why so many pieces? The engine knows nothing of windows, because it also runs in its tests and
behind the MCP server. `crates/tauri-plugin` connects it to the window that the app (`src-tauri/`)
opens, on its own or started by the OpenGOAL Launcher ([7](#7-on-its-own-or-from-the-opengoal-launcher)).

```mermaid
flowchart LR
  subgraph Window["The editor's window (src-tauri/), on its own or started by the OpenGOAL Launcher"]
    UI["Interface<br/>ui/"]
    Plugin["Plugin<br/>crates/tauri-plugin"]
    Engine["Engine<br/>crates/core"]
    UI -- "calls, jle:// data" --> Plugin
    Plugin -- "events" --> UI
    Plugin --> Engine
  end
  Assistant["AI assistant"] --> MCP["MCP server<br/>crates/mcp"]
  MCP -- "remote control<br/>127.0.0.1:47821" --> Engine
  Engine -- "runs (extraction)" --> Extractor["OpenGOAL's extractor<br/>the game installed"]
  Engine -- "starts, drives (F5)" --> Game["gk, goalc<br/>the game installed"]
```

## 4. The engine: the document and its history

**The document is a tree.** Open `ctyinda` and the engine holds a tree of nodes
(`crates/core/src/scene/`). At its top is a group for the level. Under it are the pieces of its
shell (the ground, cut by texture: one piece holds all the cobblestones), its decor (a group per
kind of thing: all its lamp posts), its collision and its actors (the doors, the crates). Your
additions sit next to them: a placed prefab is a group whose children are its pieces.

**Copies share their shape.** The 40 lamp posts of a district are 40 nodes, each with its own
matrix (its place), but they share one mesh: the shape is stored once. If you reshape one of them,
it first gets a copy of its own, and the 39 others keep theirs. Rust calls this "copy on write"
(`Arc::make_mut`).

**Every change is undoable.** Each change of the document goes through the history
(`crates/core/src/history.rs`). An entry holds two recipes, one to undo and one to redo, and a label
("Move", "Delete"). Delete 3 trees and the entry remembers those 3 trees; undo puts them back.
Because an entry is a recipe and not a copy of the whole level, it costs little: the history keeps
the last 200. Each change also adds one to the **revision**, which the interface compares to know
whether it is up to date.

**The tools belong to the engine.** Each tool has its own file in `crates/core/src/editor/`
([12](#12-who-does-what) lists them). Take the terrain brush: the interface sends the points of your
stroke, the engine raises the ground under them and answers with the new ground. The interface only
shows the brush's circle.

**The editor places; Blender models.** The engine makes no walls, floors or houses of its own:
what the game lacks is modeled in Blender with the editor's add-on and placed as a prefab
([27](#27-the-blender-add-on-and-the-editor)).

**Finding what a ray meets** has to be fast. The interface asks what is under the mouse at every
move, to light it up, and testing the ray against every triangle of a level would be far too slow.
So the engine sorts the triangles into boxes, the boxes into bigger boxes, and so on: a **BVH**
(`crates/core/src/scene/bvh.rs`). The ray tests a big box first; if it misses it, everything inside
is skipped at once. A ray cast at the sky above the slums misses the boxes of every house in the
first tests, and none of their triangles is ever looked at.

## 5. The interface: what you see and touch

**Components.** `ui/LevelEditor.svelte` is the root. It holds the title bar, the frame
(`components/frame/`: the menus, the toolbar, the story bar), the bar of icons on the left and the
panel of its tab (`components/panels/`: Levels, Terrain, Prefabs, Catalog, Gameplay, Zones,
Nav-mesh, Lighting), the inspector (`components/inspector/`), the windows (`components/windows/`) and the
guide (`components/guide/`).
Each is a Svelte component: one file with its HTML, its code and its style, which redraws itself
when its data changes.

**A copy of what the engine says.** `ui/lib/engine.svelte.ts` keeps what the engine answered to
`get_state` ([13](#13-the-engines-api)). When `jle:changed` says the state changed, it asks again,
and every panel showing that state redraws on its own. The Groups window never asks "has a group been added?". It shows the list it is given, and
Svelte redraws it when the list changes.

**The texts** are not in the code. `t("menu.file.export_game")` reads `"Export for the game..."`
in `lang/en.json`, or its French in `lang/fr.json` ([Your first change](#your-first-change) edits it).

**The 3D view** (`ui/render/`). `renderer.ts` draws with WebGL2. For every visible node, it gives
the graphics card the node's mesh, its material and its matrix, and asks it to draw. The meshes and
textures are read once from the engine and kept in the graphics card's memory, so moving the crate
sends a new matrix (16 numbers), not its triangles again. There are two ways of drawing:

- **the editor's view**: simple light, so that every surface is visible;
- **the game rendering** (`game_view.ts`, the **G** key): the decor drawn with the game's own
  shader, its 8 palettes mixed by the hour and the weather. The engine cuts the level into chunks
  of 128 m: move the crate, and only its chunk is made again, not the whole district.

**What the interface decides alone**: the camera, the gizmo while you drag, the box you draw, the
previews while a button is held, and the shine of an element chosen in a list (the Gameplay,
Lighting, Zones, Nav-mesh and Groups lists): `viewport.focus(ids)` (`ui/render/viewport_api.ts`)
frames their bounds (6 m at least) and `flash(ids)` outlines them bright, pulsing three times for
1.5 s (`FLASH_MS`; the renderer's `outlineFlash` and `flashStrength`). Everything that changes the document goes to the engine as one
call.

## 6. How the two talk

There are three channels.

**1. Calls.** One Tauri command carries every call: a name and its arguments, answered with JSON.

```ts
await call("open_level", { name: "ctyinda" });
const state = await call("get_state", {});
```

There are about 185 calls, all listed in `crates/core/src/editor/api.rs`. Their names are checked.
`ui/lib/api.ts` lists them all, so TypeScript refuses a typo such as `call("opne_level")` before the
program even runs, and a test of the engine checks that this list is exactly the engine's.

**2. Events.** The engine only speaks first through events:

| Event | When | Example |
|---|---|---|
| `jle:changed` | after a call changed something, once, saying what | `{"revision": 13, "scene": true}` after the crate moved |
| `jle:progress` | while a long job runs | the extraction at 40 % |
| `jle:log` | a line of the log | "Level ctyinda loaded (... actors)" |
| `jle:request` | the engine needs the interface | the MCP server wants a picture of the 3D view |

**3. `jle://` addresses.** Meshes and textures are big, and JSON is text. A vertex's position
written `[123.456789, 4.000000, -35.500000]` is about 35 characters; the same position in binary is
12 bytes. For a level of many thousands of triangles, JSON would be several times more to send and
far more to read. So the 3D view reads them like files, from a web address that the plugin answers
(`jle://localhost/mesh/42`, `https://jle.localhost/mesh/42` on Windows), and receives numbers ready
for the graphics card. The scene comes the same way, and only **what changed since the last time**:
after the crate moved, the answer holds one node (84 bytes: its id, its mesh, its 16 numbers), not
every node of the level.

## 7. On its own, or from the OpenGOAL Launcher

The same program opens two ways: on its own, or from the OpenGOAL Launcher, which installs the
editor's releases and starts the active one with what it already knows. The editor uses what it is
given without asking who started it:

| | On its own (*Jak Level Editor*) | From the OpenGOAL Launcher |
|---|---|---|
| Installed and opened | by you: an installer or the portable zip of a release ([user guide](user-guide.md#download-it)) | by the launcher ([17](#17-in-the-launcher)) |
| The library, at first (the host's `default_library`) | with the OpenGOAL Launcher installed (its `settings.json`), `<the launcher's install folder>/jak-level-editor`, taken without asking (`library_given`); else `Documents/Jak Level Editor`, offered by the first-run assistant | `<the launcher's install folder>/jak-level-editor` (`--default-library`), taken without asking |
| Its preferences | `%APPDATA%/OpenGOAL/level-editor` | the same folder |
| The game levels are extracted from and tried in (`game_installs`) | the folder chosen in *File > Settings* (the preference `game_installs`), else the games the OpenGOAL Launcher installed on the computer (its `settings.json`) | the game the launcher installed with its active version (`--game-install`) |
| Command line | yes ([19](#19-command-line)) | the launcher's |

These are the Windows folders ([16](#16-what-the-host-gives-the-editor) gives Linux's and macOS's).
Because both ways share the preferences folder, the library, the language and the recent projects
follow the editor however you open it. The launcher keeps no copy of the editor's code, so a new
release of this repository reaches its users without a new release of the launcher
([RELEASING.md](../RELEASING.md#5-the-opengoal-launcher)). `python tools/smoke_hosts.py --editor
<exe>` starts a built editor both ways, with fresh preferences, and checks that each finds the games
where it should.

Neither way installs or compiles the game: **F5** tries the level in the game you installed, and the
export writes files to copy into a jak-project, OpenGOAL's sources ([24](#24-the-export-for-the-game);
for users, the guide's [section 15](user-guide.md#15-playing-it-in-the-game-try-it-export-it)).

## 8. Long work, and the assistant's remote control

**One thing at a time.** The engine sits behind a lock, so only one thing at a time touches the
document. If an assistant places a house while you move a tree, the two changes happen one after
the other, never mixed, and each is one undo step.

**Long work does not freeze the window.** Extracting a disc takes more than a minute, reading a big
level a few seconds. If the engine held the lock all that time, the whole window would wait. So a
long job runs on a thread of its own (`Editor::run_job`). It reads what it needs, sends
`jle:progress` for the progress bar while it works, and takes the lock only at the end, to put its
result in the document. Meanwhile you keep working.

**A clock.** Every 50 ms (20 times a second), the plugin calls `Editor::tick`. That is what moves
the hour forward in the game rendering and flashes a storm's lightning.

**The remote control.** When you let an assistant control the editor (**File > Settings >
Assistant (MCP)**), the editor listens on `127.0.0.1:47821`. `127.0.0.1` means *this computer*:
nothing on the network can reach it. The editor also writes a password, a random **token** of 128
bits, into `remote.json` in its preferences' folder, and refuses any request without it. Why a
password on your own computer? A web page you visit could send requests to that port, but it cannot
read your files, so it cannot know the token. A request is one line of JSON:

```json
{"id": 7, "tool": "place", "args": {"kind": "prefab", "name": "small-fountain", "position": [0, 0, 18]}, "token": "9f2c..."}
```

**The MCP server** (`crates/mcp`) is the assistant's side: a small program the assistant starts,
which passes each tool call on. The tools run under the same lock as your clicks, so you see them
happen and Ctrl+Z undoes them ([mcp.md](mcp.md): what an assistant can do;
[25](#25-the-remote-control-and-the-mcp-server): the protocol).

## 9. From your disc to the game

Follow the industrial zone, `ctyinda`, from the disc to the game:

1. **On the disc**, it is `CIA.DGO`, a file of the `DGO` folder of your Jak 3. OpenGOAL extracted
   it into its installation (`iso_data/jak3/`). Nothing of the game is in this repository:
   everything comes from your copy.
2. **The extraction** (File > Extract game assets). OpenGOAL's own extractor reads the DGO and
   writes what its game draws (`ctyinda.fr3`), its objects and its models. From them, the editor
   writes into your library `jak3/ctyinda/decor/ctyinda-background.glb` (the shell, the decor, the
   collision and the actors, each piece with its 8 palettes), `jak3/ctyinda/models/` (the actors'
   models) and `jak3/ctyinda/level.json` (what the folder holds). The whole game, 272 levels, takes
   about half a minute on an SSD ([20](#20-the-extraction) has the measures).
3. **What the disc does not say plainly** is in `data/`: which kinds of actors are creatures, what
   settings each object's code reads, the order of the story's tasks. Python scripts in `tools/`
   read it from OpenGOAL's decompiled code. That is how the inspector knows that a door can stay
   locked until a task of the story is done.
4. **The export** (Level > Export for the game) writes into `exports/<your project>/` the files
   OpenGOAL's level builder reads: the decor in the game's units, the level's description, the code
   of the behaviors you set, the nav meshes, and a README with the lines to add to a jak-project.
   You copy them there and build, and the level is in the game.

The export also translates what the game cannot take as it is. Take Jak's collision: around Jak,
the game keeps the collision of at most 461 triangles, and the decor you see is far denser. So the
export keeps the game's own collision where the level's decor is untouched, and gives a piece you
placed a simpler collision made from its shape ([24](#24-the-export-for-the-game)).

### The game a level is made for

A level is made for one game (`LevelSettings::game`: `"jak1"`, `"jak2"`, `""` for Jak 3, which the
projects of before the choice are), chosen at the start (`ui/components/windows/GameChoiceWindow.svelte`),
by File > New level (`new_level {game}`) or the Game menu (`set_game`, undoable). The last choice is
`Prefs::game`, the game of the levels opened or made next. Whatever the game, the editor builds with
the levels of all three as Jak 3 draws them; the export and the try follow the level's game. What
depends on the game, and where it lives:

| What | Where | Today |
|---|---|---|
| Reading the levels | OpenGOAL's extractor, then `crates/core/src/io/extraction/` | the three games; a level of Jak II or Jak 1 made decor of Jak 3 when it comes into a document (`levels.rs`: `make_game_level`: its textures renamed apart, Jak 1's collision converted) |
| The extracted levels | `library/<game>/` | `jak3/`, `jak2/`, `jak1/` |
| What the editor knows of a game | `data/<game>/` | `data/jak3/` (objects, story, particles and their sprite pages, animated texture slots, what a zone can play, the levels' zones), `data/jak2/` (creatures, animated texture slots, continue points), `data/jak1/` (continue points) |
| The game rendering | `crates/core/src/game/`, `ui/render/game_view.ts` | Jak 3's background shader and its hours and weathers; Jak 1's palettes made Jak 3's when its levels come in (`scene/jak1_light.rs`) |
| The export | `crates/core/src/io/game_export/` | Jak 3's files: `goal_src/jak3/`, `custom_assets/jak3/`, everything; Jak 1's and Jak II's (`other_games.rs`): decor, collision, continue points ([24](#24-the-export-for-the-game)) |
| The try in the game | `crates/core/src/editor/game_test.rs` | the level's game, in its installation |
| The interface | `ui/lib/games.ts` | the three `ready` |

The objects of the catalog, their behaviors, the zones and the nav meshes are Jak 3's (its data, its
code): bringing them to another game means that game's data in `data/<game>/` and its code in the
export.

## 10. Build it yourself, and test it

You build the editor yourself to work on it, or to use a version not released yet. You need:

- [Rust](https://rustup.rs), stable (1.89 or later). On Windows, rustup offers to install the
  Visual Studio C++ build tools that Rust links with: accept.
- [Node.js](https://nodejs.org) 22. Yarn, the interface's package manager, comes through `npx`, so
  there is nothing more to install.
- Git. On Windows, with [Scoop](https://scoop.sh) in a PowerShell window:
  `scoop install git python`; or `winget`'s `Git.Git`.
- On Linux, the system packages of a Tauri application:
  [Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/) (webkit2gtk 4.1 and others).

Then, step by step:

1. Get this repository (`git clone ...`, or the ZIP from the repository's page) and open a terminal
   in its folder.
2. For an AI agent working on the editor, also run `git submodule update --init` (the knowledge base
   and the editor's skills, in `.agents/skills/`), then `npx yarn skills:link` (Claude Code's links
   to them, in `.claude/skills/`).
3. Build the editor and start it. The first time takes a few minutes.

```bash
npx yarn install     # the interface's packages, once
npx yarn tauri dev   # build the editor and start it
```

`npx yarn tauri dev` is for working on the editor: the interface reloads when its files change. To
make the program itself and its installers:

```bash
npx yarn tauri build
```

It writes `target/release/jak-level-editor.exe` (`jak-level-editor` on Linux); next time, just
double-click it. The installers are in `target/release/bundle/` (`.msi`, `.deb`, `.AppImage`). The
levels are read from a game installed with OpenGOAL ([The extraction](#20-the-extraction)).

The tests:

```bash
cargo test -p jak-level-editor-core -p jak-level-editor-mcp   # the engine's and the MCP server's tests
npx yarn typecheck                                           # the interface's types (svelte-check)
cargo fmt --all --check                                      # the Rust code's formatting (cargo fmt --all fixes it)
npx yarn check-format                                        # the interface's formatting (npx yarn format fixes it)
```

The engine's tests need no game data: those that read the extracted levels find them in the
editor's library (its preferences' `library_root`, only read; else `library/` of the repository,
`test_library::real_library`) and skip themselves when it holds no `jak3/library.json`. They check, among others, the scene, glTF round trips,
prefabs and groups, the export for the game, the translations, the game view, the weathers, the
terrain brush and the nav meshes. GitHub runs the same checks at every push
([workflows.md](workflows.md)).

### Your first change

Say you want the menu entry *Export for the game...* to read *Export to OpenGOAL...*:

1. Find the text. It is in `lang/en.json`, under the key `menu.file.export_game`
   (`git grep "Export for the game" lang/` finds it).
2. Change it there, and its French under the same key in `lang/fr.json`.
3. Run `npx yarn tauri dev`: the editor starts with the new text. No code changed, because
   `ui/components/frame/MenuBar.svelte` asks for `t("menu.file.export_game")`, whatever it says.
4. Run the checks above, then commit.

A change of the engine goes the same way. Find the call in `crates/core/src/editor/api.rs`, which
lists them all: `"transform_nodes" =>` leads to `Editor::transform_nodes`. Change it, add or adjust
a test next to it (the `tests.rs` files, or `crates/core/tests/`), then run
`cargo test -p jak-level-editor-core`.

# Part 2, the technical reference

The details, for when you change the code. The paths are the repository's.

## 11. Layout

```text
Cargo.toml                        the Rust workspace: crates/core, crates/tauri-plugin, crates/mcp, src-tauri
crates/
  core/                           jak-level-editor-core (lib jle_core): the engine, no Tauri
    src/math.rs                   vectors, quaternions, matrices, boxes, rays
    src/history.rs, log.rs,       the undo history, the log, the translations (printf arguments),
      i18n.rs, prefs.rs, host.rs  the preferences, what the host gives (16)
    src/scene/                    the document: nodes, meshes, materials, the BVH and picking, the
                                  ground, the terrain, shapes, the story, assemblies, the
                                  light of what is placed and its brightness (relight), the
                                  light computed with its shadows and lamps (light_bake), Jak 1's
                                  palettes made Jak 3's (jak1_light), particles, skeletons, a
                                  level's style
    src/io/                       glTF, the library and its index, the catalog, prefabs (the
                                  user's, the game's, custom ones) and their recipes (recipes.rs),
                                  the game's data, the texture palette, behaviors of objects and of
                                  decor, zones (zones.rs), the export for the game and its nav
                                  meshes, Jak 1's props as actors (prop_actors.rs), the games'
                                  sounds (voices.rs, sound_banks.rs; Jak 1's and Jak II's:
                                  game_audio.rs, music_render.rs), Jak II's structures, the user's
                                  own models (user_models.rs: Blender's)
    src/game/                     the game view's chunks (view.rs), the game's mood: hour, weather,
                                  fog, lights (mood.rs)
    src/navmesh.rs, navmesh/      nav mesh generation (rerecast, a Rust port of Recast; recast.rs:
                                  Recast's own steps where rerecast differs); its ground: the
                                  decor shown, a game level's collision of ground mode instead of
                                  its decor (navmesh_surfaces)
    src/editor/                   the application without its interface: the Editor (mod.rs), the
                                  dispatch of `call` (api.rs), get_state (state.rs), the tools (12),
                                  levels, projects and their linked levels (project.rs,
                                  assembly.rs), selection, inspector, panels, catalog, thumbnails
                                  and sounds (thumbs.rs), extraction, effects, ocean, surfaces,
                                  behaviors, the jle:// encoders (protocol.rs), the remote control
                                  and its tools (remote.rs, remote_tools/)
    src/bin/prefab-recipes.rs     the prefabs' recipes written and checked on the author's machine
                                  (21)
    tests/                        tests of the whole engine
  tauri-plugin/                   tauri-plugin-jak-level-editor: the engine inside a Tauri app (its
                                  command, its events, the jle:// protocol, the remote control, the
                                  command line)
  mcp/                            jak-level-editor-mcp: the MCP server (stdio) for AI assistants
ui/                               the interface module: <LevelEditor/> and everything under it
  LevelEditor.svelte              the root component the app mounts
  lib/                            rpc.ts (calls to the engine, jleUrl), api.ts (the calls' names),
                                  engine.svelte.ts (its state and events), i18n.ts, actions,
                                  shortcuts, windows, games.ts (the games), game_test (F5)
  render/                         the WebGL2 viewport: renderer, camera and controls, the game view,
                                  the sky, particles, the gizmo, labels, overlays (routes, nav
                                  meshes, the game's regions, coordinates), the tools (select,
                                  place, terrain, stretch, eraser, preview), the panels' pictures; dev/: the viewport alone on a mock
                                  engine (http://localhost:3001/ui/render/dev/ with `npx vite`)
  components/                     frame/ (menus, toolbar, story bar), panels/ (the left panel's
                                  tabs: Levels, Terrain, Prefabs, Catalog, Gameplay, Zones,
                                  Nav-mesh), inspector/, windows/, guide/, common/
src/, index.html, package.json    the standalone app's frontend (mounts ui/LevelEditor.svelte), its
                                  fonts
src-tauri/                        the standalone app (binary jak-level-editor): Tauri + the plugin,
                                  tauri.conf.json, its capability, its icons (from app-icon.svg)
third-party/                      where the third-party code is, and its licenses
.claude/skills/                   links to .agents/skills/ (npx yarn skills:link), never committed
.mcp.json                         the MCP server, for Claude Code started in this folder
.github/workflows/                lint.yaml, build.yaml, release.yaml (workflows.md)
```

`data/`, `lang/`, `tools/`, `docs/` and `.agents/skills/` are in the map of
[3](#3-the-map-of-the-repository). The editor is all Rust and TypeScript: OpenGOAL's programs (its
extractor, its compiler, its game) are the installation's, run as they are
([20](#20-the-extraction), [24](#the-try-in-the-game-f5)).

## 12. Who does what

The engine (`jle_core`) owns the document and everything computed from it ([1](#1-the-editor-in-one-example)).
Each of its tools is a file of `crates/core/src/editor/`:

| File | What it does |
|---|---|
| `placement.rs` | the Place tool: what is placed (a prefab, an object of the catalog, a model, a decor part of a level, a shape), where it goes, lit like the level around it; the prefabs made of the selection |
| `variant.rs` | a game prefab placed as a variant: its stains, vines, awnings, signs and lamps left out (one in five), moved along their wall, resized and turned a little; its roof plates and beams turned a few degrees; the whole mirrored if asked. Variant 0 is the building as the game made it |
| `terrain_tool.rs` | the terrain brush (the Terrain tab, the MCP's `terrain`): a ground of one texture of a level's ground (`floor_texture`), laid under a square with the level's relief, raised, dug, smoothed, flattened or erased, shown see-through until the button is let go; hills generated of that ground; upright walls raised from it (`wall`, `unwall`: the MCP's); drawn by `ui/render/terrain_tool.svelte.ts` |
| `ground_details.rs` | the grounds the brush offers for a level (`terrain_ground`: its floor's texture and its other ground textures, each a ground of its own); the details older documents' brush strewed (`og_ground_detail`), kept on their ground when it is raised, dug or flattened, taken away with it when it is erased. The details are prefabs now (`tools/level_prefabs/recipes_details.py`) |
| `stretch.rs` | the stretch handles of any element in the Scale mode (R): a box made in the editor (a zone, water, the death zone) made larger by 0.5 m steps, else its box in its own frame (a prefab or a group whole) scaled along a side; `stretch_handles` says where they are and how far they go, `stretch` resizes or scales it at the size a handle was dragged to, its other side kept; drawn and dragged by `ui/render/stretch_tool.svelte.ts` |
| `regions.rs` | the game's regions of the document's levels (`level_regions`: spheres, faces, volumes, what their scripts do), one made a zone of the editor's (`region_to_zone`), the game's own then left out of the export of the level replaced (`LevelSettings::regions_replaced`); any left out or put back (`set_region_left_out`, one undo step) |
| `eraser.rs` | the eraser: what a click takes away (`erase_target`: a group whole, a ground detail of an older document alone, never the locked ground) and the erasing, one undo step; `ui/render/eraser_tool.svelte.ts` outlines it red |
| `export.rs` (`generate_navmesh_call`), `crates/core/src/navmesh.rs` | the nav mesh tools of the Nav-mesh tab (`ui/render/navmesh_tool.svelte.ts`, their palette `NavmeshPalette.svelte`): a rectangle dragged (Surface) asks `generate_navmesh` for a region, and `replace_navmeshes` replaces the editor's nav meshes there, never the game level's own (`og_navmesh_game`); points clicked (Path) ask `navmesh_path` (`navmesh_path_call`), whose `navmesh::path_navmesh` makes a strip 4 m wide along them (one quad a cut, mitred at the joints, each cut at the ground's height under it, at most 255 polygons), marked `og_navmesh_path`; the Eraser deletes the one under the cursor. `navmesh_data`'s `regenerable` is true only for a surface of the editor in a level that is not one of the game's |
| `arrange.rs` | arranging, repeating, the history list, the gameplay markers (start, checkpoints, creatures' spawn points, death zones), zones and water placed (their look: `water_material`), the routes of moving objects |
| `groups.rs` | groups: elements kept together under a name (`og_group`) |
| `preview.rs` | the inspector's preview of an object's animation or effect |
| `export.rs`, `game_test.rs` | the export for the game, the try in the game ([24](#24-the-export-for-the-game)) |

The other files of `editor/` serve the panels and the document: `levels.rs` (the levels opened and
added; Jak II's and Jak 1's made decor of Jak 3, `make_game_level`), `project.rs` and `assembly.rs` (projects,
[21](#21-files)), `selection.rs`, `inspector.rs` (its edits, the light slider: `set_brightness`),
`behaviors.rs` and `surfaces.rs` (the inspector's sections), `roles.rs` (what a decor part is for
by its name, `role_of`: the roles `variant.rs` varies), `catalog.rs` (the panels' lists, the
recipes baked), `thumbs.rs` (the panels' pictures, the sounds heard), `extract.rs`, `ocean.rs`,
`pick_calls.rs`, `state.rs`.

**Stretch handles** (`stretch.rs`). Each handle is a side of the element's box in its frame (an
axis, a side); it carries the size it changes, its step (0.5 m for a box made in the editor, 5 cm
otherwise) and its bounds. The view projects the mouse's ray onto the handle's line, snaps the size
and shows the element scaled from its other side (`store.setPreview`) with its box; on release,
`stretch` resizes the box (`reshape`, moved by half the growth; pulled up, its base stays) or
scales the element about its other side, so that side stays, in one undo step.

## 13. The engine's API

One Tauri command carries every call, so the API belongs to the engine and can be tested without
Tauri:

```ts
invoke("plugin:jak-level-editor|call", { name: "open_level", args: { name: "ctyinda" } })
```

```rust
// crates/core/src/editor/api.rs
impl Editor {
    pub fn call(&mut self, name: &str, args: &serde_json::Value) -> Result<serde_json::Value, String>;
}
```

`call` dispatches on `name`. The names are snake_case, the names of the C++ editor's functions. An
error is a translation key with its arguments when the interface shows it (`"levels.no_library"`),
else English text. `get_state` answers what the interface shows besides the scene: the document,
the selection, the tool, the history's labels, the jobs, the log's last lines, the view's settings.

After a call, `call` compares the engine before and after (the history's revision, the scene, the
selection, the state the interface shows) and emits `jle:changed` once, saying what changed:
`{"revision": 12, "scene": true, "selection": true, "state": true}`, plus `document`, `materials`,
`textures` and `gameview`. Queries (`get_state`, `node`, `pick`...) never emit it. The other events
are in [6](#6-how-the-two-talk). When the engine sends `jle:request` (a capture of the view for the
MCP server, a camera move), the interface answers with `call("frontend_reply", {id, ...})`.

## 14. The `jle://` protocol (binary data for the viewport)

The plugin serves the viewport's data on a URI scheme of its own: `jle://localhost/<path>` on Linux
and macOS, `https://jle.localhost/<path>` on Windows (WebView2 serves custom protocols that way).
`ui/lib/rpc.ts` builds the address with `jleUrl(path)`. Numbers are little-endian.

| Path | Answer |
|---|---|
| `scene?full=1` | the render state: every node (else only what changed since the last answer, and the ids removed) |
| `mesh/<uid>` | a mesh's primitives: positions, normals, uvs, colors, indices, material |
| `texture/<index>` | a texture of the document: `u32 width, u32 height`, RGBA bytes |
| `materials` | JSON: the document's materials (texture, color, alpha, blend, cutoff, two sides) |
| `thumb/<name>` | a thumbnail the interface drew before (PNG of <preferences>/thumbs), 404 until then |
| `preview/<kind>?...` | what a thumbnail draws: a mesh with its own materials and textures (`JLEP`) |
| `palette?game=&background=&name=` | the image of a texture of the games, as `texture/<index>` |
| `asset?path=` | a file of the library (a model's .glb for a preview, a sprite) |
| `voice?name=` | a WAV: a voice line or a music of Jak 3, read from the game installed (`io/voices.rs`); a music of Jak 1 or Jak II played a minute (`io/game_audio.rs`) |
| `sound?name=` | a WAV: an ambient loop, one turn of its sample, from the sound banks of the game installed (`io/sound_banks.rs`; Jak 1's and Jak II's: `io/game_audio.rs`) |

`scene` (format `JLES` 1): `u32 magic "JLES"`, `u32 version`, `u32 full (1) or delta (0)`,
`u32 count`, then per node `u32 id, u32 parent, u8 kind, u8 flags, u16 reserved, u32 mesh uid
(low 32 bits, 0 none), u32 mesh version, f32 world[16]` (column-major), then `u32 removed`, then
the ids removed. Flags: 1 visible (with its parents, and the story), 2 locked, 4 reference level,
8 under an actor (its model), 16 has game lighting, 32 selected, 64 water. For an actor, the u16
is the low 16 bits of the FNV-1a hash of its etype (the color of its marker).

`mesh/<uid>` (format `JLEM` 1): `u32 magic "JLEM"`, `u32 version`, `u32 prims`, then per primitive
`u32 vertices, u32 indices, i32 material, u32 flags (1 uv, 2 colors, 4 backdrop: fogged by
distance)` followed by its arrays `f32 pos[3n]`, `f32 nrm[3n]`, `f32 uv[2n]` (if any),
`u8 col[4n]` (if any), `u32 idx[m]`.

`materials`: `{"materials": [...], "textures": [{"version": n}, ...]}`, each material `{name,
texture, base_color, alpha: "opaque"|"mask"|"blend", blend: ""|"add"|"add_alpha"|"subtract"|"half",
cutoff, double_sided, translucent, water}`.

### The panels' pictures

The interface draws the pictures of the catalog and the prefabs itself (`ui/render/thumbnails.ts`:
128 pixels, a 3/4 view framed as the C++ editor framed them), in a WebGL2 context of its own. It
reads what to draw from `preview/<kind>`: `model?path=` (a model or a prefab of the library),
`part?path=<a level's background>&node=<the node whose mesh it is>`,
`level?path=<a level's background>` (all of it, from above, its textures shrunk),
`icon?etype=&family=` (an object of the game without a model) or `shape?preset=`. The effects are drawn from the game's particles
(`particle_thumb.ts`). A picture drawn is kept with
`call("thumb_store", {name, png})` (base64), and asked first as `thumb/<name>` next time. `name` is
the FNV-1a 64 of its key in hexadecimal: `m:<path>@<stamp>`, `p:<path>#<node>@<stamp>`,
`b:<path>@<stamp>` (a level), `i1:<etype>#<family>`, `e2:<group>@0`, `s:<preset>`.

`preview/<kind>` (format `JLEP` 1): `u32 magic "JLEP"`, `u32 version`, `u32 json bytes`, the JSON
(padded with spaces to 4 bytes: `{materials, textures: [{version}], bounds: {lo, hi}, draws:
[{mesh, world}]}`, the materials as `materials` gives them, `bounds` what the picture frames,
`draws` where each mesh is drawn), `u32 meshes`, then each `u32 bytes` and the mesh (`JLEM`, its
materials indexing the package's), `u32 textures`, then each texture as `texture/<index>`: `u32
width, u32 height`, RGBA bytes.

`palette?...` waits while the engine reads the texture (it reads a level's file once for all the
textures asked of it), and answers 404 when that level has no such texture.

### Game view

View > Game rendering (G) draws the decor as the game does (`ui/render/game_view.ts`, the game's
TFragment shader). The decor comes in chunks: the pieces sharing a palette (a tree of an extracted
level, or the new geometry) in a cell of 128 m. `jle_core::game::view::GameViewChunks` makes them
from the document, and makes them again only where an edit touched them. The mood (the palettes'
weights, the fog, the sky) comes from the call `game_mood`.

| Path | Answer |
|---|---|
| `gameview` | `GameViewChunks::update(&scene)`, then `encode_chunk_list()`: the chunks |
| `gameview/chunk/<id>` | `encode_chunk(id)`: a chunk's vertices, indices and draws |
| `gameview/palette/<key>` | `encode_palette(key)`: a palette the chunks use |

`gameview` (format `JLGL` 1): `u32 magic "JLGL"`, `u32 version`, `u32 count`, then per chunk (40
bytes) `u32 id, u32 version, u32 palette, u32 triangles, f32 lo[3], f32 hi[3]` (its box, meters).
A chunk's version and a palette's key are new each time it is made (unique for the life of the
program): the interface keeps chunks by (id, version) and palettes by key.

`gameview/chunk/<id>` (format `JLGC` 1): `u32 magic "JLGC"`, `u32 version`, `u32 id, u32 chunk
version, u32 palette, u32 vertices, u32 indices, u32 draws, f32 lo[3], f32 hi[3]` (56 bytes),
then per draw (16 bytes) `u32 first, u32 count` (into the indices), `i32 texture` (the document's,
-1 a white one), `u8 flags` (1 translucent tree, 2 depth write, 4 alpha test, 8 a texture of the
editor's: its alpha halved), `u8 aref` (alpha test: what is under aref / 127 is not drawn), `u8
blend` (0 none, 1 alpha, 2 add alpha, 3 add, 4 subtract, 5 half: the PS2's), `u8 0`; then per
vertex (24 bytes) `f32 x, y, z` (game units: 4096 per meter), `f32 s, t`, `u16 color` (in the
palette), `u16 0`; then `u32 idx[indices]`. The normal tree's draws come first.

`gameview/palette/<key>` (format `JLGP` 1): `u32 magic "JLGP"`, `u32 version`, `u32 colors`, then
32 bytes per color: its 8 palettes' RGBA (128 is 1.0), palette k at k * 4.

## 15. Threads

The plugin keeps the engine in an `Arc<Mutex<Editor>>`, one lock around the whole editor
([8](#8-long-work-and-the-assistants-remote-control) explains why, and the 50 ms clock). The jobs
of `Editor::run_job` are a level read (opened or added), a nav mesh, an export, a try in the game
and the land that hides the ocean. Each holds what it reads (`Arc`s of the library), emits
`jle:progress` as it goes, applies its result under the lock, then emits `jle:changed`. The
extraction, the library's index and the prefabs baked from their recipes run on threads of their
own; the clock (`Editor::tick`) polls the last two (`poll_library_work`). The remote control's tools
run under the same lock: one that waits (a level loading, a job, a picture of the view) is asked
again every few milliseconds, the lock let go in between.

## 16. What the host gives the editor

The application that hosts the editor (`src-tauri/`, the app) gives it a `Host`
(`crates/core/src/host.rs`, passed with `tauri_plugin_jak_level_editor::Builder::host`) with two
fields: `default_library`, where the library goes until the user chooses one, and `game_installs`,
the games installed, by game (`jak3`: the launcher's installation folder). An application that
starts the app, as the OpenGOAL Launcher does, fills them with the command line's
`--default-library` and `--game-install` ([19](#19-command-line)); the table of
[7](#7-on-its-own-or-from-the-opengoal-launcher) gives their values. The editor never asks who gave
them: it uses what it is given and hides what it is not.

**The games installed** (`io/game_install.rs`, `game_installs` in `editor/game_test.rs`). For each
game, the first of: the host's folder (`--game-install`, `from_host`); the preference
`game_installs` (*File > Settings*: `set_game_install {game, folder}`, a folder given to one game
going to the other games it holds that have none; `game: "all"` sets it for every game the folder
holds); the folder the OpenGOAL Launcher installed it in, read from its `settings.json`
(`installationDir` and `games.<game>.isInstalled`, in `prefs::launcher_dir()`, the Launcher's config
folder) even when the editor runs on its own (`from_launcher`). The folder is laid out as the
Launcher's (`active/bin/`, `active/<game>/data/`), a release's (`gk`, `data/`) or a jak-project's
(`out/build/<preset>/bin/`).

**The preferences** (`crates/core/src/prefs.rs`) and what is kept next to them (what the catalog
read of the levels in `index/`, `remote.json`) are in `Prefs::dir()`,
whoever started the editor: `$JLE_PREFS_DIR` when it is set (tests and captures, with fresh
preferences), else `%APPDATA%/OpenGOAL/level-editor` on Windows, `~/.local/share/OpenGOAL/level-editor`
on Linux, `~/Library/Application Support/OpenGOAL/level-editor` on macOS. The first time, the
newest folder of the earlier editors becomes that one, its caches with it. The others are deleted,
then and at every start: the standalone app's `OpenGOAL/jak-level-editor`, the OpenGOAL Launcher's
`<its config folder>/OpenGOAL-Launcher/jak-level-editor` and the C++ editor's
`OpenGOAL/open-goal-level-editor`. The heavy caches, made again when missing, are in the library's
`cache/` (`prefs::cache_dir`): the panels' pictures (`thumbs/`) and the tries in the game
(`game-test/`), on the disk of the games the library holds; in `Prefs::dir()` without a library or
with `$JLE_PREFS_DIR`. Those of the earlier editors, in `Prefs::dir()`, are deleted at start.

**The library** (`crates/core/src/editor/library.rs`). Until the user has chosen one (the
preference `library_chosen`), the interface shows the first-run assistant (`library_setup`,
`choose_library {path}`), which offers `default_library`. Preferences from before that preference
whose library holds an extracted game count as chosen. A host's library marked `library_given` (the
OpenGOAL Launcher's folder: given by `--default-library`, or found by the standalone app when the
Launcher is installed) is taken as chosen at the start, without the assistant, and kept in the
preferences: started either way, the editor then uses the same library. File > Settings changes the library later;
another folder is used as it is, and nothing is moved or deleted. `default_library` falls back to
`library/` of the editor's repository only when the program runs from it (a development build),
never to the program's folder.

## 17. In the launcher

The launcher installs the editor the way it installs OpenGOAL's tools. Its *Settings > Level
Editor* lists this repository's releases and downloads a release's
`jak-level-editor-portable-<platform>.zip` (checked against GitHub's SHA-256 of it) into
`<install>/versions/level-editor/<version>/`. One version is active; the header shows an icon when a
newer release is out. The sidebar's *Level Editor* button starts the active version:

```text
jak-level-editor --lang fr --default-library=<install>/jak-level-editor --game-install=jak3=<install> ...
```

`--lang` is the launcher's language. There is one `--game-install` per game the launcher installed
with its active version. A version of the editor that does not know an option written
`--name=value` skips it whole (v1.0.0 does), so the launcher can start any release. The launcher's
side is `src-tauri/src/commands/features/level_editor.rs` of
[whozghiar/open-goal-launcher](https://github.com/whozghiar/open-goal-launcher).

## 18. Conventions

- The Rust code follows the C++ editor file for file (`src/scene/terrain.cpp` ->
  `crates/core/src/scene/terrain.rs`), with the same names in snake_case, the same comments (they
  explain the game) and the same behavior. The comments still name the C++ files they come from.
  To read one, find the commit that removed them
  (`git log -1 --format=%H --diff-filter=D -- src/main.cpp`), take its parent (`<hash>^`), then
  `git show <commit>:src/...`.
- Shared data: `Arc<Mesh>` (copy on write with `Arc::make_mut`); meshes' derived data (bounds,
  BVH) computed lazily behind `OnceLock`/`RwLock`.
- JSON: `serde_json::Value` for what the C++ kept in `nlohmann::json` (extras, game data).
- Interface texts: `lang/<code>.json`, with the same keys as the C++ editor. Their printf arguments
  (`%s`, `%d`, `%zu`, `%.1f`) are formatted by `ui/lib/i18n.ts` for the interface (`t("key")`) and
  by `jle_core::i18n` for the log and the MCP answers (`tr("key")`). A test checks that every key of
  `en.json` is in every language, with the same arguments.
- Tests: `#[cfg(test)]` modules and `crates/core/tests/`, run by the commands of
  [10](#10-build-it-yourself-and-test-it); `npx vite build` builds the interface alone.
- The interface's calls: `ui/lib/api.ts` holds `CallName`, the names of `api.rs`'s calls, which
  `call()` takes. The test `the_interfaces_calls_are_the_engines` fails when the list differs from
  `api.rs`'s; `JLE_WRITE_API=1 cargo test -p jak-level-editor-core the_interfaces_calls` writes it
  again.
- Formatting: `rustfmt.toml` (2 spaces), prettier for the interface (`npx yarn format`).
- The games: `ui/lib/games.ts` lists the series' games, which are `ready` (a level can be made and
  exported for it) and `extractable` ([9](#the-game-a-level-is-made-for)); today all three are
  both. What is planned shows the class `wip` of `ui/components/common/classes.ts` with the text
  `wip` (*Work in progress*): in the Game menu (a game not ready), File > Extract game assets and
  the Extract window (a game not extractable).

## 19. Command line

```text
jak-level-editor [project.glb] [--library <folder>] [--lang <code>] [--remote-port <port>] [--hidden]
                 [--open-level <name>] [--default-library=<folder>] [--game-install=<game>=<folder>]...
jak-level-editor-mcp [--remote-port <port>]
```

- `project.glb` is opened at the start. `--open-level` opens a level of the library instead
  (`--open-level ctyinda`).
- `--library` chooses the library folder and `--lang` the language, for one session. The library
  replaces the one chosen at the first start (else the host's default), and no first-run assistant
  shows.
- `--remote-port` starts the remote control on that port for the session, as the MCP server does
  when it starts the editor; `0` means "as the preferences say" ([25](#25-the-remote-control-and-the-mcp-server)).
- `--hidden` runs the editor without a window and without touching the preferences (scripts).
- `--default-library=<folder>` and `--game-install=<game>=<folder>` (once per game: `jak3`, `jak2`,
  `jak1`)
  fill the host's two fields ([16](#16-what-the-host-gives-the-editor)); *File > Settings* shows a
  game given this way without letting it change. The OpenGOAL Launcher gives these and `--lang`
  ([17](#17-in-the-launcher)).
- `JLE_PREFS_DIR` (environment) puts the preferences in another folder
  ([16](#16-what-the-host-gives-the-editor)); for the MCP server, it is the folder of the editor's
  `remote.json`.
- `jak-level-editor-mcp` is the MCP server ([25](#25-the-remote-control-and-the-mcp-server)).
- The C++ editor's other modes have their equivalents: `--selftest` is
  `cargo test -p jak-level-editor-core`, `--mcp` is `jak-level-editor-mcp`, and the pictures of
  `--screenshot` are taken through the remote control and the web view's DevTools
  ([captures](captures/README.md)).

The app hands its command line to the plugin
(`tauri_plugin_jak_level_editor::Builder::new().args(std::env::args()).host(host()).build()`). The
plugin takes the translations (`lang/`) and the game's tables (`data/`) from the app's resources
(`bundle.resources` of `src-tauri/tauri.conf.json`), else from the repository. A build copies them
next to the program, in `target/<profile>/`: build again after changing them.

## 20. The extraction

**File > Extract game assets** reads the levels of a game installed with OpenGOAL and writes them
into the library (`crates/core/src/io/extraction/`, run on a thread of its own by
`crates/core/src/editor/extract.rs`). Only OpenGOAL's own programs read the game: nothing of it is
compiled into the editor, and nothing is written in the installation. The Extract window's game is
the installation of `game_installs` ([16](#16-what-the-host-gives-the-editor)):
`extract_detect {game}` answers its folder, the installation found or why not, its disc's serial
and its levels; `extract_start {game, output}` starts the extraction.

| Step | Who | What |
|---|---|---|
| The installation | `io/game_install.rs`, `find_extraction` | the folder given by the host (`--game-install`) or chosen in *File > Settings*: its `extractor`, the disc's files OpenGOAL extracted (`iso_data/<game>/`), the decompiler's configuration (`decompiler/config/<game>/`) |
| The levels | `game_levels` | `levels_to_extract` of the configuration's inputs, those whose DGO is on the disc |
| Reading the levels | OpenGOAL's `extractor --decompile`, by batches of 34 levels, two batches at once | in `<preferences>/extract/<game>/<n>/data/`: a copy of the configuration, its inputs narrowed to the common files and the batch's DGOs; it writes each level's `.fr3` (what its game draws) and its objects (`raw_obj/`, `entities/`), not its models as glTF (`rip_levels` off) |
| The decor | `decor.rs`, from the `.fr3` (`fr3.rs`, format 43) | `<level>/decor/<level>-background.glb`: the shell in pieces, the prototypes and a node per instance, the 8 light palettes, the collision by surface, the actors |
| The actors and regions | `bsp.rs`, from the level's bsp-header (`goal_object.rs` links the object) | each actor with the type of its tags (`lump_types`); Jak 3's regions |
| The models | `models.rs`, from the `.fr3` and the level's art groups (`art.rs`, `lzo.rs`) | each model as OpenGOAL's extractor writes it (fr3_to_gltf.cpp), with its own vertices only: its skeleton, animations and blend shapes; its materials' blends from the `.fr3`; the texture of an animated slot from `data/<game>/texture-slots.json` |
| What the folder holds | `mod.rs` | `level.json`; `library.json`; the particles' textures (`common/sprites/`, from `data/jak3/sprite-pages.json`) |

A run reads the common file once for its 34 levels, which it reads in parallel, and the streamed
art (`JAEXTERN.STR`: the common models' animations). It uses up to 2.5 GB of memory and 0.3 GB of
disk, deleted once its levels are written. The `.fr3` format follows OpenGOAL's `TFRAG3_VERSION`
(common/custom_data/Tfrag3Data.h): when a tooling writes another version, the extraction refuses
it, naming the version, until `fr3.rs` reads it.

The editor writes the models itself, not OpenGOAL's extractor, for two reasons:

- The extractor's models lose all their animations at random. `add_merc` (fr3_to_gltf.cpp) keeps a
  reference to the model's node; the skeleton's nodes added after it move the node list, and the
  test that writes the animations then reads freed memory. Some models of every run lose them (35
  of Jak 3's in the library ogle-extract wrote, from the same code), more when several levels are
  read at once.
- Each of the extractor's models holds the whole level's vertices: 16 GB written for Jak 3.

`models.rs` writes them as `add_merc` does, the same files bit for bit, but every model keeps all
its animations, and one extraction gives the same files as the next. The `.fr3` does not keep which
level vertex a blend shape's vertex is (`mod_to_global_vertex_idx`). The editor finds it again from
the modifiable draws, matched strip by strip with the draws they come from.

Two more fixes on the fly. A level that two DGOs hold (Jak II's `nest`, in `NES.DGO` and
`NESTT.DGO`) is read again alone, because the extractor names a `.fr3` after its level. The actors'
scripts take the line breaks of the extractor's `entities/<level>-actors.json` around the editor's
values (the extractor prints a list's integers times 8).

Measured with Jak 3 (SCES-52460), OpenGOAL v0.3.9, on a 16-core processor and an SSD: 272 levels in
31 seconds, 3.6 GB (Jak II: 147 levels in 28 seconds, 2.6 GB). A library on a hard disk takes about
two minutes per game, writing the files. The test `extracts_from_the_installation` (ignored: it
needs the game) runs it:

```bash
JLE_GAME_INSTALL="<OpenGOAL Launcher folder>" JLE_EXTRACT_OUT=<library folder> \
  cargo test -p jak-level-editor-core --lib extracts_from_the_installation -- --ignored --nocapture
```

`JLE_EXTRACT_LEVELS=CIA.DGO,CTA.DGO` extracts only these; `JLE_GAME=jak2` extracts Jak II, `jak1`
Jak and Daxter (its configuration's objects' map, `goal_src/jak1/build/`, copied with it:
`copy_referenced`).

## 21. Files

### The library

```text
library/jak3/library.json                          the game, its version, the levels extracted
library/jak3/common/models/*.glb                   the models every level uses
library/jak3/common/sprites/<page>/<texture>.png   the textures of the particles
library/jak3/<level>/decor/<level>-background.glb  a level: decor, collision and actors
library/jak3/<level>/models/<model>-lodN.glb       the models of its actors
library/jak3/<level>/level.json                    what the folder holds (DGO, actors, models, regions)
library/jak2/...                                   Jak II's levels, the same way
library/jak1/...                                   Jak and Daxter's levels, the same way (its collision converted to Jak 3's surfaces when a level comes in: levels.rs jak1_pat_to_jak3; its palettes made Jak 3's: scene/jak1_light.rs; its waters and props kept as decor: levels.rs waters_as_decor, props_as_decor)
library/prefabricated/*.glb                        the user's prefabs, and those the editor ships, baked from their recipes (data/prefabs/*.json)
library/prefabricated/game/<game>/<level>/*.glb    the game's prefabs, baked from their recipes (data/prefabs/game/)
library/prefabricated/custom/prefab-<zone>-*.glb   custom prefabs in a zone's style, baked from their recipes (data/prefabs/custom/)
library/prefabricated/custom/prefab-jak<n>-<place>-<what>.glb   the same, named after their game and place: a level's ground details (tools/level_prefabs/recipes_details.py), Main Town's streets (recipes_maintown2.py)
library/models/<name>/<name>.glb                   the user's own models (Blender's: io/user_models.rs)
library/projects/<name>/                           a saved project
library/projects/<group>/<name>/                   a project of a folder of projects (the levels of one world)
library/exports/<project>/                         a level exported for the game
library/exports/<group>/<project>/                 one of a folder of projects (the try finds both)
library/textures-index.json, building-patterns.json   the Blender add-on's measures (tools/game_textures.py, tools/game_buildings.py: 27)
library/cache/thumbs/, cache/game-test/<game>/     the caches made again when missing: the panels' pictures, the tries in the game (prefs::cache_dir)
```

A level of Jak 1 opened or added (`make_game_level`) keeps its look under Jak 3's lights: Jak 1's 8
palettes are times of day mixed two at a time, Jak 3's add up as layers, so Jak 3's are made from
Jak 1's by a matrix fitted once per channel (`scene/jak1_light.rs`, `JAK1_TO_JAK3`: noon within 15 %
of Jak 1's). Its waters (`water-anim` actors, the looks of Jak 1's table) become visible water decor
(`waters_as_decor`), its other actors decor of their model (`props_as_decor`): the bridges,
platforms and machines Jak walks on collide by their shape, the solid ones by their box, the spring
pads bounce Jak (`jak1_prop_decor`). A type drawing a model not named after it finds it in
`JAK1_PROP_MODELS` (the beach's buckets: crate-bucket; springbox: bounceytarp; the jungle's elevator: plat-button; a periscope: its
base and its mirror). Crates, orbs, power cells, scout flies, eco and living beings are left out
(`JAK1_NOT_DECOR`).

### Project (`.glb`)

A regular glTF binary. Each node carries its kind in its extras (`og_kind`: `render`, `collision`,
`actor`, `group`, `navmesh`). Instancing is kept: the copies of an element share its mesh.

| Extra | On | What it is |
|---|---|---|
| `og_level`, `og_companion`, `og_layer`, `og_reference` | groups | a level added, a level shown with it, a mission layer, the original a level replaces |
| `og_project` | root groups | a level linked: its project's `.glb`, relative to the library (below) |
| `og_group` | root elements | the group they are in: `{id, name, prefab}` (a prefab placed: `prefab` true) |
| `og_navmesh` | nav meshes | `verts` (relative to the node), `polys` (3 or 4 corners), `adj` (the polygon across each edge, -1 a border) |
| `etype`, `aid`, `game_task`, `bsphere`, `lump`, `lump_types` | actors | the game's data of the actor; its model is a `render` child marked `og_actor_visual` |
| `og_behavior` | actors | what it does: `open` (approach, locked, always, when), `when`, `distance`, `loads`, `active`, `leave`, `present` (conditions: `{when: always|never|task|pressed|gone, arg}`); `partner`, set by the export: the doors of an airlock's other end |
| `og_decor` | decor | its collision, ground material, effect on Jak, bounce, launch; a prop of Jak 1's `motion` and `break` ([decor-in-the-game.md](decor-in-the-game.md#jak-1s-props)) |
| `og_prop_of` | decor | the Jak 1 type a prop of a level of Jak 1 was drawn by (`props_as_decor`) |
| `og_zone` | zones | what a zone does while Jak is in it (`io/zones.rs`): `water`, `look`, `sound`, `music`, `voice`, `camera_distance`, `camera_height`, `task`, `loads`, `unloads`, `description` |
| `og_spawn` | actors | a creature's spawn point: the editor draws its flag, never the creature |
| `og_brightness` | decor | the inspector's light slider: its palettes and colors times this against the light it gets (0.25 to 2.5), kept when it is lit again |
| `og_tod_unlit` | decor | its lighting before the light was computed (`scene/light_bake.rs`), as `og_tod`: what each computation starts from |
| `og_lamp` | light sources | a light source's `color` (`rrggbb`), `radius` (m), `intensity`, `when` (`night`, `always`, `flicker`: palettes 5, 6, 7); its actor's `etype` is `light-lamp`, never exported; a circle that lights toward its −Y |
| `og_lamp_game` | light sources | one read from the game's level: its settings and place when read (`{lamp, t, r}`); it adds light only once changed (`light_bake::game_lamp_changed`) |
| `og_navmesh_game` | nav meshes | one read from the game's level |
| `og_navmesh_path` | nav meshes | one made by the Path tool: never regenerated |
| `og_ground_detail` | decor | a detail an older document's terrain brush strewed: its terrain, its height above the ground |
| `og_shape` | shapes | kind, size, texture repeat, steps, bend, corners, bumps |
| `og_import` | Jak II's | the game, level and part it comes from, its checks |
| `og_tod` | decor | the game's lighting: `palette` (8 RGBA per color) and `index` (per primitive, per vertex); `local`: lit like the level around it (`og_lit_here`) |
| `og_translucent`, `og_blend` | materials | drawn without its depth; the PS2 blend (`add`, `add_alpha`, `subtract`, `half`) |

The level the project comes from and the level it replaces are in `asset.extras.ogle.settings`,
with the options of its last export (`export`: name, nickname, replaces, memory, ocean...).

**Projects of several levels** (`crates/core/src/editor/assembly.rs`). A root group with
`og_project` links another project: the project's file holds the group alone (`ExportOptions::bare`);
opening it reads the linked project into the group (`read_linked_levels`, the group back at the
origin, the level's settings kept on it as `og_project_settings`). Saving writes each linked level
back into its own project (`linked_scene`: its nodes at the root where they are in the world, its
settings; `save_linked_levels`), then the project's file. **Export** exports each linked level with
its own last options into its own folder (`linked_export_work`, one after the other:
`export_all`); **F5** tries the linked level of the selection, else the first, with the others
exported again into `<library>/cache/game-test/jak3/linked/<level>/` and built with it (those replacing a
level of the game in its place). The levels a linked level holds itself (`og_level` under it) are
part of it: not listed as the document's. A project's file has its name in its settings
(`project`, read from the file's header by `project_title`: the Projects menu lists those files,
Levels > Custom the others); `set_level_replaces` sets the level of the game a linked level
replaces (in `og_project_settings`, saved into its project).

**Projects as folders.** `create_project` makes `projects/<name>/<name>.glb` (a project's file,
no level yet), `new_level_in_project` an empty level in its folder linked into it,
`gather_into_project` saves the document, moves the folders of its levels (the one open, the
linked ones) into a project's (unlinked from the project they were in) and links them. A level of
the game changed is saved at once as `<level>_custom` (`keep_game_level_edits`, run by
`after_change`: the first change of a document opened from the library).

**The Gameplay and Zones tabs.** `io/zones.rs gameplay_kind` sorts the elements: the gameplay
elements (start, checkpoint, creature, death zone, water) and the zones; `view_shows` gives View's
choice (Gameplay elements, Zones, Lighting for the light sources' circles, Ocean for the water of
Haven's sea; all off but the game rendering at start, `ViewSettings::default`) to the snapshot, the
picks, the box selection and the game view's chunks. A tab of the left panel shows its kind while
open (`LevelEditor.svelte`: Gameplay, Zones, Nav-mesh and Lighting turn their View flag on, set
back as it was when another tab opens) and clears the selection. The tab open sets
`selectable_only` (`set_selectable_only`: picks and boxes keep only its kind) and the level it works
on (`set_target_level`): `place_at` puts the gameplay elements and zones placed into that level's
group (`placing_level`), one start a level.
Crates and precursor orbs of the three games (`is_pickup`: their actors, and Jak 1's crates kept as
props that break) are never shown nor picked: they stay in the document and are exported.

**The game's regions and continue points** (`editor/regions.rs`,
`ui/render/regions_overlay.svelte.ts`). `level_regions` lists the regions of the document's levels
and their continue points (Jak 3's from the game data, Jak 1's and Jak II's from
`data/<game>/continues.json`), drawn as flags with the gameplay elements: blue where Jak enters a
level, green where he comes back.

### Prefab (`.glb`)

The same format, holding only the prefab's elements, around a pivot at the bottom center of their
bounds. Once placed, its roots become a group named after it (the groups it was made of are
forgotten).

### Prefab recipes (`data/prefabs/**/*.json`)

A prefab of the game, a custom one or one of the few My prefabs the editor ships is made of the
game's meshes and textures, which the editor cannot ship. It ships a recipe instead,
`data/prefabs/<the prefab's path>.json` (`io/recipes.rs`; `game/<game>/<level>/`, `custom/`, or
at the root for `prefabricated/*.glb`), and bakes the `.glb` on the user's machine from the user's
extracted levels:

| Field | What it holds |
|---|---|
| `sources` | the levels it takes from, `[game, level]` |
| `nodes` | the prefab's hierarchy: name, parent, kind, matrix, extras |
| a node's `piece` | a level's mesh by node name and `nth`, moved by `offset`, cut by a `crop` box or a `keep` list of triangles, its `colors` kept, neutral, lit or listed (`col`: derived values), thickened (`solidify`), its pictures swapped (`tex`), its lighting a level node's (`tod`) or its own (`light`) |
| a node's `parts` | level meshes moved and turned into it (pieces joined into one mesh in Blender): a level node, a matrix, the triangles kept, its lighting when the prefab's own |
| a collision's `boxes`, `copies` | the boxes the Blender add-on gives drawn nodes (the bounds of their vertices) and copies of their triangles, by node |
| a node's `mesh` | the prefab's own triangles (roofs, modelled parts, the collision's other shapes), their materials' textures by name |
| `materials` | the own meshes' materials: a texture is a level's (by name), or one made for the editor's prefabs (`src: -1`, named `custom-` or `jle-`, or 64 x 64 at most), the file `data/prefabs/textures/<name>.png` |

`solidify` is Blender's Solidify as `tools/level_prefabs/blender_fill.py` thin() sets it, to
Blender's rounding: Newell face normals, quality normals, even thickness, computed in Blender's
Z-up frame, and the rim's quads cut as Blender cuts them. Where a quad's two triangles face
opposite ways, their normals cancel and the last bits decide where the shell goes, so anything
less exact gives other triangles.

The catalog bakes the recipes when the library changes (`ensure_baked`, from
`editor/catalog.rs`): a prefab missing, or baked from an older recipe (the `.glb`'s asset extras
hold the recipe's hash, `jle_recipe`), is baked again; a `.glb` without that mark (made by hand or
in Blender) is never overwritten. A recipe of a game the user has not extracted waits; the Prefabs
panel says which games it waits for.

`prefab-recipes` (`crates/core/src/bin/prefab-recipes.rs`, run from the repository's root with
`cargo run -p jak-level-editor-core --bin prefab-recipes -- <command>`; `--library`, `--recipes`)
writes the recipes on the author's machine: `update [<filter>...]` finds each prefab's elements in
the levels (by name, then by their triangles), writes its recipe, bakes it into
`target/recipe-check/` and compares the bake with the prefab (nodes, triangles, textures by name, lighting); a prefab whose bake differs, or whose own
elements have the shapes of the game's meshes, gets no recipe and the command says why. `check`
lists the prefabs without a recipe and the recipes without a prefab; `bake` does what the editor
does. `audit` lists the elements told by their own triangles whose shapes are the game's (pieces
scaled, or edited past recognition): the game's geometry a recipe would carry.

A prefab changed or deleted in the library takes its recipe with it: run `update` on it, or delete
its recipe (a recipe left alone bakes the prefab again where it is missing). The editor reads
`data/` from the copy a build puts next to the program ([19](#19-command-line)).

### Nav meshes for the game (`.json`)

The `entity-nav-mesh` objects as they are in the game's memory, in the data blob format of
OpenGOAL's level tools (`words`, `pointers`, `types`, `symbols`, `roots`): the `nav_data` of a level
for a custom level builder. The polygon grid follows the game's own rule: the grids the editor makes
for the game's nav meshes are the game's, byte for byte.

### Extracted level

`<level>-background.glb` holds the level's shell (tfrag) in pieces (the large ones, the terrain,
marked `og_terrain`, with `og_measure`), its decor (a group per prototype, whose instances share
the mesh), its collision (a node per surface: `collide_pat`) and its actors. Every piece keeps the
game's lighting in `og_tod`. `level.json` lists the actors by type with the data of one of each
(the catalog's templates) and the level's regions (`region_trees`).

### Ground and decor

When a level opens, its ground is locked: clicks and boxes go to what stands on it, and **Select the
ground** reaches it. The shell's pieces are cut by texture, so a piece named `city-port-grnd-cobl`
holds every triangle of that cobblestone, the walls built with it included. A piece marked
`og_terrain` is ground when:

1. it is large and flat: 60 m across at least, half of its surface flat (`ground_piece`);
2. its texture is not a structure's: `roof`, `bridge`, `pillar`, `palace`, `tower-side`, `monitor`,
   `beam`, `pipe`, `brace` are never ground;
3. its texture is natural ground (`sand`, `grass`, `rock`, `dirt`, `mud`, `snow`, `beach`, `mount`,
   `dune`, `cliff`, `lava`, `ground`), or nothing lies under it. To check, down rays are cast from
   64 points of its flat surfaces, whichever way their triangles face; nothing lies under it when
   fewer than half of them meet another piece (not a backdrop) more than 1 m below. A roof, a
   ceiling, a bridge, a slab of debris lying on the ground and a water surface over its bed all
   have something under them;
4. it is not a long narrow piece (under 12 m wide, 8 times as long) standing more than 10 m over the
   level's ground (the floor under a quarter of the ground's area): a wall's top, a walkway.

When a ground keeps walls more than 3 m above its floor (40 % of what stands there upright), they
move to a piece of their own, `<name>-walls`, selected like the rest. Projects saved before get the
same when they are opened.

Over the 94 levels of Jak 3 with a shell (9 130 large pieces), this leaves 446 grounds of the 647 the
first rule alone gives. The 201 others are selected like decor again: 59 of the far views of the
city, 53 floors, plates and rubble lying on others, 34 roofs and ceilings, 28 pieces of the palace,
pillars, beams, braces and bridges, 24 water surfaces, and the 3 tops of the farms' walls. 33
grounds had walls split off. In the city's levels, what stays ground is the ground of the streets
(5 to 9 m: cobblestones, pavement, the slums, the ditches, the outposts' yards, the farms' grass).
The upper floors of interiors (caves, the Precursor levels) stay ground too: they are walked on.

## 22. Game data

`data/jak3/game-data.json` is what the editor knows of the game beyond the extracted files: names
and rules read in OpenGOAL's decompiled code, no asset.

| Part | What it is |
|---|---|
| `actors.roles` | the types that are creatures or logic (the others are objects) |
| `actors.objects`, `models`, `skeletons` | the objects' families, the models each type draws |
| `actors.effects`, `unlisted`, `placeholders` | the particle effects, the logic the catalog does not offer, the types that spawn nothing |
| `actors.water_looks` | the model of each look of the water actors |
| `actors.params`, `parents`, `code`, `code_needs` | what each type's code reads (tag, kind, default), its parent, its code file and what it needs |
| `oceans` | each ocean map: corner, height, cells, near ocean, far ocean |
| `levels` | per level: task mask, ocean, layer, companions, neighbors, continue points |
| `story` | the task nodes in the order of the game, and what depends on them |
| `enums` | the enums of the parameters |

| File | Made by |
|---|---|
| `data/jak3/game-data.json` | `python tools/gen_game_data.py <jak-project>/goal_src` (with `tools/object_categories.json`) |
| `data/jak3/particles.json`, `data/jak3/sprite-pages.json` (the texture pages the extraction writes to `common/sprites/`) | `python tools/gen_particles.py <jak-project>/goal_src` |
| `data/jak3/zones.json` (what a zone can play: musics, voice lines, ambient loops and their sound banks) | `python tools/gen_zone_data.py <jak-project>/goal_src <library>` (the loops from the extracted levels' regions) |
| `data/jak3/level_zones.json` (the zone of each level with decor of its own: the Terrain tab's zones) | `python tools/gen_level_zones.py` (from the table of the skill `skill-zone-design`, `levels-jak3.md`) |
| `data/jak1/continues.json`, `data/jak2/continues.json` (the continue points of their levels, drawn as flags) | `python tools/game_continues.py --jak-project <jak-project>` (each game's `level-info.gc`) |
| `data/jak2/creatures.json` | `python tools/gen_jak2_creatures.py <jak-project>/decompiler/config/jak2/all-types.gc` |
| `data/creatures.json`'s `spawn` of Jak 1 and Jak II (the code files and art groups a level's DGO needs for each creature) | `python tools/gen_creature_spawns.py <jak-project>/goal_src` |
| `data/jak2/texture-slots.json`, `data/jak3/texture-slots.json` | `python tools/gen_texture_slots.py <jak-project>/common/texture/texture_slots.cpp` |
| `data/prefabs/**/*.json` (the prefabs' recipes, [21](#prefab-recipes-dataprefabsjson)) | `prefab-recipes update` |

`python tools/check_levels.py [--library <library>]` checks that a library holds every level the
extractor lists, and for Jak 3 every layer the story lends a level.

The scripts read a checkout of the game's own code (read only). Build the editor again afterwards,
since it reads the copy a build puts next to it ([19](#19-command-line)); the engine's tests read
`data/` itself.

## 23. The game rendering

- **The renderer**: the shader of OpenGOAL's background renderer (`TFragment`'s `tfrag3`), ported
  to WebGL2 in `ui/render/game_view.ts`, draws the decor as the level builder makes it of the export
  (`crates/core/src/game/view.rs`), with the game's camera. Its chunks are in
  [14, Game view](#game-view).
- **The time of day and the weather** (`crates/core/src/game/mood.rs`) follow Jak 3's mood code
  (`init-weather!` and `update-mood-exterior`). The 9 fog tables (no cloud: haze, clear, smog;
  overcast: fog, clear, rain; storm: fog, clear, rain), the 3 color tables and the 3 channel groups
  of `mood-tables.gc` are mixed for the weather's `cloud` and `fog`. Then the two snapshots of the
  hour (`*mood-interp-table*`) are mixed: the 8 palettes' weights, the fog, the sky color, the
  models' lights. The level's lamps follow the city's (palette 5 at night).
- **The light computed** (`crates/core/src/scene/light_bake.rs`, the Lighting tab): rays from each
  vertex against one tree of the level's geometry in the world (`bvh.rs`, the first hit ends a
  shadow ray), on every core: toward the sky (12 around the normal: the corners), toward the 4
  directions of `*mood-direction-table*` (the shadows) and toward the light sources. A node keeps its
  light from before (`Node::unlit`, saved as `og_tod_unlit`): palette 0 is darkened by the shadows
  and the corners, palettes 1..4 by their direction's shadow, palettes 5..7 get the light sources
  added. A light source faces its −Y: a vertex gets ((1 + dot(−Y, toward the vertex))·0.5)² of it
  (all in front, a quarter to the side, none behind). One placed, moved, turned, set or deleted
  lights again what is within its reach, the sun's palettes kept. The game's own light sources and
  nav meshes come from the game installed, read as a level opens or is added (`editor/game_level.rs`,
  `load_game_extras`, outside the history: the level stays unchanged; `import_game_lights` and
  `import_game_navmeshes` for the MCP): the level's bsp, the last object of its DGO in the decompiler's
  `dgo.txt`, read from `<data>/decompiler_out/<game>/raw_obj/<bsp>.go` (`io/extraction/bsp.rs`,
  `read_lights`, `read_navmeshes`; Jak II and Jak 3). Their light is already in the level's
  palettes, so a game light source counts only once changed (`og_lamp_game`). `reset_lamp` puts one back as `og_lamp_game` holds it; `reset_level` (`editor/levels.rs`) reads a level of the game again (`open_level` or `add_level` in a job), replaces its nodes with it and its game extras, in one undo step.
  Jak II's export adds a mood lighting palettes 5..7 to the level's code (its `update-mood-default`
  leaves them off); Jak 1's gets them through its night palettes (`jak1_light.rs`).
- **The sky** (`ui/render/sky.ts`) is drawn behind the level: the mood's sky color high up and its
  fog color at the horizon; the sun and the moon moving along an arc through the day (from the
  morning's light direction, +x, to the evening's); stars at night. Procedural clouds drift,
  covering as much of the sky as the weather's `mood-clouds` (`cloud-min` .. `cloud-max`). They are
  lit by the ambient light and the sun as `sky-tng` lights its clouds, darker in a storm, and a
  lightning flash lights them. A level without a sky (`LevelSettings::no_sky`) is drawn on black. The Game rendering window shows half a turn of the sky in a texture.
- **Rain and lightning**: rain streaks fall around the camera (`rain` 0..1). A storm (cloud above
  0.75) flashes every 5 to 10 seconds (`gen-lightning-and-thunder!`), brightening the light from
  above.
- **Effects**: the particle effects run by the game's rules (`data/jak3/particles.json`,
  `ui/render/particles.ts`; `crates/core/src/scene/particles.rs` is the reference its tests prove).
  Some parts launch only at some hours, and in the game rendering they fade in the fog with
  distance. A particle mixes with what is behind it as the game sets it: added for
  `sp-cpuinfo-flag-3` and glows (fire, sparks, lights), subtracted for `-4`, mixed for the others.
  Fire, flames and lava take their color, alpha and size over their life from the game's curves
  (`birth-func-curve`, `live-func-curve`: the `curves` of `particles.json`).

## 24. The export for the game

What **Export for the game...** and `export_level` write, in `library/exports/<project>/`:

| File | What it is |
|---|---|
| `custom_assets/jak3/levels/<name>/<name>.glb` | the decor in the game's space (its vertices at their world place, the nodes without a matrix: each coordinate one the builder can pack, `packable`), lit with the 8 palettes, the builder's extras (collision); the game's collision, a node per surface |
| `.../<name>.jsonc` | the level for the builder: names, `base_id`, art groups, actors (typed lumps), regions of a level replaced and of the zones |
| `goal_src/jak3/levels/<name>/<name>-obs.gc` | the level's code: the behaviors set in the editor |
| `custom_assets/jak3/models/custom_levels/j1-<model>.glb` | the models of the props of Jak 1 that move or break (`io/prop_actors.rs`): the library's model files with one animation kept, listed in the `.jsonc`'s `custom_models` (drawn from the `.fr3`), built by `(build-actor "j1-<model>")` into art groups the `.gd` lists ([decor-in-the-game.md](decor-in-the-game.md#jak-1s-props)) |
| `.../<name>.gd`, `<name>-nav.json`, `level-info.gc` | its DGO, its nav meshes, its definition for `level-info.gc` |
| `.../JLE<hex>.SBK` | the level's own sound bank, when a zone plays a music or an ambient loop of Jak 1 or Jak II (`io/game_audio.rs`, below) |
| `README.md` | how to bring it into the game, what the export changed |

A prop of Jak 1 that moves or breaks (its decor's `motion` or `break`, by default its type's) is
not written into the decor: `export_props` (`io/prop_actors.rs`) makes it an actor of the level's
code drawing its model, the library's file of it (`LevelExportOptions::prop_models`, found by
`export_work` in Jak 1's library: the model of the node's name, in the level it came from).

The zones (`io/zones.rs`, a node's `og_zone`) are boxes the export never draws (but a water's
surface, below; none for the look `ocean`, K_OCEAN_LOOK: Haven's sea, which the game's ocean draws):
each becomes a
volume region of 6 faces (outward normals, their distance from the origin) in the tree the game
reads for it. A face's 4 corners are written as a strip (A B D C), as the game's own faces:
`region.gc` tests where Jak crosses a face in the triangles (p0 p1 p2) and (p1 p2 p3), so corners
going round would leave a quarter of each face that never fires. Water goes in the tree `water`
(`(water height <top> (swim wade))`, Haven's sea too, or `water-anim` when a water of the game
stands in it: `water.gc` reads it), its volume reaching `K_WATER_REGION_ABOVE` (10 m) above the
water as the game's own reach 10 to 80 m higher: Jak's water is looked up from points above him,
and a region ending at its surface loses the water a frame in two (a board bobs on it). The city's
own sea regions are `(water ocean 0 ...)`: not used, a board bobs on them too and there is no water
where the ocean is not drawn (along the city's walls). The rest goes in the tree `target`, run
against Jak's position by `region.gc`: `talker-spawn` and `task-close!` on entering,
`sound-play-loop`, `setting-pers music` and the camera's `string-min/max-length/height` while
inside (the settings drop when he leaves). The ambient loops' sound banks go into the continue
points' `:want-sound`. A zone's `loads` and `unloads` (levels separated by spaces) become a function of the
level's code (`jle-<level>-zone-f<n>`, the level's helper `jle-<level>-zone-levels`) its region's
`on-enter` calls with `(apply ...)`: a region script runs only the game's script forms, and `apply`
calls a function of no argument. The function wants the zone's levels first, then those the game
wants already but the unloads, as many as it holds (3, or as many as the zone loads), and shows the
zone's. Each level has its own functions: a function of a level let go is gone with it. The try in
the game reads the levels an exported level's zones load from that code.

A zone of the look `ocean` (Haven's sea) where the city's ocean map has holes (along its walls the
game draws no sea and finds no water) gets the level's code `jle-<level>-ocean-fill`, run when the
level loads: a 96 m cell the map has nothing of (its `ocean-trans-indices` parent -1) takes the
open sea's cell and its bit of land in its 768 m block's mid mask is cleared (else it is not
drawn), a 24 m cell left out (near index #xffff) a mask of sea all over.

A level replacing one of the game's is declared by a line after the game's definition
(`(set! (-> <level> nickname) '<its nickname>)`, and its ocean), the game's own definition left as
it is: the README's step, and what the try evaluates.

The decor that bounces or launches Jak is an actor of the level's code each, its type named after
its unique actor name (`pad-bounce`, `pad-bounce-2`: elements of the same name, Jak 1's spring
pads, would define one type twice).

A door whose behavior `loads` a level (`io/behaviors.rs`) asks for it from its
`destination-loaded?` while Jak comes towards it (his velocity towards the door): in place of the
levels he is not in, the door's own level and a level's layers (`ctywide-ff`) kept. Walking away
from it, back from that level, he leaves the loads to the zones; asking every frame, the door undid
the zone that brought the city back behind it.

The doors of an airlock (doors deriving `com-airlock` 12 to 50 m apart: one at each end, or Jak
II's two) get the names of the other end's in their behavior's `partner` (`write.rs`): each door's type overrides
`want-cross-airlock?`, so that it opens only while Jak is nearer its end than the other's and the
other's doors are shut. One end is open at a time, the levels behind loading meanwhile, as the
game's own airlocks do.

A zone's voice line is heard in the editor (`ui/components/common/SoundPlayer.svelte`): the route
`voice?name=` of the plugin's protocol (`editor/thumbs.rs`) reads it from the game installed,
without extracting anything (`io/voices.rs`): Jak 3's `VAG/VAGDIR.AYB` (8-character names packed
in 42 bits, base 38) gives where the stream starts in `VAGWAD.<language>` (`VAGWAD.INT` for the
international ones), its 48-byte VAG header its size and rate, and its PS2 ADPCM (stereo in chunks
of 0x2000 bytes, 0x1000 in a directory of version 3) is decoded into a WAV, as OpenGOAL's extractor
does (`streamed_audio.cpp`). Jak 3's musics are streams of the same files (`city1`, stereo). An
ambient loop (`sound?name=`, `io/sound_banks.rs`) is read from the sound banks its zone loads
(`SBK/<bank>.SBK`, an `SBlk` block as 989snd's `SFXBlock::ReadBlock` reads it): its name in the
bank's hashed names (`CAN_FIRE` for `can-fire`), its first tone's sample decoded until its end mark
(one turn of the loop) at the rate its tone plays it at note 60 (48 kHz at its center note, 44.1 kHz
for a PS1 note).

Jak 1's and Jak II's musics and ambient loops (a zone's `music` or `sound` named `jak1-<name>`,
`jak2-<name>`) come from those games' discs (`io/game_audio.rs`; the disc of a game's folder in the
settings or the host's, else of another game's folder: the Launcher's holds them all). The choices
are each disc's `MUS/*.MUS` and the named sounds of its `SBK/*.SBK` whose sample loops (Jak 1's
names are in a list before its bank, with their falloff; Jak II's in the bank). Jak 3's engine
cannot play them as they are: its overlord plays sounds by name only, and a music bank's sound has
none (989snd's `MusicBank`); its musics are VAG streams found in `VAGDIR.AYB`/`VAGWAD`, files of the
game an export must not change. So the export writes the level's own bank, `jle<5 hex digits of the
level's name>` (`<BANK>.SBK` in the level's folder), an `SBlk` of version 1 with names and user data
as OpenGOAL's 989snd reads it: an ambient loop is copied with its grains (version 2's turned into
version 1's), its samples and the sounds it starts; a music is played into PCM by
`io/music_render.rs` (a port of OpenGOAL's 989snd sequencer: MIDI and AME scripts at 240 ticks a
second, the SPU's voices, ADSR and pitch at 48 kHz, its loop found where the sequencer comes back
to a state it was in at a sequence's start) and written as two tones of PS2 ADPCM (left, right)
looping from there, at full scale (the overlord plays a sound on the square of its group's volume,
Jak 3's own musics, streams, on the volume itself: they stay a little quieter), in the sound group
music, its falloff curve 10 (the overlord neither pans nor
lowers it with distance). Each is named `jle<8 hex digits>` of its zone name. The zone's regions
play them as Jak 3's (`sound-play-loop`, a music with `(setting-pers music mode #f)` stopping the
game's); the continue points want the bank first, and the `on-enter` of such a zone calls the
level's `jle-<level>-bank`, which puts it in a free place of `*load-state* want-sound` (else the
last) for a Jak coming by another way. The README says to copy the bank into `out/jak3/iso/`, the
try copies it there with its DGO (taken out when it stops). Heard in the editor: an ambient loop's
first tone's sample, a music's first minute played.

A water's surface is drawn: its `look` (`K_WATER_LOOKS`) names a water texture of a level of the
game (a .glb of the library and the image in it), the color of that place's water and how
see-through it is; the editor copies the image with that color and alpha into the document
(`water_material`: the game lights the level's vertex colors, not the editor's), and the export
writes the zone's top (`zone_water_surface`: `water_surface`, in cells of 8 m; a round zone's own
top, `water_surface_of`) as a mesh of the level without collision, see-through (the level's
translucent tree); the game view draws that surface, not the box, lit as the builder lights it (its
white vertex colors put as they are in its 8 palettes). Its texture stays still: the game
animates the water textures of its own levels only (`TextureAnimator` draws into the slots of their
`-dest` textures), and OpenGOAL's level builder gives a custom level's textures no slot.

**Far from the origin.** The builder packs each vertex of the decor in float around a fixed offset,
then checks that it gets it back within 7 units (4096 a meter). Beyond 4.4 km from the origin (the
temple of Jak 3 reaches 4384.4 m), the rounding fails that check now and then, and the build stops.
So the export writes the vertices where the builder reads them (no node matrix for it to multiply,
in its own rounding), and moves each coordinate by the few units, 2 mm at most, that let it pass
(`gltf::packable` does the builder's computation again).

**Collision.** Jak 3 gathers the collision around Jak in a cache of 461 triangles, and the decor's
shape is far denser than the game's collision. So the export writes the game's collision where the
level's own decor is still in place, none where a piece was deleted or moved (the collision nearest
to a piece taken out goes with it), and a collision made from the shape for the pieces placed (4 m
across or more, and every shape of the editor). The report lists the places still too dense.
A piece is in place when its faces are where the level as extracted (`o.originals`) has them, once
moved as its level's collision group was (a level moved or turned as a whole keeps the game's
collision, which moved with it; the box of its faces, so that a piece whose origin the editor moved
to its middle stays in place), or when nine in ten of its points are (`mostly_in_place`: a few points
moved by the Topology tool of earlier versions). The game's collision near a piece taken out is cut down to 2 m
triangles (`keep_parts`; finer, the cut's edge alone filled the 461 triangles Jak gathers). The
collision's heights (`LevelSettings::collision_heights`, the export's `collision_heights`) cut every
collision mesh written (`clip_band`). The builder's grid of the collision (`collision_grid_bytes`: a cell every
30000 units, 7.3 m, 255 at most along an axis, 4 bytes each however empty) goes into the level's
memory: the report says when it passes 1 MB. ctywide's collision spans its mountains, 255 x 214 x
255 cells (55 MB), where its slot in the city holds about 4 MB.

**Lighting.** Each piece keeps its 8 palettes as the game has them. The pieces made in the editor
get palettes made from their color, in the proportions of the level's. A new level is lit by the
city's mood (its mood function is `update-mood-ctyindb`, in the game's common code). It has no sky
(`LevelSettings::no_sky`, set for a new level) until the Lighting tab's **Make a sky** (`set_sky`):
then Jak 3's `level-info` gets `:level-flags (level-flags sky)` (else `(level-flags)`), Jak 1's and
Jak II's `:sky #t` (else `#f`). Its palettes 5 to 7 (the lamps at night, the lights always on, the
flickering ones) are then lit as the editor shows them. With the default mood they stay off, and
the pieces of indoor levels, lit by them alone, are black.

**Gameplay.** The editor's start flag (an actor of type `jak-start`) gives the start. Each
checkpoint flag (type `checkpoint`) becomes a continue point `<name>-checkpoint-<n>` in
`level-info.gc`, and an actor of the level's code that calls `set-continue!` with it when Jak passes
within 4 m. Each continue point wants its level and the levels of the zone loading that level
nearest to it, the one holding it first (`levels_with`): the game loads them when Jak starts or comes
back there, as the districts' continue points want the city's center (a district beyond an airlock
comes back with `ctywide-ff` and the levels its airlock loads). A level replacing one of the game's keeps the game's
continue points, and the report says so. The flags themselves are never written. A death zone is a shape whose collision is
invisible, with the event `endlessfall`.

**What changes.** Jak 3's surfaces are written with the first game's fields, which the builder reads
(the nearest material; rails, slides and shocks are lost and counted). The actor types the game
lacks are left out. The actors' scripts are left out too: their behavior is the level's code. Paths
move with their actor, and links between actors by id become links by name.

**What the official builder lacks.** OpenGOAL's own level builder lacks what the editor's levels
need: a level without regions, nav meshes, flat collision fragments, translucent surfaces,
collision on both sides per mesh, the list of everything visible. The export and the level's code
make up for it, so the official tooling builds and plays the levels, a try in the game included.
(The user's fork `whozghiar/jak-project` fixes these in its builder instead; the level's code then
leaves what the level already has.)

The export writes (`write.rs`):

- one region that does nothing when the level has none (the builder dies without one);
- the collision of the decor colliding by its shape as invisible meshes seen from both sides
  (`-collision-shape-*`): the builder makes one side, and the decor faces either way;
- the flat triangles of the collision meshes moved by 1/64 m (`lift_flat`): the builder loses some
  of a flat fragment's;
- a face that gives the builder's grid a cell along a side under 7.3 m;
- for a level colliding nowhere (a backdrop seen from afar), a face 200 m under its start
  (`<name>-collision-under`): the builder writes an empty collision then, and the game crashes
  when the level loads.

What the builder does not write in the level, the level's code sets (`level_login_code` in
`builder.rs`, `<name>-login` at the end of `<name>-obs.gc`). The level's definition calls it at its
callback slot 33. The game calls that slot in `birth` of a level, after its bsp's birth and before
the birth of the bsp's nav meshes (`nav-meshes`); its actors are born in the frames after. Each part
runs only when the level lacks it:

| Part | What the code does |
|---|---|
| visibility | `all-visible-list`: 2048 bytes set, in the level's heap (`malloc 'loading-level`); the game copies it into the level's `vis-bits` every frame (`cam-update.gc`): with `ps2-actor-vis?`, on by default, an actor not in them is never born (`entity.gc`) |
| translucent surfaces, when an exported material is (`translucent_in_game`) | a `drawable-tree-tfrag-trans` made like the level's `drawable-tree-tfrag` (its arrays shared), added to a new `drawable-tree-array`: the game draws the TRANS trees of the level's `.fr3` through it (`draw-drawable-tree-tfrag-trans`) |
| nav meshes | the blob of `navmesh_blob` as static data of the code (`*<name>-nav-words*`, `*<name>-nav-links*`), copied into the level's heap 16-aligned and linked there: its pointers, its type tags (as `uint`), symbols, empty lists; the bsp's `nav-meshes` a boxed array of its roots |

The official goalc compiles this code (checked on two levels, 8 nav meshes), and the try in the
game builds it with the rest of the level's code.

**Into the game** by hand: the export's `README.md` gives the exact lines (for a replacement, the
one `:nickname` to change), and the user guide's [Export it](user-guide.md#export-it) walks through
the copy, the build (`(mi)`) and the start (`gk -g jak3 -- -boot -fakeiso -debug`).

### For Jak and Daxter and Jak II

A level made for Jak 1 or Jak II (`LevelExportOptions::game`, from `LevelSettings::game`) is
written by the same `export_level`, under that game's folders (`custom_assets/jak1/levels/<name>/`,
`custom_assets/jak2/...`), for that game's level builder (`goalc/build_level/jak1`, `jak2`: the
tools `build-level` and `build-level2` of its `game.gp`'s `build-custom-level`). The three builders
share the decor's reading (`gltf_mesh_extract`: the 8 palettes, the collision's extras in Jak 1's
fields, which Jak II's and Jak 3's convert), so the `.glb` is written as for Jak 3. The rest is
`other_games.rs`, after the game's test-zone:

| File | Jak 1 | Jak II |
|---|---|---|
| `<name>.jsonc` | `ambients` (the builder requires it), no `cameras` (with no actor, the builder reads past the end of its list of ids), no regions (it reads none); Sandover's sky as the test-zone: `sky` and `tex_remap` `village1`, `textures` `[["village1-vis-alpha"]]` (the builder reads them from `VI1.DGO`) | `base_region_id` and the region that does nothing (without regions, the builder's region array keeps an unset pointer to the actors) |
| `<name>.gd` | village1's texture pages in its order (`tpage-398` ... `tpage-1470`), then the level | the level |
| `level-info.gc` | a `level-load-info` of Jak 1 (`:mood '*village1-mood*`, `update-mood-village1`, `:sky #t`, `:ocean #f`), continue points with `:lev0` | a `level-load-info` of Jak II (`update-mood-default`, `:sky #t`, its `load-buffer-mode` from the export's memory, the haze as `fog-mult` and `min-fog`), continue points wanting the level alone (6 `level-buffer-state`) |
| `README.md` | the lines for `goal_src/jak1/game.gp`, `goalc -g jak1`, `gk -g jak1` | the same for `jak2` |

Both builders write `actors` as given, an empty list here: what only Jak 3's export makes is left
out, each with a note (`export.note.game_*`): the objects of the catalog (Jak 3's types and data),
the decor that bounces or launches Jak (an actor of the level's code), Jak 1's props that move or
break (written as still decor), the zones and their water, sounds and loads, the nav meshes, the
trigger of the checkpoints (their continue points stay), a level replaced, Haven's sea, the level's
code and its login slot. With Jak 3's `GameData` set aside (`export_level`'s `data`), the names are
not checked against that game's levels.

Checked: Jak II's, built by its official goalc and played (F5: Jak on the ground placed in the
editor, under the default mood's sky); Jak 1's, built by the official goalc's `build-level` and
played (F5: Jak on the ground, creatures born, the light of the editor's hour). Jak 1's own load
boundaries (`load-boundary-data.gc`, lines in its world that load Sandover and the jungle when the
camera crosses them) would take a level built around the origin out from under Jak: F5 clears
`*load-boundary-list*` before starting, and sets the game's hour to the editor's (Jak 1's clock
starts at midnight); the export's README tells the same for a manual try.

### The try in the game (F5)

A try (`crates/core/src/editor/game_test.rs`, the job `game_test`) does the same without touching
the game's sources, in the game the user installed (the level's game; Jak 3's steps below). `crates/core/src/io/game_install.rs` finds it: a
Launcher installation, an OpenGOAL release, a jak-project.

| Step | What | Where |
|---|---|---|
| export | the document exported as the level `jle-test` (nickname `jlt`) | `<library>/cache/game-test/jak3/work/` |
| goalc | the game's `goalc`, kept between tries (not when the last try's game closed on its own: a goalc left connected to a crashed game hung on its next `make`): a fresh goalc knows no type, so it compiles the engine once (`(make "$OUT/obj/entity-debug.o")`, about 20 s), in a project of its own: links to the installed game's `goal_src`, `iso_data` and `decompiler_out/jak3/raw_obj`, a copy of its `decompiler/config/jak3/`, an `out/` of its own | `<library>/cache/game-test/jak3/goalc/` |
| build | goalc loads `jle-test.gp`: the game's `game.gp`, then the lines the export's README adds to it (`build-custom-level`, the level's code as a `goalc` step, `custom-level-cgo`), the level linked into the project's `custom_assets/jak3/levels/`. Its `inputs.jsonc` lists `GAME.CGO` and the fewest DGOs holding the level's art groups, as the game's `goal_src/jak3/dgos/*.gd` list them (`art_group_dgos`): the builder reads no other. `(make "$OUT/iso/JLT.DGO")` builds the level, compiles its code and packs it | `goalc/out/jak3/` |
| put | the DGO and the `.fr3` copied next to the game's | the game's `out/jak3/iso/JLT.DGO`, `out/jak3/fr3/jle-test.fr3` |
| start | `gk -- -boot -fakeiso -debug` (the last try's closed first: it scans `out/jak3/iso` when it starts), goalc connected (`(lt)`) once Jak is there | |
| load | the level declared to the running game (the `level-load-info` of `level-info.gc`, then added to the front of `*level-load-list*`: `lookup-level-info` and `get-continue-by-name` read that list), `(start 'play ...)` at `jle-test-start`, until the level is `active` | |

The steps are those of the level's game (`LevelSettings::game`): its installation, its folders
(`game-test/<game>/`, `out/<game>/`), `goalc -g <game>` and `gk --game <game>`, which boots when
it prints `calling play` (Jak 1's `calling play`, Jak II's and Jak 3's `calling play-boot!`).
`entity-debug.o` comes after `level-info.o` and the target's code in the three games' `game.gd`, so
the same `make` teaches goalc the types the level's definition and `start` need. Jak 1's and Jak
II's level is `active` for `(level-status *level* '<name>)`, Jak 3's for `level-status?` and its
second argument. A level for Jak 1 or Jak II is tried alone (the cases below are Jak 3's), without
`K_VISIBLE_OBJECTS` (it has no object); Jak 1's `inputs.jsonc` lists `DGO/VI1.DGO` too, where its
builder reads Sandover's sky.

Two cases change the steps:

- **A replacement** (the document's `replaces`, set in the export window): the try builds the same
  `JLT.DGO`, but declares nothing new: it sets the game's level's `nickname` to `jlt`, so that the
  game's own definition (its continues, its neighbours, its memory) loads the try's DGO. It starts
  at the document's checkpoint or `jle-test-start`, else at the game's nearest continue whose
  `shows` lists the replaced level (`replaced_continue`), and waits for that level to be `active`.
  With the export's `ocean` `city` (kept in `LevelSettings::ocean`) it sets that definition's
  `ocean` too: `ctywide` draws no sea of its own, the districts by the water do.
- **Levels added and replaced**: a level added to the document that an export replaces (its
  `level-info.gc` starts with `;; <name> replaces <level> in the game.`; the latest one) is built
  with the try like the linked levels below, and loaded in place of the game's by its nickname
  (`replaced_added_levels`).
- **Models of props**: the models of the props of Jak 1 that move or break, of the try's level and
  of the linked levels (their `.jsonc`'s `custom_models`), are copied into the project's
  `custom_assets/jak3/models/custom_levels/` (`copy_prop_models`), where `build-actor` and the
  level builder read them, and built (`(build-actor "<model>" :force-run #t)`: the copy keeps its
  file's time) before the DGOs that list them.
- **Objects born**: `K_VISIBLE_OBJECTS`, a process of the try's game, sets the visibility bits of
  every level without visibility data each frame: with the option PS2 actor visibility on, the game
  births only the objects whose bit is set (`is-object-visible?` in `actors-update`).
- **Linked levels**: an element whose behavior `loads` a level the user exported before (a door
  that loads `hjungle`), or a zone whose `loads` lists one, brings that export into the try
  (`linked_levels`: the `custom_assets/jak3/levels/<name>/` of `<library>/exports/*/`), and the
  levels the `want-load` of that export's own zones list, in turn (a district loading the level
  beyond it). Its folder is linked into the
  project next to the try's, its art groups join the ones whose DGOs `inputs.jsonc` lists, its code
  and its DGO (the name its `.gd` gives) are built the same way, copied into the game, and declared
  after the try's level. The game loads it when Jak opens the door, as it would once installed.

When a `make` stops on a type or a global goalc does not know yet ("Type squad-control is
unknown", "The symbol *race-state* was looked up as a global variable, but it does not exist"), the
try makes the file of the game's sources that defines it, then the target again (`make` in
`game_test.rs`). The game's project gives each file of the game's code the files before it in its
DGO's list as dependencies, which `game.gp` itself calls "slightly wrong": a file listed by two DGOs
belongs to the first one only. A level of the slums lists the burning bush (`des-burning-bush`),
which comes after `was-squad-control` in Spargus' list; that list names `squad-control-h` too, but an
earlier list took it, so nothing builds it before `was-squad-control`, which derives from it.
The engine's own `make` (`entity-debug.o`) goes through it too: Jak 1's `pad.gc` reads
`*pc-settings*`, defined by `pc/pckernel-impl.gc`, which its chain of dependencies never reaches.

goalc is driven through its nREPL port (a free one). Each form is followed by one that prints
`jle-done-<n>` (with `seval` and `fmt`), whose text says the form is done: goalc prints its prompt
before its answers, and goos' `print` would stay in its buffer. The editor keeps the last megabytes of goalc's
output; a form's mark counts from the start of the whole output, so that a long build (a world's
levels) dropping the front of it does not hide the form's end.

gk takes 8111 + the game's number (8114 for Jak 3) whatever its `--port` says (`game/runtime.cpp`,
`deci2_runner`). In its code that is `mov edi, 8111` then `add edi, [g_game_version]` (the bytes
`bf af 1f 00 00 03 3d`): `gk_on_port` copies the installation's gk to `game-test/jak3/gk-<port>/`
with 8111 changed, so that it listens on the first free port from 8130, and goalc connects there
(`listen-to-target "127.0.0.1" <port>`). Two tries, or a try and another session's game, run at
once; the installation is never written. A gk whose code is not that (another build) runs as it
is, on 8114. `tools/gk_on_port.py` makes the same copy for games started by hand. A try refuses to
start while another program holds its port, and stops when gk says it could not take it: goalc
never talks to another game. `stop_game_test` (the window closing) kills gk and goalc (killed,
because a goalc that quits resets its game) and removes the two files. `goalc.log` and `gk.log` are
written next to `work/` as the two programs print (`Program::start`), from their start: readable
while the game runs.

## 25. The remote control and the MCP server

The editor listens on `127.0.0.1` only (`crates/core/src/editor/remote.rs`), in two cases:

- while the user lets an assistant control the editor (the preference `remote_control`, File >
  Settings; the calls `remote_state` and `set_remote_control {on}`), on port 47821;
- for the session the MCP server started the editor for, on the port of `--remote-port <port>`.

When it starts listening, it writes `remote.json` (`{"port", "token"}`, a random token of 128 bits)
into the preferences' folder, and deletes it when it stops. The protocol is one JSON line per
request, `{"id", "tool", "args", "token"}`, and one per answer,
`{"id", "ok", "result" | "error", "image"}`. A request without the token, or with another, is answered "refused" and its connection
closed. A line that is not a JSON object (a web page's HTTP request sent to the port) closes the
connection unanswered.

The tools are the MCP server's. They run under the engine's lock like the user's actions
([15](#15-threads)), so they show at once and can be undone. `capture_view` asks the interface for
a picture of its 3D view (the event `jle:request`, answered with `frontend_reply`).

`jak-level-editor-mcp` (`crates/mcp`) speaks MCP on its standard input and output. It reads the
token from `remote.json` (in `$JLE_PREFS_DIR`, else the editor's preferences' folder) and forwards
each tool call with it. When no editor listens, it starts `jak-level-editor --remote-port <port>`,
found next to it, else in `target/release/` or `target/debug/`. The tools, their arguments and the
rules of an agent are in [the MCP tutorial](mcp.md#9-every-tool).

The C++ editor's `ui_input` (mouse and key events, pictures of the whole window) is gone: the
interface is a web page now. Its tests and the documentation's pictures drive it through the
DevTools protocol of its web view. Start the editor with
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<port>` (Windows), then use
`Page.captureScreenshot`, `Input.dispatchMouseEvent`, and
`window.__TAURI_INTERNALS__.invoke("plugin:jak-level-editor|call", {name, args})` for any call of
the engine ([captures](captures/README.md)).

## 26. Known limitations

- **The editor's own view** lights every surface with the brightest of its palettes; the game
  rendering lights as the game does.
- **The game rendering** draws the background with the game's renderer. The actors' models, the
  ocean (waves of its own), the effects and the sky are the editor's: the sky imitates the game's
  colors and clouds, not its textures, its sun's exact orbit nor its cloud mesh. The weather stays
  where it is set (the game moves it slowly on its own); the desert's sandstorms are not offered.
- **Effects**: what a particle's own code does (`birth-func`, `func`) is not done; some effects of
  the game come from an object's code rather than from a part-spawner.
- **Scale**: the game draws decor at any scale, but gives most of its objects their own size.
- **The story is a line**: the task nodes in the order of the game.
- **Assemblies** are found by touch (boxes, not shapes); a structure wider than 60 m is cut.
- **The terrain brush** draws a height field: no overhangs, caves or arches.
- **Collision**: the game's collision of a piece moved goes away with it; small pieces placed
  collide only when told to.
- **Several levels**: each is loaded whole; one ocean map is drawn.
- **The ocean** is left out, in squares of 3 m, where the ground of the levels around (the game's
  neighbors, the city seen from afar) stands above it. Land thinner than 27 m (a sea wall) keeps its
  water; water closed in by that land (not reaching the map's edge nor the document's own levels)
  goes too. Inside the box of the document's own levels, only their pieces hide it.
- **Nav meshes**: the meshes of a large ground are not linked; they do not follow the decor.
- **Behaviors**: the generated code compiles and the level builds; "the object is there" is
  checked when the level loads.
- **Replacing a level**: the game is told through one line of its code, changed by hand.
- **Jak II's structures** have no collision of their own (made from their shape) and no behavior.
- **The light of what you place** is copied from the nearest lit surfaces facing the same way, not
  baked like the artists' (no shadows).
- **The export** leaves out the levels' cameras. Of the game's regions (its ambient loops, its
  loads), it keeps only those of a level replaced; a level of its own plays sounds through its
  zones. Objects whose code gets their
  own level by its name (`GameData::needs_levels`, from `level-get`) are left out of a level of
  another name, and battles always are (their creatures' models are not in the level). The code
  files of the DGO are ordered by `GameData::order_code`: each original DGO's order kept, every
  type after its parent's file (game data `actors.parents`, all the types outside KERNEL.CGO and
  GAME.CGO).

## 27. The Blender add-on and the editor

The Blender add-ons, one per game, built by `tools/blender/build_addons.py` from one package
(`tools/blender/jak_structure_creation_helper/` and its game profiles `games/`, [their page](blender-addon.md)), and the editor share the library and nothing else: no code, no
process. One rule draws the line between them: **the editor places and arranges what the game
has; Blender shapes what the game lacks.**

| The editor (Rust) | The add-on (Python, in Blender) |
|---|---|
| the extraction, the levels, their light (`og_tod`), the game's collision, actors, gameplay | the textures of the extracted levels, listed and laid as the game lays them (`core.py`, `textures-index.json`) |
| the game's prefabs and the custom ones (built in Blender by `tools/level_prefabs/`, shipped as recipes baked from the user's levels: `io/recipes.rs`; listed from their asset extras: `io/prefabs.rs`) and their variants (`editor/variant.rs`: details left out, moved, turned; mirrored), placed at once | parts at the game's sizes, the levels' own pieces and buildings to model next to or from (`core.add_piece`, `core.add_building`) |
| the terrain brush (`terrain_tool.rs`), the zones, water and death zone boxes and their stretch handles (`stretch.rs`) | walls, floors, stairs, houses: new faces, extruding, cutting, UV mapping (Blender's own tools) |
| the decor's collision as a whole piece (`og_decor`: its kind, surface, effect) | collision models, one per surface (`core.make_collision`) |
| the user's prefabs and models, placed, lit like their surroundings, exported for the game | the prefab the editor reads (`og_kind`, `og_model`, `og_decor`: `core.export_prefab`) |
| the MCP server: `reference_image` shows a picture (`remote_tools/picture.rs`); the picture route places the level's own buildings as variants | the measures of each level's buildings (`patterns.py` → `building-patterns.json`): texture rules, piece lists, `--compare` |

They agree through files: the prefab `.glb` ([21](#prefab-glb)), the two JSON files of measures,
and the editor's preferences, where the add-on finds the library (`core.editor_library`, the folder
`prefs.rs` uses). The editor reads the prefabs folder again when its window comes back (the Prefabs
panel) and when the MCP lists or places prefabs; it reads a prefab again when its file changed.

### How the shipped prefabs are made

The prefabs the editor ships are built in Blender from the author's extracted levels, then told as
recipes ([21](#prefab-recipes-dataprefabsjson)):

| Step | Script | What it does |
|---|---|---|
| compose | `tools/level_prefabs/recipes_<set>.py` (on `engine.py`) | a set's prefabs as pieces of a level placed by matrices, arranged as the level arranges them (dressed facade modules, bays and corners, clusters lifted whole), into `.cache/level-prefabs/recipes-<set>.json`; `recipes_details.py` the grounds' details, `recipes_stairs.py` stairs in five zones' textures |
| build | `run_build.py <set> all` sends `blender_build.py` to Blender (its MCP on port 9877, or `--headless`: `blender -b`) | each level imported once, its meshes copied (`crop`: a chunk's faces in a box, `all` or `not-all` of them; `reuv`: textures repeated k times along u where the game stretches one), lit (`tod.py`: the game's palettes back on each piece), made solid (`blender_fill.py`), its collision made by the add-on, exported to `library/prefabricated/custom/` |
| the game's | `game_build.py` (entries of `game_prefabs.json`) | the game's own assemblies, the level's nodes where the level has them, to `library/prefabricated/game/<game>/<level>/` |
| look | `editor.py start`, `review.py <set>`, `study.py` | a private editor (its own preferences and port) photographs each prefab, or a level before its recipes are written |
| ship | `prefab-recipes update <filter>` | the recipe written into `data/prefabs/`, checked by baking it again |

### What moved, and why

| Was | Now | Why |
|---|---|---|
| buildings generated in Blender (`plan.py`: from facade modules; `vary_building`: variants) and sent back by the MCP tool `build_in_blender`, which ran Blender without a window | variants made by the editor when it places a game prefab (`variant`, `mirror`) | a round trip through Blender for pieces the editor already has: seconds per building, copies of the game's meshes in a prefab, and a Blender install needed for the picture route |
| structures the editor built of a level's pieces and grew when resized (`structures.rs`: walls, floors, houses; `ramparts.rs`, `stairs.rs`; the Build tool, `build_tool.rs`, drawing a zone's kit `prefab-<zone>-kit-*`; the MCP's `build_structure`, `build_house`, `set_structure`, `building_kit`, `create_prefab_set` and `place` kind `shape`) | modeled in Blender with the add-on, placed as prefabs; the stretch handles resize the editor's boxes and scale anything else | the editor places, Blender models: one place to model, and no second copy of the game's building rules |
| the Topology tool (points and faces of a mesh moved) and the Collision tool (collision faces painted, deleted, moved, added) | a piece is fitted, and its collision made, in Blender; the inspector's **In the game** sets a piece's collision as a whole | making and editing faces is modeling: Blender does it better |
| `reference_image` ranked levels by color from the add-on's measures | it shows the picture and its colors | the colors told levels apart badly, and the editor read a file only the add-on writes |

### What still overlaps

| Overlap | Where | Next step |
|---|---|---|
| The roles of a piece or a texture | `roles.rs` (`K_ROLES`), `tools/game_textures.py` (`ROLES`), `patterns.py` (`ROLES`) | one table in `data/` read by both languages |
| The prefab format | `og_decor` written by hand in `core._decor`; the editor corrects an unknown value silently (an unknown material becomes `stone`) | the editor logs what it corrected; a schema of `og_decor` in `data/` |
| The library's folder | `core.editor_library` repeats `prefs.rs`'s folder | the editor writes the library's path where both read it |
| The game's alpha | the add-on doubles a texture's alpha, the editor halves a model's own (the PS2's 128 is opaque) | one place: the editor's importer, with a flag the add-on sets |
