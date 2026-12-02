"""What the add-on does, apart from its interface (also used by tools/blender_kit.py): the editor's
library and its index of the game's textures (tools/game_textures.py), the game's images and
materials, UV at the game's scale, collision models, the export for Jak Level Editor."""
import json, math, os, re, struct, sys

import bpy
import bmesh
from mathutils import Matrix, Vector

from . import games as profiles


CUT = 0.149          # the game's alpha reference (on the doubled alpha)
FLAGS = ("noedge", "nocamera", "noentity", "nolineofsight")   # og_decor's collision flags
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
    """{game: textures} of the index: the add-on's game only, every game from the source folder"""
    return {g: t for g, t in index.items() if not g.startswith("_") and (not profiles.ACTIVE or g == profiles.GAME)}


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
    own alpha), packed; named as the editor names the game's textures (jak1-<name>, jak2-<name>, Jak 3's as they are)"""
    for im in bpy.data.images:
        if im.get("jle_tex") == name and im.get("jle_game") == game:
            return im
    src = bpy.data.images.load(image_file(library, index, game, name))
    w, h = src.size
    px = [0.0] * (w * h * 4)
    src.pixels.foreach_get(px)
    for i in range(3, len(px), 4):
        px[i] = min(1.0, px[i] * 2.0)
    img = bpy.data.images.new(profiles.PROFILES[game].IMAGE_PREFIX + name, w, h, alpha=True)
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
    m["jle_mpr"] = float(rule.get("mpr") or e.get("mpr") or profiles.repeat(game))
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


def surface_of(name, game=None):
    """the surface a texture's name says, by the game's words (games/<game>.py)"""
    return profiles.surface_of(name, game)


# ---------------------------------------------------------------- UV at the game's scale
# Cube project, Fit faces and Randomize UV after Theory-box's Jak 1 Level Builder Tool (uv_tools.py),
# in world space: the parts of a wall line up, and a face seen from the back is never mirrored
def frame(n):
    """the (u, v) world axes of a face turned to `n`: a wall's upright (v up), a floor's along X and Y"""
    up = Vector((0, 1, 0)) if abs(n.z) > 0.7 else Vector((0, 0, 1))
    u = up.cross(n)
    if u.length < 1e-6:
        u = Vector((1, 0, 0))
    u.normalize()
    return u, n.cross(u).normalized()


def _world(bm, faces, mw):
    """(the UV layer, each face's world normal) of `faces` of an object placed by `mw`"""
    n3 = mw.to_3x3().inverted_safe().transposed()
    return bm.loops.layers.uv.verify(), {f: (n3 @ f.normal).normalized() for f in faces}


def _near_origin(uv, faces, key):
    """each island (faces joined by edges, the same `key`) moved by whole repeats next to UV 0: the same
    look, and UVs that stay small far from the scene's middle"""
    fs, seen = set(faces), set()
    for f in faces:
        if f in seen:
            continue
        isl, todo = [], [f]
        seen.add(f)
        while todo:
            g = todo.pop()
            isl.append(g)
            for h in {h for e in g.edges for h in e.link_faces}:
                if h in fs and h not in seen and key[h] == key[f]:
                    seen.add(h)
                    todo.append(h)
        lo = [math.floor(min(l[uv].uv[i] for g in isl for l in g.loops) + 1e-6) for i in (0, 1)]
        for g in isl:
            for l in g.loops:
                l[uv].uv = (l[uv].uv[0] - lo[0], l[uv].uv[1] - lo[1])


def box_uv(bm, faces, mpr, mw=Matrix(), rot90=False):
    """Cube project: each face along its nearest world axis, walls upright, one repeat every `mpr`
    meters (turned a quarter with `rot90`)"""
    uv, normal = _world(bm, faces, mw)
    side = {}
    for f in faces:
        i = max(range(3), key=lambda k: abs(normal[f][k]))
        n = Vector((0, 0, 0))
        n[i] = 1.0 if normal[f][i] >= 0 else -1.0
        side[f] = i * 2 + (n[i] > 0)
        u, v = frame(n)
        for l in f.loops:
            p = mw @ l.vert.co
            a, b = p.dot(u) / mpr, p.dot(v) / mpr
            l[uv].uv = (b, -a) if rot90 else (a, b)
    _near_origin(uv, faces, side)


_SQUARE, _CORNER = ((0, 0), (1, 0), (1, 1), (0, 1)), ((0, 0), (1, 0), (0, 1))


def fit_uv(bm, faces, mw=Matrix(), rot90=False):
    """Fit faces: each face its whole image once (what the game lays once: a door, a window, a sign): a
    quad's corners on the image's, its bottom edge along U, upright on a wall; a triangle's widest corner
    on (0, 0); a face of more sides fitted by its bounds"""
    uv, normal = _world(bm, faces, mw)
    for f in faces:
        u, v = frame(normal[f])
        p = [mw @ l.vert.co for l in f.loops]
        k = len(p)
        if k == 4:
            s = max(range(4), key=lambda i: (p[(i + 1) % 4] - p[i]).normalized().dot(u))
            out = [_SQUARE[(i - s) % 4] for i in range(4)]
        elif k == 3:
            s = max(range(3), key=lambda i: (p[(i + 1) % 3] - p[i]).angle(p[(i + 2) % 3] - p[i], 0.0))
            out = [_CORNER[(i - s) % 3] for i in range(3)]
        else:
            us, vs = [x.dot(u) for x in p], [x.dot(v) for x in p]
            du, dv = (max(us) - min(us)) or 1.0, (max(vs) - min(vs)) or 1.0
            out = [((a - min(us)) / du, (b - min(vs)) / dv) for a, b in zip(us, vs)]
        for l, (a, b) in zip(f.loops, out):
            l[uv].uv = (b, 1.0 - a) if rot90 else (a, b)


def jitter_uv(bm, faces, dist, seed=0):
    """Randomize UV: each UV point moved at random by up to `dist` (1: a whole repeat), the faces that
    share it still joined: a little life in a texture the game would not lay twice the same"""
    import random
    rng = random.Random(seed)
    uv = bm.loops.layers.uv.verify()
    done = set()
    for f in sorted(faces, key=lambda f: f.index):
        for l in f.loops:
            if l in done:
                continue
            c = l[uv].uv.copy()
            same = [x for x in l.vert.link_loops if x not in done and (x[uv].uv - c).length < 1e-5]
            a, r = rng.uniform(0.0, 2 * math.pi), dist * math.sqrt(rng.random())
            for x in same:
                x[uv].uv = (x[uv].uv[0] + r * math.cos(a), x[uv].uv[1] + r * math.sin(a))
            done.update(same)


def game_uv(obj, rot90=False, size=0.0, bm=None, faces=None):
    """the faces of `obj` (all, or `faces` of the edit-mode `bm`) mapped as the game maps their
    material's texture: laid once on the face (jle_fit), else repeated every so many meters (jle_mpr,
    the game's usual when unknown; `size` when given), upright or on its side (jle_side)"""
    own = bm is None
    if own:
        bm = bmesh.new()
        bm.from_mesh(obj.data)
    bm.normal_update()
    mats = list(obj.data.materials) or [None]
    by_mat = {}
    for f in bm.faces if faces is None else faces:
        by_mat.setdefault(min(f.material_index, len(mats) - 1), []).append(f)
    for mi, fs in by_mat.items():
        m = mats[mi]
        side = rot90 != bool(m and m.get("jle_side"))
        if m and m.get("jle_fit") and not size:
            fit_uv(bm, fs, obj.matrix_world, side)
        else:
            mpr = size or float(m.get("jle_mpr", 0.0) if m else 0.0) or profiles.repeat(m.get("jle_game") if m else None)
            box_uv(bm, fs, mpr, obj.matrix_world, side)
    if own:
        bm.to_mesh(obj.data)
        bm.free()
        obj.data.update()


# ---------------------------------------------------------------- collision
def prop(obj, key, default):
    """an object's collision setting of the add-on (Surface, Event, Mode, Flags: <prefix>_<key>)"""
    return getattr(obj, f"{profiles.OP}_{key}", default)


def object_surface(obj):
    s = prop(obj, "surface", "AUTO")
    if s == "NONE":
        return None
    if s != "AUTO":
        return s.lower()
    counts = {}
    for p in obj.data.polygons:
        m = obj.data.materials[p.material_index] if obj.data.materials else None
        if m and m.get("jle_decal"):
            continue
        name = (m.get("jle_tex") if m else None) or (m.name if m else "")
        k = surface_of(name, m.get("jle_game") if m else None)
        counts[k] = counts.get(k, 0) + 1
    return max(counts, key=counts.get) if counts else surface_of("")


def collision_key(obj):
    """(surface, event, mode, flags) of `obj`'s collision, None when Jak goes through it"""
    s = object_surface(obj)
    if not s:
        return None
    return (s, prop(obj, "event", "none").lower(), prop(obj, "mode", "AUTO").lower(),
            tuple(f for f in FLAGS if f.upper() in prop(obj, "flags", set())))


def key_label(key):
    """stone, wood-deadly, metal-wall-noedge...: a collision model's name"""
    s, event, mode, flags = key
    return "-".join([s] + [event] * (event != "none") + [mode] * (mode != "auto") + list(flags))


def is_drawn(obj):
    """a part of the structure: exported (not Jak's reference, not a collision model)"""
    return obj.type == "MESH" and not obj.get("jsc_reference") and not obj.get("jsc_collision")


def is_visual(obj):
    """a drawn part Jak meets (not a decal, not marked No collision, not a game's piece Jak goes
    through: a window, a vine, a stain...)"""
    if not is_drawn(obj) or prop(obj, "surface", "AUTO") == "NONE" or obj.get("jsc_role") in NO_COLLISION:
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


# a collision model's wire colour by its surface (Viewport Shading > Wireframe > Object); the others magenta
SURFACE_COLORS = {"stone": (0.55, 0.7, 1.0), "wood": (1.0, 0.6, 0.15), "metal": (0.25, 0.95, 0.95),
                  "grass": (0.45, 0.95, 0.3), "dirt": (0.8, 0.55, 0.35), "sand": (1.0, 0.9, 0.45),
                  "ice": (0.85, 0.95, 1.0), "snow": (1.0, 1.0, 1.0)}


def footprint(obj):
    """where a part is, how large and how many vertices: a part whose footprint changed since its
    collision was made is no longer the one Jak meets"""
    pts = [obj.matrix_world @ Vector(c) for c in obj.bound_box]
    return " ".join(f"{min(p[i] for p in pts):.2f} {max(p[i] for p in pts):.2f}" for i in range(3)) + \
        f" {len(obj.data.vertices)}"


def make_collision(objs, mode="BOX", collection_name="JSC Collision"):
    """one collision object per surface (with its event, mode and flags) from `objs`; returns them"""
    col = bpy.data.collections.get(collection_name)
    if col is None:
        col = bpy.data.collections.new(collection_name)
        bpy.context.scene.collection.children.link(col)
    for o in list(col.objects):
        me = o.data
        bpy.data.objects.remove(o, do_unlink=True)
        if me and not me.users:
            bpy.data.meshes.remove(me)   # its name free again: wood, not wood.003
    groups, parts = {}, {}
    for obj in objs:
        if not is_visual(obj):
            continue
        key = collision_key(obj)
        if not key:
            continue
        shape = collision_shapes(obj, mode)
        if shape is None:
            continue
        parts.setdefault(key, {})[obj.name] = footprint(obj)
        dst = groups.setdefault(key, bmesh.new())
        vmap = {v: dst.verts.new(v.co) for v in shape.verts}
        for f in shape.faces:
            try:
                dst.faces.new([vmap[v] for v in f.verts])
            except ValueError:
                pass
        shape.free()
    out = []
    for key, bm in groups.items():
        if not bm.faces:
            bm.free()
            continue
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0001)
        me = bpy.data.meshes.new(f"JSC_Collision_{key_label(key).capitalize()}")
        bm.to_mesh(me)
        bm.free()
        me.materials.append(clear_material())
        ob = bpy.data.objects.new(me.name, me)
        ob["jsc_collision"], ob["jsc_event"], ob["jsc_mode"], ob["jsc_flags"] = key[0], key[1], key[2], list(key[3])
        ob["jsc_label"] = key_label(key)
        ob["jsc_parts"] = parts[key]           # what it was made from (the prefab check)
        # each surface its own wire colour (Viewport Shading > Wireframe > Object)
        ob.color = (*SURFACE_COLORS.get(key[0], (1.0, 0.3, 0.8)), 1.0)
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


# ---------------------------------------------------------------- arrange: Set to floor, Copies along the curve
# after Theory-box's Jak 1 Level Builder Tool (object_tools.py)
def drop_to_floor(objs):
    """Set to floor: each of `objs` moved straight down (or up) until its lowest point rests on the first
    surface under its middle (another part, a piece of the game; never the collision, Jak's size nor
    what moves with it), on the grid (Z = 0) when there is none; the objects that found none"""
    scene, dg = bpy.context.scene, bpy.context.evaluated_depsgraph_get()
    skip = set(objs) | {c for o in objs for c in o.children_recursive}
    missed = []
    for o in [o for o in objs if o.parent not in skip]:
        group = [o] + list(o.children_recursive)
        pts = [x.matrix_world @ Vector(c) for x in group if x.type == "MESH" for c in x.bound_box] or \
            [o.matrix_world.translation]
        low = min(p.z for p in pts)
        # from 1 m above its foot: a foot sunk into the ground still finds it
        at = Vector(((min(p.x for p in pts) + max(p.x for p in pts)) / 2,
                     (min(p.y for p in pts) + max(p.y for p in pts)) / 2, low + 1.0))
        z = 0.0
        for _ in range(64):
            hit, loc, _, _, ob, _ = scene.ray_cast(dg, at, Vector((0, 0, -1)))
            if not hit:
                missed.append(o)
                break
            if ob.original in skip or ob.get("jsc_collision") or ob.get("jsc_reference"):
                at = loc - Vector((0, 0, 1e-3))
                continue
            z = loc.z
            break
        o.matrix_world = Matrix.Translation((0, 0, z - low)) @ o.matrix_world
    return missed


def curve_points(curve):
    """(the world points along `curve` as Blender subdivides it, whether it is closed)"""
    ev = curve.evaluated_get(bpy.context.evaluated_depsgraph_get())
    me = ev.to_mesh()
    pts = [curve.matrix_world @ v.co for v in me.vertices]   # ponytail: one spline; several would be joined
    ev.to_mesh_clear()
    return pts, bool(curve.data.splines) and curve.data.splines[0].use_cyclic_u


def along(points, count=0, spacing=0.0, closed=False):
    """[(position, direction)] along the polyline `points`: `count` evenly from end to end (around it,
    when `closed`), or one every `spacing` meters from its start"""
    pts = list(points) + (list(points[:1]) if closed else [])
    if len(pts) < 2:
        return []
    acc = [0.0]
    for a, b in zip(pts, pts[1:]):
        acc.append(acc[-1] + (b - a).length)
    total = acc[-1]
    if spacing:
        ds = [i * spacing for i in range(int(total / spacing + 1e-6) + 1)]
        ds = [d for d in ds if not closed or d < total - 1e-6]
    else:
        ds = [total * i / (count if closed else max(count - 1, 1)) for i in range(count)]
    out = []
    for d in ds:
        i = next((k for k in range(1, len(pts)) if acc[k] >= d), len(pts) - 1)
        seg = acc[i] - acc[i - 1]
        out.append((pts[i - 1].lerp(pts[i], (d - acc[i - 1]) / seg if seg else 0.0), (pts[i] - pts[i - 1]).normalized()))
    return out


def distribute(objs, curve, count=0, spacing=0.0, align="TURN"):
    """Copies along the curve: the group `objs` moved to the first of the points `along` gives, copies of
    it (linked: the same meshes) at the others, each placed by the group's bottom middle, its longer side
    along the curve (TURN: turned only, a lamp stays upright; SLOPE: up and down the slopes too, a
    railing; NONE: as it is); the group and its copies"""
    was = {o: o.matrix_world.copy() for o in objs}
    pts = [o.matrix_world @ Vector(c) for o in objs for c in o.bound_box]
    lo = Vector([min(p[i] for p in pts) for i in range(3)])
    hi = Vector([max(p[i] for p in pts) for i in range(3)])
    ref = Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))
    base = 0.0 if hi.x - lo.x >= hi.y - lo.y else math.pi / 2
    points, closed = curve_points(curve)
    out = []
    for pos, d in along(points, count, spacing, closed):
        rot, flat = Matrix(), math.hypot(d.x, d.y)
        if align != "NONE" and flat > 1e-6:
            rot = Matrix.Rotation(math.atan2(d.y, d.x) - base, 4, "Z")
            if align == "SLOPE":
                rot = Matrix.Rotation(math.atan2(d.z, flat), 4, Vector((d.x, d.y, 0)).cross(Vector((0, 0, 1))).normalized()) @ rot
        m, first = Matrix.Translation(pos) @ rot @ Matrix.Translation(-ref), not out
        for o in objs:
            c = o
            if not first:
                c = o.copy()
                c.parent = None   # ponytail: a hierarchy comes out flat; copy it as one if parented parts matter
                for col in o.users_collection:
                    col.objects.link(c)
            c.matrix_world = m @ was[o]
            out.append(c)
    return out


# ---------------------------------------------------------------- the prefab check (after Theory-box's audit.py)
def _image(m):
    return next((n.image for n in (m.node_tree.nodes if m and m.node_tree else []) if n.type == "TEX_IMAGE" and n.image), None)


def tex_name(m):
    """the game's name of the texture a material wears ("" when it wears none)"""
    if m.get("jle_tex"):
        return m["jle_tex"]
    im = _image(m)
    return re.sub(r"^jak[12]-|\.png$", "", re.sub(r"\.\d{3}$", "", im.name)) if im else ""


def repeat_on(obj, mi):
    """(meters along U, along V) one repeat of its texture covers on the faces of material slot `mi` of
    `obj`, weighted by their area; None without UV"""
    me = obj.data
    if not me.uv_layers:
        return None
    uv, mw = me.uv_layers.active.data, obj.matrix_world
    su = sv = w = 0.0
    for p in me.polygons:
        if p.material_index != mi:
            continue
        i0, i1, i2 = p.loop_indices[:3]   # a face's first corner: its faces are flat
        p0, p1, p2 = (mw @ me.vertices[me.loops[i].vertex_index].co for i in (i0, i1, i2))
        (u1, v1), (u2, v2) = uv[i1].uv - uv[i0].uv, uv[i2].uv - uv[i0].uv
        det, area = u1 * v2 - u2 * v1, (p1 - p0).cross(p2 - p0).length / 2
        if abs(det) < 1e-12 or area < 1e-9:
            continue
        su += ((v2 * (p1 - p0) - v1 * (p2 - p0)) / det).length * area
        sv += ((u1 * (p2 - p0) - u2 * (p1 - p0)) / det).length * area
        w += area
    return (su / w, sv / w) if w else None


def check_prefab(parts, collision, index=None, pattern=None, zone=""):
    """the prefab check, before the export: [(red, object's name, what, how to fix it)], red first; red
    would break or look wrong in the game, the others work, but less well"""
    from . import patterns
    out = []

    def say(red, o, what, fix):
        out.append((red, o.name if o else "", what, fix))

    if not parts:
        say(True, None, "nothing to export", "show the parts, or select them")
    made = {}
    for c in collision:
        made.update({k: v for k, v in (c.get("jsc_parts") or {}).items()})
    for c, (_, _, near) in zip(collision, density(collision)):
        if near > 460:
            say(True, c, f"~{near:.0f} collision triangles near Jak",
                "over 460 he may fall through: Boxes, join small parts, or No collision on decorative ones")
    if parts and not collision:
        say(False, None, "no collision made yet", "Export makes it with the shape set: Make the collision to see it first")
    known = {g: t for g, t in (index or {}).items() if not g.startswith("_")}
    tris = 0
    for o in parts:
        me = o.data
        tris += sum(len(p.vertices) - 2 for p in me.polygons)
        if o.matrix_world.determinant() < 0:
            say(True, o, "mirrored (negative scale)", "Object > Apply > Scale, then Mesh > Normals > Recalculate Outside")
        if is_visual(o) and max(o.dimensions) < 0.25:
            say(False, o, "under 0.25 m: left out of the collision", "Surface: No collision, or join it to a larger part")
        elif is_visual(o) and collision:
            if o.name not in made:
                say(True, o, "not in the collision: Jak goes through it", "Make the collision again")
            elif made[o.name] != footprint(o):
                say(True, o, "moved or changed since its collision", "Make the collision again")
        if o.get("jsc_role"):
            continue    # a piece of the game: its faces, textures and UVs are the game's
        ngons = sum(len(p.vertices) > 4 for p in me.polygons)
        if ngons:
            say(False, o, f"{ngons} faces of over 4 sides", "Blender triangulates them at export, perhaps badly: Face > Triangulate Faces")
        for mi in sorted({p.material_index for p in me.polygons}):
            m = me.materials[mi] if mi < len(me.materials) else None
            name = tex_name(m) if m else ""
            if not name:
                say(False, o, "a plain colour, no texture", "the editor draws it in that one colour: apply one of the game's textures")
                continue
            if not me.uv_layers:
                say(True, o, f"{name}: no UV map", "its texture smeared over it: UV > Cube project")
                continue
            game = m.get("jle_game") or next((g for g, t in known.items() if name in t), None)
            if known and not game:
                say(False, o, f"{name}: not one of the game's textures",
                    "pick one in Textures of the game: the add-on lays those at the game's scale")
            elif game and profiles.ACTIVE and game != profiles.GAME:
                say(False, o, f"{name}: a texture of {profiles.PROFILES[game].NAME}",
                    f"{profiles.ACTIVE.NAME}'s levels never wear it: pick one in Textures of the game")
            mpr = float(m.get("jle_mpr") or 0.0)
            got = repeat_on(o, mi) if mpr and not (m.get("jle_fit") or m.get("jle_decal")) else None
            got = max(got, key=lambda x: abs(math.log(x / mpr))) if got else None
            if got and not 0.67 < got / mpr < 1.5:
                say(False, o, f"{name}: a repeat every {got:.1f} m, the game's {mpr:g} m",
                    "stretched by a scale or an edit: UV > Cube project, Texture size 0")
    if pattern and parts:
        pts = [o.matrix_world @ Vector(c) for o in parts for c in o.bound_box]
        size = [max(p[i] for p in pts) - min(p[i] for p in pts) for i in range(3)]
        note = patterns.too_dense(tris, (size[0], size[2], size[1]), pattern, zone)
        if note:
            say(False, None, note.split(": ")[0], note.split(": ", 1)[1])
    # the same note on several parts: once, on the first of them
    rows = {}
    for red, name, what, fix in out:
        rows.setdefault((red, what, fix), []).append(name)
    return sorted([(red, names[0], what + (f" (+{len(names) - 1} more)" if len(names) > 1 else ""), fix)
                   for (red, what, fix), names in rows.items()], key=lambda r: not r[0])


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


def _decor(kind, material="stone", event="none", mode="auto", flags=()):
    """og_decor as the editor reads it (crates/core/src/io/decor_behaviors.rs decor_behavior_of)"""
    c = {"event": event, "kind": kind, "material": material, "mode": mode}
    c.update({f: True for f in flags})
    return {"collision": c}


def _collision_decor(o):
    return _decor("invisible", o["jsc_collision"], o.get("jsc_event", "none"), o.get("jsc_mode", "auto"),
                  tuple(o.get("jsc_flags", ())))


def _label(o):
    return o.get("jsc_label") or o["jsc_collision"]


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
            o["og_model"] = f"{name}-collision-{_label(o)}" if surf else name
            o["og_decor"] = _collision_decor(o) if surf else _decor("none")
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
    for objs, n in [(list(visual), name)] + [([c], f"{name}-collision-{_label(c)}") for c in collision]:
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
    """(game, pattern) of a level's buildings, the game asked first; (None, None) when unmeasured, or
    measured from prefabs of the game no longer where they were (measure them again)"""
    pats = load_patterns(library)
    for g in [profiles.GAME] if profiles.ACTIVE else ([game] if game else []) + ["jak3", "jak2", "jak1"]:
        p = pats.get(g, {}).get(level)
        if p and os.path.isfile(os.path.join(library, "prefabricated", "game", p["buildings"][0]["file"])):
            return g, p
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
        if x["role"] == "facade" and f["wall"] >= 0.5 and not re.search(r"pipe|tube|metal|wood|window|door", n):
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


def _selftest_tools():
    """the UV, arrange and check tools on boxes: their numbers, not their looks"""
    def box(name, size, at):
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation(at) @ Matrix.Diagonal((*size, 1)))
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me)
        bm.free()
        ob = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob

    before = set(bpy.data.objects)
    try:
        # Cube project: a wall 4 m long at 2 m a repeat spans 2 repeats, its back not mirrored, near UV 0
        wall = box("jsc-t-wall", (4, 0.5, 3), (100, 0, 1.5))
        bm = bmesh.new()
        bm.from_mesh(wall.data)
        bm.normal_update()
        box_uv(bm, bm.faces, 2.0, wall.matrix_world)
        uv = bm.loops.layers.uv.active
        for f in bm.faces:
            us = [l[uv].uv.x for l in f.loops]
            assert min(us) >= 0 and min(us) < 1, us
            if abs(f.normal.y) > 0.9:       # front and back: 4 m wide, U from left to right seen from the face
                assert abs(max(us) - min(us) - 2.0) < 1e-4, us
                left = min(f.loops, key=lambda l: l.vert.co.x * -f.normal.y)
                assert abs(left[uv].uv.x - min(us)) < 1e-4
        # Fit faces: each quad its corners on the image's
        fit_uv(bm, bm.faces, wall.matrix_world)
        for f in bm.faces:
            assert sorted((round(l[uv].uv.x), round(l[uv].uv.y)) for l in f.loops) == [(0, 0), (0, 1), (1, 0), (1, 1)]
        bm.free()
        # along: 10 m straight, 3 from end to end, every 4 m, a closed square's corners
        line = [Vector((0, 0, 0)), Vector((10, 0, 0))]
        assert [round(p.x, 3) for p, _ in along(line, 3)] == [0, 5, 10]
        assert [round(p.x, 3) for p, _ in along(line, spacing=4.0)] == [0, 4, 8]
        sq = [Vector(v) for v in ((0, 0, 0), (2, 0, 0), (2, 2, 0), (0, 2, 0))]
        assert [tuple(round(c) for c in p[:2]) for p, _ in along(sq, 4, closed=True)] == [(0, 0), (2, 0), (2, 2), (0, 2)]
        # Copies along the curve: a post along a curve up the Y axis, turned only
        cu = bpy.data.curves.new("jsc-t-curve", "CURVE")
        sp = cu.splines.new("POLY")
        sp.points.add(1)
        sp.points[0].co, sp.points[1].co = (0, 0, 0, 1), (0, 8, 0, 1)
        curve = bpy.data.objects.new("jsc-t-curve", cu)
        bpy.context.scene.collection.objects.link(curve)
        rail = box("jsc-t-rail", (2, 0.2, 1), (50, 50, 0.5))
        bpy.context.view_layer.update()
        copies = distribute([rail], curve, count=3)
        bpy.context.view_layer.update()
        mid = lambda o: sum((o.matrix_world @ Vector(b) for b in o.bound_box), Vector()) / 8
        assert len(copies) == 3 and copies[0] is rail and [round(mid(c).y, 3) for c in copies] == [0, 4, 8]
        assert abs(min((copies[1].matrix_world @ Vector(b)).z for b in copies[1].bound_box)) < 1e-4
        assert abs(copies[0].dimensions.x - 2) < 1e-4 and abs(round(math.degrees(copies[0].matrix_world.to_euler().z)) % 180) == 90
        # Set to floor: on the slab under it, else on the grid
        slab = box("jsc-t-slab", (6, 6, 0.4), (-50, 0, 2.8))
        post = box("jsc-t-post", (1, 1, 2), (-50, 0, 9))
        lone = box("jsc-t-lone", (1, 1, 1), (-80, 0, 7))
        bpy.context.view_layer.update()
        assert drop_to_floor([post, lone]) == [lone]
        bpy.context.view_layer.update()
        assert abs(min((post.matrix_world @ Vector(c)).z for c in post.bound_box) - 3.0) < 1e-3
        assert abs(min((lone.matrix_world @ Vector(c)).z for c in lone.bound_box)) < 1e-3
        # the check: a part moved after its collision, a crumb, plain colours
        crumb = box("jsc-t-crumb", (0.1, 0.1, 0.1), (-50, 0, 3.05))
        col = make_collision([slab, post, crumb], "BOX", "JSC Selftest")
        assert col and set(col[0]["jsc_parts"].keys()) == {slab.name, post.name}
        assert not [r for r in check_prefab([slab, post], col) if r[0]]
        post.location.x += 1
        bpy.context.view_layer.update()
        rows = check_prefab([slab, post, crumb], col)
        assert rows[0][:3] == (True, post.name, "moved or changed since its collision"), rows
        assert (False, crumb.name, "under 0.25 m: left out of the collision") in [r[:3] for r in rows], rows
        assert any(r[2].startswith("a plain colour") and r[2].endswith("(+2 more)") for r in rows), rows
    finally:
        for o in set(bpy.data.objects) - before:
            bpy.data.objects.remove(o)
        c = bpy.data.collections.get("JSC Selftest")
        if c:
            bpy.data.collections.remove(c)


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
    # a collision model's name and og_decor, as the editor reads them
    assert key_label(("wood", "deadly", "wall", ("noedge",))) == "wood-deadly-wall-noedge"
    assert key_label(("stone", "none", "auto", ())) == "stone"
    assert _decor("invisible", "ice", "burn", "ground", ("nocamera",)) == {"collision": {
        "event": "burn", "kind": "invisible", "material": "ice", "mode": "ground", "nocamera": True}}
    _selftest_tools()
    profiles.selftest()
    print("selftest ok")
