# What the decor can do in the game

This page is for the curious, and for whoever works on the editor: you do not need it to use
the editor. It answers one question. Once a level is exported, what can a piece of decor (a wall, a
slab, a vent grate, a model made in Blender, a structure of Jak II) do in the game: collide,
throw Jak up, send him away, break, bend? Each answer comes from a study of the game's code,
followed by what the editor makes of it.

The paths are those of a [jak-project](https://github.com/open-goal/jak-project) checkout:
`goal_src/jak3/...` is the game's decompiled code, `goalc/build_level/...` OpenGOAL's level
builder, and `goalc/build_actor/...` its actor builder. Line numbers are those of the checkout
studied, and move with its versions. In the code, distances are in game units: 4096 per meter.

## What the editor offers

Select a piece of decor: the inspector's **In the game** is a bar of icons
(`ui/components/inspector/DecorBehavior.svelte`). A click turns a behavior on or off, the small
arrow next to an icon opens its choices. It sets every selected piece at once, and is undone like
any change. The setting is kept in the node's extras (`og_decor`,
`crates/core/src/io/decor_behaviors.rs`), saved with the project and in prefabs, and written by
**Level > Export for the game...** (`crates/core/src/io/game_export/`). The MCP tool `set_decor`
sets the same.

| Behavior | For a piece of decor | How the editor makes it | Parameters |
|---|---|---|---|
| **Collision**: by its shape, by the box around it (a detailed model), none (walked through), invisible (an invisible wall); its material, what it does to Jak, its mode and its flags | offered | the level builder's own glTF extras on the piece; the box is an invisible mesh of 12 triangles in its place. No code | material 0-22, event 0-6, mode 0-2, 4 flags |
| **Deadly, endless fall, burn, melt** | offered | `collide_event` 1, 2, 3, 6 | |
| **Bounce**: Jak landing on its top is thrown up *height* meters, on foot, in a dive and on the jetboard | offered | a `bouncer` of the game without a model, as the Industrial Zone's board vents are, on top of the piece: a type of the level deriving `bouncer`, with a sphere (prim-id 9) that also jumps Jak on `'touch` from above | `spring-height` (11 m by default), `behavior-type` |
| **Propulsion**: Jak stepping on its top is thrown along an arc to a point *distance* meters away, *height* above, turned *yaw* degrees from the piece's facing, in *time* seconds | offered | the game's directed launch (`'launch-dir`), sent as the Metal Head puffers send it, by a small `process-drawable` type of the level with no model | the way (game units), the time (300 = 1 s), the gravity |
| **Moving** (a prop of Jak 1: a windmill, a water wheel, a lamp) | offered for Jak 1's props | an actor of the level's code drawing the prop's model, made an art group of the level ([Jak 1's props](#jak-1s-props)) | its axis, a turn in degrees a second, a swing and its period, the rate of its animation |
| **Breaking** as a crate (a crate, a barrel, a bucket of Jak 1) | offered for Jak 1's props | a crate of Jak 3's wearing the prop's model ([Jak 1's props](#jak-1s-props)) | its strength (wood, iron, steel, dark eco), what it holds and how many |
| **Breaking** into pieces (the game's fences, bridges, cacti) | not offered | needs a skinned model of its own (`build_actor`) and generated code ([Breakable](#breakable)) | health, particles; pieces need a skin |
| **Squash** (the awnings) | not offered | an actor of its own, skinned, with an `idle` animation ([Deformation](#deformation)) | its frames 2 to 6 |
| **Dip, tilt** (`plat`, `rigid-body-platform`, `vol-balance-plat`) | not offered | an actor of its own with a collision mesh | a dip of 819.2 (0.2 m); `player-weight` 6.6 m |
| **Sway** (`tpl-banner`, `wascity-flag`) | not offered | an actor of its own, skinned, with a looping animation | |

## Collision through the level builder

The builder reads these extras in `goalc/build_level/common/gltf_mesh_extract.cpp`. Extras on a
material override those on its node (505-513).

| Extra | Effect |
|---|---|
| `set_invisible` (node or material) | not drawn: skipped by the tfrag pass (106-118) and the tie pass (262-273). **Its collision is still built**: the collision pass (489-568) never checks it |
| `set_collision` | must be 1, or none of the keys below are read (442-446) |
| `ignore` | no collision for that node or primitive (450-453, 515-517) |
| `collide_material`, `collide_event`, `collide_mode` | Jak 1's numbering, checked against each maximum (456-476); a missing key reads as 0 |
| `nolineofsight`, `noedge`, `nocamera`, `noentity` | flags (464-484) |

Two settings of the level's `.jsonc` matter too. `automatic_wall_detection` (on by default, with
`automatic_wall_angle` at 30 degrees) makes the steep faces walls after the extras are applied, so
it wins over `collide_mode` (593-606; `goalc/build_level/jak3/build_level.cpp:27-29`).
`double_sided_collide` doubles every face (582-589).

`jak3_pat` converts the surfaces to Jak 3's (`goalc/build_level/collide/common/collide_common.h:668-792`,
called from `goalc/build_level/collide/jak3/collide.cpp:142-155`). Only what Jak 1 has gets
through:

- **Materials 0 to 22**: stone, ice, quicksand, waterbottom, tar, sand, wood, grass, pcmetal, snow,
  deepsnow, hotcoals, lava, crwood, gravel, dirt, metal, straw, tube, swamp, stopproj, rotate,
  neutral. Jak 3's crmetal, carpet, grmetal, shmetal, hdwood, squish, mhshroom, forest, mhswamp and
  dmaker cannot be reached.
- **Events 0 to 6**: none, deadly, endlessfall, burn, deadlyup, burnup, melt. Slide, lip, lipramp,
  shock, shockup, hide, rail, slippery, drag, waterfloor, hang, fry and slime cannot.
- **Modes**: ground, wall, obstacle (no halfpipe).
- **Flags**: the four above. nojak, noboard, nopilot, noproj and noendlessfall cannot be set.

So, for a piece of decor:

| Wanted | Extras the editor writes |
|---|---|
| seen, walked through (cables, light shafts, foliage) | `set_collision: 1, ignore: 1` |
| not seen, solid (an invisible wall) | `set_collision: 1, set_invisible: 1` |
| faces of the collision edited one by one (the Collision tool of earlier versions, kept in their projects) | the levels' collision meshes, a surface per triangle (`og_tri_pat_views`), and the tool's own (`og_collision: "made"`, written whatever the export's collision choice), written by surface as `<level>-collision-<material>-<event>-<mode>` (`crates/core/src/io/game_export/write.rs`) |
| solid by the box around it (a detailed model: a statue, a model of your own) | the piece `set_collision: 1, ignore: 1`; a mesh `<piece>-collision-box` (its own bounds where it stands) `set_collision: 1, set_invisible: 1, double_sided: 1` with the piece's surface and event (`box_around`, `crates/core/src/io/game_export/write.rs`) |
| deadly, endless fall, burns, melts | `collide_event` 1, 2, 3, 6 (4 and 5: deadly and burn throwing Jak up) |
| its surface (the sound and dust of the steps; ice slides) | `collide_material`, in the builder's numbering (`builder_material`, `crates/core/src/io/decor_behaviors.rs`) |

How Jak 3 reacts is in `react-to-pat!` (`goal_src/jak3/engine/collide/collide-shape.gc:737-894`).
Deadly is an `'attack` of 2 damage that shoves Jak 3 m up (777-792), and burn the same in the burn
mode (793-808). Deadlyup and burnup throw Jak up (`target-attack-up`, 809-822). Melt and
endlessfall are an `'attack-invinc` (823-834, 859-873). Ice and gravel give their slippery
surfaces, quicksand its own, and tube a surface Jak cannot walk on (741-760).

**There is no bouncing surface in Jak 3**, and the slide and slippery events cannot be reached
through the builder: a bounce has to be an object.

### How much collision the game takes

Before it moves Jak, the game gathers the collision around him in a cache with room for 461
triangles (the `tris` array of `engine/collide/collide-cache-h.gc`). It fills the cache from a box
built around his collision shape (`fill-cache-for-shape`, `engine/collide/collide-shape.gc:1859`):
his root sphere, 2.2 m in radius and 1.2 m above his feet (`root-radius`,
`engine/target/target-util.gc:402`), widened by his speed and 1 m (`fill-cache-integrate-and-collide`,
`logic-target.gc:2549`). The background's triangles past the 460th are dropped
(`collide-cache.gc:69`, and the same test in the code that reads the level's collide hash,
`game/mips2c/jak3_functions/collide_hash.cpp`, which prints `print-exceeded-max-cache-tris` in debug
mode). Jak then falls through the floor there.

The game's own collision is made for this cache: `ctyindb`'s has 23,928 triangles, and at most 156
of them fall in that box on any of its floors. Its decor has 451,162. Made into collision by the
builder (and doubled by `double_sided_collide`), it puts more than 461 triangles in the box on
18.9 % of the floors (median 188, up to 2,862 near the pipes). So the editor keeps the game's
collision where the decor is the game's, gives the pieces placed or moved a collision from their
shape only when they are 4 m across or more (or when told to), and its export report lists the
places still over the limit.

## Bounce

Every bouncer of the game derives from `bouncer` (`goal_src/jak3/engine/common-obs/bouncer.gc`,
loaded with the game's common code):

| Types | Model | Collision | Throws Jak |
|---|---|---|---|
| `industrial-board-vent`, `industrialb-board-vent`, `port-board-vent` (`levels/city/industrial/ctyinda-obs.gc:65-94`, `ctyindb-obs.gc:10-39`, `levels/city/port/ctyport-scenes.gc:1662-1691`) | **none**: `init-skel!` does nothing | a sphere, prim-id 8, 2.5 m around a point 1 m up, not solid | on the board only |
| `jump-pad` (abstract, `levels/sewer/jump-pad.gc:10`), `for-jump-pad`, `sew-jump-pad` | its own, a fan joint | a solid mesh (prim-id 2) and a sphere (prim-id 8) | on the board only |
| `tpl-bouncer` (`levels/temple/temple-obs.gc:36-224`), `vol-bouncer` (`levels/volcano/volcano-obs.gc:1145`) | its own | a solid mesh, prim-id 1 | on foot, in a dive, on the board |
| `wascity-awning-a`, `-b` (`levels/wascity/waswide-obs.gc:674-775`) | its own | a solid mesh, prim-id 1 | on foot, in a dive, on the board |

How `bouncer` works:

- `init-from-entity!` (240-250) calls `init-collision!`, `process-drawable-from-entity!` and
  `init-skel!`, and reads two lumps: `spring-height` (a float, 45056 = 11 m by default) and
  `behavior-type` (1: the alternate jump's camera, 180-183). A subtype overrides both init methods:
  the base `init-skel!` only calls `break!` (212-216), and the base `init-collision!` makes a mesh
  prim with prim-id 0, which no handler matches (218-238).
- The prim-id's bits tell what touches it (`prims-touching?`, `engine/collide/collide-touch.gc:369-396`).
  `'bonk` with mask 1 (37-48) comes from Jak landing on a **solid** prim (a change of vertical speed,
  a contact normal with y above 0.75: `engine/target/target-handler.gc:1723-1785`); `'attack`
  matches mask 1 in a dive, 9 on the board (90-118); `'touch` on a solid prim with bit 1 squashes it
  (`smush`), and bit 4 forbids the double jump (49-89).
- It throws Jak with the `'jump` event, `spring-height` as both heights: `target-jump` on foot
  (`target-handler.gc:1786-1793`), on the board only in `target-board-stance`
  (`engine/target/board/board-states.gc:577-585`).
- It works without a model: every state checks that its `draw` is set (121, 150, 165, 186).

The board vents are exactly a bouncer without a model. Jak touches prims that are not solid too:
his post-update calls `find-overlapping-shapes` every frame (`engine/target/logic-target.gc:2699-2704`)
and forwards the `'touched` it finds as `'touch` (`target-handler.gc:1005, 1041`); his collide-with
includes `crate`. The vent types live in the Industrial Zone's and the port's DGOs, not loaded with
a custom level, so the editor derives `bouncer` itself.

**What the editor generates** (`bounce_code`, `crates/core/src/io/decor_behaviors.rs`): for each
piece set to bounce, a type `<level>-<piece>-bounce` deriving `bouncer`. Its `init-skel!` does
nothing, and its `init-collision!` makes one sphere (prim-id 9: dive and board; collide-as `crate`,
collide-with `jak player-list`, overlap only) of the piece's half width (1 to 20 m), 0.5 m above its
top. Its `idle` state adds what the board vents lack, a bounce on foot: on `'touch`, when Jak is
above it (less than 0.3 m below its top) and not going up, it sends `'jump` with the
`spring-height` of its lump (the height set, in game units) and goes to `fire`. Everything else goes
to the bouncer's own handler (the dive and the board). The actor is written in the level's `.jsonc`
at the middle of the piece's top, and the piece keeps the collision the builder makes from its
shape.

## Propulsion

What the game has:

- **Board vents** draw nothing and spawn no particle. They throw Jak only on `'attack 'board`,
  which the board sends on any touch (`engine/target/board/target-board.gc:718-781`). The steam
  comes from separate particle groups (`group-ctyinda-red-floor-vent`,
  `levels/city/industrial/ctyinda-part.gc:1020`); the grate is decor.
- **`launcher`** (`engine/common-obs/generic-obs.gc:2066-2671`): no model, a sphere of 3 m, active
  only while Jak has a blue eco power-up (2521, 2579). It sends Jak 1's `'launch` parameters (2550,
  2594), where Jak 3 reads `'launch` as height, height, surface and velocity
  (`target-handler.gc:1202-1210`): a leftover that cannot be used. Lumps: `spring-height` (40 m by
  default), `mode`, `alt-vector`.
- **`glider-thermal`** (`levels/glider/glider-ring.gc:244, 687-721`): particles spawned by the
  glider task's manager, lifting the glider only (1213-1227).
- **`warp-gate`, `air-train`** (`engine/common-obs/warp-gate.gc:457-770, 1056-1175`): teleporters
  with their own models. **`precur-jump-plate`** (`levels/precursor/precura-obs.gc:208-350`): a
  turning platform with its own model.
- **The directed launch**, `'launch-dir`: a displacement to the landing point, a flight time (300 =
  1 second) and a gravity (for example -327680). It puts Jak in `target-launch-dir`
  (`target-handler.gc:1211-1217`, `engine/target/target-launch.gc:10`), and is ignored on the
  board. `mhcity-puffer` sends it from a purely geometric test
  (`levels/mhcity/mhcity-obs2.gc:160-206`).

**What the editor generates** (`launch_code`): for each piece set to propel, a type
`<level>-<piece>-launch` deriving `process-drawable`, with no model and no collision. It holds the
landing point, in the world: the middle of the piece's top, plus *distance* along its facing turned
by *yaw*, plus *height*. Each frame, when Jak is within the piece's half width of its middle
(horizontally) and within 1.5 m of its top's height, it sends `'launch-dir` with the way from Jak to
the landing point, the time set (in 300ths of a second) and the gravity -327680 (as its bits,
-929038336, as the puffers send it). The board ignores it, as in the game.

## Breakable

| Types | Break on | Then |
|---|---|---|
| `fac-break-fence-a`, `-b`, `-c` (`levels/factory/factoryc-obs2.gc:185-600`) | `'impact-impulse` above 16384 (vehicles) | a `joint-exploder` on a second skeleton (`-explode`), particles |
| `krimson-wall-break` (`levels/city/common/krimson-wall.gc:98-260`) | `'break` (scripted) | a streamed animation, explosions |
| `tpl-break-alcove` (`temple-obs.gc:2009-2172`) | `'attack` with Dark Jak's dark-smack (2069) | its animation, particles, its `on-exit` script |
| `tpl-stone-break` (`levels/temple/templex-obs.gc:96`) | `'ridden` (116) | falls; 20 mesh prims |
| `vol-break-ground` (`levels/volcano/volcano-obs2.gc:246`) | ridden for 0.1 s (295) | hides a tie of the background with `prototypes-game-visible-set!` (357-366, `engine/draw/drawable.gc:377-395`) and plays its own model |
| `cav-break-bridge` (`levels/mine/prebot-extras.gc:10-206`) | `'attack` | falls, `joint-exploder` |
| `for-break-bridge-board-a` to `-d` (`levels/forest/forest-bridges.gc:90-170`) | `'trigger`, or `'attack` by an uppercut, a dive or the board | `joint-exploder`, dust; completes a subtask |
| `wascity-cactus` (`waswide-obs.gc:272-560`) | `'attack`: light hits shake its joints and take 0.1 of its 1.0 health; knockbacks or Dark Jak break it | `joint-exploder`, `drop-pickup` |
| `des-cactus-a`, `-b` (`levels/desert/des-cactus.gc:10-300`) | damage of 2 or more against its health; `'impact-impulse` above 204800 | `joint-exploder` |

How the pieces fly (`joint-exploder.gc`, with its default tuning, `new joint-exploder-tuning` with
0):

- each joint listed gets a speed of -20 to 20 m/s along the ground (81920 units) and 5 to 15 m/s up
  (20480 to 61440), and a random axis it turns about by `rot-speed`, 8.4 degrees **a frame**
  (`init-joint-list`);
- each frame, it falls by `gravity` -286720 (70 m/s²) and moves (`integrate-and-kill`);
- off the level's collision it bounces: the speed is reflected, with 0.75 of it kept along the
  ground (`hit-xz-reaction`) and 0.7 up (`hit-y-reaction`), and it turns half as fast
  (`do-collision-response`);
- the model shrinks to nothing in `duration` (2 s), its height in three quarters of that time
  (`joint-exploder-shatter`).

Tuning 1 throws the pieces away from a point (Jak, 4 m up: the fences), and some objects change the
numbers (the desert's cacti: 4 s, 40 m/s², 10 to 30 m/s up). The inspector's Preview throws the
pieces with tuning 0, off the bottom of the model (`exploded`, `crates/core/src/editor/preview.rs`).

The tools of the common code: `joint-exploder` (`engine/anim/joint-exploder.gc:37-51, 730-769`: a
skeleton group, an animation, a list of joints), `debris-spawn` (`engine/common-obs/debris.gc:478`:
it needs its parent's joints, and its art groups live in level DGOs), `group-crate-explode` and
`group-crate-steel-explode` (`engine/common-obs/crates.gc:245, 258`: particles only).

**The decor the builder makes cannot break.** It is merged into one tfrag and tie with no
visibility per prototype (`goalc/build_level/common/Tie.cpp:37-38`), and its collision is the
level's static collide hash: nothing of it can be hidden while the game runs.

The way, for a later version, is to export the piece as an actor of its own with `build_actor`
(`goalc/build_actor/jak3/build_actor.cpp:578-654`). Without a skin, it gets the joints align,
prejoint and main and a default `<name>-idle` animation; with a skin, real joints and the glTF's
animations. Its `gen-mesh` option (`-m`) makes its collision meshes from the same extras
(`goalc/build_actor/common/MercExtract.cpp:381-478`), at most 255 vertices per mesh. The actor is
listed in the level's `custom_models` (`goalc/build_level/jak3/build_level.cpp:234-239`), its
`-ag.go` goes into the DGO, and `def-actor` declares it (`engine/data/art-h.gc:489-514`);
`levels/test-zone/test-zone-obs.gc` is the working example (a mesh prim, and a skeleton initialized
from `*test-actor-sg*`). The level's code can then make it breakable: a solid mesh prim; on
`'attack` (once per attack id, as `wascity-cactus` does), take health; at the end, hide it, clear
its collide-as and collide-with, spawn `group-crate-explode` with `part-tracker-spawn`, and mark it
dead with `process-entity-status!`. Breaking into pieces needs a skinned model, one bone per piece,
for `joint-exploder`.

## Jak 1's props

A level of Jak 1 opened in the editor keeps what its actors draw as props of the decor (a node each,
`og_prop_of` its Jak 1 type: `crates/core/src/editor/levels.rs`, `props_as_decor`). The decor the
builder makes cannot move, so a prop that moves or breaks is exported as an actor of the level's
code instead, drawing the prop's own model (`crates/core/src/io/prop_actors.rs`). Nothing of the
game is changed: the model and the code are the level's.

**The model.** The library keeps each model of Jak 1 as the extractor wrote it, a skinned `.glb`
with its animations. The export copies it to `custom_assets/jak3/models/custom_levels/j1-<model>.glb`
(a name of its own: Jak 3 has a `warp-gate` of its own too), keeping one animation (the idle one)
and dropping the others: OpenGOAL 0.3.9's `build-actor` dies on an animation of one key
(`compress_animation` on an empty frame list). The keys of the one kept are respaced 1/60 s apart,
so that `build-actor`, sampling at 60 frames a second, makes a frame of each key, and the last key a
hair later, so that the loop's last frame (the first pose again) is kept. The level's `.jsonc` lists
it in `custom_models` (its geometry and textures in the level's `.fr3`:
`goalc/build_level/common/build_level.cpp`, `add_model_to_level`), `game.gp` builds its art group
with `(build-actor "j1-<model>")` (its joints and animation, `$OUT/obj/j1-<model>-ag.go`), and the
level's `.gd` lists that art group before the level. Its merc-ctrl is named `<art group>-lod0`,
the model `add_model_to_level` adds: the PC renderer finds one by the other.

**The code** (`export_props`): a `defskelgroup` per model, named after the level (two levels of Jak
1 loaded at once each have their own), and two types:

- `<level>-j1-prop`, deriving `process-drawable`, for what moves. It reads the lump `jle-prop`
  (model, axis, turn, sway, period, animation rate, scale, main joint) and, each frame, turns its
  root about the axis (a quaternion about the axis taken from the actor's own rotation, times that
  rotation, as Jak 1's `windmill-sail-idle` does), swings it (a sine over the period, the model's
  main joint staying where it is: Jak 1's hut lamps hang from it), and plays its animation with
  `(ja :num! (loop! rate))`. Its `actor-pause` is cleared: it moves when far away too, as Jak 1's.
- `<level>-j1-crate`, deriving Jak 3's `crate` (`engine/common-obs/crates.gc`) for what breaks:
  Jak 3's crate breaks it, spawns what it holds and plays its sounds and particles. It overrides
  `init-skel!` (the prop's model, the strength's `penetrated-by`, as `crate` does for its own
  looks), `init-collision!` (a sphere of the crate's size: the prop's model has no collision mesh,
  and `build-actor`'s `:gen-mesh` takes only one primitive a mesh) and `smush-update!` (the prop's
  scale kept as Jak's landing squashes it: Jak 1's buckets are half size).

**What Jak 1's code does** (`goal_src/jak1`), the motion each type gets (`JAK1_MOTIONS`; the
inspector's **Moves** changes it):

| Type | Jak 1's code | In the export |
|---|---|---|
| `windmill-sail` (village) | `windmill-sail-idle`: `quaternion-axis-angle!` about its x, a turn in 4800 ticks (16 s) once the sail is mended, 90000 before (`levels/village1/village-obs.gc`) | turns about x, 22.5 degrees a second |
| `sagesail` (the sage's hut) | the same about z, 3000 ticks (10 s) | about z, 36 degrees a second |
| `windspinner` | about y, 145.6 to 291.3 units a frame, with the wind | about y, 60 degrees a second |
| `hutlamp` (13 in the village) | a `joint-mod-set-local` on its joint, 1820.44 units (10 degrees) each way over a `cyclegen` of 900 ticks | swings 10 degrees about x over 3 s, from its main joint |
| `bladeassm` (beach) | a prebind function turning its joint about z, 3640.889 units a second (`levels/beach/beach-obs.gc`) | about z, 20 degrees a second |
| `windmill-one` (the beach's water wheels) | its idle animation at half speed (`seek! max 0.5`): the wheel, its belts and gears | its animation, rate 0.5 |
| `harvester` (beach) | its idle animation once its task is done | its animation, rate 1 |
| `lurkerm-tall-sail`, `lurkerm-short-sail` (jungle) | `quaternion-rotate-local-y!` 12743.111 units a second, the short one the other way, its animation at half speed (`levels/jungle/jungle-obs.gc`) | about y, 70 degrees a second (-70), its animation at 0.5 |
| `towertop` (the jungle's tower) | its idle animation, `seek! max 0.4` | its animation, rate 0.4 |

The rate of an animation is Jak 1's: the extractor writes its keys `speed` x 60 a second
(`decompiler/level_extractor/fr3_to_gltf.cpp`), the export plays them as fast
(`rate x keys a second / 60`, the art group's frames being 60 a second).

**What breaks**: Jak 1's crates (`crate`, and `barrel` and `bucket` deriving it,
`engine/common-obs/crates.gc`). A crate is kept by the conversion now, wearing its look's model
(`crate-wood`, `-iron`, `-steel`, `-darkeco`: its `crate-type`, wood by default, a crate holding a
scout fly iron and an iron one holding anything else wood, as Jak 1's `params-init` makes them,
`jak1_crate_look`), and what its `eco-info` holds converted to Jak
3's `pickup-type` (`engine/game/game-info-h.gc`): eco stays eco, orbs (Jak 1's `money`) become Jak
3's precursor orbs (`skill`), scout flies and power cells an orb each, nothing (Jak 3's crate's own
green eco at random) when it says nothing. Jak 1's steel crates (broken by yellow eco and the flut
flut) become iron ones: Jak 3's steel breaks only on the board, in a vehicle or as Dark Jak. The
inspector's **Breaks** changes the strength, what it holds and how many. A document whose levels of Jak 1
were converted before the crates were kept (2026-11-12) gets them with the engine's call
`add_jak1_crates` (`add_jak1_crates` in `crates/core/src/editor/levels.rs`: read from the library's
level, put under the document's group of the level's actors, one undo step).

A prop that moves keeps the box it collided by (an invisible box where it stands, as a piece of decor
colliding by its box: the harvesters); one that breaks has its sphere only, so that nothing stays
once it is broken. Jak cannot stand on a crate's sphere as on a box.

**What stays still, and why**:

- `mayorgears`: its model has no animation in the library (the extractor wrote none), and its gears
  turn by it.
- Platforms and bridges Jak stands on (`plat`, `plat-eco`, `plat-flip`, `ropebridge`,
  `precurbridge`, `accordian`, `logtrap`, `lurkerm-piston`): a moving actor needs a collision mesh
  that moves with it (`build-actor`'s `:gen-mesh` keeps one primitive a mesh, and Jak 1's models
  have several), and the decor's collision cannot move; they stay where Jak can walk on them.
- Doors (`maindoor`, `sidedoor`, `jng-iris-door`, `launcherdoor`) and the story's objects
  (`ecoventrock`, `lrocklrg`, `grottopole`, `flutflutegg`, `eggtop`, `warpgate`,
  `warp-gate-switch`, `mistycannon`, the mirrors and periscopes): they open or move on a task of
  Jak 1's story, which a level of Jak 3 does not have.
- `fishermans-boat`: a `rigid-body-platform` floating on the village's water, which Jak rides.
- The spring pads (`springbox`) already throw Jak up as decor (see [Bounce](#bounce)); their tarp
  does not play its animation.

## Deformation

Everything that bends needs a skeleton of its own:

- **The awnings and the temple and volcano bouncers**: their own animation. `smush` seeks the
  `idle` animation between frames 6 and 2 by Jak's horizontal distance (`bouncer.gc:146-171`), and
  `fire` plays from frame 6 to the end (186-194).
- **`base-plat`, `plat`** (`engine/common-obs/base-plat.gc:46-110`): a `'bonk` dips the whole
  platform 0.2 m, a rigid movement that needs a mesh prim and an art group.
- **`rigid-body-platform`** (`engine/common-obs/rigid-body-plat.gc:44-389`, in the VOCA DGO, not the
  common code): a body floating at the ocean's or a `water-actor`'s height, tilted by Jak's weight
  (`'ridden`) and by `'bonk`s; it sinks without water.
- **`vol-balance-plat`** (`volcano-obs.gc:571-800`): a body hanging from a chain of joints (4 to
  12), with two collision meshes.
- **`tpl-banner`** (`levels/temple/temple-obs2.gc:1930-1975`), **`wascity-flag-a`** to **`-d`**
  (`waswide-obs.gc:73-170`): a looping animation, no collision, no reaction to Jak.
- Joints turned by hits: the cactus of Spargus (290-317), the sway of `des-plant`
  (`des-cactus.gc:37-95`).

What each needs for a piece of decor is in [What the editor offers](#what-the-editor-offers); the
route is the one of [Breakable](#breakable).

## What was checked

- The engine's tests (`the_decors_behaviors`, `crates/core/src/io/game_export/tests.rs`) export a
  level with a slab of deadly ice, a cable Jak goes through, a pad that bounces and a ramp that
  launches. They check the extras, the actors (their place, their `spring-height`) and the code the
  export writes.
- The study above was made by reading jak-project's code (read only; nothing of it was changed).
- Jak 1's props: the tests `jak1_props_move_and_break`, `a_model_file_keeps_one_animation_retimed`
  and `jak1_props_exported_as_actors` (`crates/core/src/io/prop_actors.rs`), and
  `jak1_props_as_their_game_draws_them` (`crates/core/src/editor/levels.rs`). In the game (Jak 3
  v0.3.9, the editor's **Try in the game**, 2026-11-12), the beach of Jak 1 opened as it is: the
  water wheels turn with their belts, the blade assembly turns, a wooden crate of Jak 1 breaks under
  a spin kick and gives green eco, an iron one breaks under a dive and gives an orb, the models
  built by `build-actor` and drawn from the level's `.fr3`. Jak 1's village, beach and jungle
  converted and tried together: the village's windmill turns, its hut
  lamps swing from their hooks, a crate holding a scout fly (iron, Jak 1's look) stands a spin kick,
  breaks under a dive and gives an orb Jak picks up; a beach bucket breaks and gives green eco; the
  jungle's lurker sail turns and the tower's top plays its animation; a dark eco crate breaks and
  takes Jak 2 of his health.
- The bounce: Jak dropped on a spring pad of Jak 1's jungle (a bounce generated for the decor) is
  thrown 13 m up, in the game (the world above).
- **Not checked yet**: the generated propulsion code played in the game. The behaviors of the game's
  own objects (doors, board vents, elevators) were compiled against Jak 3's code before; it follows
  the same path, but has not been.
