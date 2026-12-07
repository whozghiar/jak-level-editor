# Zones, nav meshes and light: a worked example

This page builds one concrete thing, step by step: the street of the README's tutorial becomes a
guarded street at night. A zone plays the slums' music while Jak is in the street, two guards walk
on the ground you give them, and lamps light the street after dark. The last part does the same on a
level of the game, where the editor reads the level's own zones, nav meshes and light sources, and
puts them back as the game has them when you ask.

**Before you start**: follow steps 1 to 6 of [Your first level, from A to Z](../README.md#your-first-level-from-a-to-z).
You then have a new level of Jak 3 with a street of the slums, two buildings facing each other
across it, a footbridge between them, Jak's start, a checkpoint, a robot guard and a death zone.
The check boxes at the top left of the view (**Gameplay elements**, **Nav meshes**, **Zones**,
**Lighting**) show what each part of this page makes: a tab turns its own on while it is open.

## 1. A zone: what plays while Jak is in it

A zone is a box the game never draws. While Jak is inside it, the game does what the zone says:
plays a music or a sound, says a line, moves the camera, loads or lets go of levels. Here, the
street gets the music of the game's slums.

1. Open the **Zones** tab (the cube) and click **Create a zone**, then click in the street.
2. Drag the box's orange arrows until it covers the street, from one end to the other and a little
   higher than Jak can jump (16 m is plenty).
3. In the inspector, type the name `Street music`, click the green color, and choose **city1** under
   **Music**. The play button beside it plays it: city1 is the music of Jak 3's slums.

![The Zones tab: the zone over the street, green, named Street music, its music city1](captures/howto/zone.png)

The view writes the zone's name over it in its color, so that you tell your zones apart at a
glance. What a zone can do:

| Setting | In the game | Example |
|---|---|---|
| **Music** | plays while Jak is in the zone; a zone over the whole level gives the level its music | `city1` over the street |
| **Ambient sound** | a loop of the game (wind, water, a crowd) heard while Jak is in the zone | a crowd in a market |
| **Voice line** | a line of the game when Jak walks in (not when he starts there), once per save | Daxter's hint before a jump |
| **Camera behind**, **Camera above** | how far behind and how high the camera follows Jak, in meters (0: as the game does) | farther in a wide square, closer in a corridor |
| **Loads**, **Unloads** | the levels the game loads or lets go when Jak walks in | in an airlock: load your district, let go of the slums |
| **Name**, **Color**, the few words | for you only: the game never reads them | |

**Check it**: press **F5** and walk Jak into the street: the music starts.

## 2. Nav meshes: where the guards walk

The game's creatures only walk where the level allows them to walk: on its **nav meshes**, flat
shapes laid on the ground. The robot of step 6 has none under it yet. The export leaves out a
creature with no nav mesh under it, and **Check the level** in the Gameplay tab says so in red.

Open the **Nav-mesh** tab (the footprints) and click **Create a nav mesh**: a small palette opens at
the left of the view with three tools.

| Tool | What you do | What it makes |
|---|---|---|
| **Surface** | drag a rectangle over the ground | the ground inside it where a creature can walk, around the walls and the crates |
| **Path** | click points along the ground, then double-click or press **Enter** | a strip 4 m wide along the points, following the ground: a creature walks along it |
| **Eraser** | click a nav mesh | it is deleted (**Ctrl+Z** brings it back) |

**A surface for the first guard.** Choose **Surface** and drag a rectangle over the open ground
west of the buildings, where the robot stands. The ground turns color where a creature can walk.

![Create a nav mesh's palette, Surface: the ground west of the buildings in color](captures/howto/navmesh-surface.png)

**A path for a second guard.** Choose **Path**, click the ground at the east end of the street, then
two points along it, and one under the footbridge. The strip follows the mouse as you go, and the
text by the cursor counts the points. Press **Enter** (or double-click) to make it. **Backspace**
takes the last point off, **Escape** the whole path.

![Path: three points clicked along the street, the strip drawn to the cursor](captures/howto/navmesh-path.png)

**The second guard.** In the **Gameplay** tab, click the robot's picture under **Creatures**, then
click the start of the path. Check **Gameplay elements** and **Nav meshes** over the view: each
guard's mark stands on its own nav mesh, the robot of step 6 on the surface, the new one at the
start of the path.

![The surface beyond the footbridge and the path in color, a guard's mark on each](captures/howto/navmesh-guards.png)

Good to know:

- A creature stays on the nav mesh it is born on: the surface and the path are two patrols that
  never meet. Draw one surface over the whole place for a creature that goes everywhere.
- A new surface replaces your nav meshes inside its rectangle; a path never replaces anything.
- **More settings...** sets the size of the creature the surfaces are made for (how far it keeps from
  the walls, the room it needs above it, the highest step) and writes the nav meshes alone for the
  game.
- Change the buildings afterwards, and draw the surface again: it does not follow the decor.

**Check it**: in the Gameplay tab, **Check the level** reads **Nothing missing**.

## 3. Light sources: the street at night

The game lights a level with layers of light mixed by the hour: the sky, the sun, and the level's
lamps, some lit only at night. A light source of the editor is a circle whose light goes where it
faces; the game draws only its light.

1. Open the **Lighting** tab (the light bulb).
2. Under **Light source**, choose a warm color, **At night**, and a reach of 14 m.
3. Click **Light source**, then **Place it by hand**, and click the ground by a building's door: the
   circle goes 2.5 m up, pointing down, and lights the street around it at once. Place a second one
   across the street, and a blue one set to **Flickering**.
4. Unfold **Compute the light**, check **Sun and sky** and **Light sources**, and click **Compute the
   light**: the buildings cast their shadows on the street.
5. Under **Hour and weather**, click **Night**.

![The Lighting tab: three light sources listed, one selected, the street at 22:00](captures/howto/light-sources.png)

| **Lit** | When | For |
|---|---|---|
| **At night** | from 18:00 to 6:00 | street lamps, windows |
| **Always** | day and night | a sign, a fire |
| **Flickering** | always, trembling | a neon, a torch |

![The street at 22:00, as the game will show it](captures/howto/light-night.png)

**Check it**: **F5** starts the game at the hour the editor shows: at 22:00, the lamps are lit.

## 4. On a level of the game

Open a level of the game instead (**Levels**, `ctysluma`, **Load the level**): the editor reads
from the game installed what the level already has, and lists it in the tabs.

| Tab | What the game's level has | What you can do with it |
|---|---|---|
| **Zones** | **The game's zones**, their continue points read in words | read them; your own zones go next to them |
| **Nav-mesh** | **The level's** nav meshes, kept as the game has them | show them, delete one; yours never replace them |
| **Lighting** | **The level's** light sources | change one, then put it back as in the game |

Reading them changes nothing: the level stays as it was until you change something.

**A light source of the game, changed then put back.** Click one in the Lighting tab's list and
give it a red color: it is marked **changed** and lights the level in red. Its inspector shows
**Reset as in the game**: one click puts back its color, reach, strength, place and direction.

![A light source of the slums made red, marked changed; its inspector's Reset as in the game](captures/howto/game-light.png)

**The whole level, as the game has it.** When you want to start over, the **Levels** tab has a
reset button on the row of each level of the game (the round arrow): **Reset the level** puts the
level back as the game has it. What you changed, deleted or placed in it is gone, and its light
sources and nav meshes are read again from the game. **Ctrl+Z** brings everything back.

![The Levels tab: the row of ctysluma, its Reset the level button and what it does](captures/howto/level-reset.png)

## When something does not work

| What you see | Why | What to do |
|---|---|---|
| A creature is missing in the game | no nav mesh under it | a **Surface** or a **Path** under it |
| The guard never leaves a small area | its nav mesh is cut by walls or crates | a larger surface, or a path to where it should go |
| A path's strip climbs onto a roof | a point was clicked on the roof | **Backspace**, then click the ground |
| The zone's music does not start | the box does not reach where Jak walks (too low, too short) | **Zones** checked over the view: stretch the box over the street |
| The zone's voice line never plays | Jak starts inside the zone | move Jak's start out of it |
| A light source changes nothing by day | it is lit **At night** | look at **Night**, or set it to **Always** |
| A light source of the level adds no light | the game's light is already there | change it: it then lights like yours |

The [user guide](user-guide.md) tells every setting of these tabs:
[zones](user-guide.md#gameplay-start-checkpoints-creatures-death-zones-zones),
[nav meshes](user-guide.md#13-nav-mesh-where-creatures-walk),
[lighting](user-guide.md#lighting-the-level-the-lighting-tab).
