# The MCP server: building levels with an AI assistant

This page shows how to let an AI assistant build levels in Jak Level Editor for you. You say what
you want in your own words; the assistant opens the level, places the buildings and the decor,
looks at the result and shows it to you.

[Part 1](#part-1-for-you) is for you: what it is, how to set it up and what to ask.
[Part 2](#part-2-for-the-assistant) is for the assistant: what a level is made of, the four rules
that make it look right, recipes and every tool. You can read it too, to know what to expect.

![What an assistant built and saw, at the height of the player's eyes: a street of Jak II's Main Town, a fountain, trees](captures/mcp/assistant-view.png)

## Contents

- [Part 1, for you](#part-1-for-you)
  1. [What it is, in plain words](#1-what-it-is-in-plain-words)
  2. [Setting it up](#2-setting-it-up)
  3. [Your first requests](#3-your-first-requests)
  4. [What it can do](#4-what-it-can-do)
  5. [How it works](#5-how-it-works)
- [Part 2, for the assistant](#part-2-for-the-assistant)
  6. [What you need to know about a level](#6-what-you-need-to-know-about-a-level)
  7. [The four rules](#7-the-four-rules)
  8. [Recipes](#8-recipes)
  9. [Every tool](#9-every-tool)
  10. [When something goes wrong](#10-when-something-goes-wrong)

# Part 1, for you

## 1. What it is, in plain words

**MCP** (Model Context Protocol) is a common language that lets an AI assistant use the tools of a
program. The editor comes with an **MCP server**, `jak-level-editor-mcp`: a small program that
carries the assistant's requests to the editor. Say the assistant asks to *place the prefab
small-fountain at 0, 0, 18*. The server passes the request on, and the fountain appears in your
window.

Who does what:

- **You** talk to the assistant (Claude Code, or any other MCP client) in your own words.
- **The assistant** picks the editor's tools and their settings, and calls them one after the
  other.
- **The editor** carries out each call in its window, the same way it carries out your clicks. You
  see it happen and can stop the assistant at any moment. **Edit > Undo** (Ctrl+Z) takes back any
  step.

## 2. Setting it up

1. **Get the editor and its MCP server.** Unzip a release's `jak-level-editor-mcp-<platform>.zip`
   next to the editor's program. Or build both into `target/release/`: `npx yarn install` once,
   `npx vite build`, then `cargo build --release -p jak-level-editor -p jak-level-editor-mcp`
   ([Build it yourself](architecture.md#10-build-it-yourself-and-test-it)).
2. **Extract the game** ([user guide](user-guide.md#extract-your-game)). Without its levels, there
   is nothing to build with.
3. **Connect Claude Code.** Start Claude Code in the repository's folder and accept the server
   `jak-level-editor` that its `.mcp.json` offers. Its tools then show as
   `mcp__jak-level-editor__<tool>`. The `.mcp.json` names the Windows program
   (`target/release/jak-level-editor-mcp.exe`), so from another folder, or on Linux, add the
   server once:

   ```bash
   # Windows, the repository in D:\levels\jak-level-editor
   claude mcp add jak-level-editor -- "D:/levels/jak-level-editor/target/release/jak-level-editor-mcp.exe"
   # Linux, the repository in ~/jak-level-editor
   claude mcp add jak-level-editor -- ~/jak-level-editor/target/release/jak-level-editor-mcp
   ```

   The skill `level-building-mcp` (in `.agents/skills/jak-level-editor-skills/`: run
   `git submodule update --init`, then `npx yarn skills:link`) reminds Claude Code of
   [Part 2](#part-2-for-the-assistant) whenever it builds.
4. **Or connect another client.** Run `<repository>/target/release/jak-level-editor-mcp` as a
   *stdio* server (the client talks to it through its standard input and output). Add
   `--remote-port <port>` if the editor uses a port other than 47821.
5. **Let the server reach the editor.** When no editor is running, the server starts one, which
   takes a few seconds the first time. It looks for the editor's program next to itself, then in
   `target/release/` and `target/debug/`. To use an editor you opened yourself (on its own or from
   the OpenGOAL Launcher), tick **File > Settings > Assistant (MCP) > Let an assistant control the
   editor**, or close it and let the server start one.
6. **Check.** Ask the assistant to call `get_status`. It answers with the library and the document,
   for example `{"levels": 272, "document": {"open": true, "level": "ctysluma", "elements": 13193, ...}, ...}`,
   and the editor's status bar says **Assistant connected**.

## 3. Your first requests

Talk to the assistant as you would to a person who knows Jak 3 and the editor. A few examples, and
what the assistant does with each:

| You ask | What the assistant does |
|---|---|
| *"Open the slums and show me a picture of the tower at dusk."* | Opens the slums (`open_level ctysluma`), points the camera at the tower (`set_camera`) and takes a picture at 18:00 in the game rendering (`capture_view`). You get the picture in the conversation. |
| *"Build a little square with a fountain and two trees in front of the tower."* | Finds the ground with `raycast`, places the prefabs `small-fountain` and `haven-tree` with `place`, looks at them from where the player walks with `capture_view`, then shows you a picture. |
| *"Make this door open only once the crate in front of it is broken."* | Finds the door and the crate with `find_nodes`, then sets the door's behavior with `set_actor` ([recipe](#make-an-object-do-something)). |
| *"Put a street of Haven City's Main Town in the desert."* | Opens a desert level, picks prefabs of Jak II's buildings with `list_prefabs`, places them with their backs away from the player, and matches their light to the level's with `match_lighting`. |
| *"Build a house of the slums on the empty square, two floors, worn."* | Calls `build_house` with `level: "ctysluma"`: the slums' own plaster, wooden windows and door, pipes, stains and roof plates. Then it takes pictures from the street ([recipe](#build-a-house-like-a-levels)). |
| *"Make it a jumping course: Jak starts on the first platform, a checkpoint halfway, falling kills him."* | Places a `start` on the first platform, a `checkpoint` halfway and a `death_zone` under the platforms, with `place` and `kind: "gameplay"` ([recipe](#make-it-playable)). |
| *"Close this street with a wall of the industrial zone, 60 m long, then make it twice as high."* | Calls `build_structure` with `kind: "wall"`, `level: "ctyinda"`, `size: [60, 0, 0]`: a solid wall of the zone's metal, joints and pipes. Then `set_structure` with a new `height` builds it again higher, without stretching it ([recipe](#walls-and-floors-that-grow)). |
| *"Give this platform a route to the other roof."* | Calls `set_route` with the route's points. In the game, the platform goes along them and back ([recipe](#routes-of-moving-objects)). |
| *"Put two guards on the roofs."* | Makes the ground that creatures walk on (`generate_navmesh`), then places a creature at each spot: `place` with `kind: "gameplay"`, `name: "creature"`, `creature: "kg-grunt"`. |
| *"Put a row of eight lamp posts along the street."* | Places one lamp post, copies it 7 times in a row with `repeat`, then drops every one onto the ground with `arrange` (`how: "ground"`) so that none floats ([recipe](#repeat-and-arrange)). |
| *"Save it as my-square, then export it for the game."* | Calls `save_project` with `my-square`, then `export_level`: the files to copy into a jak-project checkout, with a README that says how ([recipe](#save-and-export-only-when-the-user-asks)). |

Good habits:

- **Say where.** "In front of the tower", "on the roof of the hip-hop bar", "100 m north of the
  palace": the assistant finds the place in the level.
- **Ask for pictures.** The assistant looks at its work before it says it is done (one of its
  rules), and it can send you the picture.
- **Ask it to save.** It never touches your files or the game on its own: when you like the level,
  ask it to save, and to export it for the game.

## 4. What it can do

The assistant can:

- **look around**: open levels, side by side or at a point of the story; find elements; take
  pictures at any hour and in any weather, with the game rendering;
- **place and build**: the game's objects, models, decor parts and prefabs, up to 2,000 at once;
  houses, walls and floors in a level's style; shapes; natural ground; textures;
- **build from a picture**: pick the level that looks like it and place that level's buildings
  where the picture has them, each one a different variant;
- **change**: move, copy, delete, group, line up, repeat; set what an object or a piece of decor
  does in the game; make the level playable (start, checkpoints, death zones, creatures, water,
  zones that play sounds or load levels);
- **save and export**, make nav meshes, undo and redo.

[Every tool](#9-every-tool) lists the tools one by one.

## 5. How it works

```text
 your assistant  --MCP, stdio-->  jak-level-editor-mcp  --TCP 127.0.0.1:47821-->  the editor's window
```

The server talks to the editor through a network connection (TCP) that never leaves your
computer: the editor listens only on 127.0.0.1, and only when you allowed it in the settings or
when the server started it. Each request carries a secret key (a *token*) that the editor writes
into `remote.json` in its settings folder (`OpenGOAL/level-editor`).
[Architecture](architecture.md#8-long-work-and-the-assistants-remote-control) explains why.

# Part 2, for the assistant

This part is for the AI agent that builds or changes levels with the editor's tools. They are
levels of Jak 3; a level can also be made for Jak II or Jak and Daxter, with less of it in the game
([Save and export](#save-and-export-only-when-the-user-asks)). Each notion is explained where it
first appears; the editor's own interface is in the [user guide](user-guide.md).

## 6. What you need to know about a level

### Coordinates

- Positions are in **meters**, `[x, y, z]`, and **Y is up**. A Jak 3 level is a few hundred meters
  across. Jak is a little under 2 m tall: look from 1.6 m above the ground to see what the player
  sees.
- All the game's levels share **one world**, and each level sits where the game puts it. The slums
  of Haven City (`ctysluma`), for example, span about x = 730 to 1190 and z = -100 to 410. Two
  levels that touch in the game touch in the editor too. A new level (`new_level`) starts empty,
  around `[0, 0, 0]`.
- Angles are in degrees. `yaw_deg` turns around the vertical axis.

Example: to put a crate on the ground under the point `[120, 50, 900]`, either `raycast` from there
straight down to find the ground, or `place` the crate with `on_ground: true`, which drops it onto
the first surface below the position.

### The document

What the editor has open is the **document**. It holds one level of the game (`open_level`),
maybe with other levels added next to it (`add_level`), a new empty level (`new_level`), or a
project saved before (`open_project`). It is
made of **elements** (also called nodes), each with an **id** (a number):

| Kind | What it is | Example |
|---|---|---|
| `render` | a piece of **decor**: something drawn, that does nothing by itself | a wall, a pipe, a roof, a lamp post |
| `actor` | an **object** of the game: its code makes it do something | a door, a crate, an elevator, a steam vent |
| `group` | an element that holds others | a whole level added, a prototype of decor and its copies |
| `navmesh` | where the game's creatures walk | |

The **ground** of a level is **locked**: clicks and searches skip it, so that you work on what
stands on it. `find_nodes` with `include_locked` finds it.

**Crates and precursor orbs** (and a Jak 1 prop set to `break`) are never drawn, in the view or in
`capture_view`'s pictures, and `raycast` goes through them. They are still in the document:
`find_nodes` finds them, and the export writes them.

The document is made for **one game**, `get_status`'s `document.game` (`jak3`, `jak2` or `jak1`):
the one the user chose when the editor started, or in its **Game** menu. A level opened or made
new is for that game; no tool changes it, and `export_level` follows it.

### Prefabs, groups and assemblies

- A **prefab** is a set of elements saved together, to be placed again anywhere: a house, a market
  stall, a fountain. The user's prefabs are in `library/prefabricated/`. The **game's prefabs**
  (`game_prefabs`) are the game's own structures of Jak 3 and Jak II rebuilt in Blender, solid,
  each with its game, level and type (house, building, structure, machine, furniture, nature,
  misc). The **custom prefabs** (`custom_prefabs`) are new prefabs in the style of a zone, named
  after it (`prefab-j3-ctyind-...`, zone `j3-ctyind`). `list_prefabs` lists the three, and `place`
  with `kind: "prefab"` and a name puts one in.
- A building of the game can be placed as a **variant** of itself. With `variant` 1, 2, 3... its
  structure stays as the game made it, but some of its stains, vines, signs, lamps and awnings are
  left out or moved, and its roof plates turn. Each number gives a different one; `0` (the
  default) is the building as it is. `mirror: true` swaps its left and right.
- A placed prefab becomes a **group**: its elements stay together (`list_groups`, `select` with
  `group`). You can make groups of your own with `group`. When a tool answers with an element that
  belongs to a group, the answer has a `group` field.
- An **assembly** is a structure the editor finds by itself: elements that touch each other, the
  ground left out (`list_assemblies`). A house of the game with its facades, roof and windows is an
  assembly. Assemblies are the way to take a whole building out of a level.

### Light, hour and weather

The game lights its levels with colors stored at every corner of their triangles. Each corner has
8 colors, the game's *palettes*: one for the ambient light, four for the sun coming from four
directions, three for the level's own lamps. The game mixes them according to the hour and the
weather. What you place **takes the light of the level around it** by itself
([user guide](user-guide.md#the-light-of-what-you-place)), and a new level is lit as Haven City is,
its lamps on at night. The **game rendering** draws the level with the game's own renderer, as it
will look in the game. Set its hour and weather with `set_view`, then look with `capture_view`.
`set_level` gives the level a haze in the game (`haze` 0 to 1: its fog nearer and never thin, 0.6
to 0.8 for a smoggy slum), which the export writes.

## 7. The four rules

The server gives you these rules in short when it starts (its `instructions`). Here they are in
full.

### Rule 1: prefabs hold structures, not crumbs

A prefab is **a structure**: a building, a bridge, a fountain. Small loose pieces (bolts, debris,
stains, papers, tiny props) clutter it and look careless once it is placed elsewhere. So
`create_prefab` leaves out every element smaller than **0.5 m** across (its `min_size`) and gives
their names in its answer (`left_out`). Keep that default. Give a smaller `min_size` only for a
prefab of small things (a shelf of bottles), and check what was left out. The game's objects
(actors: a door, a crate) are always kept, whatever their size.

```text
create_prefab {"ids": [512, 513, 514], "name": "slums-house-corner"}
  -> {"name": "slums-house-corner", "left_out": ["city-trash-01.mb-3", "city-bolt-02.mb-7"]}
```

### Rule 2: facades are not buildings

The game's buildings are made to be seen **from where the player can go**. Many of them are only
**a front** (a *facade*): a wall full of windows, signs and pipes, with nothing behind it, or a few
panels open at the back. In the game this never shows, because the player can never get behind.
In a new level where the player can walk around it, the same facade shows **its back**: empty
space, the inside of its panels, pieces floating. This is the most common mistake in a level built
from the game's pieces.

| From the street: what it was made for | From behind: what the player must never see |
|---|---|
| ![front](captures/mcp/facade-front.png) | ![back](captures/mcp/facade-back.png) |

So when a building comes from the game (a prefab of the game, an assembly, decor parts), decide
**where the player will see it from** before you place it:

- Put it where **only its front can be seen**: against a wall or a cliff, at the edge of the level,
  between other buildings, or back to back with another facade.
- **Never put it in the middle of a place the player can walk around.**
- Look at it from behind and beside, from every place the player can reach
  ([rule 3](#rule-3-look-before-you-report)). If its back shows, move it, turn it, or hide its back
  behind other pieces that touch it (another building, or a `wall` shape placed with `style`).

Example: the shop front of the industrial zone above belongs at the end of a street, its back
against the level's outer wall. A building of Main Town, closed on every side, can stand in the
middle of a square.

### Rule 3: look before you report

Never say a level is done without looking at it. At least:

1. Turn on the game's renderer in a plain light: `set_view` with `game_view: true`, `hour: 12` and
   `weather: "clear"`. Then look at the hour and weather the user wants.
2. `capture_view` from **the player's height**: `set_camera` 1.6 m above the ground, in the
   streets, in front of and behind what you built.
3. `capture_view` from above, to see that nothing floats, nothing overlaps and nothing is missing.
4. Tell the user what you see, problems included.

### Rule 4: build like the level

A structure must look like it belongs to its level: its materials, colors, kind of windows and
wear. Never a bare flat wall of one texture. Take the first of these ways that fits:

1. **A building the level has**: `place` its prefab with a `variant` (1, 2, 3...), and `mirror`
   some copies, so that no two look alike.
2. **A house, a wall, a floor**: `build_house` or `build_structure` makes it whole and solid from
   the level's own pieces. The game's facades are flat behind, so prefer these wherever the player
   could get behind. Resize them with `set_structure`, never with a scale in `transform_nodes`,
   which would stretch them ([Walls and floors that grow](#walls-and-floors-that-grow)).
3. **Any other structure** (a tower, a gate, a ceiling): `building_kit` gives the level's parts
   and textures. Make the masses as shapes in the level's style, with **relief** (a plinth, bands
   between the floors, pillars a little out of the wall, overhangs under the roof), then put the
   level's parts on them ([the recipe](#build-any-structure-from-a-levels-kit)).
4. **What the level has no piece for**: model it in Blender ([the add-on](blender-addon.md)).

**Mind the scale.** The game's buildings are large: a floor is about as high as two of the level's
windows (11 m in the slums). Take sizes from the kit, never from real-life houses.

## 8. Recipes

Each recipe answers a request in plain words, given at its top or in
[Your first requests](#3-your-first-requests), with the calls in order. Answers (after `->`) are
shortened.

### Look at a level before changing it

*"Open the slums and show me the spot where we will build."*

```text
get_status                                   -> what is open, the camera, the selection
open_level {"name": "ctysluma", "actors": true}
get_level_info {"name": "ctysluma"}          -> its neighbors, its continue points (where the game
                                                starts the player: good places to look from)
find_nodes {"near": [1142, 12, 198], "radius": 25}
raycast {"origin": [1142, 60, 198], "direction": [0, -1, 0]}   -> the ground: its height
set_camera {"position": [1124, 12.6, 229], "look_at": [1142, 12, 198]}
capture_view {"game_hour": 12}
```

### Build a small street from prefabs

*"Build a street of Jak II's Main Town, with a fountain and two trees."*

This run made the first picture of this page. The buildings are the user's own prefabs, made with
`create_prefab` from Jak II's Main Town (`main-town-building-a`, `-c`, `-d`); any prefab from
`list_prefabs` works. They are closed on every side, so the player may walk around them (rule 2).

```text
new_level
place {"kind": "shape", "name": "ground", "style": "ctysluma", "position": [0, 0, 0],
       "size": [160, 0.5, 120], "bumps": 0}                  -> the pavement, 0.5 m thick, flat
                                                                (bumps: how much a ground goes up and down)
list_prefabs                                                 -> the user's and the game's
place {"kind": "prefab", "name": "main-town-building-a", "position": [-45, 0.5, -20], "on_ground": true}
place {"kind": "prefab", "name": "main-town-building-c", "position": [-3, 0.5, -20], "on_ground": true}
place {"kind": "prefab", "name": "main-town-building-d", "position": [39, 0.5, -20], "on_ground": true}
list_groups                                                  -> {"groups": [{"group": 1, "name":
                                                                "main-town-building-a", "prefab": true,
                                                                "ids": [12, 13, ...]}, ...]}
place {"kind": "prefab", "name": "small-fountain", "position": [0, 0.5, 18], "on_ground": true}
place {"kind": "prefab", "name": "haven-tree", "position": [-25, 0.5, 30], "on_ground": true}
place {"kind": "prefab", "name": "haven-tree", "position": [25, 0.5, 30], "on_ground": true}
set_view {"game_view": true, "hour": 16, "weather": "few_clouds"}
set_camera {"position": [8, 2.1, 48], "look_at": [-4, 10, -10]}
capture_view                                                 (rule 3)
```

![The street from above](captures/mcp/street-above.png)

### Take a building out of a level as a prefab

*"Save one of Spargus's houses as a prefab."*

```text
open_level {"name": "wascitya", "actors": false}
list_assemblies {"min_elements": 40}          -> whole structures, the largest first:
                                                 {"assemblies": [{"ids": [4210, 4211, ..., 4302],
                                                  "box": [[2391, 18, -120], [2428, 41, -84]], ...}, ...]}
select {"assembly": 4210}                     -> shows it to the user
set_camera {"frame": [4210], "yaw_deg": 30, "pitch_deg": -25}
capture_view                                  -> check it is the whole house, nothing else
create_prefab {"ids": [4210, 4211, ..., 4302], "name": "spargus-house"}
                                              -> {"name": "spargus-house", "left_out": [...]}
```

### Set the mood

*"Show it to me at sunset, then at night, then in a storm."*

```text
set_view {"game_view": true, "hour": 18.5, "weather": "few_clouds"}   -> a sunset
set_view {"hour": 22, "weather": "clear"}                              -> night, lamps on, stars
set_view {"hour": 15, "weather": "storm_rain"}                         -> rain and lightning
capture_view
```

The weather sets the sun's light, the ambient light, the fog and the sky of the game rendering.
`weather` takes one of the game's: `clear`, `few_clouds` (the game's start), `haze`, `smog`,
`overcast`, `overcast_fog`, `rain`, `storm`, `storm_rain`, `storm_fog`. Or give the two numbers the
game itself uses: `cloud` (0 a clear sky, 0.5 overcast, 1 a storm) and `fog` (0 hazy, 0.5 clear,
1 rainy under clouds, smoggy under a clear sky). `rain` (0 to 1) draws rain falling, apart from
them. `level_lights` turns the level's lamps on or off at night.

### Make an object do something

```text
find_nodes {"etype": "com-airlock-outer"}   -> a door: its id
find_nodes {"etype": "crate"}               -> a crate: its name
set_actor {"id": 655, "behavior": {"open": "when", "when": {"when": "gone", "arg": "crate-163"}, "distance": 10}}
```

Once crate-163 is broken, the door opens when Jak comes within 10 m. The export writes this as the
level's own code.

`set_actor`'s `params` also take `vis-dist` for any object (game units): the game removes an object
farther than that from the camera, measured from where it stands at first; an elevator riding a
long shaft needs more than its default.

Decor does things too, with `set_decor`: its collision (none, invisible, a ground material, deadly),
a bounce or a launch that throws Jak, and for a prop of a level of Jak 1 (a windmill, a sail, a
crate), a `motion` (it turns, swings or plays its animation) or a `break` (Jak breaks it as a
crate, with what it holds).

```text
set_decor {"ids": [902], "motion": {"axis": "y", "turn": 30}}
set_decor {"ids": [905], "break": {"strength": "wood", "contents": "orbs", "count": 3}}
```

### Draw natural ground

*"Make desert hills, with a dry riverbed and a flat spot for a camp."*

```text
terrain {"mode": "generate", "position": [0, 0, 0], "area": [96, 96], "hills": 14, "style": "desertb"}
  -> {"id": 88}
terrain {"id": 88, "mode": "dig", "position": [-40, 0, -10], "to": [40, 0, 15], "size": 10, "amount": 3}
terrain {"id": 88, "mode": "flatten", "position": [20, 6, -25], "size": 22, "height": 6}
```

The first call makes the hills and answers the terrain's `id`. Later calls with that `id` change
it: `dig` a ditch from `position` to `to`, `flatten` a spot to a `height`.

A ground is one texture of a level's ground, never a mix of them: the port has three, three
grounds. `floor_texture` picks one by its texture's name (the `style` level's floor by default),
`wall_texture` the texture of the slopes, walls and edges. `generate` makes hills of that ground
alone. Its details (rocks, pebbles, a road's damage, craters) are prefabs placed on it with `place`:
the custom prefabs named after their place, such as `prefab-jak3-old-slums-pebbles` or
`prefab-jak3-port-crater` (`list_prefabs`). Over the level's own ground, the hills follow it (its
surface, not the dirt decals and grass on it) and take its light; elsewhere the ground is lit like
the level's open ground.

### Build a house like a level's

```text
build_house {"level": "ctysluma", "position": [1142, 12, 198], "yaw_deg": 0,
             "floors": 2, "wear": 0.5}
  -> {"group": "house-ctysluma", "elements": 88, "size": [28.4, 26, 19.8],
      "parts": {"window": "city-slum-window-01.mb", "door": "city-slum-door-01.mb",
                "roof": "city-slum-roof-metalplates-damaged-02.mb", "pipe": "...", "wear": "12"}}
set_camera {"position": [1124, 12.6, 229], "look_at": [1142, 20, 198]}
capture_view {"game_hour": 11}
```

The house stands on the highest ground under it, its foundation going down where the ground is
lower. Its door faces `yaw_deg` (0 is +z). `roof` is `auto` (the level's: flat in Spargus, sloped
elsewhere), `gable`, `hip` or `flat`; `width` and `depth` are in meters; another `seed` gives other
windows and wear. A level without windows or doors of its own (the industrial zone) borrows Haven
City's.

![The same call in three levels: Spargus, the slums, Haven City](captures/building/houses.png)

### Walls and floors that grow

```text
build_structure {"kind": "wall", "level": "ctyinda", "position": [0, 0, -20], "size": [36, 0, 0]}
  -> {"group": "wall-ctyinda", "elements": 53, "size": [...],
      "parts": {"column": "city-ind-joint-BOT-01.mb", "relief": "...", "pipe": "...", "wear": "8"},
      "ids": [412, ...]}
set_structure {"id": 412, "length": 60, "height": 22}   -> built again: more bays, two floors
build_structure {"kind": "floor", "level": "ctysluma", "position": [0, 0, 10], "size": [32, 0, 24]}
```

A wall runs along x before its turn (`yaw_deg`), its front towards +z. It is solid: the level's
texture covers both faces and its top. Its bays and their details come from their number, so a
longer wall keeps the bays it had and gets new ones. A `0` in `size` takes the level's own measure
(rule 4), and `windows: true` puts the level's windows in some bays. `create_prefab_set
{"level": "wascitya"}` saves nine of these structures as the user's prefabs (only when the user
asks for prefabs); once placed, they still grow.

### Ramparts of a zone's kit

```text
build_structure {"kind": "rampart", "kit": "j3-ctyind", "position": [0, 0, 0],
                 "size": [148, 0, 0], "gates": [2], "towers": [0, 4]}
  -> {"group": "rampart-j3-ctyind", ...}
set_structure {"id": <one of its ids>, "length": 222}   -> six bays, its gate and towers kept
set_structure {"id": <one of its ids>, "depth": 111}    -> an enclosure
set_structure {"id": <one of its ids>, "gates": [2, 9], "towers": [0, 6, 9, 15]}
```

A rampart is made of the custom prefabs `prefab-<kit>-kit-corner`, `-wall`, `-gate` and `-tower`
(`list_prefabs`; a wrong `kit` answers with the kits there are). The kits are `j1-village1`,
`j2-ctygen`, `j3-ctyind`, `j3-ctyind-catwalk`, `j3-ctyport` and `j3-ctywide`; a kit's module (37 m
for `j3-ctyind`: a corner every 37 m) is in its wall prefab's description. It runs along x before its
turn, centered on `position`; with a depth in `size` it goes round an enclosure; with a `path` it
follows the corners given, in meters from `position`, whole modules apart
(`"path": [[0, 0], [74, 0], [74, 74]]`: an L), and ending on its first corner closes it. Its length
and depth are rounded to whole modules (the kit's corner and wall). `gates` are the bays that are
gates and `towers` the corners that are watchtowers, counted from the first: along a straight
rampart or a path, or round the enclosure from its front left (front, right side, back, left side).
`set_structure` takes the whole lists again. The kit's `-kit-floor` and `-kit-ceiling` tiles (their
top at their origin, the tile size their module's first number) and `-kit-stairs` (their foot at
their origin, one wall's height up along +z), when it has them, are placed with `place`. A kit's
gate may come with objects of the game, placed with it in the rampart's group: `j3-ctywide`'s is
Jak II's airlock through the rampart, with its four doors. Where a `j3-ctyport` rampart turns, its
corner stands on the turn's bisector.

### Stairs that grow

```text
build_structure {"kind": "stairs", "level": "ctyslumc", "piece": "ctyslumc-road-stair",
                 "position": [0, 0, 20], "yaw_deg": 90, "size": [22, 6, 0]}
  -> {"group": "stairs-ctyslumc-road-stair", "elements": 11, ...}
set_structure {"id": <one of its ids>, "height": 12}   -> eight flights up, from the same foot
build_structure {"kind": "stairs", "kit": "j3-ctyind", "position": [0, 0, 0], "size": [0, 28, 0]}
```

Stairs are flights of the game's stairs (`level` and `piece`: `ctyslumc-road-stair`,
`ctyslumc-road-stair2` of `ctyslumb`, `wascity-stadium-entrance-steps-01` of `wascitya`,
`wstd-stands-stairs-a` of `wasstada`, `tpl-entry-stair-step` of `templea`) or of a kit's stairs
(`kit`). Each flight is repeated up its slope to `size`'s height and side by side to its width, a
little larger or smaller to fit, with a block of its stone under each flight but the first.
`position` is the middle of their footprint; they go up along +z turned by `yaw_deg`.
`set_structure` makes them again from their foot. For stairs of a given shape, `place` the custom
prefabs `prefab-<zone>-stairs-<shape>`, shape `straight`, `l-turn`, `u-turn`, `spiral`, `fan`,
`imperial` or `pyramid` (zones `j3-ctyind`, `j3-ctyport`, `j3-ctyslum`, `j3-ctysluma`,
`j3-wascity`).

![Walls and floors of four levels: the industrial zone, the slums, Spargus, Haven City](captures/building/walls.png)

### Build any structure from a level's kit

*"Build a wall of the slums with a window, a plinth and some wear."*

`building_kit` answers the level's parts by role (window, door, pipe, wear, roof...), each with its
size once it faces +z and the `rotation_deg` that turns it so. The masses are shapes: `style` names
the level, `surface` the look (`building`, `roof`, `trim` for frames and bands, `wall` and `floor`
for the level's own). This wall faces +z; for one turned by a yaw, turn every position around it
and add the yaw to each part's `rotation_deg` y.

```text
building_kit {"level": "ctysluma"}
  -> {"kit": {"wall": {"texture": "city-slumwall-06", "tile": 5.93}, "flat_roofs": false,
      "parts": {"window": [{"name": "city-slum-window-01", "size": [3.83, 4.95, 1.0],
                            "rotation_deg": [0, 180, 0]}],
                "wear": [{"name": "city-ind-bullet-hole-01", "size": [2.12, 1.96, 0], ...}], ...}}}
place_many {"items": [
  {"kind": "shape", "name": "wall", "style": "ctysluma", "surface": "building",
   "position": [-8, 0.5, 0], "size": [8, 11, 0.6]},
  {"kind": "shape", "name": "window", "style": "ctysluma", "surface": "building",
   "position": [0, 0.5, 0], "size": [8, 11, 0.6], "opening": [3.5, 4.55]},
  {"kind": "shape", "name": "wall", "style": "ctysluma", "surface": "building",
   "position": [8, 0.5, 0], "size": [8, 11, 0.6]},
  {"kind": "shape", "name": "box", "style": "ctysluma", "surface": "trim",
   "position": [0, 0.5, 0], "size": [25, 0.8, 1.2]},                       <- the plinth
  {"kind": "shape", "name": "box", "style": "ctysluma", "surface": "trim",
   "position": [0, 11, 0], "size": [25, 0.5, 1.4]},                        <- the band under the roof
  {"kind": "decor", "level": "ctysluma", "name": "city-slum-window-01",
   "position": [0, 3.5, 0.15], "rotation_deg": [0, 180, 0]},               <- in its opening
  {"kind": "decor", "level": "ctysluma", "name": "city-ind-bullet-hole-01",
   "position": [-8, 3.5, 0.32], "rotation_deg": [0, 0, 0]}]}               <- on the wall's face
```

- A window shape's opening sits in the middle of its height: the window part goes
  `(height - window height) / 2` above the wall's base, the opening about 0.92 of its size (its
  frame covers the edges).
- A part whose `rotation_deg` is a yaw alone (all but some pipes) has its `position` at the middle
  of its bottom. Decals (depth 0 in `size`) go 2 cm in front of the wall's face.
- A part a little larger than the room for it: `scale` it down evenly, never one way only.

### Make it playable

```text
place {"kind": "gameplay", "name": "start", "position": [0, 1, 0], "yaw_deg": 90}
place {"kind": "gameplay", "name": "checkpoint", "position": [16, 3, 0]}
place {"kind": "gameplay", "name": "death_zone", "position": [16, -12, 0], "size": [60, 1, 30]}
place {"kind": "gameplay", "name": "zone", "position": [0, 0, 0], "size": [24, 10, 24]}   -> {"nodes": [{"id": 81}]}
zone_choices {"filter": "jump"}
set_zone {"id": 81, "voice": "DSbop002", "music": "city1", "camera_distance": 20}
place {"kind": "gameplay", "name": "water", "position": [32, -3, 0], "size": [16, 4, 16]}
place {"kind": "gameplay", "name": "water", "position": [0, 2.6, 0], "size": [19.6, 0.8, 19.6], "shape": "cylinder"}
set_zone {"id": 83, "water": "wade", "look": "city"}
```

At the export, the start and the checkpoints become the level's continue points, the places where
the game starts Jak. A level has one start; placing a second one moves it. A death zone becomes an
invisible box: Jak falls to his death in it and comes back at his last checkpoint. Put one below
every edge he can fall from. A `creature` (its type in `creature`: `grunt`, `kg-grunt`, `flitter`
or `roboguard`) needs a nav mesh under it (`generate_navmesh`), or the export leaves it out.

A `zone` changes the game while Jak is in it, as `set_zone` says: a voice line of the game with its
hint when he walks in (not when he starts in it), an ambient loop, a music, the follow camera's
distance and height while he is inside, a task node closed when he enters. A `water` zone is a zone
Jak wades and swims in up to its top; the game draws its surface in a `look` of the game's water
(city, sewer, oasis, palace, forest, ruins, nest: the level's by default), or `ocean`: Haven's sea,
drawn by the game's ocean. `shape: "cylinder"` makes a zone round, for a fountain's basin. The names
are the game's: `zone_choices`. An ambient loop's sound bank is loaded where Jak starts, three banks
a level. Jak 1's and Jak II's musics and ambient loops play too (`jak1-<name>`, `jak2-<name>` in
`zone_choices`): the export puts them in the level's own sound bank, and its README says to copy it
into the game's `out/jak3/iso/`.

`loads` (level names separated by spaces) makes the game load and show those levels when Jak walks
in: `set_zone {"id": 84, "loads": "ctywide-ff mydist"}` beyond an airlock to a district of yours,
`"ctywide-ff ctysluma ctyindb"` inside the wall to bring the city back. The levels the game holds
already stay, but the `unloads`, as many as it holds, let go to make room:
`set_zone {"id": 84, "loads": "mydist", "unloads": "ctysluma ctyindb"}` in the airlock.
`description` keeps a few words saying what a zone is for (shown by its name in the editor, never
read by the game): give every zone one,
`set_zone {"id": 84, "description": "Loads the district beyond the airlock"}`.

### Routes of moving objects

```text
place {"kind": "object", "name": "plat", "position": [8, 2.5, 6]}       -> {"nodes": [{"id": 77}]}
set_route {"id": 77, "points": [[8, 2.5, 6], [16, 4, 6], [24, 5, 6]]}
  -> {"tag": "path", "points": [[8, 2.5, 6], [16, 4, 6], [24, 5, 6]]}
```

In the game, a platform or an elevator (an object whose type has a path) goes along its route and
back. Its own place comes first. Moved later, it takes its route with it; `points: []` removes it.

### Repeat and arrange

```text
place {"kind": "decor", "level": "ctygenb", "name": "city-street-lamp-overhead-01",
       "position": [0, 0.5, 0]}                       -> {"nodes": [{"id": 412, ...}]}
repeat {"ids": [412], "mode": "row", "count": 7, "axis": "x", "spacing": 8}
                                                      -> {"copies": 7, "ids": [...]}
arrange {"ids": [412, ...], "how": "ground"}          -> each on the ground under it
```

`repeat` `circle` puts the copies around a circle of `radius` the elements are on; `scatter` puts
them at random within `radius` on the ground, each turned and sized a little differently (`vary`).

### Save and export (only when the user asks)

```text
save_project {"name": "main-town-street"}     -> library/projects/main-town-street/
export_level {"name": "mtstreet", "nickname": "mts"}
                                              -> library/exports/main-town-street/: the folder takes
                                                 the project's name, the level in the game "mtstreet";
                                                 its README.md says how to add it to the game
```

`export_level` also takes `memory` (`small-edge` for a level loaded beside the city's districts),
`ocean` (`"city"`: the game draws Haven's sea wherever the level shows) and `collision_heights`
(`[-3, 44.5]`: the game's collision kept between those heights). The last two stay with the document
and the try in the game uses them. `replaces` (`replace_level`'s by default) writes the document's
own level alone, to load in place of that level of the game; `collision: "decor"` makes all the
collision from the decor instead of the levels' own. The answer's `notes` say what was changed or
left out.

The export is for the game the level is made for (`get_status`'s `document.game`, the user's
choice: [the user guide](user-guide.md#the-game-of-a-level)): a level for Jak II or Jak and Daxter
gets its decor, its collision, its start and its checkpoints (as continue points only); its objects,
zones, nav meshes, bouncing and launching decor and moving props are left out or kept as plain
decor, each with a note.

### Build what a picture shows

*"Here is a picture of a street of Jak II's slums: make it in Jak 3's."* The assistant follows the
skill `skill-image-to-building`; this run made the picture below:

```text
reference_image {"path": "C:/Users/you/Pictures/street.png"}
  -> the picture and its main colors
list_prefabs
  -> the slums' buildings: "Slum building (two floors)", "Slum building (corner)", "Small slum house"...
new_level, then place a ground in the slums' style
place_many {"items": [
  {"kind": "prefab", "name": "Slum building (two floors)", "position": [22, 0, -48], "yaw_deg": -59, "variant": 2},
  {"kind": "prefab", "name": "Slum building (corner)", "position": [70, 0, -62], "yaw_deg": -75, "variant": 3, "mirror": true},
  {"kind": "prefab", "name": "Small slum house", "position": [-26, 0, -42], "yaw_deg": 10, "variant": 4}]}
set_camera {"position": [-4, 3.2, 7.4], "look_at": [4, 4.5, -5]}   <- the picture's viewpoint
capture_view                                                        <- compared with the picture
transform_nodes ...                                                  <- the corner building turned to face the street
```

![The picture (top) and the street made from it in a new level (bottom), from the same viewpoint](captures/mcp/picture-rebuilt.png)

The first view showed the corner building from behind and the small house too close; turning the
one and moving the other fixed it. One difference remains: the ground of Jak 3's slums is greyer
than Jak II's sand, because only the level's own textures are used.

- Choose the level by what the picture shows (its architecture) and by the user's words. Colors
  alone tell levels apart badly.
- Take sizes from the level, never from the picture: a building of the game keeps its own size.
- Give each copy its own `variant` ([rule 4](#rule-4-build-like-the-level)), and look from above
  for overlaps ([rule 3](#rule-3-look-before-you-report)) before you compare with the picture.

## 9. Every tool

Your client receives the full description of every argument from `tools/list`.

| Tool | What it does |
|---|---|
| **Status and levels** | |
| `get_status` | the library, the document (its levels, its game, bounds, unsaved changes), the story view, the camera, the selection, the view (game rendering, hour, weather) |
| `list_levels` | the levels that can be opened (`filter`, `near`: a level's neighbors, `game: "jak2"` or `"jak1"`: Jak II's, Jak 1's) |
| `open_level`, `new_level` | open a level (`actors: false`: its decor alone; `game: "jak2"` or `"jak1"`: a level of Jak II or Jak 1, its decor made Jak 3's) or start an empty one; both refuse unsaved changes unless `discard_changes` |
| `add_level`, `remove_level`, `merge_level` | add a level next to the one open, at its place in the world (`reference`: washed in blue, never exported; `game`: one of Jak II or Jak 1, its decor alone); take it out; make it part of the document's own level |
| `get_level_info` | a level's neighbors, continue points, role and bounds |
| `replace_level` | make the document a replacement of a level of the game (the original shown in blue, aligned, turned) |
| `set_story` | show the levels at a point of the story |
| **Finding things** | |
| `find_nodes` | elements by name, type (`etype`), kind, near a point, in a box, in a group; their id, position, size, box, group |
| `get_node` | everything about one element (an actor's data and what it can do) |
| `raycast` | the first surface along a ray: the ground under a point, a wall in front |
| `list_assemblies` | the whole structures of the decor (a house, a bridge) |
| `list_groups` | the groups: the prefabs placed and the groups made, with their elements and box |
| **Choosing what to place** | |
| `list_prefabs` | the user's prefabs (`library/prefabricated/`), the game's (`game_prefabs`) and the custom ones (`custom_prefabs`, `prefab-<zone>-...`) |
| `list_catalog` | the objects of the game: `group` `objects` (props, doors, water), `effects` (smoke, fire, lights, sparks, water: `effect_kind`), `interactive` (crates, platforms, buttons) |
| `list_models`, `list_decor` | the game's models and the user's own (those answer `from: "my-models"`), placed as decor; the decor parts of the levels (`game: "jak2"`: Jak II's, for both) |
| `list_textures` | textures for `set_material` |
| **Building** | |
| `place`, `place_many` | put a `prefab` (a building of the game as a `variant` of it, `mirror`ed), an `object`, a `model` (or a `.glb` made in Blender, `path`: imported into My models first), a `decor` part, a new `shape` (box, floor, wall, doorway, window, pillar, ramp, stairs, roof, roof-hip, cylinder, ground; `style` and `surface`: a level's look) or a `gameplay` element (`start`, `checkpoint`, `creature`, `death_zone`, `zone`, `water`) at a position, turned, scaled, `on_ground`; `place_many` up to 2,000 at once, one undo |
| `build_house` | a whole house in the style of a level, from its own pieces (rule 4) |
| `build_structure`, `set_structure` | a solid wall, floor or house of a level's pieces, a rampart of a kit, stairs of the game's flights; built again at another size or look (more pieces, not stretched) |
| `create_prefab_set` | nine structures of a level saved as the user's prefabs, still growing once placed |
| `set_route` | the route a moving platform or an elevator goes along |
| `building_kit` | a level's building parts by role, their size and turn, its buildings' textures (a level of Jak II: `jak2/<level>`) |
| `reference_image` | a picture the user gives (`path`), shown to the assistant with its main colors (`colors`: how many, 6 by default) |
| `transform_nodes`, `duplicate_nodes`, `delete_nodes` | move, turn, scale; copy; delete |
| `arrange`, `repeat` | put elements in order (`ground`, `height`, `line`, `face`); copies in a `row`, a `circle` or `scatter`ed |
| `set_shape`, `set_material` | a shape's size, bends, corners; a texture for elements |
| `terrain` | natural ground: paint, erase, raise, dig, smooth, flatten, walls, generated hills, of one of a level's grounds (`floor_texture`) |
| `group`, `ungroup` | name a group of elements, or undo one |
| `create_prefab` | save elements as a prefab (`min_size`: [rule 1](#rule-1-prefabs-hold-structures-not-crumbs)) |
| `match_lighting` | bring a structure of Jak II to the brightness of the level, or scale its light by a `factor` |
| `set_actor` | what an object does (doors, bouncers, elevators, crates, presence) and its parameters |
| `set_decor` | what the game does with decor: collision, ground material, bounce, launch; a Jak 1 prop's `motion` and `break` |
| `set_level` | the level's haze in the game (0..1: its fog nearer, never thin) |
| `set_zone`, `zone_choices` | what a zone does while Jak is in it: water and its look, a voice line, an ambient loop, a music (Jak 1's and Jak II's too), the camera, a task closed, the levels it loads and unloads, a few words saying what it is for; `zone_choices`: the names they can take |
| `restore_effects` | put back the level's particle effects |
| `set_visibility`, `select` | hide or show; show elements, a level, an assembly or a group to the user |
| **Checking** | |
| `set_camera` | look from a position at a point, or frame elements |
| `set_view` | the game rendering, the hour, the weather, the rain, the lightning, the lamps, the effects |
| `capture_view` | a picture of the view (`game_hour`: the game rendering at that hour; `only`: some elements alone) |
| **Saving and exporting** | |
| `save_project`, `open_project` | save the document in `library/projects/<name>/`, open one |
| `export_level` | write the level for OpenGOAL's level builder of the document's game (`library/exports/<project>/`) |
| `generate_navmesh`, `export_navmesh` | where the game's creatures walk |
| `undo`, `redo` | take back, do again |

## 10. When something goes wrong

| Problem | What to do |
|---|---|
| `cannot find the editor's program` or `the editor did not start` | The editor is not built, is not next to the server, or its library is missing. Build both, then start the editor once by hand. |
| A call waits for a long time | Opening a level, or listing the decor or the prefabs for the first time, makes the editor read the levels (seconds to a minute). The call answers when it is done. |
| `no document` | Call `open_level` or `new_level` first. |
| `the document has unsaved changes` | `open_level`, `new_level` and `open_project` keep the user's work. Ask the user: `save_project` first, or call again with `discard_changes: true`. |
| `Jak II was not extracted` (or `Jak 1`) | The levels of that game come from its disc: the user extracts it first ([user guide](user-guide.md#extract-your-game)). |
| An element's id is not found | Ids change when elements are deleted and the deletion undone. Find them again with `find_nodes` or `list_groups`. |
| A tool of this page is missing | The editor is older than this page. Build it again, then restart your client. |
| A building shows its back | Move it, turn it, or hide its back ([rule 2](#rule-2-facades-are-not-buildings)). |
| A piece is too dark or too bright | It took the light of the level around it. For a structure of Jak II, use `match_lighting`; its `factor` scales the light of any piece (1.5: half as bright again). |
