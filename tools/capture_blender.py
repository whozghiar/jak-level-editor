"""The pictures of the Blender add-ons' page (docs/blender-addon.md): its screenshots in
docs/captures/blender/ and its GIFs docs/gifs/blender-*.gif, taken in Blender with the Jak 3 add-on as
built (tools/blender/build_addons.py) and installed into a throwaway Blender user folder (yours is
untouched). The page's example is built with the add-on's buttons: a wooden footbridge for the slums,
31 m long and 12 m up between two buildings, on two of the slums' stone pillars; its panels captured,
its collision made and checked; then each GIF's action, step by step:

  python tools/capture_blender.py [--library <library>] [--out <folder>] [--gifs <folder>] [--export]

Needs Pillow (crops, captions, GIFs) and Blender 4.2 or later (the newest under Program Files, or
--blender). The library is only read (--export writes the footbridge into its prefabs): the measures of
the game's buildings and the textures' pictures go to a scratch folder, removed at the end. Blender runs
with --enable-event-simulate, which lets the script open the sidebar's Jak 3 tab (Python cannot set it):
its window ignores the real mouse and keyboard until it closes, by itself."""
import argparse, json, math, os, shutil, subprocess, sys, tempfile, traceback

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(REPO, "tools"))
import editor_library  # noqa: E402
ADDON = "bl_ext.user_default.jak3_object_helper"
GIF_W, GIF_CROP = 800, 1000   # the GIFs' width; the width of the 3D view they show (sidebar included)


def args(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--library", default=editor_library.library())
    ap.add_argument("--out", default=os.path.join(REPO, "docs", "captures", "blender"))
    ap.add_argument("--gifs", default=os.path.join(REPO, "docs", "gifs"))
    ap.add_argument("--export", action="store_true", help="export the footbridge into the library's prefabs")
    ap.add_argument("--blender", help="Blender's executable (default: on PATH, else the newest under Program Files)")
    ap.add_argument("--inside", metavar="SCRATCH", help=argparse.SUPPRESS)   # run by Blender itself
    return ap.parse_args(argv)


# ------------------------------------------------------------------------------------------------ outside Blender
def outside(a):
    sys.path.insert(0, os.path.join(REPO, "tools", "blender"))
    import build_addons
    zips = build_addons.build(os.path.join(REPO, "target", "blender-addons"))
    blender = a.blender or build_addons.find_blender()
    scratch = tempfile.mkdtemp(prefix="jsc-capture-")
    try:
        env = dict(os.environ, BLENDER_USER_RESOURCES=os.path.join(scratch, "user"))
        os.makedirs(env["BLENDER_USER_RESOURCES"])
        subprocess.run([blender, "--command", "extension", "install-file", "-r", "user_default", "-e",
                        next(z for z in zips if os.path.basename(z).startswith("jak3_"))], env=env, check=True)
        subprocess.run([blender, "--enable-event-simulate", "--window-geometry", "0", "0", "1600", "900",
                        "--python", os.path.abspath(__file__), "--", "--inside", scratch, "--library", a.library]
                       + ["--export"] * a.export, env=env, check=True)
        pictures(scratch, a.out, a.gifs)
    finally:
        shutil.rmtree(scratch, ignore_errors=True)


def pictures(scratch, out, gifs):
    """the screenshots cropped into `out`; the GIFs' frames cropped, scaled, captioned, assembled"""
    from PIL import Image, ImageDraw, ImageFont
    with open(os.path.join(scratch, "shots.json"), encoding="utf-8") as f:
        shots = json.load(f)
    os.makedirs(out, exist_ok=True)
    os.makedirs(gifs, exist_ok=True)
    font = ImageFont.load_default(18)
    anim = {}
    for s in shots:
        im = Image.open(s["file"]).convert("RGB").crop(s["crop"])
        if s.get("png"):
            im.save(os.path.join(out, s["png"]), optimize=True)
            print(os.path.join(out, s["png"]))
            continue
        im = im.resize((GIF_W, round(im.height * GIF_W / im.width)), Image.LANCZOS)
        frame = Image.new("RGB", (GIF_W, im.height + 36), (28, 28, 28))
        frame.paste(im)
        ImageDraw.Draw(frame).text((14, im.height + 8), s["caption"], fill=(240, 240, 240), font=font)
        anim.setdefault(s["gif"], []).append((frame, s["ms"]))
    for name, frames in anim.items():
        path = os.path.join(gifs, f"{name}.gif")
        frames[0][0].save(path, save_all=True, append_images=[f for f, _ in frames[1:]],
                          duration=[ms for _, ms in frames], loop=0, optimize=True)
        print(path, f"{os.path.getsize(path) / 1e6:.2f} MB")


# ------------------------------------------------------------------------------------------------ inside Blender
def inside(a):
    import addon_utils, importlib
    import bmesh, bpy
    from mathutils import Euler, Matrix, Vector

    if ADDON not in bpy.context.preferences.addons:
        addon_utils.enable(ADDON, default_set=True)
    J = importlib.import_module(ADDON)
    scratch = a.inside
    # the measures and the pictures into the scratch folder: the library only read
    J.patterns.build(a.library, ("jak3",), os.path.join(scratch, "building-patterns.json"))
    J.core.patterns_path = lambda library: os.path.join(scratch, "building-patterns.json")

    def cache_dir(library, game):
        d = os.path.join(scratch, "textures-cache", game)
        os.makedirs(d, exist_ok=True)
        return d
    J.core.cache_dir = cache_dir
    bpy.context.preferences.view.show_splash = False
    bpy.context.preferences.view.ui_scale = 1.1
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    S = lambda: getattr(bpy.context.scene, J.OP)
    shots = []

    def view3d():
        win = bpy.context.window_manager.windows[0]
        area = next(x for x in win.screen.areas if x.type == "VIEW_3D")
        return win, area, next(r for r in area.regions if r.type == "WINDOW"), next(r for r in area.regions if r.type == "UI")

    def op(name, **kw):
        win, area, region, _ = view3d()
        with bpy.context.temp_override(window=win, area=area, region=region, scene=win.scene):
            return getattr(getattr(bpy.ops, J.OP), name)(**kw)

    def select(objs, active=None):
        for o in bpy.context.view_layer.objects:
            o.select_set(o in objs)
        bpy.context.view_layer.objects.active = active or (objs[0] if objs else None)

    def part(kind, at, **settings):
        """a part of the Build panel at `at`; its objects (a piece of the game may come with others)"""
        for k, v in settings.items():
            setattr(S(), k, v)
        bpy.context.scene.cursor.location = at
        op("part", kind=kind)
        return list(bpy.context.selected_objects)

    def box(name, size, at):
        """a plain box, modeled as one would in Blender"""
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Diagonal((*size, 1)))
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me)
        bm.free()
        ob = bpy.data.objects.new(name, me)
        ob.location = at
        bpy.context.scene.collection.objects.link(ob)
        return ob

    def along_x(objs):
        """the game's pieces laid along the footbridge (X) when they came across it, turned around their middle"""
        bpy.context.view_layer.update()
        for o in objs:
            pts = [o.matrix_world @ Vector(c) for c in o.bound_box]
            lo = Vector([min(p[i] for p in pts) for i in range(3)])
            hi = Vector([max(p[i] for p in pts) for i in range(3)])
            if hi.y - lo.y > hi.x - lo.x:
                mid = (lo + hi) / 2
                o.matrix_world = Matrix.Translation(mid) @ Matrix.Rotation(math.pi / 2, 4, "Z") @ Matrix.Translation(-mid) @ o.matrix_world

    def curve(name, pts, smooth=False):
        cu = bpy.data.curves.new(name, "CURVE")
        cu.dimensions = "3D"
        sp = cu.splines.new("BEZIER" if smooth else "POLY")
        if smooth:
            sp.bezier_points.add(len(pts) - 1)
            for p, c in zip(sp.bezier_points, pts):
                p.co, p.handle_left_type, p.handle_right_type = c, "AUTO", "AUTO"
        else:
            sp.points.add(len(pts) - 1)
            for p, c in zip(sp.points, pts):
                p.co = (*c, 1.0)
        ob = bpy.data.objects.new(name, cu)
        bpy.context.scene.collection.objects.link(ob)
        return ob

    def pick(name, search=None):
        s = S()
        s.search = search or name
        s.active = next(i for i, r in enumerate(s.results) if r.name == name)

    def look(objs=(), rot=(70, 0, -22), room=1.3, at=None, dist=None, shift=0.11):
        """the 3D view turned to `rot`, around `objs` (or `at`, `dist` away), moved out from under the
        sidebar (`shift`: about the part of the view it covers)"""
        bpy.context.view_layer.update()
        if objs:
            pts = [o.matrix_world @ Vector(c) for o in objs for c in o.bound_box]
            lo = Vector([min(p[i] for p in pts) for i in range(3)])
            hi = Vector([max(p[i] for p in pts) for i in range(3)])
            at, dist = at or (lo + hi) / 2, dist or (hi - lo).length * room
        r3 = view3d()[1].spaces[0].region_3d
        r3.view_perspective = "PERSP"
        r3.view_rotation = Euler([math.radians(v) for v in rot]).to_quaternion()
        r3.view_location, r3.view_distance = Vector(at), dist
        r3.view_location += r3.view_rotation @ Vector((shift * dist, 0, 0))

    subs = [J.JSC_PT_textures, J.JSC_PT_uv, J.JSC_PT_build, J.JSC_PT_arrange, J.JSC_PT_collision]
    originals = list(subs)

    def panels(*opened, n=[0]):
        """the add-on's sub-panels registered again under new names (Blender keeps a panel's folding by
        its name), in their order, only the `opened` ones open"""
        n[0] += 1
        for c in subs:
            bpy.utils.unregister_class(c)
        subs[:] = [type(f"{c.__name__}_{n[0]}", (c,), {"bl_idname": f"{c.__name__}_{n[0]}",
                                                       "bl_options": set() if c in opened else {"DEFAULT_CLOSED"}})
                   for c in originals]
        for c in subs:
            bpy.utils.register_class(c)

    def shot(png=None, crop="sidebar", gif=None, ms=1600, caption="", rows=0):
        """the window's picture: a screenshot of the page (cropped to the sidebar, its first `rows`, the
        3D view or the window) and/or a GIF's frame (the 3D view)"""
        win, area, _, ui = view3d()
        path = os.path.join(scratch, f"shot-{len(shots):03d}.png")
        with bpy.context.temp_override(window=win, area=area):
            bpy.ops.screen.screenshot(filepath=path)
        h = win.height   # crops from the top left; Blender's regions from the bottom left
        boxes = {"window": [0, 0, win.width, h],
                 "sidebar": [ui.x, h - ui.y - ui.height, ui.x + ui.width - 26, h - ui.y],   # its tabs left out
                 "view": [area.x, h - area.y - area.height, area.x + area.width, h - area.y]}
        if png:
            box = boxes[crop]
            if rows:   # the panel's top rows alone, without the empty sidebar under it
                box[3] = box[1] + rows
            shots.append({"file": path, "crop": box, "png": png})
        if gif:
            shots.append({"file": path, "crop": boxes["view"], "gif": gif, "ms": ms, "caption": caption})

    def tab():
        """the sidebar turned to the add-on's tab (Ctrl + wheel over its tabs), the mouse then out of the way"""
        win = view3d()[0]
        for _ in range(10):
            ui = view3d()[3]
            if ui.active_panel_category == J._Panel.bl_category:
                break
            x, y = ui.x + ui.width - 8, ui.y + ui.height - 40
            win.event_simulate(type="MOUSEMOVE", value="NOTHING", x=x, y=y)
            win.event_simulate(type="WHEELDOWNMOUSE", value="PRESS", x=x, y=y, ctrl=True)
            yield 0.4
        area = view3d()[1]
        win.event_simulate(type="MOUSEMOVE", value="NOTHING", x=area.x + 300, y=area.y + area.height - 150)

    def scroll(steps):
        win, area, _, ui = view3d()
        for _ in range(steps):
            win.event_simulate(type="WHEELDOWNMOUSE", value="PRESS", x=ui.x + ui.width // 2, y=ui.y + ui.height // 2)
        win.event_simulate(type="MOUSEMOVE", value="NOTHING", x=area.x + 300, y=area.y + area.height - 150)

    def clear():
        for o in list(bpy.data.objects):
            bpy.data.objects.remove(o)
        bpy.context.scene.cursor.location = (0, 0, 0)

    # -------------------------------------------------------------------- the footbridge (the page's example)
    LENGTH, WIDE, HIGH = 31.2, 3.0, 12.0   # between two facades 31 m apart, 12 m up

    def footbridge():
        """a floor slab in the slums' dirty wood, the game's beams under it, the slums' railings copied
        along its edges, two of the slums' stone pillars set on the floor; Jak's size on it"""
        s = S()
        s.library = a.library
        s.level, s.role = "ctysluma", "wood"
        s.zone = "ctysluma"
        deck = part("SLAB", (0, 0, HIGH), part_length=LENGTH, part_width=WIDE)[0]
        pick("city-dirtywood")
        select([deck])
        op("apply")
        n = 4   # the beams four a side at the game's length, never stretched far from it
        for i in range(n):
            for y in (-1.1, 1.1):
                along_x(part("BEAM", (-LENGTH / 2 + (i + 0.5) * LENGTH / n, y, HIGH - 0.9), part_length=LENGTH / n))
        s.along_mode, s.along_spacing, s.along_align = "SPACING", 2.6, "TURN"
        for y in (-1.35, 1.35):   # a railing, then copies of it along the deck's edge
            rail = part("RAILING", (0, y, HIGH), part_length=2.6)
            edge = curve("edge", [(-LENGTH / 2 + 1.3, y, HIGH), (LENGTH / 2 - 1.3, y, HIGH)])
            select(rail + [edge], edge)
            op("along_curve")
            bpy.data.objects.remove(edge)
        pillars = part("POST", (-8.0, 0, 3.0), part_height=HIGH - 0.4) + part("POST", (8.0, 0, 3.0))
        select(pillars)
        op("floor")
        s.weather_deg = 1.5
        op("weather")
        part("JAK", (3.0, 0, HIGH))
        select([])
        op("previews")
        return pillars

    def script():
        win, area, region, ui = view3d()
        sp = area.spaces[0]
        sp.show_region_ui = True
        sp.shading.type = "MATERIAL"
        sp.shading.wireframe_color_type = "OBJECT"   # the collision's wires coloured by surface
        sp.overlay.show_floor = True
        yield 1.0
        pillars = footbridge()
        look(list(bpy.context.scene.objects), (72, 0, -20), 1.25, shift=0.08)
        yield 0.5
        yield from tab()
        outliner = next(x for x in win.screen.areas if x.type == "OUTLINER")
        with bpy.context.temp_override(window=win, area=outliner, region=next(r for r in outliner.regions if r.type == "WINDOW")):
            bpy.ops.outliner.show_one_level(open=False)
        yield 6.0   # the shaders compiled
        shot("overview.png", "window")
        shot("textures.png")
        panels(J.JSC_PT_build)
        yield 1.0
        scroll(14)   # down to the zone's pieces
        yield 1.0
        shot("build.png")
        # the rest in a 3D view as large as the GIFs show it: the window's other areas closed, the 3D
        # view's left part split off and turned into a text editor
        for x in [x for x in win.screen.areas if x.type != "VIEW_3D"]:
            with bpy.context.temp_override(window=win, area=x):
                bpy.ops.screen.area_close()
        yield 1.0
        win, area, _, _ = view3d()
        with bpy.context.temp_override(window=win, area=area):
            bpy.ops.screen.area_split(direction="VERTICAL", factor=1 - GIF_CROP / area.width)
        yield 0.5
        min((x for x in win.screen.areas if x.type == "VIEW_3D"), key=lambda x: x.x).type = "TEXT_EDITOR"
        yield 0.5
        print("JSC 3D view", view3d()[1].width, "x", view3d()[1].height)
        yield from tab()
        right = max(pillars, key=lambda o: o.matrix_world.translation.x)

        def on_right():
            look(at=(5.5, 0, 6.5), dist=27, rot=(74, 0, -18))
        on_right()
        panels(J.JSC_PT_collision)
        select([])
        S().export_name = "slum-footbridge"
        op("check")
        yield 1.0
        g = "blender-check"
        shot(gif=g, caption="Check the prefab: no collision made yet (grey: works, less well)")
        op("collision")
        yield 1.0
        shot(gif=g, caption="Make the collision: a model per surface, drawn as wire")
        right.location.x += 2.0
        bpy.context.view_layer.update()
        op("check")
        yield 1.0
        shot("check.png", rows=505, gif=g, ms=2200, caption="A pillar moved: red, its collision no longer fits it")
        op("issue", obj=S().issues[0].obj, fix=S().issues[0].fix)
        yield 1.0
        shot(gif=g, caption="A click on the line selects the part")
        right.location.x -= 2.0
        select([])
        op("collision")
        on_right()
        yield 1.0
        shot(gif=g, ms=2200, caption="Make the collision again: nothing red left")
        look(list(bpy.context.scene.objects), (72, 0, -20), 1.1)
        yield 1.0
        shot("collision.png", "view")
        if a.export:
            S().export_target, S().replace = "PREFAB", True
            op("export")
            print("JSC exported", S().export_name)

        # -------------------------------------------------------------------- a texture, laid as the game lays it
        clear()
        wall = box("wall", (8, 0.8, 5), (0, 0, 3.5))
        base = box("base", (8.6, 1.4, 1.0), (0, 0, 0.5))
        look([wall, base], (74, 0, -24), 1.5)
        panels(J.JSC_PT_textures)
        s = S()
        s.level, s.role = "", "ALL"
        pick("city-slumwall-06", "slumwall")
        op("previews")
        select([wall])
        yield 2.0
        g = "blender-texture"
        shot(gif=g, ms=2000, caption="A wall modeled in Blender; the slums' wall textures listed")
        op("apply")
        yield 2.0
        shot(gif=g, ms=2000, caption=f"Apply to the selection: a repeat every {wall.data.materials[0]['jle_mpr']:g} m, as on the slums' buildings")
        pick("city-slum-stonewall-bricks")
        select([base])
        op("apply")
        select([])
        yield 2.0
        shot(gif=g, ms=2600, caption="The base in the slums' bricks, laid as the game lays them")

        # -------------------------------------------------------------------- Cube project
        clear()
        wall = part("WALL", (0, 0, 0), part_length=6.0, part_height=5.0, part_width=0.9, plinth=False)[0]
        pick("city-slum-stonewall-bricks")
        select([wall])
        op("apply")
        look(at=(0, 0, 2.5), dist=30, rot=(78, 0, -18))
        panels(J.JSC_PT_uv)
        yield 2.0
        g = "blender-cube-project"
        shot(gif=g, caption="A wall of the slums' bricks, at the game's scale")
        wall.scale.x = 2.5
        bpy.context.view_layer.update()
        yield 1.0
        shot(gif=g, caption="Made longer with the scale: its bricks stretched too")
        op("cube_project")
        yield 1.0
        shot("uv.png", rows=425, gif=g, ms=2600, caption="UV > Cube project: the bricks back at the game's scale")

        # -------------------------------------------------------------------- Copies along the curve, Set to floor
        clear()
        ground = []
        for x, z in ((-9.0, 0.0), (0.0, 1.0), (9.0, 2.0)):   # terraces, each a little higher
            ground += part("SLAB", (x, 0, z), part_length=9.0, part_width=12.0)
        path = curve("path", [(-12, -3, 6), (-4, 2, 6), (4, -2, 6), (12, 3, 6)], smooth=True)
        s.zone = ""   # the add-on's own railing: a rail on balusters, in the wood listed
        pick("city-dirtywood")
        rail = part("RAILING", (-12, -9, 6), part_length=2.6)
        s.zone = "ctysluma"
        look(ground + [path] + rail, (62, 0, -16), 1.0)
        panels(J.JSC_PT_arrange)
        select(rail + [path], path)
        yield 2.0
        g = "blender-along-curve"
        shot("arrange.png", rows=440, gif=g, caption="A railing and a curve, the curve selected last")
        s.along_mode, s.along_count, s.along_align = "COUNT", 7, "TURN"
        placed = J.core.distribute(rail, path, count=7)   # the button's work, kept to undo it below
        select(placed, placed[0])
        yield 1.0
        shot(gif=g, caption="Copies along the curve: 7, turned along it")
        for o in placed[len(rail):]:
            bpy.data.objects.remove(o)
        select(rail + [path], path)
        s.along_mode, s.along_spacing = "SPACING", 2.6
        op("along_curve")
        yield 1.0
        shot(gif=g, caption="Spacing 2.6 m: one railing after the other")
        op("floor")
        select([])
        yield 1.0
        shot(gif=g, ms=2600, caption="Set to floor: each one down onto the ground under it")

    steps = script()

    def tick():
        try:
            return next(steps)
        except StopIteration:
            with open(os.path.join(scratch, "shots.json"), "w", encoding="utf-8") as f:
                json.dump(shots, f)
            code = 0
        except Exception:
            traceback.print_exc()
            code = 1
        sys.stdout.flush()
        os._exit(code)   # no quit.blend, no preferences written

    bpy.app.timers.register(tick, first_interval=1.0)


if __name__ == "__main__":
    A = args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else sys.argv[1:])
    if not A.inside:
        outside(A)
    else:
        try:
            inside(A)
        except Exception:
            traceback.print_exc()
            sys.stdout.flush()
            os._exit(1)   # else Blender's window would stay open, waiting
