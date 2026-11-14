"""The pictures of the Blender add-on Jak Structure Creation Helper's page (docs/blender-addon.md),
in docs/captures/blender/. Blender with factory settings (your preferences untouched), the add-on
taken from the repository; the page's example built with the add-on's buttons: a wooden footbridge
for the slums, 31 m long and 12 m up between two buildings, on two of the slums' stone pillars; its
panels captured, its collision made, then exported as the prefab `slum-footbridge` (--export) and
Blender closed without writing anything else (not even its quit.blend):

  blender --factory-startup --enable-event-simulate --window-geometry 0 0 1600 900 \
      --python tools/capture_blender.py -- [--library <library>] [--out <folder>] [--export]

The library (the game's prefabs built by tools/level_prefabs/game_build.py, tools/game_textures.py's index and tools/game_buildings.py's
measures built) is only read, but for --export; the add-on's picture cache
(<library>/textures-cache/) may grow. --enable-event-simulate lets the script open the sidebar's Jak
tab, which Blender's Python cannot set: the window then ignores the real mouse and keyboard until it
closes."""
import argparse, math, os, sys, traceback

import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(REPO, "tools", "blender"))
import jak_structure_creation_helper as J  # noqa: E402

ap = argparse.ArgumentParser()
ap.add_argument("--library", default=os.path.join(REPO, "library"))
ap.add_argument("--out", default=os.path.join(REPO, "docs", "captures", "blender"))
ap.add_argument("--export", action="store_true", help="export the footbridge into the library's prefabs")
ARGS = ap.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
os.makedirs(ARGS.out, exist_ok=True)

bpy.context.preferences.view.show_splash = False
J.register()
for o in list(bpy.data.objects):
    bpy.data.objects.remove(o)


def view3d():
    win = bpy.context.window_manager.windows[0]
    area = next(a for a in win.screen.areas if a.type == "VIEW_3D")
    return win, area, next(r for r in area.regions if r.type == "WINDOW"), next(r for r in area.regions if r.type == "UI")


def op(name, **kw):
    win, area, region, _ = view3d()
    with bpy.context.temp_override(window=win, area=area, region=region, scene=win.scene):
        return getattr(bpy.ops.jsc, name)(**kw)


def part(kind, at, **settings):
    s = bpy.context.scene.jsc
    for k, v in settings.items():
        setattr(s, k, v)
    bpy.context.scene.cursor.location = at
    op("part", kind=kind)
    return bpy.context.view_layer.objects.active


SUBS = [J.JSC_PT_textures, J.JSC_PT_build, J.JSC_PT_collision]


def panels(closed, n=[0]):
    """the add-on's sub-panels registered again under new names (Blender keeps a panel's folding by
    its name), in their order, the `closed` ones folded"""
    n[0] += 1
    for c in SUBS:
        bpy.utils.unregister_class(c)
    originals = (J.JSC_PT_textures, J.JSC_PT_build, J.JSC_PT_collision)
    SUBS[:] = [type(f"{c.__name__}_{n[0]}", (c,), {"bl_idname": f"{c.__name__}_{n[0]}",
                                                   "bl_options": {"DEFAULT_CLOSED"} if c in closed else set()})
               for c in originals]
    for c in SUBS:
        bpy.utils.register_class(c)


def shot(name, sidebar=False):
    """the window, or its sidebar alone (cut out of the window's picture)"""
    win, area, _, ui = view3d()
    path = os.path.join(ARGS.out, name)
    with bpy.context.temp_override(window=win, area=area):
        bpy.ops.screen.screenshot(filepath=path)
    if sidebar:
        im = bpy.data.images.load(path)
        w, h = im.size
        px = np.empty(w * h * 4, dtype=np.float32)
        im.pixels.foreach_get(px)
        # the tabs (24 px at the right) left out; image rows go from the bottom, as region.y does
        x0, y0, cw, ch = ui.x, ui.y, ui.width - 24, ui.height
        crop = px.reshape(h, w, 4)[y0:y0 + ch, x0:x0 + cw].copy()
        out = bpy.data.images.new(name, cw, ch)
        out.pixels.foreach_set(crop.ravel())
        out.filepath_raw, out.file_format = path, "PNG"
        out.save()
        bpy.data.images.remove(im)
        bpy.data.images.remove(out)
    print("JSC picture", path)


LENGTH, WIDTH, HIGH = 31.2, 3.0, 12.0   # the footbridge: between two facades 31 m apart, 12 m up


def along_x(objs):
    """the game's pieces laid along the footbridge (X) when they came across it, turned around their
    middle"""
    bpy.context.view_layer.update()  # their matrices, once placed
    for o in objs:
        pts = [o.matrix_world @ Vector(c) for c in o.bound_box]
        lo = Vector([min(p[i] for p in pts) for i in range(3)])
        hi = Vector([max(p[i] for p in pts) for i in range(3)])
        if hi.y - lo.y > hi.x - lo.x:
            mid = (lo + hi) / 2
            o.matrix_world = Matrix.Translation(mid) @ Matrix.Rotation(math.pi / 2, 4, "Z") @ Matrix.Translation(-mid) @ o.matrix_world


def add_all(kind, spots, **settings):
    out = []
    for at in spots:
        part(kind, at, **settings)
        out += list(bpy.context.selected_objects)
    return out


def build():
    """the footbridge, with the add-on's buttons: a floor slab in the slums' dirty wood, the game's
    wooden beams under it, the game's railings on both sides, two of the slums' stone pillars under
    it; Jak's size on it"""
    s = bpy.context.scene.jsc
    s.library = ARGS.library
    s.game, s.level, s.role, s.search = "jak3", "ctysluma", "wood", "city-dirtywood"
    s.zone = "ctysluma"
    deck = part("SLAB", (0, 0, HIGH), part_length=LENGTH, part_width=WIDTH)
    s.active = next(i for i, r in enumerate(s.results) if r.name == "city-dirtywood")
    for o in bpy.context.scene.objects:
        o.select_set(False)
    deck.select_set(True)
    bpy.context.view_layer.objects.active = deck
    op("apply")
    n = 4  # the beams four a side, at the game's length: never stretched far from it
    beams = add_all("BEAM", [(-LENGTH / 2 + (i + 0.5) * LENGTH / n, y, HIGH - 0.9) for i in range(n) for y in (-1.1, 1.1)],
                    part_length=LENGTH / n)
    along_x(beams)
    k = 12  # the railings, the slums' slatted ones, side by side
    rails = add_all("RAILING", [(-LENGTH / 2 + (i + 0.5) * LENGTH / k, y, HIGH) for i in range(k) for y in (-1.35, 1.35)],
                    part_length=LENGTH / k)
    along_x(rails)
    pillars = add_all("POST", [(x, 0, 0) for x in (-8.0, 8.0)], part_height=HIGH - 0.4)
    for o in bpy.context.scene.objects:
        o.select_set(o in pillars)
    s.weather_deg = 1.5
    op("weather")
    part("JAK", (3.0, 0, HIGH))
    for o in bpy.context.scene.objects:
        o.select_set(False)
    bpy.context.view_layer.objects.active = None
    op("previews")


def script():
    win, area, region, ui = view3d()
    sp = area.spaces[0]
    sp.show_region_ui = True
    sp.shading.type = "MATERIAL"
    sp.overlay.show_floor = True
    bpy.context.scene.cursor.location = (0, 0, 0)
    yield 1.0
    build()
    r3 = sp.region_3d
    r3.view_perspective = "PERSP"
    r3.view_rotation = Euler((math.radians(72), 0, math.radians(-20))).to_quaternion()
    with bpy.context.temp_override(window=win, area=area, region=region):
        bpy.ops.view3d.view_all()
    r3.view_distance *= 0.7
    # what the sidebar would cover moved to its left
    r3.view_location += r3.view_rotation @ Vector((0.14 * r3.view_distance, 0, 0))
    yield 0.5
    for _ in range(8):  # the sidebar's tabs turned to Jak (Ctrl + wheel over them)
        _, _, _, ui = view3d()
        if ui.active_panel_category == "Jak":
            break
        x, y = ui.x + ui.width - 8, ui.y + ui.height - 40
        win.event_simulate(type="MOUSEMOVE", value="NOTHING", x=x, y=y)
        win.event_simulate(type="WHEELDOWNMOUSE", value="PRESS", x=x, y=y, ctrl=True)
        yield 0.4
    # the mouse out of the way, over the 3D view's empty top left
    win.event_simulate(type="MOUSEMOVE", value="NOTHING", x=area.x + 300, y=area.y + area.height - 150)
    # the outliner folded to its collections
    outliner = next(a for a in win.screen.areas if a.type == "OUTLINER")
    with bpy.context.temp_override(window=win, area=outliner,
                                   region=next(r for r in outliner.regions if r.type == "WINDOW")):
        bpy.ops.outliner.show_one_level(open=False)
    yield 6.0  # the shaders compiled
    shot("overview.png")
    shot("textures.png", sidebar=True)
    panels(closed={J.JSC_PT_textures, J.JSC_PT_collision})
    yield 1.0
    # the sidebar scrolled down to the building's box (the wheel over it)
    _, _, _, ui = view3d()
    for _ in range(14):
        win.event_simulate(type="WHEELDOWNMOUSE", value="PRESS", x=ui.x + ui.width // 2, y=ui.y + ui.height // 2)
    win.event_simulate(type="MOUSEMOVE", value="NOTHING", x=area.x + 300, y=area.y + area.height - 150)
    yield 1.0
    shot("build.png", sidebar=True)
    for o in bpy.context.scene.objects:
        o.select_set(False)
    op("collision")
    s = bpy.context.scene.jsc
    s.export_name = "slum-footbridge"
    panels(closed={J.JSC_PT_textures, J.JSC_PT_build})
    yield 1.5
    shot("collision.png")
    if ARGS.export:
        s.export_target, s.replace = "PREFAB", True
        for o in bpy.context.scene.objects:
            o.select_set(False)
        op("export")
        print("JSC exported", s.export_name)


def run():
    steps = script()

    def tick():
        try:
            return next(steps)
        except StopIteration:
            code = 0
        except Exception:
            traceback.print_exc()
            code = 1
        sys.stdout.flush()
        os._exit(code)  # no quit.blend, no preferences written

    bpy.app.timers.register(tick, first_interval=1.0)


run()
