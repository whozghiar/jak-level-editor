# Runs inside Blender, sent by run_build.py (custom sets) or game_build.py (the game's prefabs)
# through the Blender MCP server, which first set REPO, EXPORT and either
# - RECIPES (a recipes-<set>.json), SET, NAMES (the prefabs to build): each prefab's pieces are the
#   level's meshes placed by the recipe's matrices (game axes turned to Blender's), exported to
#   library/prefabricated/custom/prefab-<zone>-<name>.glb (its zone that of the set: ZONES; a
#   recipe can name itself: prefab-jak2-main-town-...);
# - GAME_PREFABS (entries of game_prefabs.json: Jak 3's, Jak II's, Jak 1's): each prefab is the
#   level's own nodes where the level has them, made solid (blender_fill.py), exported to
#   library/prefabricated/game/<game>/<level>/<id>.glb.
#
# The level is imported whole into a scene of its own (lvl-<game>-<level>, once per Blender session;
# DROP_LEVELS removes them), its meshes copied, their vertex colors neutralized, Jak II's and Jak 1's
# materials renamed (jak2-<name>, jak1-<name>); the add-on (kit_prefab) makes the collision (a box per
# piece) and exports. Each file says what it is in its asset extras (jle_prefab: kind, name, game,
# level, type or zone, description), which the editor's Prefabs panel reads. Prints JLE_REPORT {name:
# size, triangles, pieces, collision}.
import bpy, bmesh, json, math, os, re, struct, sys, importlib.util
import numpy as np
from mathutils import Vector, Matrix

sys.path.insert(0, os.path.join(REPO, "tools"))
import editor_library  # noqa: E402
LIB = editor_library.library()
for _k in [k for k in sys.modules if k.startswith("jak_structure_creation_helper")]:
    del sys.modules[_k]   # the add-on's code as it is now on disk, not as Blender first loaded it
if os.path.join(REPO, "tools", "blender") not in sys.path:
    sys.path.insert(0, os.path.join(REPO, "tools", "blender"))      # the add-on as it is in the repository
if "KIT" not in globals() or not KIT.get("library"):
    exec(open(os.path.join(REPO, "tools", "blender_kit.py"), encoding="utf-8").read())   # kit_prefab
    KIT["library"] = LIB
    KIT["index"] = json.load(open(os.path.join(LIB, "textures-index.json"), encoding="utf-8"))
_spec = importlib.util.spec_from_file_location(
    "patterns", os.path.join(REPO, "tools", "blender", "jak_structure_creation_helper", "patterns.py"))
_pat = importlib.util.module_from_spec(_spec); _spec.loader.exec_module(_pat)
G2B = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))   # the game's Y up to Blender's Z up
SELF_LIT = re.compile(r"litwindow|lamp|light|neon|window-flat-lit|lit$")
RUIN = re.compile(r"ruin", re.I)          # open to the sky by design: never roofed


# blender -b (game_build.py --workers): no window, one scene; the levels in collections of their own
HEADLESS = bpy.context.window is None


def work_scene(name="jle-prefabs"):
    if HEADLESS:
        return bpy.context.scene
    sc = bpy.data.scenes.get(name) or bpy.data.scenes.new(name)
    bpy.context.window.scene = sc
    return sc


def clear(sc):
    """the scene's prefab and collision, not the levels imported into it"""
    for c in list(sc.collection.children):
        if c.name.startswith("lvl-"):
            continue
        for o in list(c.all_objects):
            bpy.data.objects.remove(o, do_unlink=True)
        bpy.data.collections.remove(c)
    for o in list(sc.collection.objects):
        bpy.data.objects.remove(o, do_unlink=True)


def bbox(objs):
    pts = [o.matrix_world @ Vector(c) for o in objs for c in o.bound_box]
    return Vector([min(p[i] for p in pts) for i in range(3)]), Vector([max(p[i] for p in pts) for i in range(3)])


def tris(objs):
    return sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in objs if o.type == "MESH")


def level_scene(game, level):
    """the extracted level imported whole into a scene of its own (headless: a collection), once"""
    name = f"lvl-{game}-{level}"
    if HEADLESS:
        col = bpy.data.collections.get(name)
        if col is None:
            col = bpy.data.collections.new(name)
            bpy.context.scene.collection.children.link(col)
            vl = bpy.context.view_layer
            vl.active_layer_collection = vl.layer_collection.children[name]
            bpy.ops.import_scene.gltf(filepath=os.path.join(LIB, game, level, "decor", f"{level}-background.glb"))
            vl.active_layer_collection = vl.layer_collection
            col.hide_render = True
        return col
    if game == "jak3" and f"lvl-{level}" in bpy.data.scenes:
        name = f"lvl-{level}"
    if name not in bpy.data.scenes:
        keep = bpy.context.window.scene
        sc = bpy.data.scenes.new(name)
        bpy.context.window.scene = sc
        bpy.ops.import_scene.gltf(filepath=os.path.join(LIB, game, level, "decor", f"{level}-background.glb"))
        bpy.context.window.scene = keep
    return bpy.data.scenes[name]


SRC = {}


def source(game, level, piece):
    """the level's mesh of a piece: a tie by its piece name, a tfrag chunk by its node name"""
    key = (game, level)
    if key not in SRC:
        SRC[key] = {}
        # the ties (.mb) first: a tfrag chunk's short name ('vil1-windmill-conductor') never shadows a tie's
        for o in sorted(level_scene(game, level).objects, key=lambda o: ".mb" not in o.name):
            if o.type == "MESH":
                n = re.sub(r"(\.mb)?(-\d+)?(\.\d{3})?$", "", o.name).removesuffix(".mb")
                SRC[key].setdefault(n, o.data)
                SRC[key].setdefault(re.sub(r"\.\d{3}$", "", o.name), o.data)
    return SRC[key][piece]


def neutral(me, cap=0.36):
    """the level's vertex colors are each place's brightest light (a fire's orange near the braziers):
    a piece tinted by such a light gets its gray (at most `cap`, a facade's), lit like the street"""
    a = me.color_attributes.get("Color")
    if a is None:
        return
    c = np.empty(len(a.data) * 4, dtype=np.float32)
    a.data.foreach_get("color", c)
    c = c.reshape(-1, 4)
    if (c[:, :3].max(1) - c[:, :3].min(1)).mean() < 0.06 and c[:, :3].max() <= cap + 0.04:
        return
    g = np.minimum(c[:, :3] @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32), cap)
    c[:, 0] = c[:, 1] = c[:, 2] = g
    a.data.foreach_set("color", c.ravel())


LUM = np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)


def lit(me, level, self_lit=False):
    """a piece of an indoor level lit like the room it is placed in (a recipe's "light"): its colors a
    neutral gray whose mean is `level`, its own shading kept but softened. An indoor level's colors are
    its lamps' light (Jak II's fortress: 0.14 to 0.2), which the export of a new level, lit by the city's
    mood, multiplies by its ambient light: black in the game beside the modeled floors (no color: white).
    A lamp keeps its bright parts"""
    a = me.color_attributes.get("Color")
    if a is None:
        return
    c = np.empty(len(a.data) * 4, dtype=np.float32)
    a.data.foreach_get("color", c)
    c = c.reshape(-1, 4)
    g = c[:, :3] @ LUM
    g = np.minimum(level * np.sqrt(g / max(float(g.mean()), 1e-3)), min(1.25 * level, 1.0))   # no white-hot spot
    c[:, :3] = np.maximum(c[:, :3], g[:, None]) if self_lit else g[:, None]
    a.data.foreach_set("color", c.ravel())


def paint(me, level):
    """a part modeled here (no color: drawn white, twice the texture in the game) at the gray `level`"""
    a = me.color_attributes.get("Color") or me.color_attributes.new("Color", "FLOAT_COLOR", "CORNER")
    c = np.full((len(a.data), 4), level, dtype=np.float32)
    c[:, 3] = 1.0
    a.data.foreach_set("color", c.ravel())


OTHER_GAMES = ("jak1", "jak2")      # their textures renamed apart from Jak 3's of the same names


def game_material(m, game):
    """Jak II's (Jak 1's) texture as the editor names it (jak2-<name>, jak1-<name>), not mistaken for
    Jak 3's of that name"""
    p = game + "-"
    base = re.sub(r"\.\d{3}$", "", m.name)
    if base.startswith(p):
        return m
    name = p + base
    if name in bpy.data.materials:
        return bpy.data.materials[name]
    m2 = m.copy(); m2.name = name
    for n in m2.node_tree.nodes:
        if n.type == "TEX_IMAGE" and n.image and not n.image.name.startswith(p):
            iname = p + re.sub(r"\.\d{3}$", "", n.image.name)
            im = bpy.data.images.get(iname)
            if im is None:
                im = n.image.copy(); im.name = iname
            n.image = im
    return m2


MESHES = {}


def mesh(piece, game, level, center=None, light=None, crop=None, reuv=None):
    """the prefab's copy of a level mesh (shared by all its copies), colors neutralized (`light`: lit());
    `crop`: [lo, hi] of the game's axes, a tfrag chunk's faces whose middle is in that box (a gate
    taken out of the wall it is part of); [lo, hi, "all"]: the faces wholly in it, [lo, hi, "not-all"]
    the others (a piece cut in two); `reuv`: {regex of its textures: k}, those textures repeated k
    times as often along their u (where the game lays one once along a whole ledge: stretched)"""
    key = (piece, game, level, light, json.dumps(crop), json.dumps(reuv))
    if key in MESHES:
        return MESHES[key]
    me = source(game, level, piece).copy()
    me.name = f"pf-{game}-{piece}"
    if crop is not None:
        bm = bmesh.new()
        bm.from_mesh(me)
        inside = lambda v: all(crop[0][i] <= c <= crop[1][i] for i, c in enumerate((v.x, v.z, -v.y)))
        mode = crop[2] if len(crop) > 2 else "middle"
        keep = {"middle": lambda f: inside(f.calc_center_median()),
                "all": lambda f: all(inside(v.co) for v in f.verts),          # wholly in the box
                "not-all": lambda f: not all(inside(v.co) for v in f.verts)}[mode]
        out = [f for f in bm.faces if not keep(f)]
        bmesh.ops.delete(bm, geom=out, context="FACES")
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
        bm.to_mesh(me)
        bm.free()
    if reuv:    # (the editor and the game repeat textures; Blender's preview clamps them)
        uv = me.uv_layers.active
        for rx, k in reuv.items():
            rx = re.compile(rx)
            for p in me.polygons:
                mt = me.materials[p.material_index]
                if mt is not None and rx.search(mt.name):
                    for li in p.loop_indices:
                        uv.data[li].uv.x *= k
    if center is not None:   # a tfrag chunk: world positions, centred on its center (the recipe's T(center))
        me.transform(Matrix.Translation(-(G2B @ Vector((*center, 1.0))).xyz))
    if light:
        lit(me, light, bool(SELF_LIT.search(piece)))
    elif not SELF_LIT.search(piece):
        neutral(me, 0.26 if re.search(r"crater|rubble|rock|stone-chunk|debris", piece) else 0.36)
    if game in OTHER_GAMES:
        for i, m in enumerate(me.materials):
            if m:
                me.materials[i] = game_material(m, game)
    MESHES[key] = me
    return me


def level_material(game, level, tex):
    """the level's own material of texture `tex` (Jak II's renamed jak2-<tex>), for a part modeled here"""
    key = ("mat", game, level, tex)
    if key not in MESHES:
        found = None
        for o in level_scene(game, level).objects:
            if o.type == "MESH":
                found = next((m for m in o.data.materials if m and re.sub(r"\.\d{3}$", "", m.name) == tex), None)
                if found:
                    break
        if found is None:
            raise KeyError(f"{tex}: no material of {game}/{level}")
        MESHES[key] = game_material(found, game) if game in OTHER_GAMES else found
    return MESHES[key]


def modeled(name, verts, faces, tex, game, level, uvs=None):
    """a part the recipe models (a floor, a ceiling, a terrace): `verts` in the game's axes, its faces
    textured with `tex` of `level`, repeated at the meters the game repeats it (its UVs from the faces'
    own coordinates, so that two parts side by side continue each other); `uvs`: each face's corners'
    UVs instead (a band laid as the game lays it on the piece beside)"""
    e = KIT["index"].get(game, {}).get(tex) or {}
    m = max(1.0, min(10.0, float(e.get("mpr") or 4.0)))
    me = bpy.data.meshes.new(f"pf-{name}")
    me.from_pydata([tuple((G2B @ Vector((*v, 1.0))).xyz) for v in verts], [], faces)
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)     # outward: seen from outside the slab
    bm.to_mesh(me)
    bm.free()
    uv = me.uv_layers.new()
    for p in me.polygons:
        n = [abs(c) for c in p.normal]          # Blender's axes: z up
        a, b = {0: (1, 2), 1: (0, 2), 2: (0, 1)}[n.index(max(n))]     # the face's own plane
        for li in p.loop_indices:
            vi = me.loops[li].vertex_index
            co = me.vertices[vi].co
            # by vertex, not by corner: recalc_face_normals may have turned the face round
            uv.data[li].uv = uvs[p.index][list(faces[p.index]).index(vi)] if uvs else (co[a] / m, co[b] / m)
    me.materials.append(level_material(game, level, tex))
    ob = bpy.data.objects.new(name, me)
    if game in OTHER_GAMES:
        ob["og_import"] = {"game": game, "level": level}
    return ob


def box_part(name, size, M, tex, game, level):
    """a box `size` (x, y, z) centered by the game matrix M"""
    sx, sy, sz = (s / 2 for s in size)
    vs = [tuple((np.asarray(M) @ np.array([x, y, z, 1.0]))[:3]) for x in (-sx, sx) for y in (-sy, sy) for z in (-sz, sz)]
    faces = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    return modeled(name, vs, faces, tex, game, level)


def prism_part(name, poly, y0, y1, tex, game, level):
    """the polygon `poly` ([x, z] in order) extruded from y0 to y1: a slab of any outline"""
    n = len(poly)
    vs = [(x, y0, z) for x, z in poly] + [(x, y1, z) for x, z in poly]
    faces = [tuple(range(n))[::-1], tuple(range(n, 2 * n))] + [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    return modeled(name, vs, faces, tex, game, level)


def clean_names(path, meta=None):
    """images and materials without Blender's .001 (the editor knows the game's textures by name), and
    what the prefab is (`meta`) in the asset's extras"""
    with open(path, "rb") as f:
        data = f.read()
    magic, ver, _ = struct.unpack("<III", data[:12])
    jl, jt = struct.unpack("<II", data[12:20])
    j = json.loads(data[20:20 + jl])
    for key in ("images", "materials"):
        for x in j.get(key, []):
            if "name" in x:
                x["name"] = re.sub(r"\.\d{3}$", "", x["name"])
    if meta:
        j.setdefault("asset", {}).setdefault("extras", {})["jle_prefab"] = meta
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * ((4 - len(js) % 4) % 4)
    rest = data[20 + jl:]
    with open(path, "wb") as f:
        f.write(struct.pack("<III", magic, ver, 20 + len(js) + len(rest)) + struct.pack("<II", len(js), jt) + js + rest)


def shoot(objs, path, az=-35.0, el=22.0, res=(480, 360)):
    """a workbench picture of objs (textured): az, el in degrees from the front (-Y); el 90 from above"""
    sc = bpy.context.scene
    sc.render.engine = "BLENDER_WORKBENCH"
    sh = sc.display.shading
    sh.light, sh.color_type, sh.show_cavity, sh.show_shadows = "STUDIO", "TEXTURE", False, False
    sc.render.resolution_x, sc.render.resolution_y = res
    sc.world = sc.world or bpy.data.worlds.new("w")
    lo, hi = bbox(objs)
    c, r = (lo + hi) / 2, (hi - lo).length / 2
    cam = bpy.data.objects.get("jle-cam") or bpy.data.objects.new("jle-cam", bpy.data.cameras.new("jle-cam"))
    if cam.name not in sc.objects:
        sc.collection.objects.link(cam)
    cam.data.lens, cam.data.clip_end = 35, 5000
    a, e = math.radians(az), math.radians(min(el, 89.5))
    d = Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e)))
    cam.location = c + d * (r / math.tan(math.radians(25)) * 1.05)
    cam.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
    sc.camera = cam
    sc.render.filepath = path
    others = [o for o in sc.objects if o.type == "MESH" and o not in objs and not o.hide_render]
    for o in others:
        o.hide_render = True                          # the collision, the levels
    bpy.ops.render.render(write_still=True)
    for o in others:
        o.hide_render = False


def export(objs, name, rel, meta, pivot=None, solids=(), shapes=(), col_meshes=()):
    """the prefab's collision made and the whole exported to library/prefabricated/<rel>.glb
    (`pivot`: a point of the game's axes, the prefab's origin instead of its bottom middle; `solids`:
    [size, matrix] boxes of the game's axes Jak meets, not drawn: a gate's jambs in a wall's thickness;
    `shapes`: drawn pieces Jak meets by their own triangles, not their box: a battered wall, a room;
    `col_meshes`: [verts, faces] of the game's axes Jak meets, not drawn: a rail's one long prism)"""
    pivot = None if pivot is None else (G2B @ Vector((*pivot, 1.0))).xyz
    if solids or shapes or col_meshes:
        col = _core.make_collision(objs, "BOX")
        bm = bmesh.new()
        for size, M in solids:
            sx, sy, sz = (v / 2 for v in size)
            vs = [bm.verts.new((G2B @ Matrix(M) @ Vector((x, y, z, 1.0))).xyz)
                  for x in (-sx, sx) for y in (-sy, sy) for z in (-sz, sz)]
            for f in ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)):
                bm.faces.new([vs[i] for i in f])
        for ob in shapes:       # the editor's export makes a collision mesh collide from both sides
            me = ob.data
            vs = [bm.verts.new(ob.matrix_world @ v.co) for v in me.vertices]
            for p in me.polygons:
                try:
                    bm.faces.new([vs[i] for i in p.vertices])
                except ValueError:
                    pass                      # the same face twice in the game's mesh
        for verts, faces in col_meshes:
            vs = [bm.verts.new((G2B @ Vector((*v, 1.0))).xyz) for v in verts]
            for f in faces:
                bm.faces.new([vs[i] for i in f])
        me = bpy.data.meshes.new("JSC_Collision_Solid")
        bm.to_mesh(me)
        bm.free()
        me.materials.append(_core.clear_material())
        ob = bpy.data.objects.new(me.name, me)
        ob["jsc_collision"] = "stone"
        ob.display_type, ob.hide_render = "WIRE", True
        bpy.data.collections["JSC Collision"].objects.link(ob)
        drawn = [o for o in objs if _core.is_drawn(o)]
        path = _core.export_prefab(drawn, col + [ob], name, KIT["library"], True, pivot)
    else:
        path = kit_prefab(objs, name, replace=True, pivot=pivot)
    dest = os.path.join(LIB, "prefabricated", rel + ".glb")
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    os.replace(path, dest)
    clean_names(dest, meta)
    _spec_t = importlib.util.spec_from_file_location("tod", os.path.join(REPO, "tools", "level_prefabs", "tod.py"))
    _tod = importlib.util.module_from_spec(_spec_t); _spec_t.loader.exec_module(_tod)
    global TOD_STATS
    TOD_STATS = _tod.add_tod(dest)                # the pieces' lighting as their levels have it (og_tod)
    return tris(bpy.data.collections["JSC Collision"].objects)


def fresh():
    """the meshes of an earlier run (their colors, their collision) made again"""
    sc = work_scene()
    clear(sc)
    for me in [m for m in bpy.data.meshes if m.name.startswith("pf-")]:
        bpy.data.meshes.remove(me)
    bpy.data.orphans_purge(do_recursive=True)


if globals().get("DROP_LEVELS"):
    # the levels imported for the prefabs built so far: removed, Blender keeps its memory
    work_scene()
    for sc in [s for s in bpy.data.scenes if s.name.startswith("lvl-")]:
        for o in list(sc.objects):
            bpy.data.objects.remove(o, do_unlink=True)
        bpy.data.scenes.remove(sc)
    for c in [c for c in bpy.data.collections if c.name.startswith("lvl-")]:
        for o in list(c.all_objects):
            bpy.data.objects.remove(o, do_unlink=True)
        bpy.data.collections.remove(c)
    SRC.clear()
    MESHES.clear()
    fresh()
    print("JLE_REPORT {}")
elif "GAME_PREFABS" in globals():
    exec(open(os.path.join(REPO, "tools", "level_prefabs", "blender_fill.py"), encoding="utf-8").read())
    SOLID = {"house", "building", "structure"}
    fresh()
    report = {}
    for gp in GAME_PREFABS:
        sc = work_scene()
        clear(sc)
        col = bpy.data.collections.new(gp["id"]); sc.collection.children.link(col)
        objs = []
        game = gp["game"]
        picks = []
        for level, names in gp["nodes"].items():
            by_name = {}
            for o in level_scene(game, level).objects:
                if o.type == "MESH":
                    by_name.setdefault(re.sub(r"\.\d{3}$", "", o.name), []).append(o)
            picks += [(level, n, by_name.get(n, [])) for n in names]
        # a name the level has twice (Jak II's): the copy beside the prefab's other nodes
        alone = [list(s[0].matrix_world @ Vector(s[0].bound_box[0])) for _, _, s in picks if len(s) == 1]
        mid = Vector(np.median(alone, axis=0)) if alone else None
        for level, n, srcs in picks:
            if not srcs:
                continue
            src = srcs[0] if len(srcs) == 1 or mid is None else \
                min(srcs, key=lambda o: ((o.matrix_world @ Vector(o.bound_box[0])) - mid).length)
            key = ("node", game, level, src.data.name)
            if key not in MESHES:
                me = src.data.copy()
                me.name = f"pf-{game}-{n}"
                if not SELF_LIT.search(n):
                    neutral(me, 0.26 if re.search(r"crater|rubble|rock|stone-chunk|debris", n) else 0.36)
                if game in OTHER_GAMES:
                    for i, m in enumerate(me.materials):
                        if m:
                            me.materials[i] = game_material(m, game)
                MESHES[key] = me
            ob = bpy.data.objects.new(n, MESHES[key])
            ob.matrix_world = src.matrix_world.copy()
            piece = re.sub(r"(\.mb)?(-\d+)?$", "", n)
            ob["jsc_role"] = _pat.role_of(piece)
            if game in OTHER_GAMES:
                ob["og_import"] = {"game": game, "level": level}
            col.objects.link(ob)
            objs.append(ob)
        if not objs:
            report[gp["id"]] = {"error": "no node found"}
            continue
        bpy.context.view_layer.update()
        r = {"pieces": len(objs)}
        if gp["type"] in SOLID:
            r["sheets"], extra = fill(objs, col, roofed=not RUIN.search(gp["name"]))   # ruins: open to the sky
            objs += extra
            r["added"] = [o.name for o in extra]
        lo, hi = bbox(objs)
        r.update({"size": [round(hi[i] - lo[i], 1) for i in range(3)], "tris": tris(objs)})
        if EXPORT:
            g = "j" + gp["game"][-1]          # j1, j2, j3
            meta = {"kind": "game", "name": gp["name"], "game": gp["game"], "level": gp["level"], "type": gp["type"],
                    "description": gp["description"]}
            r["collision"] = export(objs, f"{g}-{gp['level']}-{gp['id']}", f"game/{gp['game']}/{gp['level']}/{gp['id']}", meta)
        if globals().get("SHOTS"):
            os.makedirs(SHOTS, exist_ok=True)
            shoot(objs, os.path.join(SHOTS, f"{gp['game']}-{gp['id']}-a.png"))
            shoot(objs, os.path.join(SHOTS, f"{gp['game']}-{gp['id']}-b.png"), az=0, el=90)
        report[gp["id"]] = r
    print("JLE_REPORT", json.dumps(report))
else:
    exec(open(os.path.join(REPO, "tools", "level_prefabs", "blender_fill.py"), encoding="utf-8").read())
    recipes = json.load(open(RECIPES, encoding="utf-8"))
    fresh()
    default_level = recipes.get("_level", SET)
    report = {}
    for name in NAMES:
        sc = work_scene()
        clear(sc)
        col = bpy.data.collections.new(name); sc.collection.children.link(col)
        objs = []
        light = recipes[name].get("light")
        for entry in recipes[name]["pieces"]:
            # [piece, matrix, game, level, tfrag center]; the first sets saved only [piece, matrix]
            piece, m = entry[0], entry[1]
            game, level = (entry[2], entry[3]) if len(entry) > 3 else ("jak3", default_level)
            # [piece, matrix, game, level, tfrag center, the source's position (its lighting), crop]
            center = entry[4] if len(entry) > 4 else None
            ob = bpy.data.objects.new(piece, mesh(piece, game, level, center, light, entry[6] if len(entry) > 6 else None,
                                                  recipes[name].get("reuv", {}).get(piece)))
            ob["jle_src"] = {"game": game, "level": level, "piece": piece,
                             "at": entry[5] if len(entry) > 5 and entry[5] else [m[i][3] for i in range(3)],
                             **({"center": center} if center is not None else {})}
            retex = recipes[name].get("retexture", {}).get(piece)
            if retex:                                     # a piece of Jak II worn with Jak 3's textures of those names
                key = ("retex", piece, game, level, tuple(retex))
                if key not in MESHES:
                    me2 = ob.data.copy()
                    for k, mt in enumerate(me2.materials):
                        if mt:
                            base = re.sub(r"^jak2-|\.\d{3}$", "", mt.name)
                            try:
                                me2.materials[k] = level_material(retex[0], retex[1], base)
                            except KeyError:
                                pass
                    MESHES[key] = me2
                ob.data = MESHES[key]
                game = retex[0]
            ob.matrix_world = G2B @ Matrix(m) @ G2B.inverted()
            ob["jsc_role"] = _pat.role_of(piece)          # the add-on's collision and texture roles
            if piece in recipes[name].get("modules", []) or re.search(r"facade-(bottom|mid|cap|side)", piece):
                ob["jsc_out"] = "+z"                      # a facade module: its front is its outside
            if game in OTHER_GAMES:
                ob["og_import"] = {"game": game, "level": level}
            for d in recipes[name].get("drawn_only", []):   # a name, or [name, x, y, z]: that copy only
                if d == piece or (isinstance(d, list) and d[0] == piece
                                  and max(abs(m[i][3] - d[1 + i]) for i in range(3)) < 0.5):
                    ob["jsc_role"] = "wear"               # drawn, not met (a gate's panel: its doorway open)
            if recipes[name].get("shape_collision") and ob["jsc_role"] not in _core.NO_COLLISION:
                ob["jsc_role"], ob["jle_shape"] = "wear", True    # met by its own triangles (export's shapes)
            col.objects.link(ob)
            objs.append(ob)
        # the parts the recipe models: [size, matrix, tex, game, level] boxes, [poly, y0, y1, tex, game, level] slabs
        for i, b in enumerate(recipes[name].get("boxes", [])):
            ob = box_part(f"{name}-box-{i}", b[0], b[1], *b[2:5])
            if light:
                paint(ob.data, light)
            col.objects.link(ob)
            objs.append(ob)
        for i, s in enumerate(recipes[name].get("slabs", [])):
            ob = prism_part(f"{name}-slab-{i}", *s[:6])
            if light:
                paint(ob.data, light)
            col.objects.link(ob)
            objs.append(ob)
        # [verts, faces, tex, game, level]: closed parts of any shape (turned blocks, sloped walls), drawn
        # only: Jak meets the recipe's solids (a part's own box would be its world box, too big once turned)
        for i, s in enumerate(recipes[name].get("meshes", [])):
            ob = modeled(f"{name}-mesh-{i}", *s[:5], uvs=s[5] if len(s) > 5 else None)
            ob["jsc_role"] = "wear"
            if len(s) > 6 and s[6]:                       # met by its own triangles (export's shapes)
                ob["jle_shape"] = True
            col.objects.link(ob)
            objs.append(ob)
        bpy.context.view_layer.update()
        r = {"pieces": len(objs)}
        if recipes[name].get("kind") == "kit":
            r["sheets"] = thin(objs)                     # a kit's sheets get their thickness, nothing added
        elif recipes[name].get("kind") in ("building", "wall"):
            r["sheets"], extra = fill(objs, col, roofed=not RUIN.search(name))
            objs += extra
            r["added"] = [o.name for o in extra]
        lo, hi = bbox(objs)
        r.update({"size": [round(hi[i] - lo[i], 1) for i in range(3)], "tris": tris(objs)})
        if EXPORT:
            rel, meta = OUT[name]
            r["collision"] = export(objs, meta["name"], rel, meta, recipes[name].get("pivot"), recipes[name].get("solids", []),
                                    [o for o in objs if o.get("jle_shape")], recipes[name].get("collision_meshes", []))
            r["tod"] = TOD_STATS                          # [nodes lit, vertices matched, by their nearest]
        if globals().get("SHOTS"):
            os.makedirs(SHOTS, exist_ok=True)
            n2 = OUT[name][1]["name"] if "OUT" in globals() else name
            shoot(objs, os.path.join(SHOTS, f"{n2}-a.png"))
            shoot(objs, os.path.join(SHOTS, f"{n2}-b.png"), az=0, el=90)
        report[name] = r
    print("JLE_REPORT", json.dumps(report))
