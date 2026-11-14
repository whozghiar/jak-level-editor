"""What the add-on does, apart from its interface (also used by tools/blender_kit.py): the editor's
library and its index of the game's textures (tools/game_textures.py), the game's images and
materials, UV at the game's scale, collision models, the export for Jak Level Editor."""
import json, math, os, re, struct, sys

import bpy
import bmesh
from mathutils import Matrix, Vector


CUT = 0.149          # the game's alpha reference (on the doubled alpha)
SURFACES = ("stone", "wood", "metal")
STONE_RX = ("stone", "rock", "brick", "cobl", "marble", "sandstone", "rubble", "slumbase", "slumwall", "plaster",
            "stucco", "ditch", "ground", "pavmnt", "cliff", "lightwall", "wall-plain", "tomb", "temple")
METAL_RX = ("metal", "pipe", "tube", "steel", "iron", "rust", "rivet", "bracket", "siding", "awning", "can", "plate",
            "side-support", "furnace", "barrel-metal", "grate")
_INDEX = {}


# ---------------------------------------------------------------- the library and its index
def editor_library():
    """the library the editor uses: its preferences' library_root (OpenGOAL/level-editor/prefs.json,
    in the folder crates/core/src/prefs.rs settings_base gives)"""
    if sys.platform == "win32":
        base = os.environ.get("APPDATA", "")
    elif sys.platform == "darwin":
        base = os.path.expanduser("~/Library/Application Support")
    else:
        base = os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share")
    try:
        with open(os.path.join(base, "OpenGOAL", "level-editor", "prefs.json"), encoding="utf-8") as f:
            return json.load(f).get("library_root", "")
    except (OSError, ValueError):
        return ""


# ------------------------------------------------------------------------------------------------ the game's pieces
# what Jak goes through
NO_COLLISION = {"window", "awning", "light", "sign", "plant", "wear", "wire"}
AXES = {"+x": (1.0, 0.0), "-x": (-1.0, 0.0), "+z": (0.0, 1.0), "-z": (0.0, -1.0)}


def mat(yaw=0.0, scale=(1.0, 1.0, 1.0), at=(0.0, 0.0, 0.0), lean=0.0):
    """4x4 (rows) of a piece: scaled, leant around its own x, turned by `yaw` around Y, moved `at`"""
    c, s = math.cos(yaw), math.sin(yaw)
    cl, sl = math.cos(lean), math.sin(lean)
    ry = [[c, 0, s], [0, 1, 0], [-s, 0, c]]
    rx = [[1, 0, 0], [0, cl, -sl], [0, sl, cl]]
    r = [[sum(ry[i][k] * rx[k][j] for k in range(3)) for j in range(3)] for i in range(3)]
    return [[r[i][0] * scale[0], r[i][1] * scale[1], r[i][2] * scale[2], at[i]] for i in range(3)] + [[0, 0, 0, 1]]


def yaw_to(axis, normal):
    """the turn that sets a piece's own `axis` (+z...) along the horizontal `normal` (x, z)"""
    a = AXES.get(axis or "+z", (0.0, 1.0))
    return math.atan2(normal[0], normal[1]) - math.atan2(a[0], a[1])


def module_out(p):
    """the side a facade module turns out of its building: across its length, the way the game turns
    it most often (its faces' winding says nothing: the game draws both sides)"""
    sx, _, sz = p["local_size"]
    pair = ("+z", "-z") if sx >= sz else ("+x", "-x")
    faces = p.get("faces") or {}
    return max(pair, key=lambda a: faces.get(a, 0))


def pick_piece(pattern, kind):
    """the level's own piece for a part of the add-on (DOOR, WINDOW, POST, BEAM, RAILING), the most
    used on its buildings, or None"""
    best = None
    for name, p in pattern.get("kit", {}).items():
        sx, sy, sz = p.get("local_size") or (0, 0, 0)
        ok = {"DOOR": p["role"] == "door",
              "WINDOW": p["role"] == "window" and p["triangles"] >= 8 and sy >= 1.5,
              "POST": p["role"] in ("post", "beam") and sy >= 2.5 * max(sx, sz, 0.01),
              "BEAM": p["role"] == "beam" and max(sx, sz) >= 2.5 * max(sy, 0.01),
              "RAILING": p["role"] == "railing"}.get(kind, False)
        if ok and (best is None or p["copies"] > pattern["kit"][best]["copies"]):
            best = name
    return best


def piece_matrix(p, length=0.0, height=0.0, normal=(0.0, 1.0)):
    """a piece at its usual size (or `length` along its long side, `height` high), facing `normal`"""
    s = [(a + b) / 2 for a, b in zip(*p["scale_range"])]
    sx, sy, sz = p["local_size"]
    if height and sy:
        s[1] = height / sy
    if length:
        i = 0 if sx >= sz else 2
        s[i] = length / max(p["local_size"][i], 1e-3)
    return mat(yaw_to(p.get("faces_out") or "+z", normal), s)


def index_path(library):
    return os.path.join(library, "textures-index.json")


def load_index(library, force=False):
    """{game: {texture: {levels, pieces, objects, alpha, blend, mpr, size, color, color_word, roles}}}"""
    path = index_path(library)
    if not os.path.isfile(path):
        return {}
    key = (path, os.path.getmtime(path))
    if force or _INDEX.get("key") != key:
        with open(path, encoding="utf-8") as f:
            _INDEX.update(key=key, data=json.load(f))
    return _INDEX["data"]


def games(index):
    return {g: t for g, t in index.items() if not g.startswith("_")}


def levels_of(index, game=None):
    out = set()
    for g, tex in games(index).items():
        if game and g != game:
            continue
        for e in tex.values():
            out.update(e["levels"])
    return sorted(out)


def roles_of(index):
    return sorted(index.get("_roles") or {r for tex in games(index).values() for e in tex.values() for r in e.get("roles", [])})


def query(index, game=None, level=None, role=None, text=None, alpha=None, color=None, n=300):
    """textures, the level's first (then its zone's: the levels sharing its first 6 letters), the
    nearest to `color` (r, g, b in 0..255) first when given"""
    rows = []
    role_rx = (index.get("_roles") or {}).get(role) if role else None
    for g, tex in games(index).items():
        if game and g != game:
            continue
        for name, e in tex.items():
            if role and role not in e.get("roles", []):
                continue
            # the texture's own name says the role: first; only its pieces' names: after
            named = 0 if not role_rx or re.search(role_rx, name) else 1
            if text and text.lower() not in name.lower() and not any(text.lower() in p for p in e["pieces"] + e["objects"]):
                continue
            if alpha == "OPAQUE" and e["alpha"] == "BLEND" or alpha and alpha != "OPAQUE" and e["alpha"] != alpha:
                continue
            lv = e["levels"]
            if level:
                near = sum(v for k, v in lv.items() if k.startswith(level[:6]) and k != level)
                if not lv.get(level) and not near:
                    continue
                tier, weight = (0, lv[level]) if lv.get(level) else (1, near)
            else:
                tier, weight = 0, sum(lv.values())
            dist = math.dist(e["color"], color) if color is not None and e.get("color") else 0.0
            rows.append((named, tier, dist, -weight, g, name))
    rows.sort()
    return [(g, name) for *_, g, name in rows[:n]]


PALETTE = [("Walls", "plaster", r"slumwall|slumbase-wall|wall-plain|plaster|stucco|lightwall|-wall", r"ditch|ground|floor|roof|top|trim"),
           ("Stone", "stone", r"stone|brick|rock|cobl", r"decal|stain"),
           ("Wood", "wood", r"wood|plank|beam|log", r"door"),
           ("Floor", "floor", r"ground|floor|pavmnt|cobl|deck|path", r"ditch|edge|blend"),
           ("Roof", "roof", r"roof|tile|shingle", r"side|rim"),
           ("Metal", "metal", r"metal|steel|siding|sheet|rust", r"pipe|door"),
           ("Pipes", "pipe", r"pipe|tube", r"^$"),
           ("Frames", "frame", r"frame|trim|support", r"^$"),
           ("Doors", "door", r"door", r"slot|bolt|airlock"),
           ("Windows", "window", r"window", r"stain"),
           ("Railings", "railing", r"rail", r"^$")]


def zone_prefix(index, level):
    """the prefix of the zone's own textures, counted by texture: city-slum for the slums, wascity
    for Spargus, temple for the Monk Temple (two words when they gather many of the level's)"""
    from collections import Counter
    c1, c2 = Counter(), Counter()
    for tex in games(index).values():
        for name, e in tex.items():
            if e["levels"].get(level):
                t = re.split(r"[-_]", name)
                c1[t[0]] += 1
                if len(t) > 1:
                    c2[name[:len(t[0]) + 1 + len(t[1])]] += 1
    if not c1:
        return ""
    p1, n1 = c1.most_common(1)[0]
    p2, n2 = c2.most_common(1)[0] if c2 else ("", 0)
    return p2 if p2.startswith(p1) and n2 >= 0.4 * n1 else p1


def palette(index, level, game=None):
    """for a level: the game's texture of each kind of part: of the level, its own name saying the
    part (the zone's prefix first, 8 px plain colors last), the most used; else the first by role"""
    prefix = zone_prefix(index, level)
    out = []
    for label, role, rx, not_rx in PALETTE:
        best = None
        for g, tex in games(index).items():
            if game and g != game:
                continue
            for name, e in tex.items():
                if e["alpha"] == "BLEND" or not re.search(rx, name) or re.search(not_rx, name):
                    continue
                w = e["levels"].get(level, 0) or sum(v for k, v in e["levels"].items() if k.startswith(level[:6])) / 10
                if not w:
                    continue
                key = (bool(prefix) and name.startswith(prefix), max(e.get("size") or [0]) > 16, w)
                if best is None or key > best[0]:
                    best = (key, (g, name))
        if best is None:
            r = query(index, game, level, role, alpha="OPAQUE", n=1)
            best = (None, r[0]) if r else None
        out.append((label, role, best[1] if best else None))
    return out


def entry(index, game, name):
    return index.get(game, {}).get(name)


# ---------------------------------------------------------------- the game's images
def _read_glb(path):
    with open(path, "rb") as f:
        f.read(12)
        jl, _ = struct.unpack("<II", f.read(8))
        j = json.loads(f.read(jl))
        head = f.read(8)
        b = f.read(struct.unpack("<II", head)[0]) if len(head) == 8 else b""
    return j, b


def cache_dir(library, game):
    d = os.path.join(library, "textures-cache", game)
    os.makedirs(d, exist_ok=True)
    return d


def extract_level(library, game, level):
    """every image of a level (decor and objects) into the cache, as the game's PNG files"""
    import glob
    d = cache_dir(library, game)
    n = 0
    for path in glob.glob(os.path.join(library, game, level, "decor", "*.glb")) + \
            glob.glob(os.path.join(library, game, level, "models", "*.glb")):
        j, b = _read_glb(path)
        for im in j.get("images", []):
            name = im.get("name")
            out = os.path.join(d, f"{name}.png")
            if not name or "bufferView" not in im or os.path.exists(out):
                continue
            bv = j["bufferViews"][im["bufferView"]]
            with open(out, "wb") as f:
                f.write(b[bv.get("byteOffset", 0):bv.get("byteOffset", 0) + bv["byteLength"]])
            n += 1
    return n


def image_file(library, index, game, name):
    """the cached PNG of a texture, extracted from the level that uses it most"""
    out = os.path.join(cache_dir(library, game), f"{name}.png")
    if not os.path.exists(out):
        e = entry(index, game, name) or {}
        for level in sorted(e.get("levels", {}), key=lambda k: -e["levels"][k]):
            extract_level(library, game, level)
            if os.path.exists(out):
                break
    if not os.path.exists(out):
        raise KeyError(f"{name}: not in the extracted levels of {game}")
    return out


def game_image(library, index, game, name):
    """the game's image, its alpha doubled (the PS2's 128 is opaque; the editor halves a model's
    own alpha), packed; named as the editor names the textures of Jak II (jak2-<name>)"""
    for im in bpy.data.images:
        if im.get("jle_tex") == name and im.get("jle_game") == game:
            return im
    src = bpy.data.images.load(image_file(library, index, game, name))
    w, h = src.size
    px = [0.0] * (w * h * 4)
    src.pixels.foreach_get(px)
    for i in range(3, len(px), 4):
        px[i] = min(1.0, px[i] * 2.0)
    img = bpy.data.images.new(("jak2-" if game == "jak2" else "") + name, w, h, alpha=True)
    img.pixels.foreach_set(px)
    img.pack()
    img["jle_tex"], img["jle_game"] = name, game
    bpy.data.images.remove(src)
    return img


def game_material(library, index, game, name, decal=False):
    """`name` opaque, or a decal blended over what is behind (og_translucent) or cut out (MASK), as the
    game's material of that texture says"""
    e = entry(index, game, name) or {}
    kind = ("blend" if e.get("alpha") == "BLEND" or e.get("blend") else "cut") if decal else "opaque"
    mname = f"jle-{name}" + ("" if kind == "opaque" else "-decal")
    m = bpy.data.materials.get(mname)
    if m:
        return m
    m = bpy.data.materials.new(mname)
    m.use_nodes = True
    nt = m.node_tree
    bsdf = nt.nodes.get("Principled BSDF")
    node = nt.nodes.new("ShaderNodeTexImage")
    node.image = game_image(library, index, game, name)
    nt.links.new(node.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 1.0
    if kind == "cut":
        gt = nt.nodes.new("ShaderNodeMath"); gt.operation = "GREATER_THAN"; gt.inputs[1].default_value = CUT
        nt.links.new(node.outputs["Alpha"], gt.inputs[0]); nt.links.new(gt.outputs["Value"], bsdf.inputs["Alpha"])
    elif kind == "blend":
        nt.links.new(node.outputs["Alpha"], bsdf.inputs["Alpha"])
        m.surface_render_method = "BLENDED"
        m["og_translucent"] = True
    m["jle_tex"], m["jle_game"], m["jle_decal"] = name, game, decal
    # laid as the game lays it on its buildings: so many meters a repeat, or once on a face, upright
    # or on its side; else the scale the index measured over the whole level
    rule = texture_rule(library, game, name)
    m["jle_mpr"] = float(rule.get("mpr") or e.get("mpr") or 4.0)
    m["jle_fit"] = bool(rule.get("fit"))
    m["jle_side"] = bool(rule.get("side"))
    return m


def clear_material():
    """drawn by nothing (collision): its texels all cut out"""
    m = bpy.data.materials.get("jle-collision")
    if m:
        return m
    img = bpy.data.images.get("jle-collision") or bpy.data.images.new("jle-collision", 4, 4, alpha=True)
    img.pixels.foreach_set([0.5, 0.5, 0.5, 0.0] * 16)
    img.pack()
    m = bpy.data.materials.new("jle-collision")
    m.use_nodes = True
    nt = m.node_tree
    bsdf = nt.nodes.get("Principled BSDF")
    node = nt.nodes.new("ShaderNodeTexImage"); node.image = img
    gt = nt.nodes.new("ShaderNodeMath"); gt.operation = "GREATER_THAN"; gt.inputs[1].default_value = CUT
    nt.links.new(node.outputs["Color"], bsdf.inputs["Base Color"])
    nt.links.new(node.outputs["Alpha"], gt.inputs[0]); nt.links.new(gt.outputs["Value"], bsdf.inputs["Alpha"])
    m["jle_collision"] = True
    return m


def surface_of(name):
    t = (name or "").lower()
    if any(k in t for k in METAL_RX):
        return "metal"
    if any(k in t for k in STONE_RX):
        return "stone"
    return "wood"


# ---------------------------------------------------------------- UV at the game's scale
def box_uv(bm, faces, mpr, scale=(1, 1, 1), rot90=False, offset=(0.0, 0.0)):
    """box projection: each face by its main axis, one repeat every `mpr` meters"""
    uv = bm.loops.layers.uv.verify()
    for f in faces:
        ax = max(range(3), key=lambda i: abs(f.normal[i]))
        a, b = [(1, 2), (0, 2), (0, 1)][ax]
        for l in f.loops:
            u = l.vert.co[a] * scale[a] / mpr + offset[0]
            v = l.vert.co[b] * scale[b] / mpr + offset[1]
            l[uv].uv = (v, u) if rot90 else (u, v)


def fit_uv(bm, faces, rot90=False):
    """each face its whole image once (a door, a window, a sign: what the game lays once, not repeats)"""
    uv = bm.loops.layers.uv.verify()
    for f in faces:
        ax = max(range(3), key=lambda i: abs(f.normal[i]))
        a, b = [(1, 2), (0, 2), (0, 1)][ax]
        us = [l.vert.co[a] for l in f.loops]
        vs = [l.vert.co[b] for l in f.loops]
        du, dv = (max(us) - min(us)) or 1.0, (max(vs) - min(vs)) or 1.0
        for l in f.loops:
            u, v = (l.vert.co[a] - min(us)) / du, (l.vert.co[b] - min(vs)) / dv
            l[uv].uv = (v, u) if rot90 else (u, v)


def game_uv(obj, rot90=False):
    """each face of `obj` mapped as the game maps its material's texture: repeated every so many
    meters (jle_mpr), upright or on its side (jle_side), or laid once on the face (jle_fit)"""
    me = obj.data
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.normal_update()
    mats = list(me.materials) or [None]
    by_mat = {}
    for f in bm.faces:
        by_mat.setdefault(min(f.material_index, len(mats) - 1), []).append(f)
    for mi, faces in by_mat.items():
        m = mats[mi]
        side = rot90 != bool(m and m.get("jle_side"))
        if m and m.get("jle_fit"):
            fit_uv(bm, faces, side)
        else:
            box_uv(bm, faces, float(m.get("jle_mpr", 4.0)) if m else 4.0, scale=obj.scale, rot90=side)
    bm.to_mesh(me)
    bm.free()
    me.update()


# ---------------------------------------------------------------- collision
def object_surface(obj):
    s = getattr(obj, "jsc_surface", "AUTO")
    if s in ("STONE", "WOOD", "METAL"):
        return s.lower()
    if s == "NONE":
        return None
    counts = {}
    for p in obj.data.polygons:
        m = obj.data.materials[p.material_index] if obj.data.materials else None
        if m and m.get("jle_decal"):
            continue
        name = (m.get("jle_tex") if m else None) or (m.name if m else "")
        counts[surface_of(name)] = counts.get(surface_of(name), 0) + 1
    return max(counts, key=counts.get) if counts else "wood"


def is_drawn(obj):
    """a part of the structure: exported (not Jak's reference, not a collision model)"""
    return obj.type == "MESH" and not obj.get("jsc_reference") and not obj.get("jsc_collision")


def is_visual(obj):
    """a drawn part Jak meets (not a decal, not marked No collision, not a game's piece Jak goes
    through: a window, a vine, a stain...)"""
    if not is_drawn(obj) or getattr(obj, "jsc_surface", "AUTO") == "NONE" or obj.get("jsc_role") in NO_COLLISION:
        return False
    mats = [m for m in obj.data.materials if m]
    return not (mats and all(m.get("jle_decal") for m in mats))


def _pieces(me):
    """the vertices' coordinates of each connected piece of a mesh (union-find over its edges)"""
    parent = list(range(len(me.vertices)))

    def root(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    for e in me.edges:
        a, b = root(e.vertices[0]), root(e.vertices[1])
        if a != b:
            parent[a] = b
    pieces = {}
    for v in me.vertices:
        pieces.setdefault(root(v.index), []).append(v.co.copy())
    return list(pieces.values())


def collision_shapes(obj, mode="BOX", min_size=0.25):
    """world-space triangles' meshes for `obj`: a box (12 triangles) around each of its connected
    pieces at least `min_size` long (each step of a stairs its own: never one block over them), or
    its convex hull"""
    if max(obj.dimensions) < min_size:
        return None
    bm = bmesh.new()
    dg = bpy.context.evaluated_depsgraph_get()
    me = obj.evaluated_get(dg).to_mesh()
    if mode == "HULL":
        pts = [obj.matrix_world @ v.co for v in me.vertices]
        obj.evaluated_get(dg).to_mesh_clear()
        vs = [bm.verts.new(p) for p in pts]
        bmesh.ops.convex_hull(bm, input=vs)
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
        if len(bm.faces) > 64:
            bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(12), verts=bm.verts, edges=bm.edges)
        bmesh.ops.triangulate(bm, faces=bm.faces)
    else:
        role = obj.get("jsc_role")
        # a piece of the game is one box (a roof's slats, a beam: their planks are not walked
        # between); a facade module's box stops 1 m out of its wall (its porch, its awning are not
        # solid blocks in the street); a part of the add-on, a box per connected piece
        pieces = [[v.co.copy() for v in me.vertices]] if role else _pieces(me)
        out = OUT_AXIS.get(obj.get("jsc_out")) if role == "facade" else None
        obj.evaluated_get(dg).to_mesh_clear()
        scale = obj.matrix_world.to_scale()
        for pts in pieces:
            lo = Vector([min(p[i] for p in pts) for i in range(3)])
            hi = Vector([max(p[i] for p in pts) for i in range(3)])
            if out:
                i, sign = out
                if sign > 0:
                    hi[i] = min(hi[i], 1.0 / max(abs(scale[i]), 1e-6))
                else:
                    lo[i] = max(lo[i], -1.0 / max(abs(scale[i]), 1e-6))
            if max(abs((hi[i] - lo[i]) * scale[i]) for i in range(3)) < min_size:
                continue
            # the corners in bound_box's order, then its six faces
            corners = [(x, y, z) for x in (lo.x, hi.x) for y, z in ((lo.y, lo.z), (lo.y, hi.z), (hi.y, hi.z), (hi.y, lo.z))]
            vs = [bm.verts.new(obj.matrix_world @ Vector(c)) for c in corners]
            for q in ((0, 1, 2, 3), (4, 7, 6, 5), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)):
                try:
                    bm.faces.new([vs[i] for i in q])
                except ValueError:
                    pass
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def make_collision(objs, mode="BOX", collection_name="JSC Collision"):
    """one collision object per surface (stone, wood, metal) from `objs`; returns them"""
    col = bpy.data.collections.get(collection_name)
    if col is None:
        col = bpy.data.collections.new(collection_name)
        bpy.context.scene.collection.children.link(col)
    for o in list(col.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    groups = {s: bmesh.new() for s in SURFACES}
    for obj in objs:
        if not is_visual(obj):
            continue
        s = object_surface(obj)
        if not s:
            continue
        shape = collision_shapes(obj, mode)
        if shape is None:
            continue
        dst = groups[s]
        vmap = {v: dst.verts.new(v.co) for v in shape.verts}
        for f in shape.faces:
            try:
                dst.faces.new([vmap[v] for v in f.verts])
            except ValueError:
                pass
        shape.free()
    out = []
    for s, bm in groups.items():
        if not bm.faces:
            bm.free()
            continue
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0001)
        me = bpy.data.meshes.new(f"JSC_Collision_{s.capitalize()}")
        bm.to_mesh(me)
        bm.free()
        me.materials.append(clear_material())
        ob = bpy.data.objects.new(me.name, me)
        ob["jsc_collision"] = s
        ob.display_type = "WIRE"
        ob.hide_render = True
        col.objects.link(ob)
        out.append(ob)
    return out


def density(objs):
    """per collision object: its triangles and about how many of them Jak meets at once (over 460
    he may fall through: the game gathers 460 triangles around him, over about 40 m2 of ground)"""
    rows = []
    for o in objs:
        tris = sum(len(p.vertices) - 2 for p in o.data.polygons)
        pts = [o.matrix_world @ Vector(c) for c in o.bound_box]
        foot = (max(p.x for p in pts) - min(p.x for p in pts)) * (max(p.y for p in pts) - min(p.y for p in pts))
        rows.append((o.name, tris, 2.0 * tris * min(1.0, 40.0 / max(foot, 1.0))))
    return rows


# ---------------------------------------------------------------- export for the editor
def _cutoff(path):
    """Blender writes no alphaCutoff for BLEND: the game's 0.149 (the editor would take glTF's 0.5).
    A material of the game's pieces doubles its color and alpha (the PS2's 128 is full): Blender keeps
    the alpha's 2 but clamps the color's to 1, which would draw the piece half as bright"""
    with open(path, "rb") as f:
        data = f.read()
    magic, ver, _ = struct.unpack("<III", data[:12])
    jl, jt = struct.unpack("<II", data[12:20])
    j = json.loads(data[20:20 + jl])
    for m in j.get("materials", []):
        if m.get("alphaMode") == "BLEND" and "alphaCutoff" not in m:
            m["alphaCutoff"] = CUT
        pbr = m.get("pbrMetallicRoughness", {})
        if pbr.get("baseColorFactor") == [1, 1, 1, 2]:
            pbr["baseColorFactor"] = [2, 2, 2, 2]
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * ((4 - len(js) % 4) % 4)
    rest = data[20 + jl:]
    with open(path, "wb") as f:
        f.write(struct.pack("<III", magic, ver, 20 + len(js) + len(rest)) + struct.pack("<II", len(js), jt) + js + rest)


def _export(objs, path):
    """`objs` (in the context's scene) to `path`, glTF Binary, Y up, their custom properties as extras"""
    sel = {o: o.select_get() for o in bpy.context.view_layer.objects}
    active = bpy.context.view_layer.objects.active
    try:
        for o in bpy.context.view_layer.objects:
            o.select_set(o in objs)
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, use_active_scene=True,
                                  export_apply=True, export_yup=True, export_animations=False, export_extras=True,
                                  export_materials="EXPORT")
    finally:
        for o, s in sel.items():
            o.select_set(s)
        bpy.context.view_layer.objects.active = active
    _cutoff(path)


def _decor(kind, material="stone"):
    return {"collision": {"event": "none", "kind": kind, "material": material, "mode": "auto"}}


def export_prefab(visual, collision, name, library, replace=False, pivot=None):
    """a prefab of the editor's library (<library>/prefabricated/<name>.glb), ready to place: the
    visual parts drawn without collision, the collision models met but not drawn (og_decor), the
    pivot at the bottom middle of the whole, as the editor's prefabs (`pivot`: another point, in
    Blender's world: a modular piece's own, so that it fits its neighbours whatever sticks out)"""
    path = os.path.join(library, "prefabricated", f"{name}.glb")
    if os.path.exists(path) and not replace:
        raise FileExistsError(path)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    objs = list(visual) + list(collision)
    pts = [o.matrix_world @ Vector(c) for o in visual for c in o.bound_box]
    if pivot is None:
        pivot = Vector(((min(p.x for p in pts) + max(p.x for p in pts)) / 2, (min(p.y for p in pts) + max(p.y for p in pts)) / 2,
                        min(p.z for p in pts)))
    saved = {}
    roots = [o for o in objs if o.parent not in objs]
    try:
        for o in objs:
            saved[o] = {k: o.get(k) for k in ("og_kind", "og_model", "og_decor")}
            o["og_kind"] = "render"
            surf = o.get("jsc_collision")
            o["og_model"] = f"{name}-collision-{surf}" if surf else name
            o["og_decor"] = _decor("invisible", surf) if surf else _decor("none")
        for o in roots:
            saved[o]["matrix"] = o.matrix_world.copy()
            o.matrix_world = Matrix.Translation(-pivot) @ o.matrix_world
        _export(objs, path)
    finally:
        for o, s in saved.items():
            if "matrix" in s:
                o.matrix_world = s["matrix"]
            for k in ("og_kind", "og_model", "og_decor"):
                if s.get(k) is None:
                    if k in o:
                        del o[k]
                else:
                    o[k] = s[k]
    return path


def export_models(visual, collision, name, folder):
    """the models of "My models": <folder>/<name>/<name>.glb and one per collision surface (place them
    at one point in the editor, give the visual one collision none and the others invisible)"""
    out = []
    for objs, n in [(list(visual), name)] + [([c], f"{name}-collision-{c['jsc_collision']}") for c in collision]:
        d = os.path.join(folder, n)
        os.makedirs(d, exist_ok=True)
        p = os.path.join(d, f"{n}.glb")
        _export(objs, p)
        out.append(p)
    return out


# ---------------------------------------------------------------- the game's pieces and buildings
_PATTERNS = {}
_PIECES = {}   # (game, piece) -> its mesh, imported once from a prefab of the game
# a piece's side out of its building (the game's axes) as Blender's mesh axis: (index, sign)
OUT_AXIS = {"+z": (1, -1), "-z": (1, 1), "+x": (0, 1), "-x": (0, -1)}
GAME_TO_BLENDER = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))   # glTF's Y up -> Z up


def patterns_path(library):
    return os.path.join(library, "building-patterns.json")


def load_patterns(library, force=False):
    """{game: {level: pattern}} measured by tools/game_buildings.py --build, or {}"""
    path = patterns_path(library)
    if not os.path.isfile(path):
        return {}
    key = (path, os.path.getmtime(path))
    if force or _PATTERNS.get("key") != key:
        with open(path, encoding="utf-8") as f:
            _PATTERNS.update(key=key, data=json.load(f))
    return _PATTERNS["data"]


def piece_name(name):
    """the game's piece a node (or an object imported from it) is a copy of"""
    return re.sub(r"(\.mb)?(-\d+)?(\.\d{3})?$", "", name).removesuffix(".mb")


def piece_mesh(library, game, pattern, name):
    """the mesh of the game's piece `name`, as the game made it (its textures, its triangles):
    imported once from a prefab of the game that holds it, then kept in the file"""
    key = (game, name)
    me = _PIECES.get(key)
    if me is not None and me.name in bpy.data.meshes:
        return me
    for m in bpy.data.meshes:
        if m.get("jsc_piece") == name and m.get("jsc_game") == game:
            _PIECES[key] = m
            return m
    rel = pattern["kit"][name]["file"]
    path = os.path.join(library, "prefabricated", "game", rel)
    before = set(bpy.data.objects)
    scene = bpy.context.scene
    tmp = bpy.data.collections.new("jsc-import")
    scene.collection.children.link(tmp)
    layer = bpy.context.view_layer.active_layer_collection
    bpy.context.view_layer.active_layer_collection = bpy.context.view_layer.layer_collection.children[tmp.name]
    try:
        bpy.ops.import_scene.gltf(filepath=path)
    finally:
        bpy.context.view_layer.active_layer_collection = layer
    for o in [o for o in bpy.data.objects if o not in before]:
        if o.type == "MESH":
            # a texture the pieces of several prefabs wear: one material (the importer makes "name.001")
            for i, m in enumerate(o.data.materials):
                base = re.sub(r"\.\d{3}$", "", m.name) if m else ""
                if m and base != m.name and bpy.data.materials.get(base):
                    o.data.materials[i] = bpy.data.materials[base]
            p = piece_name(o.name)
            if (game, p) not in _PIECES:
                o.data["jsc_piece"], o.data["jsc_game"] = p, game
                o.data.use_fake_user = True
                _PIECES[(game, p)] = o.data
        bpy.data.objects.remove(o)
    bpy.data.collections.remove(tmp)
    for m in [m for m in bpy.data.materials if m.users == 0 and re.search(r"\.\d{3}$", m.name)]:
        bpy.data.materials.remove(m)
    for im in [im for im in bpy.data.images if im.users == 0 and re.search(r"\.\d{3}$", im.name)]:
        bpy.data.images.remove(im)
    if key not in _PIECES:
        raise KeyError(f"{name}: not in {path}")
    return _PIECES[key]


def zone_pattern(library, level, game=None):
    """(game, pattern) of a level's buildings, the game asked first; (None, None) when unmeasured"""
    pats = load_patterns(library)
    for g in ([game] if game in ("jak2", "jak3") else []) + ["jak3", "jak2"]:
        if level in pats.get(g, {}):
            return g, pats[g][level]
    return None, None


def texture_rule(library, game, name):
    """how the game lays texture `name` on its buildings (the level where it covers most): {mpr
    (meters a repeat), fit (laid once on a face, not repeated), side (its image turned a quarter)}"""
    best = None
    for pattern in load_patterns(library).get(game, {}).values():
        x = pattern["textures"].get(name)
        if x and (best is None or x["area"] > best["area"]):
            best = x
    if not best:
        return {}
    return {"mpr": best["meters_per_repeat"], "fit": (best["fitted"] or 0) >= 0.6,
            "side": best["image_upright"] is not None and best["image_upright"] <= 0.4}


def pattern_palette(pattern):
    """{role of PALETTE: texture} from what the level's buildings wear, the most surface first"""
    out = {}
    for name, x in pattern["textures"].items():
        n, f = name.lower(), x["faces"]
        roles = []
        if x["role"] in ("wear", "plant", "light", "sign", "wire"):
            continue
        if x["role"] == "facade" and f["wall"] >= 0.5:
            roles.append("stone" if re.search(r"stone|brick|base|bottom|rock", n) else "plaster")
        if re.search(r"wood|plank|beam|log", n) or x["role"] in ("beam", "post"):
            roles.append("wood")
        if x["role"] == "roof" and f["top"] + f["bottom"] >= 0.3:
            roles.append("roof")
        if f["top"] >= 0.6 and x["role"] not in ("roof",):
            roles.append("floor")
        if re.search(r"metal|steel|rust|sheet|siding", n):
            roles.append("metal")
        roles += [r for r in ("pipe", "frame", "door", "railing") if x["role"] == r]
        if x["role"] == "window" and "window" in n:
            roles.append("window")
        for r in roles:
            out.setdefault(r, name)
    return out


def add_piece(library, game, pattern, name, at=(0, 0, 0), length=0.0, height=0.0, collection=None):
    """the game's piece `name` at `at`, facing Blender's front (-Y), at its usual size (or `length`
    long, `height` high), with the pieces the game always puts with it (a door's frame); its objects"""
    col = collection or bpy.context.collection
    out = []
    for n in [name] + list(pattern["kit"][name].get("with", [])):
        p = pattern["kit"].get(n)
        if not p:
            continue
        m = piece_matrix(p, length if n == name else 0.0, height if n == name else 0.0)
        ob = bpy.data.objects.new(f"jsc-{n}", piece_mesh(library, game, pattern, n))
        ob.matrix_world = Matrix.Translation(Vector(at)) @ GAME_TO_BLENDER @ Matrix(m) @ GAME_TO_BLENDER.inverted()
        ob["jsc_role"] = p["role"]
        if p.get("faces_out"):
            ob["jsc_out"] = module_out(p) if p["role"] == "facade" else p["faces_out"]
        col.objects.link(ob)
        out.append(ob)
    return out


def game_building_file(library, game, pattern, name):
    """the file of one of the level's buildings measured, by its name ("Slum house") or its file"""
    for b in pattern["buildings"]:
        if name in (b["name"], b["file"], b["file"].removesuffix(".glb")):
            return os.path.join(library, "prefabricated", "game", b["file"])
    raise KeyError(f"{name}: not one of the level's buildings ({', '.join(b['name'] for b in pattern['buildings'])})")


def add_building(library, game, level, building, at=(0, 0, 0), collection="JSC Building"):
    """one of the level's own buildings as the game made it, its pieces linked copies in
    `collection`: to model next to it or from it (its variants are the editor's); its objects"""
    from . import patterns
    pattern = load_patterns(library)[game][level]
    copies = patterns.building_copies(game_building_file(library, game, pattern, building))
    col = bpy.data.collections.get(collection) or bpy.data.collections.new(collection)
    if col.name not in bpy.context.scene.collection.children:
        bpy.context.scene.collection.children.link(col)
    move = Matrix.Translation(Vector(at))
    out = []
    for name, role, m in copies:
        if name not in pattern["kit"]:
            continue
        ob = bpy.data.objects.new(f"jsc-{name}", piece_mesh(library, game, pattern, name))
        ob.matrix_world = move @ GAME_TO_BLENDER @ Matrix(m) @ GAME_TO_BLENDER.inverted()
        ob["jsc_role"] = role
        if pattern["kit"][name].get("faces_out"):
            ob["jsc_out"] = module_out(pattern["kit"][name]) if role == "facade" else pattern["kit"][name]["faces_out"]
        col.objects.link(ob)
        out.append(ob)
    return out


def selftest():
    """blender -b --factory-startup --python-expr "import sys; sys.path.insert(0, 'tools/blender');
    from jak_structure_creation_helper import core; core.selftest()": three steps, three boxes"""
    bm = bmesh.new()
    for i in range(3):  # three separate cubes, each higher, as the Stairs part makes them
        z = (i + 1) * 0.6
        bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((0, i * 0.95, z / 2)) @ Matrix.Diagonal((3, 0.95, z, 1)))
    me = bpy.data.meshes.new("jsc-selftest")
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(me.name, me)
    bpy.context.scene.collection.objects.link(ob)
    try:
        shapes = collision_shapes(ob, "BOX")
        tops = sorted(round(max(v.co.z for v in f.verts), 2) for f in shapes.faces)
        assert len(shapes.faces) == 18, len(shapes.faces)    # 3 boxes of 6 quads
        assert set(tops) == {0.0, 0.6, 1.2, 1.8}, set(tops)   # each step its own height (one block: 0, 1.8)
        shapes.free()
    finally:
        bpy.data.objects.remove(ob)
        bpy.data.meshes.remove(me)
    print("selftest ok")
