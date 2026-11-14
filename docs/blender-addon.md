# The Blender add-on: Jak Structure Creation Helper

This page explains what the Blender add-on **Jak Structure Creation Helper** is for, how to install
it and how to use it. One complete example runs through it: a wooden footbridge for Haven's slums,
made in Blender and walked on in the game.

## What it is for

Jak Level Editor builds with what the game already has: its decor, its buildings, its objects. Most
of the time that is all you need. But sometimes the level calls for something the game never made:
a footbridge between two roofs, a market stall, a water tower. That is a modeling job, and modeling
is what Blender does best.

The add-on makes Blender speak the game's language:

- it lists **every texture** of the levels you extracted, and lays each one the way the game does
  (how often it repeats, which way up);
- it gives you **parts at the game's sizes** (walls, floor slabs, stairs) and the **level's own
  pieces** (its posts, beams, railings, doors, windows);
- it makes the **collision** Jak walks on;
- it **exports a prefab** into your library, ready to place in the editor.

## Which tool for which job

**The editor places and arranges; Blender shapes what is missing.** The two tools share your
library and nothing else, and each one does what it does best:

| You want to... | Use | Why |
|---|---|---|
| open a level, place the game's buildings, objects and decor | the editor | it has the levels open, with their light and collision |
| make a street look varied: the same building, different each time | the editor (**Another variant** while placing a prefab, [user guide](user-guide.md#7-prefabs)) | it varies the game's own buildings as the game does |
| walls, walkways, gates, floors and stairs of a zone's kit; a wall, a floor or a house of a level's pieces | the editor: the **Terrain** tab's **Walls** and **Door**, or a kit piece of **Prefabs > Custom**, draw them with the mouse; the AI assistant builds the others ([user guide](user-guide.md#8-building-your-own-pieces)) | their orange arrows rebuild them with more of the level's pieces, never stretched |
| fit a piece to the ground (move its corners) | the editor's **Topology** tool | the piece stays where it is, in its light |
| a shape the game has no piece for, or new faces on a piece | the add-on, in Blender | modeling: extruding, cutting, UV mapping |
| light, gameplay, nav meshes, trying it in the game, exporting | the editor | the add-on knows nothing of these |

## Install it

You need:

- Blender 4.2 or later;
- a library with Jak 3 (or Jak II) extracted by the editor
  ([Extract your game](user-guide.md#extract-your-game));
- the game's prefabs in that library: the editor builds them from the levels you extracted when it
  opens the library (the **Prefabs** tab shows how far it is);
- the add-on's folder, in the editor's source code:
  [`tools/blender/jak_structure_creation_helper/`](../tools/blender/jak_structure_creation_helper/).

Then:

1. Build its package, from the repository's folder:

   ```sh
   blender --command extension build --source-dir tools/blender/jak_structure_creation_helper --output-dir dist
   ```

   This writes `dist/jak_structure_creation_helper-1.0.0.zip`.
2. In Blender, open **Edit > Preferences > Get Extensions**, click the small arrow at the top
   right, choose **Install from Disk...** and pick the zip.
3. In the 3D view, press **N** to open the sidebar. The add-on is its **Jak** tab.

The add-on finds your library in the editor's settings. To use another one, change **Library** at
the top of the tab. The first time, the add-on asks for two small files of measures:

| File | What it holds | How to make it |
|---|---|---|
| `textures-index.json` | every texture of your levels: its levels, role, color and size | **Build the index** (shown while it is missing), or `python tools/game_textures.py --build --library <your library>` |
| `building-patterns.json` | what each level's buildings are made of: their pieces, their sizes, how their textures repeat | **Measure the level's buildings** (in **Build**, about a minute), or `python tools/game_buildings.py --build --library <your library>` |

## The tab at a glance

The **Jak** tab has three panels, used in this order:

| Panel | What you do there |
|---|---|
| **Textures of the game** | find a texture and put it on what you modeled |
| **Build** | add parts and the level's own pieces at the 3D cursor |
| **Collision and export** | make what Jak walks on, then send it to the editor |

## Example: a footbridge between two buildings of the slums

Two buildings of the slums face each other across a street. We want a wooden footbridge between
them, on the second floor, that Jak can walk on. The game has no such piece: we make it in Blender.

### 1. Measure the gap, in the editor

In a new level, open **Prefabs** and place **Slum building (two floors)**, one of the game's
prefabs, twice, facing each other. Press **V** while placing the second one: it becomes another
variant of the building, so the street does not look copied and pasted.

Look between them: their facades are **31 m** apart, and the band between their two floors is
**12 m** up. Those two numbers are all we need from the editor.

### 2. The deck, in Blender

1. In the **Jak** tab, open **Build** and set **Zone** to `ctysluma` (the slums). The palette now
   shows what the slums' buildings wear: `city-slumwall-06` on their walls, `city-dirtywood` for
   their wood, and so on.
2. Put the 3D cursor 12 m up (Z = 12), set **Length** to 31.2 m and **Width/Depth** to 3 m, then
   click **Floor slab**. You get a deck 31.2 m by 3 m and 0.4 m thick, its top at the cursor. The
   extra 0.2 m, 0.1 m at each end, sinks it into the walls, so no gap shows.
3. In **Textures of the game**, type `city-dirtywood` in the search box, select it, and click
   **Apply to the selection**. The wood repeats every 2.56 m, as it does on the game's buildings.

![Textures of the game: the slums' dirty wood found and applied to the deck](captures/blender/textures.png)

### 3. The level's own pieces

The parts **Post**, **Beam** and **Railing** are not new shapes: they are the slums' own pieces,
the ones used most on their buildings. That is what keeps the footbridge looking like the game.

1. **Beams**: set **Length** to 7.8 m and add four beams along each side, under the deck. A piece
   the game uses at 8 m looks wrong stretched to 31 m; four of them, end to end, look right.
2. **Railings**: set **Length** to 2.6 m and add twelve along each side. They are the slums'
   slatted railings, the ones Jak sees on their balconies.
3. **Pillars**: set **Height** to 11.6 m and add two posts under the deck, 8 m each side of its
   middle. In the slums, the tall post is a stone pillar.
4. Select the pillars and click **Lean a little**: nothing is perfectly straight in Jak's world.
5. Click **Jak's size** and put it on the deck. It is a cylinder of Jak's height (1.6 m), never
   exported, that shows whether the railing is too high.

![The Build panel: the slums' palette, the parts, the game's pieces of the zone](captures/blender/build.png)

### 4. The collision

Open **Collision and export** and click **Make the collision**. With **Boxes**, each piece of the
game gets one box, and each shape you made gets one box per block. Here that makes 396 triangles of
wood and 24 of metal.

The report also tells about how many triangles surround Jak at once: about 330 here. Keep that
under **460**. Past that, the game loses track of the ground and Jak falls through. Too many? Join
small parts, or leave decorative ones out by setting their **Surface** to **No collision**.

![The collision made, drawn as wire, and its report](captures/blender/collision.png)

### 5. Export it

Type `slum-footbridge` in **Name**, keep **Prefab (ready to place)**, and click **Export**. The add-on
writes `prefabricated/slum-footbridge.glb` into your library, with its collision. Its pivot, the
point the editor places it by, is at the middle of its bottom: the feet of the pillars.

![The finished footbridge in Blender](captures/blender/overview.png)

### 6. Place it, in the editor

Back in the editor, open **Prefabs**, **My prefabs**: `slum-footbridge` is there. (The Prefabs
panel reads the folder again when you come back to the editor's window.) Place it in the middle of
the street, on the ground. The pillars stand on the ground and the deck meets the two buildings
12 m up. The footbridge takes the light of the street around it by itself.

![The footbridge between two variants of the same slums building, from the street](captures/blender/footbridge-street.png)

### 7. Walk on it, in the game

Put **Gameplay > Jak starts here** on the deck, then press **F5**
([Try it in the game](user-guide.md#try-it-in-the-game-f5)). Jak appears on the footbridge and stays
there: the collision holds.

![Jak on the footbridge, in the game](captures/blender/jak-on-the-bridge.png)

### 8. Change it

Back in Blender, change what you want, click **Make the collision** again, tick **Replace** and
click **Export**. In the editor, delete the footbridge you placed and place it again: the editor
reads the new one.

## Textures: find one, lay it like the game

**Textures of the game** lists every texture of your extracted levels. Narrow the list with:

| Filter | Keeps |
|---|---|
| Game | Jak II, Jak 3, or both |
| Role | wood, stone, plaster, metal, pipe, railing, roof, floor, door, window... the textures named for it first |
| Level | that level's textures first, then the levels around it |
| Search | part of the texture's name, or of a game piece that wears it (`chair`, `pipe`) |
| Alpha | opaque, cut out (a railing's gaps) or blended (a stain) |
| Nearest color | the closest to a color you pick, for example on a reference picture |

**Show pictures** shows the first 150 textures. Below the list, you see the selected texture's
size, how many meters one repeat covers, its color, and which game pieces wear it.

| Button | Does |
|---|---|
| **Apply to the selection** | puts the texture on the selected objects (or faces, in Edit Mode), repeated as the game repeats it |
| **Add as decal** | a flat picture at the 3D cursor: a stain or a poster, blended or cut out as the game draws it; Jak walks through it |
| **Game scale UV** | maps the selection again after you scaled or edited it |
| **Turn 90°** | turns the texture a quarter: wood grain along a post |

## Parts and the game's pieces

Every part appears at the 3D cursor, in the zone's textures:

| Part | What you get |
|---|---|
| Wall | **Length** × **Height** × **Width/Depth**, on a 2.4 m stone base if **Stone base** is ticked |
| Floor slab | **Length** × **Width/Depth**, 0.4 m thick, its top at the cursor |
| Stairs | **Steps** steps, 0.6 m high and 0.95 m deep, 3 m wide: steps Jak can climb |
| Post, Beam, Railing, Door, Window | the zone's own piece, the one its buildings use most (a door comes with its frame) |
| Jak's size | a cylinder of Jak's size, never exported |

Under the parts, **The game's pieces of** the zone gives two more things:

- **Add the building**: one of the zone's buildings exactly as the game made it, to model next to it
  or from it. Its variants are made in the editor, not here.
- **Add the piece**: any piece of the zone's buildings, picked by role in the list (a lamp, a sign, a
  pipe).

Parts are ordinary Blender objects: move them, scale them, edit them, join them. After you resize
one, **Game scale UV** lays its texture again.

## Collision and export

Everything you model collides, unless you say otherwise. The **Surface** field of an object sets
what Jak's steps sound like on it: **Auto** reads it from its texture (stone, wood or metal), **No
collision** leaves it out. The game's windows, vines, wires, lamps, signs and stains never collide.

**Make the collision** works on the selected parts, or on all of them when none is selected. It
gathers them into one model per surface, drawn as wire, with two shapes to choose from:

- **Boxes**: one box per piece; light, and right for most buildings;
- **Hulls**: a hull around each part, following its slopes and curves.

**Export** writes into your library:

| Into | Where | The collision |
|---|---|---|
| Prefab (ready to place) | `prefabricated/<name>.glb` | included |
| My models | `models/<name>/`, plus one `models/<name>-collision-<surface>/` per surface | set up by hand in the editor: place the model and its collision models at the same point, turn the model's own collision off, make the collision models invisible |

## Checking a model against the level

`building-patterns.json` holds what each level's buildings are made of. The add-on reads its lists
and texture rules from it, and you can also use it to check a prefab you made against the level:

```sh
python tools/game_buildings.py --level ctysluma
python tools/game_buildings.py --level ctysluma --compare <library>/prefabricated/<name>.glb
```

The check says what departs from the level's buildings: too many triangles for its size, textures
they never wear, textures repeated where the game lays them once.

## For scripts and assistants

The add-on's code works without its buttons. `tools/blender_kit.py` runs inside Blender (through the
Blender MCP server, or `blender -b`) and gives:

| Function | Does |
|---|---|
| `piece(level, name, at)` | one of the level's pieces |
| `building(level, name, at)` | one of the level's buildings, as the game made it |
| `kit_prefab(objects, name)` | their collision made, then a prefab of the library |
| `kit_begin(...)`, then `box(...)`, `cyl(...)`, `decal(...)`, then `kit_end(path)` | shapes in the game's textures, each with its collision, written as models |

The skills in [`.agents/skills/jak-level-editor-skills/`](../.agents/skills/jak-level-editor-skills/README.md)
tell an assistant when to use them. How the code is laid out:
[the add-on's README](../tools/blender/jak_structure_creation_helper/README.md).
