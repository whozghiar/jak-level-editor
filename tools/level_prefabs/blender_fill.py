# Runs inside Blender, exec'd by blender_build.py: fill(objs) gives a structure made of the game's
# pieces the body it lacks, so that it never looks like sheets of paper from above.
#
# The game builds most of its walls and buildings as single-sided sheets (a facade module is a
# relief with nothing behind it), and many of its buildings have no roof: from the street nobody
# looks down at them. Two fixes, both in the pieces' own materials:
# - thin(): every standing sheet (a wall piece thinner than SHEET, at least 1.5 m high and wide) gets
#   a thickness behind its face (a Solidify modifier, applied at export: its back, its top and its
#   ends close it);
# - roof(): seen from above, a well enclosed on its four sides by the structure (the ground or a
#   floor far below the walls around it) gets a slab at the height of those walls, of the material
#   the structure's own roofs and floors are made of.
import bmesh, math, re
from collections import Counter
from mathutils import Vector
from mathutils.bvhtree import BVHTree

SHEET = 0.15                # meters: thinner than this, a piece is a sheet
# what the eye or Jak goes through, by the piece's own name (its textures' names say nothing: a
# facade's texture is often called "...window...")
SEE_THROUGH = re.compile(r"decal|stain|blotch|puddle|shadow|smoke|glow|glass|wire|cable|chain|rope|flag|banner|"
                         r"cloth|leaf|leaves|plant|grass|vine|fence|rail|grate|\bnet\b")
# never made thick: frames and boards with their own shape
NOT_THICK = re.compile(r"window|sign|lamp|light|-lit|door")


def see_through(ob):
    """a piece the eye or Jak goes through (decals, glass, wires, plants): by its name, or all its
    materials blended (the game's cut-out textures come in dithered: those are solid)"""
    if SEE_THROUGH.search(ob.name.lower()):
        return True
    mats = [m for m in ob.data.materials if m is not None]
    return bool(mats) and all(m.get("jle_decal") or getattr(m, "surface_render_method", "") == "BLENDED" for m in mats)


def thin(objs):
    """the standing sheets made thick behind their face: how many"""
    n = 0
    for ob in objs:
        if ob.type != "MESH" or see_through(ob) or NOT_THICK.search(ob.name.lower()) or len(ob.data.polygons) < 2:
            continue
        lo = Vector([min(v[i] for v in ob.bound_box) for i in range(3)])
        hi = Vector([max(v[i] for v in ob.bound_box) for i in range(3)])
        size = Vector([(hi[i] - lo[i]) * ob.matrix_world.to_3x3().col[i].length for i in range(3)])
        k = min(range(3), key=lambda i: size[i])
        if size[k] >= SHEET:
            continue
        across = (ob.matrix_world.to_3x3() @ Vector([1.0 if i == k else 0.0 for i in range(3)])).normalized()
        if abs(across.z) > 0.5:
            continue                     # a floor or a roof plate: lying, it already reads from above
        others = [size[i] for i in range(3) if i != k]
        if min(others) < 1.5:
            continue                     # a post, a bar
        mod = ob.modifiers.new("jle-thickness", "SOLIDIFY")
        mod.thickness = max(0.2, min(0.6, 0.03 * max(others)))
        mod.offset = -1.0                # behind the face, the side the game shows stays where it is
        mod.use_even_offset = True
        mod.use_rim = True
        mod.use_quality_normals = True
        n += 1
    return n


def _scene_bvh(objs):
    bm = bmesh.new()
    dg = bpy.context.evaluated_depsgraph_get()
    for ob in objs:
        if ob.type != "MESH" or see_through(ob):
            continue
        me = ob.evaluated_get(dg).to_mesh()
        part = bmesh.new()
        part.from_mesh(me)
        part.transform(ob.matrix_world)
        tmp = bpy.data.meshes.new("jle-tmp")
        part.to_mesh(tmp)
        part.free()
        bm.from_mesh(tmp)
        bpy.data.meshes.remove(tmp)
        ob.evaluated_get(dg).to_mesh_clear()
    bvh = BVHTree.FromBMesh(bm)
    bm.free()
    return bvh


def _roof_material(objs):
    """the material of the structure's own roofs and floors (faces looking up), else of its walls"""
    up, any_ = Counter(), Counter()
    zs = [(ob.matrix_world @ Vector(c)).z for ob in objs if ob.type == "MESH" for c in ob.bound_box]
    upper = min(zs) + 0.5 * (max(zs) - min(zs))          # roofs, not the floor inside
    for ob in objs:
        if ob.type != "MESH" or see_through(ob):
            continue
        rot = ob.matrix_world.to_3x3()
        sc = abs(rot.determinant())
        for p in ob.data.polygons:
            m = ob.data.materials[p.material_index] if ob.data.materials else None
            if m is None:
                continue
            a = p.area * sc
            any_[m.name] += a
            if (rot @ p.normal).normalized().z > 0.7 and (ob.matrix_world @ p.center).z > upper:
                up[m.name] += a
    name = (up or any_).most_common(1)[0][0] if (up or any_) else None
    return bpy.data.materials.get(name) if name else None


def roof(objs, col):
    """slabs over the wells the structure encloses, as one object linked to `col` (None: no well)"""
    meshes = [o for o in objs if o.type == "MESH"]
    if not meshes:
        return None
    pts = [o.matrix_world @ Vector(c) for o in meshes for c in o.bound_box]
    lo = Vector([min(p[i] for p in pts) for i in range(3)])
    hi = Vector([max(p[i] for p in pts) for i in range(3)])
    w, d, h = hi.x - lo.x, hi.y - lo.y, hi.z - lo.z
    if h < 3.0 or min(w, d) < 4.0:
        return None
    step = max(0.5, min(2.0, max(w, d) / 80))
    nx, ny = int(w / step) + 1, int(d / step) + 1
    bvh = _scene_bvh(meshes)
    top = {}
    for i in range(nx):
        for j in range(ny):
            x, y = lo.x + (i + 0.5) * step, lo.y + (j + 0.5) * step
            hit = bvh.ray_cast(Vector((x, y, hi.z + 1.0)), Vector((0, 0, -1)))
            top[i, j] = hit[0].z if hit[0] is not None else None

    dirs = [Vector((math.cos(a), math.sin(a), 0.0)) for a in (k * math.pi / 4 for k in range(8))]

    def enclosed(i, j, z0, z1):
        """walls around the cell: 7 of 8 horizontal rays meet the structure, at a quarter, half or
        three quarters of the walls' height (doors and gaps between modules let one through)"""
        x, y = lo.x + (i + 0.5) * step, lo.y + (j + 0.5) * step
        for f in (0.5, 0.25, 0.75):
            o = Vector((x, y, z0 + f * (z1 - z0)))
            if sum(bvh.ray_cast(o, v, max(w, d) * 1.2)[0] is not None for v in dirs) >= 7:
                return True
        return False

    r = max(2, int(4.0 / step))
    well = {}
    for (i, j), z in top.items():
        # the walls around: within 4 m, else farther (the middle of a wide courtyard), up to 80 m
        rr, near = r, []
        while not near and rr * step <= 80.0:
            near = [top[a, b] for a in range(max(0, i - rr), min(nx, i + rr + 1)) for b in range(max(0, j - rr), min(ny, j + rr + 1))
                    if top.get((a, b)) is not None]
            rr *= 2
        if not near:
            continue
        env = sorted(near)[int(0.9 * (len(near) - 1))]          # the walls' tops around
        floor = lo.z if z is None else z
        if env - floor > 2.5 and enclosed(i, j, floor, env):
            well[i, j] = env
    if globals().get("FILL_DEBUG"):
        deep = sum(1 for (i, j), z in top.items() if z is None or z < lo.z + 1.0)
        print("JLE_FILL", gx := (nx, ny, step), "cells", len(top), "no hit", sum(z is None for z in top.values()),
              "near floor", deep, "wells", len(well), "lo", tuple(round(c, 1) for c in lo), "hi", tuple(round(c, 1) for c in hi))
    if not well:
        return None
    # each connected well closed at the median height of the walls around it
    seen, regions = set(), []
    for c in well:
        if c in seen:
            continue
        stack, reg = [c], []
        seen.add(c)
        while stack:
            a = stack.pop()
            reg.append(a)
            for b in ((a[0] + 1, a[1]), (a[0] - 1, a[1]), (a[0], a[1] + 1), (a[0], a[1] - 1)):
                if b in well and b not in seen:
                    seen.add(b)
                    stack.append(b)
        if len(reg) * step * step >= 4.0:                          # a chimney's flue stays open
            regions.append(reg)
    if not regions:
        return None
    bm = bmesh.new()
    for reg in regions:
        z = sorted(well[c] for c in reg)[len(reg) // 2]
        verts = {}

        def v(i, j):
            if (i, j) not in verts:
                verts[i, j] = bm.verts.new((lo.x + i * step, lo.y + j * step, z))
            return verts[i, j]

        for i, j in reg:
            bm.faces.new((v(i, j), v(i + 1, j), v(i + 1, j + 1), v(i, j + 1)))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.001)
    bmesh.ops.dissolve_faces(bm, faces=bm.faces[:])              # one face a well, not one a cell
    bmesh.ops.dissolve_limit(bm, angle_limit=0.01, verts=bm.verts, edges=bm.edges)
    ext = bmesh.ops.extrude_face_region(bm, geom=bm.faces[:])
    bmesh.ops.translate(bm, vec=(0, 0, -0.4), verts=[e for e in ext["geom"] if isinstance(e, bmesh.types.BMVert)])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    uv = bm.loops.layers.uv.new("UVMap")
    for f in bm.faces:
        n = f.normal
        for l in f.loops:
            p = l.vert.co
            l[uv].uv = (p.x / 4.0, p.y / 4.0) if abs(n.z) > 0.5 else ((p.x + p.y) / 4.0, p.z / 4.0)
    me = bpy.data.meshes.new("jle-roof")
    bm.to_mesh(me)
    bm.free()
    m = _roof_material(meshes)
    if m:
        me.materials.append(m)
    col_attr = me.color_attributes.new("Color", "FLOAT_COLOR", "CORNER")
    for d in col_attr.data:
        d.color = (0.3, 0.3, 0.3, 1.0)                              # lit like the structure's neutral gray
    ob = bpy.data.objects.new("jle-roof", me)
    ob["jsc_role"] = "roof"
    col.objects.link(ob)
    return ob


def fill(objs, col, roofed=True):
    """the structure's sheets made thick and its wells roofed (`roofed`: not a ruin, open to the sky
    by design): (sheets, [objects added])"""
    n = thin(objs)
    bpy.context.view_layer.update()
    r = roof(objs, col) if roofed else None
    return n, [r] if r is not None else []
