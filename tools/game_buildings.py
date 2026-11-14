#!/usr/bin/env python3
"""How the game builds, level by level: the add-on's patterns.py
(tools/blender/jak_structure_creation_helper/patterns.py), from the command line.

  python tools/game_buildings.py --build                  # <library>/building-patterns.json (a minute)
  python tools/game_buildings.py --level ctysluma         # a level's pattern, in words
  python tools/game_buildings.py --level ctysluma --compare <prefab.glb>  # unlike the level's buildings?
  python tools/game_buildings.py --selftest
"""
import importlib.util, os, sys

_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "blender", "jak_structure_creation_helper", "patterns.py")
_spec = importlib.util.spec_from_file_location("jsc_patterns", _PATH)
patterns = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(patterns)

if __name__ == "__main__":
    sys.exit(patterns.main())
