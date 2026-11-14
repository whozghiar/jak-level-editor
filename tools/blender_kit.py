"""Building blocks for a model of Jak Level Editor made in Blender from the game's textures.

Run inside Blender (the Blender MCP's execute_blender_code, or blender -b):

    REPO = r"<repo>"
    exec(open(REPO + "/tools/blender_kit.py", encoding="utf-8").read())
    kit_begin("jle-<name>", library=r"<repo>/library")
    box((4, 0.9, 12), (0, -9, 6), tex="city-slumbase-wall-3")      # visual + its collision
    cyl(0.3, 8, (2, 2, 4), tex="city-slum-medpipe-01")
    decal("city-slum-blotch-withstreaks-01", 3, 6, (0, -9.04, 8), "-y")
    kit_end(r"<out>/<name>")      # <name>.glb + <name>-collision-<surface>.glb

    # or with the game's own pieces (tools/game_buildings.py --build measures them):
    objs = piece("ctysluma", "city-slum-lamp-01") + piece("ctysluma", "city-slum-woodbeam-small-01", (0, 0, 4))
    kit_prefab(objs, "my-slum-lamp")   # <library>/prefabricated/my-slum-lamp.glb, collision set

Sizes in meters, Blender Z up, the front towards -Y (+Z in the editor). Every visible part gets a
collision of its own, a box or a prism without bevels, in the collision model of its surface (stone,
wood, metal: read from its texture), so that Jak meets everything he sees: decals, wires and parts
under 0.25 m excepted, and `col=None` for parts drawn but not met (loose rubble: give the heap one
`solid(...)` instead). Textures are the game's (tools/game_textures.py finds them by role), loaded
straight from the extracted levels' .glb, their alpha doubled (the PS2's 128 is opaque; the editor
halves the alpha of a model's own images). The MPR table says how many meters one repeat covers.
"""
import bpy, bmesh, json, math, os, random, sys
from mathutils import Vector, Matrix, Euler

# run by exec(open(REPO + "/tools/blender_kit.py").read()): REPO says where the repository is
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)) if "__file__" in globals()
                                else os.path.join(globals()["REPO"], "tools"), "blender"))
from jak_structure_creation_helper import core as _core   # images, materials, collision material, export

KIT = {"rng": random.Random(1)}
MPR = {}            # texture -> meters per repeat (else the index's, else 4)
CUT = 0.149         # the game's alpha reference


class _Group:
    def __init__(self, name):
        self.name, self.bm, self.mats = name, bmesh.new(), []
        self.uv = self.bm.loops.layers.uv.verify()

    def mat(self, tex):
        if tex not in self.mats:
            self.mats.append(tex)
        return self.mats.index(tex)


def kit_begin(scene_name, library, mpr=None, seed=1, masked=()):
    """a scene of our own, emptied; the groups: visual and one collision group per surface"""
    old = bpy.data.scenes.get(scene_name)
    if old:
        for o in list(old.objects):
            bpy.data.objects.remove(o, do_unlink=True)
        bpy.data.scenes.remove(old)
    KIT.update(scene=bpy.data.scenes.new(scene_name), library=library, rng=random.Random(seed),
               groups={g: _Group(g) for g in ("visual", "col_stone", "col_wood", "col_metal")})
    MPR.update(mpr or {})
    index = os.path.join(library, "textures-index.json")
    KIT["index"] = json.load(open(index, encoding="utf-8")) if os.path.exists(index) else {}
    return KIT["scene"]


def surface(tex):
    return _core.surface_of(tex.lstrip("@"))


def mpr(tex):
    """meters one repeat covers: as given, else as the game repeats it on its buildings
    (building-patterns.json), else over its levels (the index), else 4"""
    t = tex.lstrip("@")
    if t in MPR:
        return MPR[t]
    for game in ("jak2", "jak3"):
        rule = _core.texture_rule(KIT["library"], game, t) if KIT.get("library") else {}
        if rule.get("mpr"):
            return max(1.0, min(10.0, rule["mpr"]))
    for g in _core.games(KIT.get("index", {})).values():
        if t in g and g[t].get("mpr"):
            return max(1.0, min(8.0, g[t]["mpr"]))
    return 4.0


def fitted(tex):
    """the game lays this texture once on a face (a door, a stain), rather than repeating it"""
    t = tex.lstrip("@")
    return any(_core.texture_rule(KIT["library"], g, t).get("fit") for g in ("jak2", "jak3")) if KIT.get("library") else False


# ---------------------------------------------------------------- the game's images: the add-on's core
def _game_of(tex):
    """the game holding `tex` (Jak II first: its name in the editor is jak2-<tex>)"""
    for game in ("jak2", "jak3"):
        if tex in KIT.get("index", {}).get(game, {}):
            return game
    raise KeyError(f"no texture {tex} in the index (tools/game_textures.py --build)")


def image(tex):
    """the game's image, its alpha doubled, packed (core.game_image)"""
    return _core.game_image(KIT["library"], KIT["index"], _game_of(tex), tex)


def material(tex):
    """`tex` opaque, or `@tex` a decal, blended or cut out as the game's material is (core.game_material)"""
    t = tex.lstrip("@")
    return _core.game_material(KIT["library"], KIT["index"], _game_of(t), t, decal=tex.startswith("@"))


# ---------------------------------------------------------------- shapes
def _faces(verts):
    return list({f for v in verts for f in v.link_faces})


def _island(seed):
    """every face connected to `seed` through edges: one box, whatever an operator rebuilt of it"""
    seen, stack = set(seed), list(seed)
    while stack:
        for e in stack.pop().edges:
            for f in e.link_faces:
                if f not in seen:
                    seen.add(f)
                    stack.append(f)
    return list(seen)


def _uv(g, faces, tex, rot90=False, fit=False):
    rng = KIT["rng"]
    fit = fit or fitted(tex)
    m, ox, oy = mpr(tex), rng.random(), rng.random()
    lo = span = None
    if fit:
        co = [v.co for f in faces for v in f.verts]
        lo = Vector((min(c.x for c in co), min(c.y for c in co), min(c.z for c in co)))
        span = Vector((max(c.x for c in co), max(c.y for c in co), max(c.z for c in co))) - lo
    for f in faces:
        ax = max(range(3), key=lambda i: abs(f.normal[i]))
        a, b = [(1, 2), (0, 2), (0, 1)][ax]
        for l in f.loops:
            c = l.vert.co
            if fit:
                u, v = (c[a] - lo[a]) / max(span[a], 1e-6), (c[b] - lo[b]) / max(span[b], 1e-6)
            else:
                u, v = c[a] / m + ox, c[b] / m + oy
            l[g.uv].uv = (v, u) if rot90 else (u, v)


def _place(g, verts, loc, rot):
    M = Matrix.Translation(Vector(loc)) @ Euler([math.radians(r) for r in rot]).to_matrix().to_4x4()
    bmesh.ops.transform(g.bm, matrix=M, verts=verts)


def solid(size, loc, rot=(0, 0, 0), col="stone"):
    """a collision box only (a heap of rubble, a ramp, a closed roof): 12 triangles"""
    g = KIT["groups"]["col_" + col]
    vs = bmesh.ops.create_cube(g.bm, size=1.0, matrix=Matrix.Diagonal((*size, 1)))["verts"]
    _place(g, vs, loc, rot)


def box(size, loc, rot=(0, 0, 0), tex="city-dirtywood", bevel=0.0, taper=1.0, faces=None, rot90=False, fit=False,
        jag=0.0, jag_axis=None, gable=False, col="auto"):
    """a box of `size` centered at `loc`, turned by `rot` (degrees): taper scales its top, gable makes it
    a triangle across y, jag breaks one end (a broken plank), faces maps '+x', '-y'... to textures.
    col: 'auto' (its texture's surface), 'stone'|'wood'|'metal', or None (not met)."""
    g = KIT["groups"]["visual"]
    rng = KIT["rng"]

    def shape(bm):
        vs = bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Diagonal((*size, 1)))["verts"]
        if gable:
            for v in vs:
                if v.co.z > 0:
                    v.co.y = 0.0
        if taper != 1.0:
            for v in vs:
                if v.co.z > 0:
                    v.co.x *= taper; v.co.y *= taper
        return vs

    vs = shape(g.bm)
    if jag:
        ax = jag_axis if jag_axis is not None else max(range(3), key=lambda i: size[i])
        hi = max(v.co[ax] for v in vs)
        cut = {v: rng.uniform(0, jag) for v in vs if abs(v.co[ax] - hi) < 1e-4}
        for v, d in cut.items():
            v.co[ax] -= d
    fs = _faces(vs)
    if bevel:
        edges = list({e for f in fs for e in f.edges})
        res = bmesh.ops.bevel(g.bm, geom=edges, offset=bevel, offset_type="OFFSET", segments=1, profile=0.5,
                              affect="EDGES", clamp_overlap=True)
        # the bevel rebuilds the box's own faces too (they are in neither list): the whole island
        fs = _island([f for f in res["faces"] if f.is_valid] + [f for f in fs if f.is_valid])
        vs = list({v for f in fs for v in f.verts})
    bmesh.ops.recalc_face_normals(g.bm, faces=fs)
    for f in fs:
        f.normal_update()
        t = tex
        if faces:
            ax = max(range(3), key=lambda i: abs(f.normal[i]))
            t = faces.get(("+" if f.normal[ax] > 0 else "-") + "xyz"[ax], faces.get("other", tex))
        f.material_index = g.mat(t)
    for t in {tex, *(faces or {}).values()}:
        sel = [f for f in fs if g.mats[f.material_index] == t]
        if sel:
            _uv(g, sel, t, rot90=rot90, fit=fit and t == tex)
    _place(g, vs, loc, rot)
    # its collision: the same box without bevel nor broken end
    if col and max(size) >= 0.25 and min(size) >= 0.02:
        s = surface(tex) if col == "auto" else col
        cg = KIT["groups"]["col_" + s]
        cvs = shape(cg.bm)
        _place(cg, cvs, loc, rot)
    return vs


def cyl(r, h, loc, rot=(0, 0, 0), tex="city-slum-medpipe-01", seg=8, r2=None, col="auto"):
    """a cylinder along its z (a pipe, a barrel): uv around it; its collision a prism of 6 sides"""
    g = KIT["groups"]["visual"]
    vs = bmesh.ops.create_cone(g.bm, cap_ends=True, cap_tris=False, segments=seg, radius1=r,
                               radius2=r if r2 is None else r2, depth=h)["verts"]
    mi, m = g.mat(tex), mpr(tex)
    fit = fitted(tex)
    if fit:   # laid once around it and along it, as the game's pipes and tanks of fitted textures
        R = max(r, r if r2 is None else r2)
        side = [v for v in vs if abs(math.hypot(v.co.x, v.co.y)) > 1e-6]
        ang = {v: math.atan2(v.co.y, v.co.x) % (2 * math.pi) for v in side}
        a_lo = min(ang.values())
    for f in _faces(vs):
        f.material_index = mi
        if abs(f.normal.z) > 0.7:
            for l in f.loops:
                c = l.vert.co
                l[g.uv].uv = (c.x / (2 * R) + 0.5, c.y / (2 * R) + 0.5) if fit else (c.x / m, c.y / m)
        elif fit:
            us = [(ang[l.vert] - a_lo) / (2 * math.pi) for l in f.loops]
            if max(us) - min(us) > 0.5:   # the face across the seam: its first side at 1
                us = [u if u > 0.5 else 1.0 for u in us]
            for l, u in zip(f.loops, us):
                l[g.uv].uv = (u, l.vert.co.z / h + 0.5)
        else:
            a0 = math.atan2(f.verts[0].co.y, f.verts[0].co.x)
            for l in f.loops:
                a = math.atan2(l.vert.co.y, l.vert.co.x)
                while a - a0 > math.pi: a -= 2 * math.pi
                while a0 - a > math.pi: a += 2 * math.pi
                l[g.uv].uv = (a * r / m, l.vert.co.z / m)
    _place(g, vs, loc, rot)
    if col and max(2 * r, h) >= 0.25:
        cg = KIT["groups"]["col_" + (surface(tex) if col == "auto" else col)]
        cvs = bmesh.ops.create_cone(cg.bm, cap_ends=True, cap_tris=False, segments=6, radius1=r,
                                    radius2=r if r2 is None else r2, depth=h)["verts"]
        _place(cg, cvs, loc, rot)
    return vs


def decal(tex, w, h, c, face, rot=0.0, flip=False):
    """a quad of the game's decal `tex` (w x h m) at c facing `face` ('+x', '-y', '+z'...): not met"""
    g = KIT["groups"]["visual"]
    r = math.radians(rot)
    pts = [(x * math.cos(r) - y * math.sin(r), x * math.sin(r) + y * math.cos(r))
           for x, y in [(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)]]
    ax, sgn = "xyz".index(face[1]), (1 if face[0] == "+" else -1)
    vs = []
    for u, v in pts:
        p = list(c)
        if ax == 0:
            p[1] += u * sgn; p[2] += v
        elif ax == 1:
            p[0] += -u * sgn; p[2] += v
        else:
            p[0] += u; p[1] += v * sgn
        vs.append(g.bm.verts.new(p))
    f = g.bm.faces.new(vs)
    f.normal_update()
    f.material_index = g.mat("@" + tex)
    for l, (u, v) in zip(f.loops, [(0, 0), (1, 0), (1, 1), (0, 1)]):
        l[g.uv].uv = ((1 - u) if flip else u, v)
    return f


def beam(p0, p1, t, tex, col="auto"):
    """a thin box from p0 to p1 (a wire, a strut at any angle)"""
    g = KIT["groups"]["visual"]
    p0, p1 = Vector(p0), Vector(p1)
    d = p1 - p0
    M = Matrix.Translation((p0 + p1) / 2) @ d.to_track_quat("Y", "Z").to_matrix().to_4x4() @ Matrix.Diagonal((t, d.length, t, 1))
    if fitted(tex):   # laid once along it, as the game's wires: uv of the unit cube, then placed
        vs = bmesh.ops.create_cube(g.bm, size=1.0)["verts"]
        for f in _faces(vs):
            f.material_index = g.mat(tex)
            a = 0 if abs(f.normal.x) < 0.5 else 2
            for l in f.loops:
                l[g.uv].uv = (l.vert.co[a] + 0.5, l.vert.co.y + 0.5)
        bmesh.ops.transform(g.bm, matrix=M, verts=vs)
    else:
        vs = bmesh.ops.create_cube(g.bm, size=1.0, matrix=M)["verts"]
        for f in _faces(vs):
            f.material_index = g.mat(tex)
            for l in f.loops:
                l[g.uv].uv = (l.vert.co.x / mpr(tex), l.vert.co.y / mpr(tex))
    if col and t >= 0.25:
        cg = KIT["groups"]["col_" + (surface(tex) if col == "auto" else col)]
        bmesh.ops.create_cube(cg.bm, size=1.0, matrix=M)


# ---------------------------------------------------------------- objects, export
def kit_objects(name):
    """the groups made meshes and objects in the scene: <Name>_Visual, <Name>_Collision<Surface>"""
    sc = KIT["scene"]
    col = bpy.data.collections.new(name)
    sc.collection.children.link(col)
    out = {}
    for g in KIT["groups"].values():
        if not g.bm.faces:
            continue
        mname = name + ("_Visual" if g.name == "visual" else "_Collision" + g.name[4:].capitalize())
        me = bpy.data.meshes.get(mname)
        if me:
            bpy.data.meshes.remove(me)
        me = bpy.data.meshes.new(mname)
        if g.name != "visual":
            bmesh.ops.remove_doubles(g.bm, verts=g.bm.verts, dist=0.0001)
        g.bm.to_mesh(me)
        g.bm.free()
        if g.name == "visual":
            for t in g.mats:
                me.materials.append(material(t))
        else:
            me.materials.append(_core.clear_material())
        ob = bpy.data.objects.new(mname, me)
        col.objects.link(ob)
        if g.name != "visual":
            ob.display_type = "WIRE"
        out[g.name] = (ob, sum(len(p.vertices) - 2 for p in me.polygons))
    return out


def kit_end(out_base):
    """the meshes made, then exported: <out_base>.glb and <out_base>-collision-<surface>.glb (glTF Binary, Y up).
    Through a collection of the context's scene: export_scene.gltf under temp_override(scene=...) crashed
    Blender 5.2 in the background; use_active_scene keeps the other scenes out."""
    name = os.path.basename(out_base)
    objs = kit_objects("".join(p.capitalize() for p in name.split("-")))
    ctx = bpy.context.scene
    tmp = bpy.data.collections.new("jle-export")
    ctx.collection.children.link(tmp)
    report = {}
    try:
        for key, (ob, tris) in objs.items():
            path = out_base + ("" if key == "visual" else "-collision-" + key[4:]) + ".glb"
            tmp.objects.link(ob)
            _core._export([ob], path)
            tmp.objects.unlink(ob)
            report[os.path.basename(path)] = tris
    finally:
        bpy.data.collections.remove(tmp)
    print("JLE_KIT", json.dumps(report))
    return report


# ---------------------------------------------------------------- the game's own pieces (the add-on's core)
def building(level, name, at=(0, 0, 0), game=None):
    """one of `level`'s own buildings (its name: "Slum house") as the game made it, to model next
    to it or from it (its variants are the editor's); its objects"""
    g, pattern = _core.zone_pattern(KIT["library"], level, game)
    if not pattern:
        raise KeyError(f"{level}: not measured (python tools/game_buildings.py --build)")
    return _core.add_building(KIT["library"], g, level, name, at=at)


def piece(level, name, at=(0, 0, 0), length=0.0, height=0.0, game=None):
    """the game's piece `name` of `level`'s buildings (with what the game puts with it: a door's
    frame), facing -Y, at its usual size; its objects"""
    g, pattern = _core.zone_pattern(KIT["library"], level, game)
    return _core.add_piece(KIT["library"], g, pattern, name, at=at, length=length, height=height)


def kit_prefab(objs, name, mode="BOX", replace=False, library=None, pivot=None):
    """`objs` (the game's pieces, the add-on's parts) a prefab of the library, ready to place: their
    collision made (one box a piece of the game, a facade module's stopping 1 m out of its wall),
    then <library>/prefabricated/<name>.glb (`library`: another one than the kit's); its path"""
    col = _core.make_collision(objs, mode)
    drawn = [o for o in objs if _core.is_drawn(o)]
    path = _core.export_prefab(drawn, col, name, library or KIT["library"], replace, pivot)
    print("JLE_PREFAB", path, sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in drawn), "triangles drawn")
    return path
