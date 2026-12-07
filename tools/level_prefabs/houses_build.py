"""Two custom houses modeled in Blender with new textures at Jak II's definition (house_textures.py):

- prefab-j2-ctyind-house: a house of Jak II's industrial section, 29 x 23 m, 23.4 m high: an ochre
  plinth, riveted plating with cut corners, a dark band with hazard stripes, an upper floor that bulges
  out, lit window slits, an airlock-like entrance, roof vents, a chimney and a big pipe;
- prefab-j3-ctyslum-house-hq: a house of the rebuilt slums by the Freedom HQ (Jak 3's ctyslumb/c,
  Jak II's slums repaired), 27 x 22 m, 22.5 m high: a stone plinth with steps, cream plaster with a
  rounded corner, varnished posts and struts, a terracotta upper floor jutting over the street with
  ribbon windows, awnings and window boxes, an overhanging teal roof, a water tank.

Closed and solid on every side, a collision model per surface (stone, wood, metal), about 0.5
triangle per m2 of facade as the game's buildings of these zones. Run:

    python tools/level_prefabs/house_textures.py
    "<blender>" -b --factory-startup --python tools/level_prefabs/houses_build.py -- [--shots <folder>]

-> library/prefabricated/custom/<name>.glb (the editor's Prefabs panel, Custom part); prints
JLE_HOUSE {name, triangles, collision}. Blender axes: Z up, the front towards -Y (+Z in the editor)."""
import bpy, bmesh, json, math, os, re, struct, sys
from mathutils import Vector, Matrix

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(REPO, "tools"))
import editor_library  # noqa: E402
LIB = editor_library.library()
TEX = os.path.join(LIB, "textures-cache", "custom")
sys.path.insert(0, os.path.join(REPO, "tools", "blender"))
exec(open(os.path.join(REPO, "tools", "blender_kit.py"), encoding="utf-8").read())   # box, cyl, beam, groups

# the new textures: meters a repeat covers (u along, v up), or laid once on the face (fit); cut out
CUSTOM = {
    "custom-indhouse-metal-wall": 5.0, "custom-indhouse-metal-band": 4.0, "custom-indhouse-metal-coping": 4.0,
    "custom-indhouse-rust-plinth": 3.5, "custom-indhouse-metal-roof": 6.0, "custom-indhouse-pipe": 2.5,
    "custom-indhouse-metal-door": "fit", "custom-indhouse-window-lit": "fit", "custom-indhouse-metal-vent": "fit",
    "custom-slumhq-plaster": 5.0, "custom-slumhq-plaster-terracotta": 5.0, "custom-slumhq-stone-base": 4.4,
    "custom-slumhq-wood-trim": 1.8, "custom-slumhq-plaster-band": 4.0, "custom-slumhq-metal-roof": 4.2,
    "custom-slumhq-window": "fit", "custom-slumhq-door": "fit", "custom-slumhq-awning": 4.0,
    "custom-slumhq-plant-flowers": "fit",
}
CUTOUT = {"custom-slumhq-plant-flowers"}
_game_mpr, _game_fitted, _game_material = mpr, fitted, material


def mpr(tex):
    t = tex.lstrip("@")
    return CUSTOM[t] if isinstance(CUSTOM.get(t), float) else _game_mpr(tex) if t not in CUSTOM else 4.0


def fitted(tex):
    t = tex.lstrip("@")
    return CUSTOM[t] == "fit" if t in CUSTOM else _game_fitted(tex)


def material(tex):
    """a new texture's material: its image packed, opaque or cut out (glTF MASK)"""
    t = tex.lstrip("@")
    if t not in CUSTOM:
        return _game_material(tex)
    m = bpy.data.materials.get(t)
    if m:
        return m
    img = bpy.data.images.load(os.path.join(TEX, f"{t}.png"))
    img.name = t
    img.pack()
    m = bpy.data.materials.new(t)
    m.use_nodes = True
    nt = m.node_tree
    bsdf = nt.nodes.get("Principled BSDF")
    node = nt.nodes.new("ShaderNodeTexImage")
    node.image = img
    nt.links.new(node.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 1.0
    if t in CUTOUT:
        gt = nt.nodes.new("ShaderNodeMath"); gt.operation = "GREATER_THAN"; gt.inputs[1].default_value = CUT
        nt.links.new(node.outputs["Alpha"], gt.inputs[0]); nt.links.new(gt.outputs["Value"], bsdf.inputs["Alpha"])
    m["jle_tex"] = t
    return m


# ---------------------------------------------------------------- outlines and prisms
def outline(x0, x1, y0, y1, corners):
    """a footprint, counter-clockwise from its front-left corner: corners ("fl", "fr", "br", "bl") are
    ("cut", size), ("round", radius, segments) or absent (square)"""
    pts = []
    for key, (cx, cy), (ax, ay), (bx, by) in (
            ("fl", (x0, y0), (0, 1), (1, 0)), ("fr", (x1, y0), (-1, 0), (0, 1)),
            ("br", (x1, y1), (0, -1), (-1, 0)), ("bl", (x0, y1), (1, 0), (0, -1))):
        c = corners.get(key)
        if not c:
            pts.append((cx, cy))
        elif c[0] == "cut":
            pts += [(cx + ax * c[1], cy + ay * c[1]), (cx + bx * c[1], cy + by * c[1])]
        else:
            r, n = c[1], c[2]
            ox, oy = cx + (ax + bx) * r, cy + (ay + by) * r          # the arc's center
            a0 = math.atan2((cy + ay * r) - oy, (cx + ax * r) - ox)
            a1 = math.atan2((cy + by * r) - oy, (cx + bx * r) - ox)
            if a1 < a0:
                a1 += 2 * math.pi
            pts += [(ox + r * math.cos(a0 + (a1 - a0) * i / n), oy + r * math.sin(a0 + (a1 - a0) * i / n)) for i in range(n + 1)]
    return pts


def prism(lo, z0, hi, z1, tex, top=None, bottom=None, vfit=False, col="auto", group="visual"):
    """the side between outline `lo` at z0 and `hi` (as many points) at z1, its texture going round it
    (u: meters along the outline, v: up, or the band's height once with vfit); `top`/`bottom` the
    textures of its caps. Its collision: the same prism, closed"""
    g = KIT["groups"]["visual"]
    n = len(lo)
    m = mpr(tex)
    bot = [g.bm.verts.new((x, y, z0)) for x, y in lo]
    up = [g.bm.verts.new((x, y, z1)) for x, y in hi]
    mi = g.mat(tex)
    s = 0.0
    for i in range(n):
        j = (i + 1) % n
        f = g.bm.faces.new((bot[i], bot[j], up[j], up[i]))
        f.material_index = mi
        d = math.dist(lo[i], lo[j])
        for l, (u, v) in zip(f.loops, ((s, 0), (s + d, 0), (s + d, 1), (s, 1))):
            l[g.uv].uv = (u / m, v if vfit else (z0 + v * (z1 - z0)) / m)
        s += d
    for ring, tx, flip in ((up, top, False), (bot, bottom, True)):
        if tx:
            f = g.bm.faces.new(ring[::-1] if flip else ring)
            f.material_index = g.mat(tx)
            for l in f.loops:
                l[g.uv].uv = (l.vert.co.x / mpr(tx), l.vert.co.y / mpr(tx))
    if col:
        cg = KIT["groups"]["col_" + (surface(tex) if col == "auto" else col)]
        cb = [cg.bm.verts.new((x, y, z0)) for x, y in lo]
        cu = [cg.bm.verts.new((x, y, z1)) for x, y in hi]
        for i in range(n):
            j = (i + 1) % n
            cg.bm.faces.new((cb[i], cb[j], cu[j], cu[i]))
        cg.bm.faces.new(cu)
        cg.bm.faces.new(cb[::-1])


def sides(poly):
    """each side of an outline: its middle, its outward normal (x, y), its length"""
    out = []
    for i in range(len(poly)):
        (x0, y0), (x1, y1) = poly[i], poly[(i + 1) % len(poly)]
        d = math.dist(poly[i], poly[(i + 1) % len(poly)])
        out.append((((x0 + x1) / 2, (y0 + y1) / 2), ((y1 - y0) / d, -(x1 - x0) / d), d))
    return out


def quad(tex, c, n, w, h, out=0.04, lean=0.0):
    """a face of `tex` laid once (a window, a door), w x h m, its middle at c (x, y, z) on a wall of
    outward normal n (x, y), `out` meters off it; `lean` meters its top goes in (a sloping wall)"""
    g = KIT["groups"]["visual"]
    t = Vector((-n[1], n[0], 0.0))
    nv = Vector((n[0], n[1], 0.0))
    c = Vector(c) + nv * out
    vs = [g.bm.verts.new(c + t * dx * w / 2 + Vector((0, 0, dz * h / 2)) - nv * lean * (dz + 1) / 2)
          for dx, dz in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    f = g.bm.faces.new(vs)
    f.material_index = g.mat(tex)
    for l, uv in zip(f.loops, ((0, 0), (1, 0), (1, 1), (0, 1))):
        l[g.uv].uv = uv


def yaw(n):
    """degrees about Z turning a box's -Y to the outward normal n"""
    return math.degrees(math.atan2(n[1], n[0])) + 90.0


# ---------------------------------------------------------------- the industrial house
def industrial_house():
    W, D = 26.0, 20.0
    ind = lambda g, c: outline(-W / 2 - g, W / 2 + g, -D / 2 - g, D / 2 + g,
                               {k: ("cut", c) for k in ("fl", "fr", "br", "bl")})
    WALL, BAND, COPE = "custom-indhouse-metal-wall", "custom-indhouse-metal-band", "custom-indhouse-metal-coping"
    PLINTH, ROOF, PIPE = "custom-indhouse-rust-plinth", "custom-indhouse-metal-roof", "custom-indhouse-pipe"
    WIN, DOOR, VENT = "custom-indhouse-window-lit", "custom-indhouse-metal-door", "custom-indhouse-metal-vent"
    # the plinth, its top sloping back to the wall
    prism(ind(0.6, 2.6), 0.0, ind(0.6, 2.6), 3.0, PLINTH, vfit=True)
    prism(ind(0.6, 2.6), 3.0, ind(0.0, 2.0), 3.8, PLINTH, vfit=True)
    # the ground floor, the band, the bulging upper floor, the coping and the roof
    prism(ind(0.0, 2.0), 3.8, ind(0.0, 2.0), 12.4, WALL)
    prism(ind(0.45, 2.45), 12.4, ind(0.45, 2.45), 13.9, BAND, top=COPE, bottom=COPE, vfit=True)
    prism(ind(-0.2, 1.8), 13.9, ind(0.7, 2.6), 18.2, WALL)
    prism(ind(0.7, 2.6), 18.2, ind(0.0, 2.0), 22.4, WALL)
    prism(ind(0.45, 2.45), 22.4, ind(0.45, 2.45), 23.4, COPE, top=ROOF, bottom=COPE, vfit=True)
    R = 23.4
    # the entrance: a block out of the front, its sliding door, a striped lintel and a lamp
    box((8.6, 2.4, 10.6), (0, -10.8, 5.3), tex=WALL, bevel=0.35, faces={"+z": COPE})
    quad(DOOR, (0, -12.0, 3.95), (0, -1), 5.2, 7.7)
    box((6.4, 0.35, 0.8), (0, -12.15, 8.3), tex=BAND, col=None)
    box((1.6, 0.5, 0.7), (0, -12.2, 9.6), tex=WIN, fit=True, col=None)
    # the ground floor's windows, a sill under each
    for x, y, n in [(-8.2, -10, (0, -1)), (8.2, -10, (0, -1)), (-7.5, 10, (0, 1)), (0, 10, (0, 1)), (7.5, 10, (0, 1)),
                    (-13, -4, (-1, 0)), (-13, 4, (-1, 0)), (13, -5, (1, 0)), (13, 1.5, (1, 0))]:
        quad(WIN, (x, y, 8.4), n, 3.4, 2.8)
        box((3.9, 0.5, 0.35), (x + n[0] * 0.25, y + n[1] * 0.25, 6.85), rot=(0, 0, yaw(n)), tex=COPE, col=None)
    # the slits of the upper floor, on its wall sloping back in
    for x, y, n in [(-9, -10, (0, -1)), (-3, -10, (0, -1)), (3, -10, (0, -1)), (9, -10, (0, -1)),
                    (-6, 10, (0, 1)), (0, 10, (0, 1)), (6, 10, (0, 1)),
                    (-13, -5, (-1, 0)), (-13, 0, (-1, 0)), (-13, 5, (-1, 0)), (13, -6, (1, 0)), (13, -1.5, (1, 0)), (13, 3, (1, 0))]:
        # the wall is 0.7 m out at z 18.2 and back at z 22.4: where z 19.1 to 20.7 is
        o0, o1 = 0.7 * (1 - 0.9 / 4.2), 0.7 * (1 - 2.5 / 4.2)
        quad(WIN, (x + n[0] * o0, y + n[1] * o0, 19.9), n, 3.0, 1.6, out=0.05, lean=o0 - o1)
    # on the roof: two vents, a chimney
    box((5.0, 4.0, 2.4), (-6, 3, R + 1.2), tex=VENT, fit=True, faces={"+z": ROOF})
    box((3.0, 3.0, 1.8), (5, -4, R + 0.9), tex=VENT, fit=True, faces={"+z": ROOF})
    cyl(0.9, 7.0, (8.5, 5.5, R + 3.5), tex=PIPE)
    cyl(1.15, 0.7, (8.5, 5.5, R + 6.65), tex=PIPE)
    # the big pipe up the right side, over the coping and into the roof, on brackets
    px, py = 14.55, 7.0
    box((2.0, 2.0, 1.0), (px, py, 0.5), tex=PLINTH)
    cyl(0.8, 24.3, (px, py, 1.0 + 12.15), tex=PIPE)
    cyl(0.8, 2.95, (13.075, py, 25.3), rot=(0, 90, 0), tex=PIPE)
    cyl(0.8, 1.9, (11.6, py, R + 0.95), tex=PIPE)
    for x in (px, 11.6):
        cyl(1.0, 1.7, (x, py, 25.3), tex=COPE, col=None)        # the elbows' collars
    for z, wx in ((7.0, 13.0), (10.5, 13.0), (13.15, 13.45), (21.0, 13.25)):
        box((px - wx, 0.5, 0.6), ((px + wx) / 2, py, z), tex=COPE)
        cyl(0.95, 0.5, (px, py, z), tex=COPE, col=None)


# ---------------------------------------------------------------- the house of the rebuilt slums
def slum_house():
    W, D = 24.0, 18.0
    RC = 6.0           # the rounded front-right corner

    def hq(g, front=0.0):
        return outline(-W / 2 - g, W / 2 + g, -D / 2 - g - front, D / 2 + g,
                       {"fl": ("cut", 0.6 + g * 0.5), "fr": ("round", RC + g, 6),
                        "br": ("cut", 0.6 + g * 0.5), "bl": ("cut", 0.6 + g * 0.5)})
    PLASTER, TERRA, STONE = "custom-slumhq-plaster", "custom-slumhq-plaster-terracotta", "custom-slumhq-stone-base"
    WOOD, BAND, ROOF = "custom-slumhq-wood-trim", "custom-slumhq-plaster-band", "custom-slumhq-metal-roof"
    WIN, DOOR, AWN, FLOW = "custom-slumhq-window", "custom-slumhq-door", "custom-slumhq-awning", "custom-slumhq-plant-flowers"
    J = 1.2            # the upper floor juts out over the street
    prism(hq(0.4), 0.0, hq(0.4), 1.4, STONE, top=STONE)
    prism(hq(0.0), 1.4, hq(0.0), 11.0, PLASTER)
    prism(hq(0.5), 11.0, hq(0.5), 12.4, BAND, top=PLASTER, bottom=PLASTER, vfit=True)
    prism(hq(0.0, J), 12.35, hq(0.0, J), 21.0, TERRA, bottom=WOOD)
    prism(hq(0.4, J), 21.0, hq(0.4, J), 21.8, BAND, bottom=PLASTER, vfit=True)
    prism(hq(1.3, J), 21.8, hq(1.3, J), 22.5, WOOD, top=ROOF, bottom=WOOD)
    R = 22.5
    # the posts of the front and the left side, flared at the foot, a block under the band; the
    # struts holding the upper floor out over the street
    for x in (-11.2, -3.0, 3.5):
        box((1.6, 1.6, 0.8), (x, -9.35, 1.8), tex=STONE)
        box((1.1, 1.1, 9.0), (x, -9.35, 6.7), tex=WOOD, taper=0.8)
        box((1.5, 1.5, 0.6), (x, -9.35, 10.7), tex=WOOD)
        beam((x, -9.1, 9.6), (x, -9.0 - J + 0.15, 12.3), 0.5, WOOD)
    for y in (-1.0, 6.0):
        box((1.6, 1.6, 0.8), (-12.35, y, 1.8), tex=STONE)
        box((1.1, 1.1, 9.0), (-12.35, y, 6.7), tex=WOOD, taper=0.8)
        box((1.5, 1.5, 0.6), (-12.35, y, 10.7), tex=WOOD)
    # the door, up four steps, in a thick frame, an awning over it on two struts
    xd = -7.2
    for k in range(1, 5):
        box((5.6, 0.6 * (5 - k), 0.35), (xd, -9.4 - 0.3 * (5 - k), 0.35 * k - 0.175), tex=STONE)
    quad(DOOR, (xd, -9.0, 5.0), (0, -1), 4.4, 7.2)
    for s in (-1, 1):
        box((0.7, 0.6, 7.6), (xd + s * 2.55, -9.25, 5.2), tex=WOOD)
        beam((xd + s * 2.9, -9.0, 9.2), (xd + s * 2.9, -10.9, 10.2), 0.3, WOOD, col=None)
    box((5.8, 0.7, 0.8), (xd, -9.3, 9.4), tex=WOOD)
    box((6.6, 2.4, 0.15), (xd, -10.15, 10.45), rot=(14, 0, 0), tex=AWN)
    # the windows of the ground floor (one each segment of the rounded corner), a sill under each
    walls0 = sides(hq(0.0))
    walls1 = sides(hq(0.0, J))
    arc = lambda s: abs(s[1][0]) > 0.05 and abs(s[1][1]) > 0.05 and s[0][0] > 0 and s[0][1] < 0   # the rounded corner
    corner0 = [s for s in walls0 if arc(s)]
    corner1 = [s for s in walls1 if arc(s)]
    low = [((0.25, -9.0), (0, -1), 3.0), ((12, 0.5), (1, 0), 3.0), ((12, 5.5), (1, 0), 3.0),
           ((-12, -5.0), (-1, 0), 3.0), ((-12, 2.5), (-1, 0), 3.0), ((-6, 9), (0, 1), 3.0), ((6, 9), (0, 1), 3.0)]
    low += [(c, n, d * 0.86) for c, n, d in corner0[1:5]]
    for (x, y), n, w in low:
        quad(WIN, (x, y, 6.2), n, w, 3.2)
        box((w + 0.4, 0.45, 0.3), (x + n[0] * 0.22, y + n[1] * 0.22, 4.45), rot=(0, 0, yaw(n)), tex=WOOD, col=None)
    # the ribbon windows of the upper floor, round the corner too, an awning over each; window boxes of
    # flowers under the front's
    yf = -9.0 - J
    up = [((x, yf), (0, -1), 3.6, True) for x in (-9.0, -4.6, -0.2, 4.0)]
    up += [((12, y), (1, 0), 3.4, False) for y in (-1.6, 2.2, 6.0)]
    up += [((-12, y), (-1, 0), 3.4, False) for y in (-6.5, -2.0, 2.5, 6.5)]
    up += [((x, 9), (0, 1), 3.4, False) for x in (-8.0, -3.0, 2.0, 7.0)]
    up += [(c, n, d * 0.9, False) for c, n, d in corner1]
    for (x, y), n, w, flowers in up:
        quad(WIN, (x, y, 16.7), n, w, 3.4)
        a = 1.4
        box((w + 0.3, a, 0.14), (x + n[0] * a / 2, y + n[1] * a / 2, 19.0), rot=(18, 0, yaw(n)), tex=ROOF)
        if flowers:
            box((w, 0.7, 0.6), (x + n[0] * 0.35, y + n[1] * 0.35, 14.6), rot=(0, 0, yaw(n)), tex=WOOD)
            quad(FLOW, (x, y, 15.3), n, w - 0.2, 0.8, out=0.35)
        else:
            box((w + 0.3, 0.4, 0.3), (x + n[0] * 0.2, y + n[1] * 0.2, 14.85), rot=(0, 0, yaw(n)), tex=WOOD, col=None)
    # on the roof: a water tank on its stand, a flue
    box((4.6, 4.6, 0.6), (-6, 4, R + 0.3), tex=WOOD)
    for dx in (-1.6, 1.6):
        for dy in (-1.6, 1.6):
            box((0.4, 0.4, 1.2), (-6 + dx, 4 + dy, R + 1.2), tex=WOOD, col=None)
    cyl(2.0, 3.0, (-6, 4, R + 3.3), tex=ROOF, seg=10)
    cyl(0.45, 3.2, (8.0, 6.5, R + 1.6), tex=ROOF)


# ---------------------------------------------------------------- export
def patch(path, meta):
    """images and materials without Blender's .001, what the prefab is in the asset's extras"""
    data = open(path, "rb").read()
    magic, ver, _ = struct.unpack("<III", data[:12])
    jl, jt = struct.unpack("<II", data[12:20])
    j = json.loads(data[20:20 + jl])
    for key in ("images", "materials"):
        for x in j.get(key, []):
            if "name" in x:
                x["name"] = re.sub(r"\.\d{3}$", "", x["name"])
    j.setdefault("asset", {}).setdefault("extras", {})["jle_prefab"] = meta
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * ((4 - len(js) % 4) % 4)
    rest = data[20 + jl:]
    with open(path, "wb") as f:
        f.write(struct.pack("<III", magic, ver, 20 + len(js) + len(rest)) + struct.pack("<II", len(js), jt) + js + rest)


def shoot(objs, path, az, el, dist=1.0, target_z=None):
    sc = bpy.context.scene
    sc.render.engine = "BLENDER_WORKBENCH"
    sh = sc.display.shading
    sh.light, sh.color_type, sh.show_cavity, sh.show_shadows = "STUDIO", "TEXTURE", False, False
    sc.render.resolution_x, sc.render.resolution_y = 800, 600
    pts = [o.matrix_world @ Vector(c) for o in objs for c in o.bound_box]
    lo = Vector([min(p[i] for p in pts) for i in range(3)])
    hi = Vector([max(p[i] for p in pts) for i in range(3)])
    c, r = (lo + hi) / 2, (hi - lo).length / 2
    if target_z is not None:
        c.z = target_z
    cam = bpy.data.objects.get("jle-cam") or bpy.data.objects.new("jle-cam", bpy.data.cameras.new("jle-cam"))
    if cam.name not in sc.collection.objects:
        sc.collection.objects.link(cam)
    cam.data.lens, cam.data.clip_end = 30, 2000
    a, e = math.radians(az), math.radians(el)
    d = Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e)))
    cam.location = c + d * (r / math.tan(math.radians(25)) * dist)
    cam.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
    sc.camera = cam
    sc.render.filepath = path
    hidden = [o for o in sc.objects if o.type == "MESH" and o not in objs and not o.hide_render]
    for o in hidden:
        o.hide_render = True
    bpy.ops.render.render(write_still=True)
    for o in hidden:
        o.hide_render = False


def build(name, make, level, zone, game, desc, shots):
    kit_begin("jle-" + name, LIB)
    KIT["scene"] = bpy.context.scene        # exported from the context's scene
    make()
    objs = kit_objects("".join(p.capitalize() for p in name.split("-")))
    visual = objs["visual"][0]
    cols = []
    for key, (ob, _) in objs.items():
        if key != "visual":
            ob["jsc_collision"] = key[4:]
            ob.hide_render = True
            cols.append(ob)
    path = _core.export_prefab([visual], cols, name, LIB, replace=True)
    dest = os.path.join(LIB, "prefabricated", "custom", f"{name}.glb")
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    os.replace(path, dest)
    patch(dest, {"kind": "custom", "name": name, "game": game, "level": level, "zone": zone, "description": desc})
    if shots:
        os.makedirs(shots, exist_ok=True)
        for k, (az, el, dist, tz) in enumerate(((-35, 14, 0.95, None), (145, 14, 0.95, None),
                                                (-80, 6, 0.9, None), (-20, 2, 0.75, 8.0), (30, 55, 1.0, None))):
            shoot([visual], os.path.join(shots, f"{name}-{k}.png"), az, el, dist, tz)
    print("JLE_HOUSE", json.dumps({"name": name, "triangles": objs["visual"][1],
                                   "collision": {k[4:]: t for k, (o, t) in objs.items() if k != "visual"}}))
    for ob, _ in objs.values():
        ob.hide_render = True


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    shots = args[args.index("--shots") + 1] if "--shots" in args else None
    build("prefab-j2-ctyind-house", industrial_house, "ctyinda", "j2-ctyind", "jak2",
          "A house of the industrial section, 29 x 23 m, two floors: riveted plating on an ochre plinth, "
          "a bulging upper floor with lit slits, an airlock door, roof vents and a big pipe "
          "(new textures at Jak II's definition)", shots)
    build("prefab-j3-ctyslum-house-hq", slum_house, "ctyslumc", "j3-ctyslum", "jak3",
          "A house of the rebuilt slums by the Freedom HQ, 27 x 22 m, two floors: Jak II's slum house "
          "repaired, cream and terracotta plaster, a rounded corner, ribbon windows with awnings and "
          "flowers, a teal roof (new textures at Jak II's definition)", shots)
