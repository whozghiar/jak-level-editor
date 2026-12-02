# The AI pipeline: what an assistant builds with, and the rules it keeps

This page is for an AI assistant building levels with Jak Level Editor. It lists the tools it has,
how they fit together and the rules it must never break. Each rule links to the page that explains
it; the editor's MCP tools and the four building rules are in [mcp.md](mcp.md).

## How a level is made

Levels are assembled **in the editor** from the games' own geometry: the levels of Jak 3, Jak II
and Jak and Daxter extracted from the user's discs, their decor, their prefabs (a building of the
game placed as a `variant` of itself) and the custom prefabs in a zone's style. The editor only
places: walls, floors, houses and anything else the game lacks are modeled in Blender, with the
game's own textures and pieces, and handed to the editor as a prefab. A level
assembled in Blender would lose what the editor keeps on each element: the game's lighting (`og_tod`),
collision, actors and kind (`og_kind`). See [architecture.md, *Files*](architecture.md#21-files).

```text
text request ──► MCP jak-level-editor ──► the editor (place_many, terrain, set_zone...)
                       ▲                                   │
 tools/ai_level_builder.py (grid ─► calls)                 ├─► capture_view (check)
                                                           └─► save_project / export_level (when asked)
 picture ──► reference_image ──► list_prefabs ──► place_many (the level's buildings, each a variant)
 what the game lacks ──► MCP blender ──► blender_kit (piece, building, kit_prefab)
                                       └─► library/prefabricated/<name>.glb ──► place / place_many
```

## The tools

| Tool | What it gives | Where it is explained |
|---|---|---|
| MCP server `jak-level-editor` | every editing tool of the editor | [mcp.md, *Every tool*](mcp.md#9-every-tool), skill `level-building-mcp` |
| MCP tools `reference_image`, `place` with `variant` and `mirror` | the user's picture and its main colors, shown to the assistant; a building of the game placed as another variant of itself, mirrored or not | [mcp.md, *Build what a picture shows*](mcp.md#build-what-a-picture-shows), skill `skill-image-to-building` |
| MCP server `blender` | Python in a running Blender 5.2 (Blender Lab's server, port 9877) | skill `skill-blender-context` |
| `tools/ai_level_builder.py` | a grid of characters turned into the editor's calls, or into Blender collection instances | skill `skill-modular-snapping` |
| `tools/game_textures.py` | the game's textures by role, level and color, with the pieces that wear them (index in `library/textures-index.json`) | skill `skill-style-match`, *Every part its texture* |
| `tools/game_buildings.py` | how each level's buildings are made (pieces, sizes, budget, textures and how they are laid), measured on the game's; `--compare` checks a prefab against them | skill `skill-zone-design`, *How the game builds, measured* |
| `tools/blender_kit.py` | the building blocks of a model in Blender: the level's pieces and buildings (`piece`, `building`), the game's textures laid as the game lays them, decals, collision on every part, export (`kit_prefab`) | its docstring, skills `skill-zone-design` and `skill-image-to-building` |
| `tools/level_prefabs/` | the prefabs the editor ships: sets composed of a level's pieces (`recipes_<set>.py`), the grounds' details (`recipes_details.py`), built in Blender (`run_build.py`, `game_build.py`), looked at in a private editor (`editor.py`, `review.py`) | `engine.py`'s docstring, [architecture.md, *How the shipped prefabs are made*](architecture.md#how-the-shipped-prefabs-are-made) |
| Add-ons built from `tools/blender/jak_structure_creation_helper/` | the Jak 1, Jak II and Jak 3 Object Helpers (`tools/blender/build_addons.py`), the same for a person in Blender's sidebar (a tab per game); its `core.py` and `patterns.py` are what `blender_kit.py` and `game_buildings.py` run | [blender-addon.md](blender-addon.md) |
| `.agents/skills/blender-agent-skills/` | Blender skills imported from EL4CTEO/blender-skills (`blender-core`, `blender-asset-qa`...): generic, the game's rules come first | their README |
| Skill `skill-image-to-building` | a building from a picture: its structure, the game's textures, collision on every part | its `SKILL.md` |
| Skill `skill-style-match` | a level's look on new geometry, the editor's or Blender's | its `SKILL.md` |
| Skill `skill-zone-design` | the design language of the three games and one entry per zone: shapes, textures, the game's sizes | its `SKILL.md`, `jak1.md`, `jak2.md`, `jak3.md`; every level's code in `levels-jak1.md`, `levels-jak2.md`, `levels-jak3.md` |

The skills are in `.agents/skills/jak-level-editor-skills/`; `npx yarn skills:link` (after
`git submodule update --init`) links them into `.claude/skills/`.

## Rules never to break

| Rule | Why | Explained in |
|---|---|---|
| Nothing of the game in git: the library, projects, exports, prefabs and `.glb` made from them stay out | they hold Sony's data | [.gitignore](../.gitignore) |
| A prefab the editor ships changed or deleted: its recipe updated (`cargo run -p jak-level-editor-core --bin prefab-recipes -- update <filter>`) or deleted, in `data/prefabs/` | the editor bakes the recipes into every user's library: a recipe left alone brings a deleted prefab back, and nobody receives the change | [architecture.md, *Prefab recipes*](architecture.md#prefab-recipes-dataprefabsjson) |
| Save and export only when the user asks; projects go to `library/projects/<name>/`, exports to `library/exports/<project>/` | the user's work is theirs to keep or discard | [mcp.md, *Save and export*](mcp.md#save-and-export-only-when-the-user-asks) |
| The four building rules: no crumbs in prefabs, facades seen from the front only, look before reporting, build like the level | the result must hold up at the player's height | [mcp.md, *The four rules*](mcp.md#7-the-four-rules) |
| Build in rule 4's order: the level's own buildings (`place` with a `variant`), then the custom prefabs of its zone, a model made in Blender only where it has none; check a modeled prefab with `game_buildings.py --compare` | the user found hand-modeled buildings too heavy and off the game's look; the editor places, Blender models | [mcp.md, *Rule 4*](mcp.md#rule-4-build-like-the-level), skill `skill-zone-design`, *How the game builds, measured* |
| Meters, Y up; a prefab's pivot at the bottom center of its bounds | modules line up and stand on the ground | [architecture.md, *Prefab*](architecture.md#prefab-glb), skill `skill-modular-snapping` |
| Materials are the game's textures, lighting its vertex colors: no shaders to assign | the game's renderer draws everything | skill `skill-style-match` |
| Blender models: glTF Binary, meters, at the origin, Base Color images of 1024 px or less, modifiers applied | what the editor checks when it imports one | [user-guide.md, *Your own models*](user-guide.md#your-own-models-from-blender) |
| In Blender, work in a scene of your own and never save over the user's file | the open file is the user's | skill `skill-blender-context` |
| Tests run on a private editor (`ai_level_builder.py --run`) or a new document, never on the user's projects | the user's work stays as it was | [below](#the-test-without-risk) |

## The test without risk

Two rooms of the industrial zone and a canal bridge between them. They use three of the
library's real assets: the prefab `ctyinda-floor-16m`, the game's prefab `Canal bridge`, and walls
(`build_structure` of `ctyinda` in the editor, the prefab `ctyinda-wall-18m` in Blender).

> [!WARNING]
> The editor no longer has `build_structure`, but `ai_level_builder.py`'s `--calls` and `--run`
> still send it for the walls: `--run` stops with an error at the first wall, after `place_many`,
> until the script places a wall prefab instead. `--selftest` and `--blender` are not affected.

```text
python tools/ai_level_builder.py --selftest
python tools/ai_level_builder.py --run --view <scratch>/layout-editor.png --eye 4 4 40 16
python tools/ai_level_builder.py --blender <scratch>/layout_blender.py
```

1. `--selftest` prints `selftest ok`.
2. `--run` starts an editor of its own: its own preferences, an empty document, nothing saved.
   It answers `place_many ok` with no errors, then stops at the walls (see above). Once the script
   places wall prefabs, the picture shows both rooms closed by their walls, open where the bridge
   joins them. `layout-editor-eye.png` is
   the player's view (1.6 m above the floor) from the first room towards the bridge. Its deck is
   flush with the floors (0.8 m), thanks to the legend's `offset`: the bridge prefab's pivot is
   not under its deck.
3. Run the Blender script through the `blender` MCP server (`execute_blender_code`), or with
   `blender -b --python`. It prints `JLE_LAYOUT 23 instances of 3 assets, 38 meshes imported, in
   scene jle-layout`. The meshes are imported once and the instances share them. Delete the scene
   `jle-layout` afterwards.
