# Jak 1, Jak II and Jak 3 Object Helper

Three Blender add-ons (Blender 4.2 or later), one per game, built from this one package. Each
models what Jak Level Editor's levels need and its game lacks: it lays the extracted levels'
textures as the game lays them, adds parts at the game's sizes and the levels' own pieces, makes
the collision with the game's surfaces and events, and exports a prefab into the editor's library.
Placing, varying and arranging stays the editor's job.

For users, [docs/blender-addon.md](../../../docs/blender-addon.md) explains how to install and use
them, with an example from Blender to the game.

## For developers

| File | What it holds |
|---|---|
| `__init__.py` | the interface: the sidebar's tab of the game, its panels and operators |
| `core.py` | the texture index, the game's materials and pieces, UV as the game maps (Cube project, Fit faces, Randomize UV), Set to floor and Copies along the curve, collision, the prefab check, export; also used by `tools/blender_kit.py` |
| `patterns.py` | the game's buildings measured level by level (`building-patterns.json`, `--compare`); `tools/game_buildings.py` runs it |
| `games/jak1.py`, `jak2.py`, `jak3.py` | each game's profile: its collision surfaces, modes and events (its `pat-h.gc`), the words that tell a texture's surface, Jak's jump and step heights, a texture's usual repeat (`MPR`) and its parts' sizes (`PARTS`, measured on the game's pieces), how the editor names its textures |
| `games/__init__.py` | the add-on's game (`_game.py`, written by the build) and what the level builder can write of it |
| `../build_addons.py` | builds the three extensions, each with its own id, name and manifest |

From the source folder (no `_game.py`), the package shows every game and keeps the prefix `jsc`:
that is how `tools/blender_kit.py` uses it (`tools/capture_blender.py` installs the built Jak 3 one). A built add-on uses
`jsc1`, `jsc2` or `jsc3` for its operators, panels and properties, so two of them installed side by
side never clash.

From the repository's folder:

```sh
# the three packages to install (Install from Disk), checked by Blender when it is found
python tools/blender/build_addons.py --validate
# the self-checks: the profiles (against an OpenGOAL checkout's pat-h.gc: --goal-src, ../jak-project by
# default) and the build; the collision (Blender); the measures
python tools/blender/build_addons.py --selftest
# each add-on from end to end, the three installed side by side in a throwaway Blender user folder:
# texture, Cube project, parts, Set to floor, Copies along the curve, collision, check, export (--games, --keep DIR)
python tools/blender/build_addons.py --test
# the profiles' measured values (repeat, parts) printed again from the library's texture index
python tools/blender/build_addons.py --measure
blender -b --factory-startup --python-expr "import sys; sys.path.insert(0, 'tools/blender'); from jak_structure_creation_helper import core; core.selftest()"
python tools/game_buildings.py --selftest
# the pictures of docs/blender-addon.md (docs/captures/blender/, docs/gifs/blender-*.gif), with the Jak 3
# add-on built and installed into a throwaway Blender user folder; --export also writes the footbridge
python tools/capture_blender.py
```

After a change, build the packages again and reinstall the add-on in Blender.

The UV tools, Set to floor, Copies along the curve and the prefab check follow Theory-box's
[Jak 1 Level Builder Tool](https://github.com/Theory-box/Jak-1-Level-Builder-Tool) (its `uv_tools.py`,
`object_tools.py` and `audit.py`), adapted to objects for the editor and to the three games.
