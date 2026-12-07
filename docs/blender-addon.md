# The Blender add-ons: Jak 1, Jak II and Jak 3 Object Helper

This page presents the three Blender add-ons that make objects for Jak Level Editor: **Jak 1 Object
Helper**, **Jak II Object Helper** and **Jak 3 Object Helper**. It explains what they are for, how to
install them, each of their tools with an example, the prefab check, the collision and the export.
One worked example runs from Blender to the game: a wooden footbridge for Haven's slums, made with
the Jak 3 add-on and walked on in the game.

![The Jak 3 tab next to the footbridge it made](captures/blender/overview.png)

## What they are for

Jak Level Editor places what the game already has: its decor, its buildings, its objects. Most of
the time that is all a level needs. Sometimes it calls for something the game never made: a wall the
player walks around, stairs, a footbridge between two roofs, a market stall. The editor does not
model: Blender does, with the add-on of your game.

**Blender shapes what the game lacks; the editor places it.** The two share your library and
nothing else:

| You want to... | Use | Why |
|---|---|---|
| open a level, place the game's buildings, objects and decor | the editor | it has the levels open, with their light and collision |
| make a street look varied: the same building, different each time | the editor (**Another variant** while placing a prefab, [user guide](user-guide.md#7-prefabs)) | it varies the game's own buildings as the game does |
| paint a level's ground, raise, dig, smooth or flatten it | the editor's **Terrain** tab ([user guide](user-guide.md#painting-a-levels-ground-the-terrain-tab)) | the ground takes the level's relief and light |
| stairs in a zone's style | the editor: the custom prefabs `prefab-<zone>-stairs-<shape>` (**Prefabs > Custom**) | they are ready to place |
| a shape the game has no piece for, fitted to its place, with its collision | an add-on, in Blender | modeling, UV mapping, collision models |
| light, gameplay, nav meshes, trying it in the game, exporting the level | the editor | the add-ons know nothing of these |

An add-on makes Blender speak its game's language:

- it lists **every texture** of the levels you extracted and lays each one as the game does: how
  many meters one repeat covers, which way up, or once on a face;
- it adds **parts at the game's sizes** and the **level's own pieces**, and arranges them: on the
  floor, along a curve;
- it makes the **collision** Jak walks on, with the game's surfaces and events;
- it **checks the prefab** for what would break or look wrong in the game;
- it **exports a prefab** into your library, ready to place in the editor.

## Install

You need:

- Blender 4.2 or later;
- a library with your game extracted by the editor ([Extract your game](user-guide.md#extract-your-game));
- the game's prefabs in that library: the editor builds them from the levels you extracted when it
  opens the library (the **Prefabs** tab shows how far it is);
- the editor's source code: the add-ons are built from
  [`tools/blender/jak_structure_creation_helper/`](../tools/blender/jak_structure_creation_helper/).

Then:

1. Build the packages, from the repository's folder:

   ```sh
   python tools/blender/build_addons.py
   ```

   This writes `jak1_object_helper-1.0.0.zip`, `jak2_object_helper-1.0.0.zip` and
   `jak3_object_helper-1.0.0.zip` into `target/blender-addons/`. Add `--validate` to have Blender
   check them, `--test` to try each one from end to end (below).
2. In Blender, open **Edit > Preferences > Get Extensions**, click the small arrow at the top right,
   choose **Install from Disk...** and pick the zip of your game. Two or three of them can be
   installed side by side: they do not clash.
3. In the 3D view, press **N** to open the sidebar. Each add-on is a tab named after its game:
   **Jak 1**, **Jak II** or **Jak 3**.

The add-on finds your library in the editor's settings; **Library**, at the top of the tab, changes
it. The first time, it asks for two files of measures:

| File | What it holds | How to make it |
|---|---|---|
| `textures-index.json` | every texture of your levels: its levels, role, color and size | **Build the index** (shown while your game is missing from it): it indexes the three games |
| `building-patterns.json` | what each level's buildings are made of: their pieces, their sizes, how their textures repeat | **Measure the level's buildings** (in **Build**, about a minute), or `python tools/game_buildings.py --build --library <your library>` |

When **Build** says `<zone>: its buildings to measure` for a zone measured before, the editor has
rebuilt the game's prefabs since: click **Measure the level's buildings** again.

The game's buildings are measured from the game's prefabs, which the editor builds for the three
games: in the Jak 1 add-on, **Build** offers the buildings and pieces of Sandover, the rock village,
the volcanic crater's village, Sentinel Beach, the jungle, Misty Island and the snowy mountain.

## Three add-ons, one per game

The add-ons share their code; a small profile per game
([`games/`](../tools/blender/jak_structure_creation_helper/games/)) gives what is the game's own:

| | Jak 1 | Jak II | Jak 3 |
|---|---|---|---|
| Textures listed | Jak 1's levels | Jak II's levels | Jak 3's levels |
| Texture names in the prefab | `jak1-<name>` | `jak2-<name>` | as they are |
| A repeat when the game's is unknown | 5 m | 4.5 m | 5.6 m |
| Surfaces in the game | 23 | 29 (adds crmetal, carpet, grmetal, shmetal, hdwood) | 34 (adds squish, mhshroom, forest, mhswamp, dmaker) |
| Events in the game | 7 | 15 (adds slide, lip, shock, hide, rail...) | 20 (adds drag, waterfloor, hang, fry, slime) |
| **Auto** surface reads | pcmetal (Precursor), metal, grass, stone (beach rocks), sand, ice, snow, dirt, straw, wood, stone | pcmetal, metal, stone, wood, grass, dirt, sand, snow, else wood | the same as Jak II |
| Door, window, post, railing of **Build** | Sandover's: door 6.4 × 7.1 m, window 5.1 × 4.2 m, post 0.8 m, railing 2.7 m | Haven's: door 5.7 × 8.1 m with its frame, window 4.55 × 5.65 m, post 1.7 m, railing 2.15 m | the same as Jak II |
| Jak's jumps | 3.5 m, 6 m with a double jump, edges 1.7 m up | the same | the same |

The surfaces and events come from each game's `pat-h.gc`, Jak's jumps from its `*TARGET-bank*`.
The repeat is the median of the measured repeats of the game's wall textures, and the parts' sizes
are measured on the game's own pieces; `python tools/blender/build_addons.py --measure` prints them
again from your texture index. **Auto** reads the texture's name: `city-dirtywood` is wood,
`vil1-haybale` straw, a Precursor texture pcmetal; anything else falls to wood. The
level builder writes collision in Jak 1's layout and converts it for Jak II and Jak 3, so every
add-on offers the 23 surfaces and 7 events Jak 1 has; the others of Jak II and Jak 3 cannot be set
from a prefab.

## The tab at a glance

The game's tab has five panels, used roughly in this order:

| Panel | What you do there |
|---|---|
| **Textures of the game** | find a texture and lay it on what you modeled |
| **UV** | map faces again: at the game's scale, once on a face, or a little at random |
| **Build** | add parts at the game's sizes and the zone's own pieces at the 3D cursor |
| **Arrange** | set parts on the floor, copy them along a curve, lean them a little |
| **Collision and export** | make what Jak walks on, check the prefab, send it to the editor |

Every button's tooltip says what it does. **UV** and **Arrange** start folded.

## Worked example: a footbridge between two buildings of the slums

Two buildings of the slums face each other across a street. We want a wooden footbridge between
them, on the second floor, that Jak can walk on. The game has no such piece: we make it in Blender.

### 1. Measure the gap, in the editor

In a new level, open **Prefabs** and place **Slum building (two floors)**, one of the game's
prefabs, twice, facing each other. Press **V** while placing the second one: it becomes another
variant of the building, so the street does not look copied and pasted.

Their facades are **31 m** apart, and the band between their two floors is **12 m** up. Those two
numbers are all we need from the editor.

### 2. The deck

1. In the **Jak 3** tab, open **Build** and set **Zone** to `ctysluma` (the slums). The palette now
   shows what the slums' buildings wear: `city-slumwall-06` on their walls, `city-dirtywood` for their
   wood, and so on.
2. Put the 3D cursor 12 m up (Z = 12), set **Length** to 31.2 m and **Width/Depth** to 3 m, then
   click **Floor slab**. You get a deck 31.2 m by 3 m and 0.4 m thick, its top at the cursor. The
   extra 0.2 m, 0.1 m at each end, sinks it into the walls, so no gap shows.
3. In **Textures of the game**, type `city-dirtywood` in the search box, select it, and click
   **Apply to the selection**. The wood repeats every 2.56 m, as it does on the game's buildings.

![Textures of the game: the slums' dirty wood found and applied to the deck](captures/blender/textures.png)

### 3. The level's own pieces

**Post**, **Beam** and **Railing** are not new shapes: they are the slums' own pieces, the ones used
most on their buildings. That is what keeps the footbridge looking like the game.

1. **Beams**: set **Length** to 7.8 m and add four beams along each side, under the deck. A piece
   the game uses at 8 m looks wrong stretched to 31 m; four of them, end to end, look right.
2. **Railings**: set **Length** to 2.6 m and add one railing on the deck's edge. Draw a curve along
   that edge (**Add > Curve > Path**, its points moved to the deck's ends, 1.3 m in). Select the
   railing, then the curve, and in **Arrange** set **Spacing** to 2.6 m and click **Copies along the
   curve**: twelve railings end to end. Do the same on the other edge, then delete the curves.
3. **Pillars**: set **Height** to 11.6 m and add two posts, 8 m each side of the deck's middle. In the
   slums, the tall post is a stone pillar. With both selected, click **Set to floor** (**Arrange**):
   they go down until their feet rest on the ground (the grid, here).
4. With the pillars still selected, click **Lean a little**: nothing is perfectly straight in Jak's
   world.
5. Click **Jak's size** and put it on the deck. It is a cylinder of Jak's height (1.6 m), never
   exported, that shows whether the railing is too high. The status bar recalls how high Jak jumps.

![The Build panel: the slums' palette, the parts, the game's pieces of the zone](captures/blender/build.png)

### 4. The collision and the check

Open **Collision and export** and click **Make the collision**. With **Boxes**, each piece of the
game gets one box, and each shape you made one box per block. Here that makes 396 triangles of wood
and 24 of metal (the pillars). The report also tells about how many triangles surround Jak at once:
about 334 here. Keep that under **460**: past that, the game loses track of the ground and Jak falls
through.

**Make the collision** also runs **Check the prefab**: nothing red is left here.

![The collision made, drawn as wire, and the check](captures/blender/collision.png)

### 5. Export it

Type `slum-footbridge` in **Name**, keep **Prefab (ready to place)**, and click **Export**. The add-on
writes `prefabricated/slum-footbridge.glb` into your library, with its collision. Its pivot, the point
the editor places it by, is at the middle of its bottom: the feet of the pillars.

### 6. Place it, in the editor

Back in the editor, open **Prefabs**, **My prefabs**: `slum-footbridge` is there. (The Prefabs panel
reads the folder again when you come back to the editor's window.) Place it in the middle of the
street, on the ground. The pillars stand on the ground and the deck meets the two buildings 12 m up.
The footbridge takes the light of the street around it by itself.

![The footbridge between two variants of the same slums building, from the street](captures/blender/footbridge-street.png)

### 7. Walk on it, in the game

Put **Gameplay > Create a start point** on the deck, then press **F5**
([Try it in the game](user-guide.md#try-it-in-the-game-f5)). Jak appears on the footbridge and stays
there: the collision holds.

![Jak on the footbridge, in the game](captures/blender/jak-on-the-bridge.png)

### 8. Change it

Back in Blender, change what you want, click **Make the collision** again, tick **Replace** and click
**Export**. In the editor, delete the footbridge you placed and place it again: the editor reads the
new one.

## Textures of the game

**Textures of the game** lists every texture of your extracted levels. Narrow the list with:

| Filter | Keeps |
|---|---|
| Role | wood, stone, plaster, metal, pipe, railing, roof, floor, door, window... the textures named for it first |
| Level | that level's textures first, then the levels around it |
| Search | part of the texture's name, or of a game piece that wears it (`chair`, `pipe`) |
| Alpha | opaque, cut out (a railing's gaps) or blended (a stain) |
| Nearest color | the closest to a color you pick, for example on a reference picture |

**Show pictures** shows the first 150 textures. Below the list, you see the selected texture's size,
how many meters one repeat covers, its color, and which game pieces wear it.

| Button | Does |
|---|---|
| **Apply to the selection** | puts the texture on the selected objects (or faces, in Edit Mode), laid as the game lays it: repeated every so many meters, or once on the face for a door or a sign |
| **Add as decal** | a flat picture at the 3D cursor: a stain or a poster, blended or cut out as the game draws it; Jak walks through it |
| **Game scale UV** (tick) | Apply maps the faces at the game's scale; untick it to keep your own UV |
| **Turn 90°** | turns the texture a quarter: wood grain along a post |

Example: a wall and its base, modeled as plain boxes, take the slums' plaster (one repeat every
5.33 m, as on the slums' buildings), then their bricks.

![A plain wall gets the slums' plaster, then its base the slums' bricks](gifs/blender-texture.gif)

## UV

**UV** maps faces again, on the selected parts, or on the selected faces in Edit Mode. The three
tools follow the UV tools of Theory-box's
[Jak 1 Level Builder Tool](https://github.com/Theory-box/Jak-1-Level-Builder-Tool), adapted to the
game's textures.

| Button | Does | When |
|---|---|---|
| **Cube project** | each face along its nearest axis, walls upright and never mirrored, one repeat every **Texture size** meters; at 0, as the game lays each face's texture (its own repeat, or once on the face); the faces of a wall line up across its parts | after scaling or editing a part |
| **Fit faces** | the whole image once on each face, upright: a quad's corners on the image's corners | a door, a window, a sign, a crate's side |
| **Randomize UV** | each UV point moved at random, by up to **Max distance** (1 is a whole repeat); the faces stay joined; another **Seed**, another result | planks or stones that look less alike |

**Texture size** at 0 is what you want most of the time: each texture keeps the repeat the game gives
it on its buildings (2.56 m for `city-dirtywood`). For a texture the game never measured, it takes the
game's usual repeat (see [Three add-ons, one per game](#three-add-ons-one-per-game)). **Turn 90°**
turns what the three buttons lay.

Example: a wall of the slums' bricks made 2.5 times longer with the scale stretches its bricks;
**Cube project** lays them at the game's scale again.

![A wall scaled longer, then Cube project](gifs/blender-cube-project.gif)

![The UV panel](captures/blender/uv.png)

## Build: parts and the game's pieces

Every part appears at the 3D cursor, in the zone's textures:

| Part | What you get |
|---|---|
| Wall | **Length** × **Height** × **Width/Depth**, on a 2.4 m stone base if **Stone base** is ticked |
| Floor slab | **Length** × **Width/Depth**, 0.4 m thick, its top at the cursor |
| Stairs | **Steps** steps, 0.35 m high and 0.95 m deep, 3 m wide: steps Jak walks up (0.5 m stops him) |
| Post, Beam, Railing, Door, Window | the zone's own piece, the one its buildings use most (a door comes with its frame); in a zone not measured yet, a part at the game's size (the table above) |
| Jak's size | a cylinder of Jak's size, never exported |

Under the parts, **The game's pieces of** the zone gives two more things:

- **Add the building**: one of the zone's buildings exactly as the game made it, to model next to it
  or from it. Its variants are made in the editor, not here.
- **Add the piece**: any piece of the zone's buildings, picked by role in the list (a lamp, a sign, a
  pipe).

Parts are ordinary Blender objects: move them, scale them, edit them, join them. After you resize one,
**Cube project** lays its texture again.

## Arrange

**Arrange** places parts relative to each other. **Set to floor** and **Copies along the curve** follow
Theory-box's Jak 1 Level Builder Tool.

| Button | Does |
|---|---|
| **Set to floor** | moves the selected parts straight down (or up) until their lowest point rests on the first surface under their middle: another part, a piece of the game. With nothing under them, they rest on the grid (Z = 0). The collision models, Jak's size and the selection itself are never a floor. |
| **Copies along the curve** | select the parts, then a curve last: the parts go to the curve's start and copies of them follow it |
| **Lean a little** | turns the selected parts by a small random angle, up to **Lean (°)** |

**Copies along the curve** takes:

| Setting | Does |
|---|---|
| **Count** | so many, from one end of the curve to the other (around it, when it is closed) |
| **Spacing** | one every so many meters from the curve's start, as far as it goes |
| **Turned along it** | the longer side of the parts follows the curve, upright: lamps, posts |
| **Along its slopes too** | they also tilt up and down with the curve: a railing on a ramp |
| **As they are** | they keep their turn |

Each copy is placed by the bottom middle of the selection, and shares its meshes: editing the mesh of
one edits them all.

Example: a railing (the **Railing** part with no zone set: a rail on balusters) copied along a curve,
7 by count, then every 2.6 m; **Set to floor** then drops each one onto the terrace under it.

![Copies along a curve, then Set to floor](gifs/blender-along-curve.gif)

![The Arrange panel](captures/blender/arrange.png)

## Collision

Everything you model collides, unless you say otherwise. The game's windows, vines, wires, lamps,
signs and stains never collide. **Collision and export** shows the active object's collision:

| Field | Sets |
|---|---|
| Surface | what Jak's steps sound like on it, and how it behaves (ice slides, lava burns): **Auto** reads it from its texture by the game's words, **No collision** leaves it out |
| Event | what touching it does: none, deadly, endless fall, burn, melt... |
| Mode | **Auto** finds walls from their slope; **Ground**, **Wall** (Jak slides off) or **Obstacle** force it |
| Flags | **No edge** (Jak cannot grab its edges), **No camera** (the camera goes through it), **No entity** (creatures and pickups go through it), **No line of sight** (it does not hide Jak) |

**Make the collision** works on the selected parts, or on all of them when none is selected. It
gathers them into one model per surface, event, mode and flags (`wood`, `ice-burn-noedge`...), drawn
as wire. Each common surface has its own wire color (wood orange, metal cyan, stone blue...): to see
them, set **Wireframe** to **Object** in the viewport's shading menu (the arrow right of the shading
buttons, **Color**). Two shapes:

- **Boxes**: one box per piece; light, and right for most buildings;
- **Hulls**: a hull around each part, following its slopes and curves.

Parts under 0.25 m get no collision.

## The prefab check

**Check the prefab** looks at what **Export** would write: the selected parts, or all the shown ones.
It runs by itself after **Make the collision** and after **Export**. Its list, in **Collision and
export**:

- **red**: would break or look wrong in the game;
- **grey**: works, but less well.

Click a line: its part is selected and framed. Hover it: its tooltip says how to fix it. The same note
on several parts shows once, with `(+N more)`. The check follows the Level Audit of Theory-box's Jak 1
Level Builder Tool, its checks made for prefabs:

| Line | Color | Why |
|---|---|---|
| `~N collision triangles near Jak` | red | over 460, Jak may fall through: Boxes, join small parts, or **No collision** on decorative ones |
| `not in the collision: Jak goes through it` | red | the part came after the collision was made |
| `moved or changed since its collision` | red | the collision no longer fits it: **Make the collision** again |
| `mirrored (negative scale)` | red | its faces may show inside out: apply the scale, recalculate the normals |
| `<texture>: no UV map` | red | its texture smears over it: **Cube project** |
| `nothing to export` | red | no part shown or selected |
| `no collision made yet` | grey | **Export** makes it with the shape set; make it first to see it |
| `under 0.25 m: left out of the collision` | grey | set its **Surface** to **No collision**, or join it to a larger part |
| `N faces of over 4 sides` | grey | Blender triangulates them at export, perhaps badly |
| `a plain colour, no texture` | grey | the editor draws it in that one color |
| `<texture>: not one of the game's textures` | grey | the add-on cannot lay it at the game's scale |
| `<texture>: a texture of Jak II` (in Jak 3's add-on) | grey | the levels of the add-on's game never wear it |
| `<texture>: a repeat every X m, the game's Y m` | grey | stretched by a scale or an edit: **Cube project** |
| `N triangles drawn, X per m2 of facade` | grey | far denser than the zone's buildings (when **Zone** is set) |

The game's own pieces are only checked for their collision: their faces, textures and UV are the
game's.

Example: the footbridge before its collision, with it, then a pillar moved after it, and the collision
made again.

![Check the prefab on the footbridge](gifs/blender-check.gif)

![A red line: the pillar moved since its collision](captures/blender/check.png)

## Export to the editor

**Export** writes into your library:

| Into | Where | The collision |
|---|---|---|
| Prefab (ready to place) | `prefabricated/<name>.glb` | included, its surface, event, mode and flags set |
| My models | `models/<name>/`, plus one `models/<name>-collision-<surface>/` per collision model | set up by hand in the editor: place the model and its collision models at the same point, turn the model's own collision off, make the collision models invisible |

A prefab's pivot is the bottom middle of the whole. Without a collision made, **Export** makes it with
the shape set. **Replace** overwrites a prefab of the same name; then the check runs, and a warning
says when it found red lines.

## Checking a model against the level

`building-patterns.json` holds what each level's buildings are made of. From the command line, it
also checks a prefab you made against the level:

```sh
python tools/game_buildings.py --level ctysluma
python tools/game_buildings.py --level ctysluma --compare <library>/prefabricated/<name>.glb
```

It says what departs from the level's buildings: too many triangles for its size, textures they never
wear, textures repeated where the game lays them once.

## Tested from Blender to the game

`python tools/blender/build_addons.py --test` installs the three add-ons side by side in a Blender
user folder of its own (yours is never touched), checks that they do not clash, then tries each one
on a level of its game (Sandover's village for Jak 1, Haven's slums for Jak II and Jak 3):

1. a stone texture of the zone laid on a 10 × 10 m deck, the deck stretched, **Cube project**
   bringing the texture back to the game's repeat;
2. a post set on the deck with **Set to floor**, a railing copied three times along a curve;
3. the collision made, **Check the prefab** red after a part moved and clear once the collision is
   made again;
4. one of the zone's buildings and pieces added, when the zone is measured;
5. the prefab exported, then read back: texture names as the editor names that game's, the
   collision invisible with surfaces and events the editor knows, the pivot at the bottom middle.

Such a prefab was also placed in a level of each game in the editor, and tried in the game with
**F5**: Jak stands on it in Jak 3 and in Jak II. For Jak 1, the export writes its collision as the
level builder expects it.

## For scripts and assistants

The add-ons' code works without their buttons. `tools/blender_kit.py` runs inside Blender (through the
Blender MCP server, or `blender -b`) and gives:

| Function | Does |
|---|---|
| `piece(level, name, at)` | one of the level's pieces |
| `building(level, name, at)` | one of the level's buildings, as the game made it |
| `kit_prefab(objects, name)` | their collision made, then a prefab of the library |
| `kit_begin(...)`, then `box(...)`, `cyl(...)`, `decal(...)`, then `kit_end(path)` | shapes in the game's textures, each with its collision, written as models |

The skills in [`.agents/skills/jak-level-editor-skills/`](../.agents/skills/jak-level-editor-skills/README.md)
tell an assistant when to use them. How the code is laid out, and how to build and check it:
[the add-ons' README](../tools/blender/jak_structure_creation_helper/README.md). The pictures of this
page are made by `python tools/capture_blender.py`.
