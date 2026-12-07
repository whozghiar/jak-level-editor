#!/usr/bin/env python3
"""Builds a level from a layout drawn as a grid of characters, with the editor's own tools.

A layout is a JSON file (the one below is the built-in demo: two rooms of the industrial zone and
a canal bridge between them):

  {"cell": 16,
   "grid": ["RR.RR",
            "RRbRR"],
   "legend": {"R": {"kind": "prefab", "name": "ctyinda-floor-16m"},
              "b": {"kind": "prefab", "name": "Canal bridge", "offset": [-1.65, -0.78, 0]}},
   "walls": {"on": "R", "level": "ctyinda", "inset": 0.6, "prefab": "ctyinda-wall-18m", "module": 18}}

- `cell`: meters per character; the character of row r, column c stands at x = c * cell,
  z = r * cell (Y up). `.` and spaces are empty.
- `legend`: a character's placements, one or a list, each the arguments of the MCP tool `place`
  without `position` (`offset` [x, y, z] from the cell's middle; `yaw_deg`, `scale`... as `place`).
  The game's prefabs go by the names list_prefabs gives them (`Canal bridge`), the custom ones by
  theirs (`prefab-j3-ctyind-block-red`), the user's by their file's (`ctyinda-floor-16m`).
- `walls`: the cells whose characters are in `on` get a wall on every side facing an empty cell,
  the sides of a row or a column joined into one wall of copies of `prefab`, one every `module`
  meters (the editor only places: walls are prefabs, made in Blender), its front towards the cell,
  `inset` meters out of the cell's edge.

Usage (from the repository root):

  python tools/ai_level_builder.py [layout.json] --calls          the MCP calls, as JSON
  python tools/ai_level_builder.py [layout.json] --run [--view v.png [--eye X Z LX LZ]] [--save p.glb]
        builds it in a private editor (its own preferences: the user's editor, preferences and
        projects are left alone); --view: the picture of capture_view, all framed; --eye: also
        v-eye.png, the player's view (1.6 m above the ground) from (X, Z) towards (LX, LZ);
        --save: a project file
  python tools/ai_level_builder.py [layout.json] --blender out.py
        a Blender script: each prefab imported once into a collection, placed as collection
        instances (no mesh copied), in a new scene `jle-layout`; run it with the Blender MCP's
        execute_blender_code or `blender -b --python out.py`
  python tools/ai_level_builder.py --selftest
"""

import argparse
import glob
import json
import os
import socket
import subprocess
import sys
import tempfile
import time

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(REPO, "tools"))
import editor_library  # noqa: E402
EMPTY = '. '
DEMO = {
  'cell': 16,
  'grid': ['RR.RR', 'RRbRR'],
  'legend': {'R': {'kind': 'prefab', 'name': 'ctyinda-floor-16m'},
             'b': {'kind': 'prefab', 'name': 'Canal bridge', 'offset': [-1.65, -0.78, 0]}},  # its deck flush with the floors
  'walls': {'on': 'R', 'level': 'ctyinda', 'inset': 0.6, 'prefab': 'ctyinda-wall-18m', 'module': 18},
}
# a side of a cell: (dr, dc) towards the neighbour, and the yaw that turns a wall's front (+z) inwards
SIDES = {(-1, 0): 0.0, (1, 0): 180.0, (0, -1): 90.0, (0, 1): -90.0}


def char_at(grid, r, c):
  return grid[r][c] if 0 <= r < len(grid) and 0 <= c < len(grid[r]) else ' '


def placements(layout):
  """The legend's placements: place arguments with their position."""
  cell, items = layout['cell'], []
  for r, row in enumerate(layout['grid']):
    for c, ch in enumerate(row):
      if ch in EMPTY:
        continue
      if ch not in layout['legend']:
        raise SystemExit(f'row {r}, column {c}: {ch!r} is not in the legend')
      entries = layout['legend'][ch]
      for e in entries if isinstance(entries, list) else [entries]:
        e = dict(e)
        dx, dy, dz = e.pop('offset', (0, 0, 0))
        items.append(dict(e, position=[c * cell + dx, dy, r * cell + dz]))
  return items


def walls(layout):
  """The walls: [(middle [x, y, z], length, yaw_deg, axis (1, 0) along x or (0, 1) along z)]."""
  spec = layout.get('walls')
  if not spec:
    return []
  grid, cell, inset = layout['grid'], layout['cell'], spec.get('inset', 0.6)
  runs = {}  # (side, line) -> cells along it
  for r, row in enumerate(grid):
    for c, ch in enumerate(row):
      if ch not in spec['on']:
        continue
      for (dr, dc) in SIDES:
        if char_at(grid, r + dr, c + dc) in EMPTY:
          key = ((dr, dc), r if dr else c)
          runs.setdefault(key, []).append(c if dr else r)
  out = []
  for ((dr, dc), line), along in sorted(runs.items()):
    along.sort()
    start = along[0]
    for i, a in enumerate(along):
      if i + 1 < len(along) and along[i + 1] == a + 1:
        continue
      mid, n = (start + a) / 2 * cell, a - start + 1
      out_by = cell / 2 + inset
      if dr:  # a side facing -z or +z: the wall runs along x
        middle, axis = [mid, 0, line * cell + dr * out_by], (1, 0)
      else:
        middle, axis = [line * cell + dc * out_by, 0, mid], (0, 1)
      out.append((middle, n * cell + 2 * inset, SIDES[(dr, dc)], axis))
      if i + 1 < len(along):
        start = along[i + 1]
  return out


def wall_copies(layout):
  """The walls as copies of their prefab: [(name, position, yaw_deg)]"""
  spec = layout.get('walls') or {}
  out = []
  for middle, length, yaw, (ax, az) in walls(layout):
    if 'prefab' not in spec:
      continue
    n = max(1, round(length / spec.get('module', layout['cell'])))
    for i in range(n):
      t = (i + 0.5) / n * length - length / 2
      out.append((spec['prefab'], [middle[0] + ax * t, middle[1], middle[2] + az * t], yaw))
  return out


def calls(layout):
  """The MCP calls that build the layout: [{"tool", "args"}]."""
  items = placements(layout) + [{'kind': 'prefab', 'name': n, 'position': p, 'yaw_deg': y}
                                for n, p, y in wall_copies(layout)]
  return [{'tool': 'place_many', 'args': {'items': items}}]


class Editor:
  """A hidden editor of its own: its remote control on `port`, preferences in a temporary folder."""

  def __init__(self, port, library, window):
    exe = next((p for p in (os.path.join(REPO, 'target', prof, 'jak-level-editor' + ('.exe' if os.name == 'nt' else ''))
                            for prof in ('release', 'debug')) if os.path.isfile(p)), None)
    if not exe:
      raise SystemExit('build the editor first (the build-and-test skill)')
    self.prefs = tempfile.mkdtemp(prefix='jle-builder-')
    # a window draws the view capture_view needs; its web view's data of its own (one shared with
    # the user's editor would keep it from appearing)
    env = dict(os.environ, JLE_PREFS_DIR=self.prefs, WEBVIEW2_USER_DATA_FOLDER=os.path.join(self.prefs, 'wv2'))
    self.proc = subprocess.Popen([exe, '--remote-port', str(port), '--library', library] + ([] if window else ['--hidden']),
                                 env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for _ in range(300):
      try:
        self.sock = socket.create_connection(('127.0.0.1', port), timeout=1)
        break
      except OSError:
        time.sleep(0.2)
    else:
      self.close()
      raise SystemExit('the editor did not start')
    self.sock.settimeout(600)
    self.f, self.n = self.sock.makefile('rwb'), 0
    for _ in range(50):
      try:
        with open(os.path.join(self.prefs, 'remote.json'), encoding='utf-8') as f:
          self.token = json.load(f)['token']
          break
      except (OSError, ValueError, KeyError):
        time.sleep(0.1)
    else:
      self.close()
      raise SystemExit('the editor wrote no remote.json')

  def call(self, tool, args, check=True):
    self.n += 1
    self.f.write((json.dumps({'id': self.n, 'tool': tool, 'args': args, 'token': self.token}) + '\n').encode())
    self.f.flush()
    while True:
      a = json.loads(self.f.readline())
      if a.get('id') == self.n:
        break
    if not a.get('ok') and check:
      raise SystemExit(f'{tool}: {a.get("error")}')
    return a

  def close(self):
    self.proc.terminate()
    try:
      self.proc.wait(timeout=30)
    except subprocess.TimeoutExpired:
      self.proc.kill()


def capture(e, path):
  for _ in range(60):  # the window's view answers once it is up
    a = e.call('capture_view', {'width': 1280, 'height': 720}, check=False)
    if a.get('ok'):
      break
    time.sleep(1)
  if a.get('ok') and a.get('image'):
    import base64
    with open(path, 'wb') as f:
      f.write(base64.b64decode(a['image']))
    print('view', path)
  else:
    print('capture_view:', a.get('error'))


def run(layout, port, library, view, save, eye=None):
  e = Editor(port, library, window=bool(view))
  try:
    for _ in range(900):  # the library's index
      if not e.call('get_status', {})['result']['document'].get('loading'):
        break
      time.sleep(0.2)
    e.call('new_level', {'discard_changes': True})  # its own empty document
    for c in calls(layout):
      a = e.call(c['tool'], c['args'])['result']
      errors = [n['error'] for n in a.get('nodes', []) if 'error' in n] if isinstance(a, dict) else None
      print(f"{c['tool']:16s} ok{'; errors: ' + json.dumps(errors) if errors else ''}")
    if view:
      e.call('select', {'ids': []})
      e.call('set_camera', {'frame': 'all'})
      capture(e, view)
      if eye:  # rule 3 of docs/mcp.md: the player's view, 1.6 m above the ground under the eye
        x, z, lx, lz = eye
        hit = e.call('raycast', {'origin': [x, 200, z]})['result']
        y = (200 - hit['distance'] if hit.get('hit') else 0) + 1.6
        e.call('set_camera', {'position': [x, y, z], 'look_at': [lx, y, lz]})
        capture(e, os.path.splitext(view)[0] + '-eye.png')
    if save:
      e.call('save_project', {'path': os.path.abspath(save)})
      print('saved', save)
  finally:
    e.close()


def prefab_path(library, name):
  slug = name.lower().replace(' ', '-')  # a game's prefab: 'Canal bridge' is game/jak3/ctygenb/canal-bridge.glb
  game = sorted(glob.glob(os.path.join(library, 'prefabricated', 'game', '*', '*', slug + '.glb')))
  for p in [os.path.join(library, 'prefabricated', name + '.glb'), *game,
            os.path.join(library, 'models', name, name + '.glb')]:
    if os.path.isfile(p):
      return p
  raise SystemExit(f'no prefab or model {name!r} in {library}')


def blender_script(layout, library):
  """A bpy script placing the layout's prefabs and models as collection instances."""
  todo, skipped = [], []
  for it in placements(layout):
    if it.get('kind') in ('prefab', 'model'):
      todo.append((it['name'], it['position'], it.get('yaw_deg', 0.0)))
    else:
      skipped.append(it.get('kind'))
  if walls(layout) and 'prefab' not in (layout.get('walls') or {}):
    skipped.append('wall')
  todo += wall_copies(layout)
  paths = {name: prefab_path(library, name).replace('\\', '/') for name, _, _ in todo}
  return f'''# made by tools/ai_level_builder.py; skipped (no Blender equivalent): {sorted(set(skipped))}
import bpy, math
PATHS = {json.dumps(paths, indent=1)}
TODO = {json.dumps(todo)}
meshes_before = len(bpy.data.meshes)
assets = {{}}
for name, path in PATHS.items():
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    coll = bpy.data.collections.new("jle-asset-" + name)
    for ob in set(bpy.data.objects) - before:
        for c in list(ob.users_collection):
            c.objects.unlink(ob)
        coll.objects.link(ob)
    assets[name] = coll
scene = bpy.data.scenes.new("jle-layout")
for name, (x, y, z), yaw in TODO:
    ob = bpy.data.objects.new(name, None)
    ob.instance_type, ob.instance_collection = "COLLECTION", assets[name]
    ob.location = (x, -z, y)  # the editor's Y up is Blender's Z up
    ob.rotation_euler = (0, 0, math.radians(yaw))
    scene.collection.objects.link(ob)
print("JLE_LAYOUT", len(TODO), "instances of", len(assets), "assets,",
      len(bpy.data.meshes) - meshes_before, "meshes imported, in scene", scene.name)
'''


def selftest():
  c = calls(DEMO)
  items = c[0]['args']['items']
  copies = wall_copies(DEMO)
  assert len(c) == 1 and items[9:] == [{'kind': 'prefab', 'name': n, 'position': p, 'yaw_deg': y} for n, p, y in copies]
  items = items[:9]
  assert [i['name'] for i in items].count('ctyinda-floor-16m') == 8
  assert items[0]['position'] == [0, 0, 0] and items[-1]['position'] == [64, 0, 16]
  assert items[6]['position'] == [32 - 1.65, -0.78, 16]  # the bridge, by its offset
  w = walls(DEMO)
  lengths = sorted(round(x[1] - 2 * 0.6) for x in w)
  assert lengths == [16, 16, 32, 32, 32, 32, 32, 32], lengths  # the gap's sides are one cell long
  north = [x for x in w if x[2] == 0.0]
  assert all(abs(x[0][2] - (-8.6)) < 1e-9 for x in north), north  # out of the edge by the inset
  assert len(copies) == sum(max(1, round(x[1] / 18)) for x in w)  # one copy every module
  print('selftest ok')


def main():
  ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
  ap.add_argument('layout', nargs='?', help='a layout JSON (the built-in demo by default)')
  ap.add_argument('--calls', action='store_true')
  ap.add_argument('--run', action='store_true')
  ap.add_argument('--view')
  ap.add_argument('--save')
  ap.add_argument('--eye', type=float, nargs=4, metavar=('X', 'Z', 'LOOK_X', 'LOOK_Z'),
                  help="with --view: also the player's view from (X, Z) towards (LOOK_X, LOOK_Z)")
  ap.add_argument('--blender', metavar='OUT_PY')
  ap.add_argument('--library', default=editor_library.library())
  ap.add_argument('--port', type=int, default=47897)
  ap.add_argument('--selftest', action='store_true')
  a = ap.parse_args()
  if a.selftest:
    return selftest()
  layout = DEMO
  if a.layout:
    with open(a.layout, encoding='utf-8') as f:
      layout = json.load(f)
  if a.calls:
    print(json.dumps(calls(layout), indent=1))
  if a.blender:
    with open(a.blender, 'w', encoding='utf-8') as f:
      f.write(blender_script(layout, a.library))
    print('wrote', a.blender)
  if a.run:
    run(layout, a.port, a.library, a.view, a.save, a.eye)
  if not (a.calls or a.blender or a.run):
    ap.print_help()


if __name__ == '__main__':
  sys.exit(main())
