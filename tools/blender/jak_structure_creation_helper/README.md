# Jak Structure Creation Helper

A Blender add-on (Blender 4.2 or later) for modeling what Jak Level Editor's levels need and the
game lacks. It lays the extracted levels' textures as the game lays them, adds parts at the game's
sizes and the levels' own pieces, makes the collision and exports a prefab into the editor's
library. Placing, varying and arranging the game's own buildings stays the editor's job.

For users, [docs/blender-addon.md](../../../docs/blender-addon.md) explains how to install and use
it, with an example from Blender to the game.

## For developers

| File | What it holds |
|---|---|
| `__init__.py` | the interface: the sidebar's Jak tab, its panels and operators |
| `core.py` | the texture index, the game's materials and pieces, UV as the game maps, collision, export; also used by `tools/blender_kit.py` |
| `patterns.py` | the game's buildings measured level by level (`building-patterns.json`, `--compare`); `tools/game_buildings.py` runs it |
| `blender_manifest.toml` | the extension's manifest |

From the repository's folder:

```sh
# the package to install (Install from Disk)
blender --command extension build --source-dir tools/blender/jak_structure_creation_helper --output-dir dist
# the self-checks: the collision (Blender), the measures (any Python with numpy)
blender -b --factory-startup --python-expr "import sys; sys.path.insert(0, 'tools/blender'); from jak_structure_creation_helper import core; core.selftest()"
python tools/game_buildings.py --selftest
# the pictures of docs/blender-addon.md (docs/captures/blender/); --export also writes the footbridge
blender --factory-startup --enable-event-simulate --window-geometry 0 0 1600 900 --python tools/capture_blender.py
```

After a change, build the package again and reinstall it in Blender.
