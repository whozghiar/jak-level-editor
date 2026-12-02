"""Jak 1, Jak II and Jak 3 Object Helper (one add-on per game, tools/blender/build_addons.py): objects
for Jak Level Editor modeled in Blender with the game's own textures. The sidebar's tab of the game (N):
its textures filtered by level, role, name, alpha and color, applied at the game's scale; UV tools; a
zone's palette (the texture the game gives each kind of part there); parts at the game's sizes; parts
set on the floor or copied along a curve; collision on every part, with the game's surfaces and events;
a check of the prefab; the export as a prefab of the editor's library, ready to place, or as models of
"My models". From the source folder (no _game.py) it shows every game. The UV tools, Set to floor,
Copies along the curve and the check follow Theory-box's Jak 1 Level Builder Tool."""
import math, os, random, subprocess, sys

import bpy
import bpy.utils.previews
import bmesh
from bpy.props import (BoolProperty, CollectionProperty, EnumProperty, FloatProperty, FloatVectorProperty,
                       IntProperty, PointerProperty, StringProperty)
from mathutils import Euler, Matrix, Vector

from . import core, games, patterns

OP = games.OP                   # jsc1, jsc2, jsc3 (jsc from the source folder): operators' and properties' prefix
PFX = OP.upper()                # JSC1_PT_library...
GAME = games.ACTIVE             # the game's profile (games/<game>.py), None from the source folder

_PREVIEWS = {}
_ENUMS = {}


def S(context):
    return getattr(context.scene, OP)


def index(context):
    lib = S(context).library
    return core.load_index(lib) if lib else {}


# ---------------------------------------------------------------- properties
class JSCTexture(bpy.types.PropertyGroup):
    game: StringProperty()


class JSCLevel(bpy.types.PropertyGroup):
    pass


class JSCSlot(bpy.types.PropertyGroup):
    role: StringProperty()
    game: StringProperty()
    tex: StringProperty()


class JSCIssue(bpy.types.PropertyGroup):
    """a line of the prefab check: red (breaks or looks wrong in the game) or grey (works, less well)"""
    red: BoolProperty()
    obj: StringProperty()
    what: StringProperty()
    fix: StringProperty()


def _game_items(self, context):
    if GAME:
        items = [(GAME.GAME, GAME.NAME, "")]
    else:
        items = [("ALL", "All games", "")] + [(g, games.PROFILES[g].NAME if g in games.PROFILES else g, "")
                                              for g in sorted(core.games(index(context)))]
    _ENUMS["game"] = items
    return items


def _role_items(self, context):
    items = [("ALL", "Any role", "")] + [(r, r.capitalize(), "") for r in core.roles_of(index(context))]
    _ENUMS["role"] = items
    return items


def refresh(self, context):
    """the list: the textures matching the filters"""
    s = S(context)
    idx = index(context)
    s.results.clear()
    if not idx:
        return
    game = None if s.game == "ALL" else s.game
    color = [c * 255 for c in s.color] if s.use_color else None
    for g, name in core.query(idx, game, s.level or None, None if s.role == "ALL" else s.role, s.search or None,
                              None if s.alpha == "ALL" else s.alpha, color, n=s.max_results):
        it = s.results.add()
        it.name, it.game = name, g
    s.active = 0
    # the levels offered: those of the game chosen
    s.levels.clear()
    for lv in core.levels_of(idx, game):
        s.levels.add().name = lv


def zone_changed(self, context):
    s = S(context)
    s.palette.clear()
    idx = index(context)
    if not idx or not s.zone:
        return
    game, pattern = core.zone_pattern(s.library, s.zone, s.game)
    worn = core.pattern_palette(pattern) if pattern else {}
    for label, role, found in core.palette(idx, s.zone):
        it = s.palette.add()
        it.name, it.role = label, role
        if role in worn:
            it.game, it.tex = game, worn[role]
        elif found:
            it.game, it.tex = found


def _building_items(self, context):
    s = S(context)
    _, pattern = core.zone_pattern(s.library, s.zone, s.game) if s.zone else (None, None)
    items = [(b["file"], b["name"], f"{b['size'][0]:g} x {b['size'][2]:g} m, {b['size'][1]:g} m high, "
              f"{b['triangles']} triangles") for b in (pattern["buildings"] if pattern else [])]
    _ENUMS["building"] = items or [("", "No building measured", "")]
    return _ENUMS["building"]


def _piece_items(self, context):
    s = S(context)
    _, pattern = core.zone_pattern(s.library, s.zone, s.game) if s.zone else (None, None)
    kit = pattern["kit"] if pattern else {}
    items = []
    for n, p in sorted(kit.items(), key=lambda x: (x[1]["role"], -x[1]["copies"])):
        if p.get("local_size"):
            size = " x ".join(f"{v:g}" for v in p["local_size"])
            items.append((n, f"{p['role']}: {n}",
                          f"{size} m, {p['triangles']} triangles, {p['copies']} copies on the level's buildings"))
    _ENUMS["piece"] = items or [("", "No pieces measured", "")]
    return _ENUMS["piece"]


class JSCSettings(bpy.types.PropertyGroup):
    library: StringProperty(name="Library", subtype="DIR_PATH", description="The editor's library (its extracted levels)",
                            update=refresh)
    python: StringProperty(name="Python", default="python", description="The Python that builds the index (with Pillow)")
    game: EnumProperty(name="Game", items=_game_items, update=refresh)
    level: StringProperty(name="Level", description="Only the textures of this level and its zone (its first 6 letters)",
                          update=refresh)
    levels: CollectionProperty(type=JSCLevel)
    role: EnumProperty(name="Role", items=_role_items, update=refresh)
    search: StringProperty(name="Search", description="A part of the texture's name or of the game's pieces wearing it",
                           update=refresh)
    alpha: EnumProperty(name="Alpha", items=[("ALL", "Any alpha", ""), ("OPAQUE", "Opaque", ""),
                                             ("MASK", "Cut out", "MASK: holes"), ("BLEND", "Blended", "decals, glass")],
                        update=refresh)
    use_color: BoolProperty(name="Nearest color", update=refresh)
    color: FloatVectorProperty(name="Color", subtype="COLOR", size=3, min=0, max=1, default=(0.55, 0.4, 0.25), update=refresh)
    max_results: IntProperty(name="Results", default=300, min=20, max=3000, update=refresh)
    results: CollectionProperty(type=JSCTexture)
    active: IntProperty(name="Texture")
    uv_game: BoolProperty(name="Game scale UV", default=True, description="Box-mapped, one repeat per the texture's meters")
    rot90: BoolProperty(name="Turn 90°", description="The texture turned a quarter on the faces (wood grain along a post)")
    zone: StringProperty(name="Zone", description="The level whose look the parts take", update=zone_changed)
    palette: CollectionProperty(type=JSCSlot)
    part_length: FloatProperty(name="Length", default=12.0, min=0.2, unit="LENGTH")
    part_height: FloatProperty(name="Height", default=12.0, min=0.2, unit="LENGTH")
    part_width: FloatProperty(name="Width/Depth", default=0.9, min=0.05, unit="LENGTH")
    plinth: BoolProperty(name="Stone base", default=True)
    steps: IntProperty(name="Steps", default=10, min=1, max=60)
    weather_deg: FloatProperty(name="Lean (°)", default=1.5, min=0, max=10)
    uv_size: FloatProperty(name="Texture size", default=0.0, min=0.0, soft_max=32.0, unit="LENGTH",
                           description=f"Meters one repeat covers. 0: as the game lays each texture (its own repeat, or "
                                       f"once on a door or a sign; {(GAME or games.jak3).MPR:g} m when unknown)")
    uv_jitter: FloatProperty(name="Max distance", default=0.05, min=0.0, soft_max=0.5,
                             description="How far each UV point may move (1: a whole repeat)")
    uv_seed: IntProperty(name="Seed", default=0, min=0, description="Another seed, another random result")
    along_mode: EnumProperty(name="Copies", items=[("COUNT", "Count", "So many copies, from one end of the curve to the other"),
                                                   ("SPACING", "Spacing", "A copy every so many meters from the curve's start")])
    along_count: IntProperty(name="Count", default=8, min=1, max=500)
    along_spacing: FloatProperty(name="Spacing", default=2.6, min=0.05, unit="LENGTH",
                                 description="Meters between two copies, along the curve")
    along_align: EnumProperty(name="Align", items=[
        ("TURN", "Turned along it", "The copies' longer side follows the curve, upright (lamps, posts)"),
        ("SLOPE", "Along its slopes too", "The copies also tilt up and down with the curve (railings, beams on a ramp)"),
        ("NONE", "As they are", "The copies keep the selection's turn")])
    issues: CollectionProperty(type=JSCIssue)
    collision_mode: EnumProperty(name="Shape", items=[("BOX", "Boxes", "a box (12 triangles) around each connected piece of a part, each step of stairs its own: light"),
                                                      ("HULL", "Hulls", "a convex hull around each part: follows sloped and round parts")])
    building: EnumProperty(name="Building", items=lambda self, context: _building_items(self, context),
                           description="One of the zone's buildings, to model next to it or from it")
    piece: EnumProperty(name="Piece", items=lambda self, context: _piece_items(self, context),
                        description="A piece of the zone's buildings, the most used first")
    export_name: StringProperty(name="Name", default="my-structure")
    export_target: EnumProperty(name="Into", items=[("PREFAB", "Prefab (ready to place)", "library/prefabricated/<name>.glb, collision set"),
                                                    ("MODELS", "My models", "library/models/<name>/: collision to set in the editor")])
    replace: BoolProperty(name="Replace", description="Replace a prefab of the same name")
    report: StringProperty()


# ---------------------------------------------------------------- textures: list and details
class JSC_UL_textures(bpy.types.UIList):
    def draw_item(self, context, layout, data, item, icon, active_data, active_propname, index_):
        pcoll = _PREVIEWS.get("main")
        key = f"{item.game}/{item.name}"
        if S(context).game == "ALL":  # the game marker only when both games are listed, the name keeps the row
            layout = layout.split(factor=0.85)
        if pcoll is not None and key in pcoll:
            layout.label(text=item.name, icon_value=pcoll[key].icon_id)
        else:
            layout.label(text=item.name, icon="TEXTURE")
        if S(context).game == "ALL":
            layout.label(text={"jak1": "1", "jak2": "II", "jak3": "3"}.get(item.game, item.game))


def _active(context):
    s = S(context)
    if 0 <= s.active < len(s.results):
        it = s.results[s.active]
        return it.game, it.name
    return None


class JSC_OT_reload(bpy.types.Operator):
    bl_idname = "jsc.reload"
    bl_label = "Reload"
    bl_description = "Read the library's index of the game's textures again"

    def execute(self, context):
        s = S(context)
        if not s.library:
            s.library = core.editor_library()
        core.load_index(s.library, force=True)
        refresh(None, context)
        return {"FINISHED"}


class JSC_OT_build_index(bpy.types.Operator):
    bl_idname = "jsc.build_index"
    bl_label = "Build the index"
    bl_description = "tools/game_textures.py: every texture of the extracted levels of the three games (a few minutes)"

    def execute(self, context):
        s = S(context)
        tools = os.path.join(os.path.dirname(os.path.normpath(s.library)), "tools")
        if not os.path.isfile(os.path.join(tools, "game_textures.py")):
            self.report({"ERROR"}, f"no {tools}/game_textures.py: the library must be in the editor's repository")
            return {"CANCELLED"}
        code = ("import sys; sys.path.insert(0, sys.argv[1]); import game_textures as g; "
                "g.build(sys.argv[2], ('jak1', 'jak2', 'jak3'))")
        r = subprocess.run([s.python, "-I", "-c", code, tools, s.library], capture_output=True, text=True)
        if r.returncode:
            self.report({"ERROR"}, (r.stderr or r.stdout)[-300:])
            return {"CANCELLED"}
        core.load_index(s.library, force=True)
        refresh(None, context)
        self.report({"INFO"}, r.stdout.strip()[-200:])
        return {"FINISHED"}


class JSC_OT_previews(bpy.types.Operator):
    bl_idname = "jsc.previews"
    bl_label = "Show pictures"
    bl_description = "Extract the pictures of the textures listed (from their levels) and show them"

    count: IntProperty(default=150)

    def execute(self, context):
        s = S(context)
        idx = index(context)
        pcoll = _PREVIEWS["main"]
        n = 0
        for it in list(s.results)[:self.count]:
            key = f"{it.game}/{it.name}"
            if key in pcoll:
                continue
            try:
                pcoll.load(key, core.image_file(s.library, idx, it.game, it.name), "IMAGE")
                n += 1
            except (KeyError, OSError):
                pass
        self.report({"INFO"}, f"{n} pictures")
        return {"FINISHED"}


def _each_mesh(context, fn, objs=None):
    """fn(obj, bm, faces) on each mesh (`objs`, else the selected parts): its selected faces in Edit Mode,
    else all of them; how many faces"""
    if objs is None:
        objs = [o for o in context.selected_objects if core.is_drawn(o)] or \
            ([context.object] if context.object and core.is_drawn(context.object) else [])
    n = 0
    for o in objs:
        edit = o.mode == "EDIT"
        if edit:
            bm = bmesh.from_edit_mesh(o.data)
        else:
            bm = bmesh.new()
            bm.from_mesh(o.data)
        bm.normal_update()
        faces = [f for f in bm.faces if f.select] if edit else list(bm.faces)
        if faces:
            fn(o, bm, faces)
            n += len(faces)
        if edit:
            bmesh.update_edit_mesh(o.data)
        else:
            bm.to_mesh(o.data)
            bm.free()
            o.data.update()
    return n


def _assign(context, obj, mat):
    """`mat` on `obj`: on its selected faces in Edit Mode, else on all; laid as the game lays it"""
    s = S(context)
    me = obj.data
    if mat.name not in [m.name for m in me.materials if m]:
        me.materials.append(mat)
    mi = [m.name if m else "" for m in me.materials].index(mat.name)

    def put(o, bm, faces):
        for f in faces:
            f.material_index = mi
        if s.uv_game and not mat.get("jle_decal"):
            core.game_uv(o, s.rot90, bm=bm, faces=faces)
    _each_mesh(context, put, [obj])


class JSC_OT_apply(bpy.types.Operator):
    bl_idname = "jsc.apply"
    bl_label = "Apply to the selection"
    bl_description = "The texture on the selected objects (or the selected faces in Edit Mode), at the game's scale"
    bl_options = {"REGISTER", "UNDO"}

    game: StringProperty()
    tex: StringProperty()

    def execute(self, context):
        s = S(context)
        game, tex = (self.game, self.tex) if self.tex else (_active(context) or (None, None))
        if not tex:
            self.report({"WARNING"}, "choose a texture")
            return {"CANCELLED"}
        objs = [o for o in context.selected_objects if o.type == "MESH"] or ([context.object] if context.object else [])
        if not objs:
            self.report({"WARNING"}, "select a mesh")
            return {"CANCELLED"}
        mat = core.game_material(s.library, index(context), game, tex)
        for o in objs:
            _assign(context, o, mat)
        return {"FINISHED"}


class JSC_OT_decal(bpy.types.Operator):
    bl_idname = "jsc.decal"
    bl_label = "Add as decal"
    bl_description = "A plane of the texture at the 3D cursor, facing its -Y (turn the cursor to turn it): blended or cut out as the game's material is; not met by Jak"
    bl_options = {"REGISTER", "UNDO"}

    width: FloatProperty(name="Width", default=3.0, min=0.1, unit="LENGTH")
    height: FloatProperty(name="Height", default=4.0, min=0.1, unit="LENGTH")

    def execute(self, context):
        s = S(context)
        act = _active(context)
        if not act:
            return {"CANCELLED"}
        game, tex = act
        me = bpy.data.meshes.new(f"decal-{tex}")
        w, h = self.width / 2, self.height / 2
        me.from_pydata([(-w, 0, -h), (w, 0, -h), (w, 0, h), (-w, 0, h)], [], [(0, 1, 2, 3)])
        me.uv_layers.new()
        for l, uv in zip(me.uv_layers[0].data, [(0, 0), (1, 0), (1, 1), (0, 1)]):
            l.uv = uv
        me.materials.append(core.game_material(s.library, index(context), game, tex, decal=True))
        ob = bpy.data.objects.new(me.name, me)
        cur = context.scene.cursor
        ob.matrix_world = Matrix.Translation(cur.location) @ cur.rotation_euler.to_matrix().to_4x4()
        setattr(ob, f"{OP}_surface", "NONE")
        context.collection.objects.link(ob)
        for o in context.selected_objects:
            o.select_set(False)
        ob.select_set(True)
        context.view_layer.objects.active = ob
        return {"FINISHED"}


# ---------------------------------------------------------------- the zone's palette, parts
def _slot_tex(s, role):
    for it in s.palette:
        if it.role == role and it.tex:
            return it.game, it.tex
    return None


class JSC_OT_slot_apply(bpy.types.Operator):
    bl_idname = "jsc.slot_apply"
    bl_label = "Apply"
    bl_description = "This texture of the zone on the selection"
    bl_options = {"REGISTER", "UNDO"}

    slot: IntProperty()

    def execute(self, context):
        it = S(context).palette[self.slot]
        return getattr(bpy.ops, OP).apply(game=it.game, tex=it.tex)


class JSC_OT_slot_set(bpy.types.Operator):
    bl_idname = "jsc.slot_set"
    bl_label = "Take the listed one"
    bl_description = "This kind of part takes the texture chosen in the list"

    slot: IntProperty()

    def execute(self, context):
        act = _active(context)
        if act:
            it = S(context).palette[self.slot]
            it.game, it.tex = act
        return {"FINISHED"}


def _cube(bm, size, loc, taper=1.0, mat=0, rot=(0, 0, 0)):
    vs = bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Diagonal((*size, 1)))["verts"]
    if taper != 1.0:
        for v in vs:
            if v.co.z > 0:
                v.co.x *= taper
                v.co.y *= taper
    bmesh.ops.transform(bm, matrix=Matrix.Translation(Vector(loc)) @ Euler([math.radians(r) for r in rot]).to_matrix().to_4x4(),
                        verts=vs)
    for f in {f for v in vs for f in v.link_faces}:
        f.material_index = mat


_P = GAME or games.jak3          # the parts' sizes: the game's (Jak 3's from the source folder)
PARTS = [("WALL", "Wall", "a wall of the zone's plaster on a stone base, as long and high as set"),
         ("SLAB", "Floor slab", "a slab of the zone's floor, 0.4 m thick, Length by Width/Depth"),
         ("POST", "Post", f"a post as high as set, {_P.PARTS['POST']:g} m wide at its foot"),
         ("BEAM", "Beam", "a beam as long as set"),
         ("STAIRS", "Stairs", f"steps Jak walks up: {_P.STEP:g} m high, 0.95 m deep, 3 m wide"),
         ("RAILING", "Railing", f"a rail on balusters, {_P.PARTS['RAILING']:g} m high, as long as set"),
         ("DOOR", "Door", "a door in a thick frame, {:g} x {:g} m".format(*_P.PARTS["DOOR"])),
         ("WINDOW", "Window", "the window texture behind an H-shaped frame, {:g} x {:g} m".format(*_P.PARTS["WINDOW"])),
         ("JAK", "Jak's size", "a cylinder of Jak's size to judge the scale, never exported: radius 0.7 m, 1.6 m")]
# the outside sizes of the parts as JSC_OT_part shapes them (Haven's): scaled to the game's PARTS
BUILT = {"DOOR": (5.7, 8.1), "WINDOW": (4.55, 5.65), "POST": 1.7, "RAILING": 2.15}


class JSC_OT_part(bpy.types.Operator):
    bl_idname = "jsc.part"
    bl_label = "Add a part"
    bl_description = "A part at the game's sizes at the 3D cursor, in the zone's textures"
    bl_options = {"REGISTER", "UNDO"}

    kind: EnumProperty(items=PARTS)

    def execute(self, context):
        s = S(context)
        idx = index(context)
        L, H, Wd = s.part_length, s.part_height, s.part_width
        game, pattern = core.zone_pattern(s.library, s.zone, s.game) if s.zone else (None, None)
        name = core.pick_piece(pattern, self.kind) if pattern else None
        if name:
            objs = core.add_piece(s.library, game, pattern, name, at=context.scene.cursor.location,
                                  length=L if self.kind in ("BEAM", "RAILING") else 0.0,
                                  height=H if self.kind == "POST" else 0.0)
            for o in context.selected_objects:
                o.select_set(False)
            for o in objs:
                o.select_set(True)
            context.view_layer.objects.active = objs[0]
            return {"FINISHED"}
        roles = {"WALL": ["plaster", "stone"], "SLAB": ["floor", "stone"], "POST": ["wood"], "BEAM": ["wood"],
                 "STAIRS": ["wood"], "RAILING": ["railing", "wood"], "DOOR": ["door", "frame"],
                 "WINDOW": ["frame", "window"], "JAK": []}[self.kind]
        mats, slots = [], []
        for r in roles:
            found = _slot_tex(s, r) or _active(context)
            m = core.game_material(s.library, idx, *found) if found and idx else None
            if m in mats:
                slots.append(mats.index(m))          # one material once
            else:
                slots.append(len(mats))
                mats.append(m)
        mi = lambda k: slots[k] if k < len(slots) else 0
        bm = bmesh.new()
        k = self.kind
        if k == "WALL":
            _cube(bm, (L, Wd, H), (0, 0, H / 2), mat=0)
            if s.plinth:
                _cube(bm, (L + 0.2, Wd + 0.5, 2.4), (0, 0, 1.2), mat=mi(1))
        elif k == "SLAB":
            _cube(bm, (L, Wd, 0.4), (0, 0, -0.2), mat=0)
        elif k == "POST":
            _cube(bm, (1.7, 1.7, H), (0, 0, H / 2), taper=0.68)
        elif k == "BEAM":
            _cube(bm, (0.6, L, 0.7), (0, 0, 0.35))
        elif k == "STAIRS":
            for i in range(s.steps):
                z = (i + 1) * _P.STEP
                _cube(bm, (3.0, 0.95, z), (0, i * 0.95, z / 2))
        elif k == "RAILING":
            _cube(bm, (L, 0.3, 0.3), (0, 0, 2.0), mat=0)
            n = max(1, round(L))
            for i in range(n + 1):
                _cube(bm, (0.22, 0.22, 2.0), (-L / 2 + i * L / n, 0, 1.0), mat=mi(1))
        elif k == "DOOR":
            _cube(bm, (4.5, 0.2, 7.5), (0, 0.3, 3.75), mat=0)
            for x in (-2.55, 2.55):
                _cube(bm, (0.6, 0.9, 8.1), (x, 0, 4.05), mat=mi(1))
            _cube(bm, (5.7, 0.9, 0.6), (0, 0, 7.8), mat=mi(1))
        elif k == "WINDOW":
            _cube(bm, (3.8, 0.1, 5.0), (0, 0.15, 2.5), mat=mi(1))
            for x in (-2.05, 2.05):
                _cube(bm, (0.45, 0.45, 5.4), (x, 0, 2.5))
            for z in (-0.1, 5.1):
                _cube(bm, (4.6, 0.5, 0.45), (0, 0, z))
            for x in (-0.5, 0.5):
                _cube(bm, (0.32, 0.3, 4.6), (x, -0.05, 2.5))
            _cube(bm, (1.4, 0.3, 0.32), (0, -0.05, 2.8))
        elif k == "JAK":
            bmesh.ops.create_cone(bm, cap_ends=True, segments=16, radius1=0.7, radius2=0.7, depth=1.6,
                                  matrix=Matrix.Translation((0, 0, 0.8)))
        if k in BUILT:
            want, b = _P.PARTS[k], BUILT[k]
            vec = ((want[0] / b[0], 1.0, want[1] / b[1]) if k in ("DOOR", "WINDOW") else
                   (want / b, want / b, 1.0) if k == "POST" else (1.0, 1.0, want / b))
            bmesh.ops.scale(bm, vec=vec, verts=bm.verts)
        me = bpy.data.meshes.new(f"jsc-{k.lower()}")
        bm.to_mesh(me)
        bm.free()
        for m in mats:
            if m:
                me.materials.append(m)
        ob = bpy.data.objects.new(me.name, me)
        ob.location = context.scene.cursor.location
        context.collection.objects.link(ob)
        if k == "JAK":
            ob["jsc_reference"] = True
            ob.display_type = "WIRE"
            ob.hide_render = True
            if GAME:
                j = GAME.JUMP
                self.report({"INFO"}, f"{GAME.NAME}: Jak jumps {j['jump']:g} m, {j['jump'] + j['double']:g} m with a double "
                                      f"jump, grabs an edge {j['edge_grab']:g} m up")
        elif me.materials:
            core.game_uv(ob, rot90=k in ("POST",))
        for o in context.selected_objects:
            o.select_set(False)
        ob.select_set(True)
        context.view_layer.objects.active = ob
        return {"FINISHED"}


# ---------------------------------------------------------------- UV: Cube project, Fit faces, Randomize UV
class _UV:
    bl_options = {"REGISTER", "UNDO"}

    def run(self, context, fn):
        n = _each_mesh(context, fn)
        if not n:
            self.report({"WARNING"}, "select a part (or its faces, in Edit Mode)")
            return {"CANCELLED"}
        self.report({"INFO"}, f"{n} faces")
        return {"FINISHED"}


class JSC_OT_cube_project(_UV, bpy.types.Operator):
    bl_idname = "jsc.cube_project"
    bl_label = "Cube project"
    bl_description = ("Each face mapped along its nearest axis, walls upright, the texture repeated every Texture size "
                      "meters, or as the game lays it at 0: after scaling or editing a part. The selected parts, or the "
                      "selected faces in Edit Mode")

    def execute(self, context):
        s = S(context)
        return self.run(context, lambda o, bm, faces: core.game_uv(o, s.rot90, s.uv_size, bm, faces))


class JSC_OT_fit_faces(_UV, bpy.types.Operator):
    bl_idname = "jsc.fit_faces"
    bl_label = "Fit faces"
    bl_description = ("The whole image once on each face, upright: a door, a window, a sign, a crate's side. The selected "
                      "parts, or the selected faces in Edit Mode")

    def execute(self, context):
        rot90 = S(context).rot90
        return self.run(context, lambda o, bm, faces: core.fit_uv(bm, faces, o.matrix_world, rot90))


class JSC_OT_randomize_uv(_UV, bpy.types.Operator):
    bl_idname = "jsc.randomize_uv"
    bl_label = "Randomize UV"
    bl_description = ("Each UV point moved a little at random, the faces still joined: planks and stones less alike. "
                      "The selected parts, or the selected faces in Edit Mode")

    def execute(self, context):
        s = S(context)
        return self.run(context, lambda o, bm, faces: core.jitter_uv(bm, faces, s.uv_jitter, s.uv_seed))


# ---------------------------------------------------------------- arrange: Set to floor, Copies along the curve
class JSC_OT_floor(bpy.types.Operator):
    bl_idname = "jsc.floor"
    bl_label = "Set to floor"
    bl_description = ("The selected parts moved straight down onto the surface under them (a deck, a roof, a piece of "
                      "the game), or onto the grid when there is none: posts on the ground, a crate on a balcony")
    bl_options = {"REGISTER", "UNDO"}

    @classmethod
    def poll(cls, context):
        return context.mode == "OBJECT" and bool(context.selected_objects)

    def execute(self, context):
        missed = core.drop_to_floor([o for o in context.selected_objects if not o.get("jsc_collision")])
        self.report({"INFO"}, f"{len(missed)} on the grid, nothing under them" if missed else "on the floor")
        return {"FINISHED"}


class JSC_OT_along_curve(bpy.types.Operator):
    bl_idname = "jsc.along_curve"
    bl_label = "Copies along the curve"
    bl_description = ("The selected parts moved to the start of the active curve (select them, then the curve last) "
                      "and copied along it: a fence, railings, lamps along a path. The copies share the parts' meshes")
    bl_options = {"REGISTER", "UNDO"}

    @classmethod
    def poll(cls, context):
        return context.mode == "OBJECT" and context.object is not None and context.object.type == "CURVE"

    def execute(self, context):
        s = S(context)
        parts = [o for o in context.selected_objects if core.is_drawn(o)]
        if not parts:
            self.report({"WARNING"}, "select the parts to copy, then the curve last")
            return {"CANCELLED"}
        copies = core.distribute(parts, context.object, s.along_count if s.along_mode == "COUNT" else 0,
                                 s.along_spacing if s.along_mode == "SPACING" else 0.0, s.along_align)
        for o in context.selected_objects:
            o.select_set(False)
        for o in copies:
            o.select_set(True)
        if copies:
            context.view_layer.objects.active = copies[0]
        self.report({"INFO"}, f"{len(copies) // len(parts)} along the curve")
        return {"FINISHED"}


class JSC_OT_weather(bpy.types.Operator):
    bl_idname = "jsc.weather"
    bl_label = "Lean a little"
    bl_description = "Nothing is exactly straight in Jak's worlds: turn the selected parts by a small random angle"
    bl_options = {"REGISTER", "UNDO"}

    seed: IntProperty(name="Seed", default=1)

    def execute(self, context):
        rng = random.Random(self.seed)
        d = math.radians(S(context).weather_deg)
        for o in context.selected_objects:
            o.rotation_euler.x += rng.uniform(-d, d)
            o.rotation_euler.y += rng.uniform(-d, d)
            o.rotation_euler.z += rng.uniform(-d, d) * 2
        return {"FINISHED"}


# ---------------------------------------------------------------- the level's buildings, the game's pieces
class JSC_OT_patterns(bpy.types.Operator):
    bl_idname = "jsc.patterns"
    bl_label = "Measure the level's buildings"
    bl_description = ("The game's buildings measured level by level (their pieces, sizes, textures), from the game's "
                      "prefabs (tools/level_prefabs/game_build.py), into the library's building-patterns.json (a minute)")

    def execute(self, context):
        s = S(context)
        try:
            out = patterns.build(s.library)  # Blender's own Python has numpy
        except (OSError, ValueError) as e:
            self.report({"ERROR"}, str(e)[-300:])
            return {"CANCELLED"}
        core.load_patterns(s.library, force=True)
        zone_changed(None, context)
        self.report({"INFO"}, f"{sum(len(v) for k, v in out.items() if not k.startswith('_'))} levels measured")
        return {"FINISHED"}


class JSC_OT_building(bpy.types.Operator):
    bl_idname = "jsc.building"
    bl_label = "Add the building"
    bl_description = ("The zone's building as the game made it, at the 3D cursor: to model next to it or from it. "
                      "Its variants are made in the editor (Another variant, while placing it)")
    bl_options = {"REGISTER", "UNDO"}

    def execute(self, context):
        s = S(context)
        game, pattern = core.zone_pattern(s.library, s.zone, s.game)
        if not pattern or not s.building:
            return {"CANCELLED"}
        objs = core.add_building(s.library, game, s.zone, s.building, at=context.scene.cursor.location,
                                 collection=f"JSC {s.zone} {s.building}")
        for o in context.selected_objects:
            o.select_set(False)
        for o in objs:
            o.select_set(True)
        tris = sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in objs)
        self.report({"INFO"}, f"{len(objs)} pieces of the game, {tris} triangles")
        return {"FINISHED"}


class JSC_OT_piece(bpy.types.Operator):
    bl_idname = "jsc.piece"
    bl_label = "Add the piece"
    bl_description = "The game's piece at the 3D cursor, facing the front (-Y), at the size the game gives it"
    bl_options = {"REGISTER", "UNDO"}

    def execute(self, context):
        s = S(context)
        game, pattern = core.zone_pattern(s.library, s.zone, s.game)
        if not pattern or not s.piece:
            return {"CANCELLED"}
        objs = core.add_piece(s.library, game, pattern, s.piece, at=context.scene.cursor.location)
        for o in context.selected_objects:
            o.select_set(False)
        for o in objs:
            o.select_set(True)
        context.view_layer.objects.active = objs[0]
        return {"FINISHED"}


# ---------------------------------------------------------------- collision, export
def _visual(context, test=core.is_visual):
    """the selected parts, else every part of the scene shown"""
    objs = [o for o in context.selected_objects if test(o)]
    return objs or [o for o in context.scene.objects if test(o) and o.visible_get()]


def _collision(context):
    col = bpy.data.collections.get("JSC Collision")
    return [o for o in col.objects if o.get("jsc_collision")] if col else []


class JSC_OT_collision(bpy.types.Operator):
    bl_idname = "jsc.collision"
    bl_label = "Make the collision"
    bl_description = "A collision for every part (the selected ones, else all), one model per surface (stone, wood, metal, read from the textures; an object's Surface overrides it)"
    bl_options = {"REGISTER", "UNDO"}

    def execute(self, context):
        out = core.make_collision(_visual(context), S(context).collision_mode)
        rows = core.density(out)
        S(context).report = "  ".join(("!" if a > 460 else "") + f"{o['jsc_label']}: {t} triangles, ~{a:.0f} near Jak"
                                      for o, (_, t, a) in zip(out, rows))
        if any(a > 460 for _, _, a in rows):
            self.report({"WARNING"}, "over 460 triangles around Jak: use boxes, or join small parts")
        _check(context)
        return {"FINISHED"}


def _check(context):
    """the prefab check of what Export would write, into the panel's list; how many red lines"""
    s = S(context)
    _, pattern = core.zone_pattern(s.library, s.zone, s.game) if s.zone else (None, None)
    s.issues.clear()
    for red, obj, what, fix in core.check_prefab(_visual(context, core.is_drawn), _collision(context), index(context),
                                                 pattern, s.zone):
        it = s.issues.add()
        it.red, it.obj, it.what, it.fix = red, obj, what, fix
    return sum(it.red for it in s.issues)


class JSC_OT_check(bpy.types.Operator):
    bl_idname = "jsc.check"
    bl_label = "Check the prefab"
    bl_description = ("What Export would write, checked: red would break or look wrong in the game, grey works but less "
                      "well. Click a line to select its part; its tooltip names the part and how to fix it")

    def execute(self, context):
        red = _check(context)
        n = len(S(context).issues)
        self.report({"WARNING"} if red else {"INFO"}, f"{red} red, {n - red} grey" if n else "nothing to say")
        return {"FINISHED"}


class JSC_OT_issue(bpy.types.Operator):
    bl_idname = "jsc.issue"
    bl_label = "Select it"
    bl_options = {"REGISTER", "UNDO"}

    obj: StringProperty()
    fix: StringProperty()

    @classmethod
    def description(cls, context, properties):
        return f"{properties.obj}: {properties.fix}" if properties.obj else properties.fix

    def execute(self, context):
        ob = context.view_layer.objects.get(self.obj)
        if ob is None:
            return {"CANCELLED"}
        if context.mode != "OBJECT":
            bpy.ops.object.mode_set(mode="OBJECT")
        for o in context.selected_objects:
            o.select_set(False)
        ob.hide_set(False)
        ob.select_set(True)
        context.view_layer.objects.active = ob
        if context.area and context.area.type == "VIEW_3D":
            bpy.ops.view3d.view_selected()
        return {"FINISHED"}


class JSC_OT_export(bpy.types.Operator):
    bl_idname = "jsc.export"
    bl_label = "Export"
    bl_description = "Into the editor's library: a prefab ready to place (collision set), or models of My models"

    def execute(self, context):
        s = S(context)
        vis = _visual(context, core.is_drawn)          # decals too: drawn, not met
        col = _collision(context) or core.make_collision(_visual(context), s.collision_mode)
        name = bpy.path.clean_name(s.export_name).replace("_", "-") or "structure"
        try:
            if s.export_target == "PREFAB":
                path = core.export_prefab(vis, col, name, s.library, s.replace)
                self.report({"INFO"}, f"{path}: in the editor's Prefabs")
            else:
                paths = core.export_models(vis, col, name, os.path.join(s.library, "models"))
                self.report({"INFO"}, f"{len(paths)} models in My models: place them at one point, the first collision none, the others invisible")
        except FileExistsError as e:
            self.report({"ERROR"}, f"{e}: exists (tick Replace)")
            return {"CANCELLED"}
        red = _check(context)
        if red:
            self.report({"WARNING"}, f"exported, with {red} red lines in the check: see Collision and export")
        return {"FINISHED"}


# ---------------------------------------------------------------- panels
class _Panel:
    bl_space_type = "VIEW_3D"
    bl_region_type = "UI"
    bl_category = GAME.NAME if GAME else "Jak"


class JSC_PT_library(_Panel, bpy.types.Panel):
    bl_label = f"{GAME.NAME} Object Helper" if GAME else "Jak Structure Creation Helper"

    def draw(self, context):
        s = S(context)
        col = self.layout.column()
        col.prop(s, "library")
        idx = index(context)
        if core.games(idx):
            col.label(text="  ".join(f"{g}: {len(idx[g])}" for g in core.games(idx)) + " textures", icon="CHECKMARK")
            col.operator(f"{OP}.reload", icon="FILE_REFRESH")
        else:
            col.label(text=f"No {GAME.NAME if GAME else 'game'} textures in the index here", icon="ERROR")
            col.prop(s, "python")
            col.operator(f"{OP}.build_index", icon="IMPORT")
            col.operator(f"{OP}.reload", icon="FILE_REFRESH")


class JSC_PT_textures(_Panel, bpy.types.Panel):
    bl_label = "Textures of the game"
    bl_parent_id = "JSC_PT_library"

    def draw(self, context):
        s = S(context)
        lay = self.layout
        row = lay.row(align=True)
        if not GAME:
            row.prop(s, "game", text="")
        row.prop(s, "role", text="")
        lay.prop_search(s, "level", s, "levels", text="Level")
        lay.prop(s, "search", text="", icon="VIEWZOOM")
        row = lay.row(align=True)
        row.prop(s, "alpha", text="")
        row.prop(s, "use_color", text="", icon="COLOR")
        if s.use_color:
            row.prop(s, "color", text="")
        lay.template_list(JSC_UL_textures.bl_idname, "", s, "results", s, "active", rows=8)
        row = lay.row(align=True)
        row.label(text=f"{len(s.results)} textures")
        row.operator(f"{OP}.previews", icon="IMAGE_DATA")
        act = _active(context)
        e = core.entry(index(context), *act) if act else None
        if e:
            box = lay.box()
            box.label(text=f"{act[1]}  ({act[0]})", icon="TEXTURE")
            col = e.get("color") or [0, 0, 0]
            size = e.get("size") or "?"
            box.label(text=f"{' x '.join(map(str, size)) if isinstance(size, list) else size} px, {e.get('mpr') or '?'} m a repeat")
            box.label(text=f"{e.get('color_word') or ''} #{col[0]:02x}{col[1]:02x}{col[2]:02x}, {e['alpha'].lower()}")
            if e["pieces"] or e["objects"]:
                box.label(text="on: " + ", ".join((e["pieces"] + e["objects"])[:3]))
            box.label(text="in: " + ", ".join(sorted(e["levels"], key=lambda k: -e["levels"][k])[:5]))
            row = box.row(align=True)
            row.prop(s, "uv_game")
            row.prop(s, "rot90")
            col = box.column(align=True)  # one button a row: their labels whole in a narrow sidebar
            col.operator(f"{OP}.apply", icon="MATERIAL")
            col.operator(f"{OP}.decal", icon="IMAGE_PLANE")


class JSC_PT_build(_Panel, bpy.types.Panel):
    bl_label = "Build"
    bl_parent_id = "JSC_PT_library"

    def draw(self, context):
        s = S(context)
        lay = self.layout
        lay.prop_search(s, "zone", s, "levels", text="Zone")
        if s.palette:
            box = lay.box()
            for i, it in enumerate(s.palette):
                row = box.row(align=True).split(factor=0.3, align=True)
                row.label(text=it.name)
                row = row.row(align=True)
                row.label(text=it.tex or "-")
                if it.tex:
                    row.operator(f"{OP}.slot_apply", text="", icon="MATERIAL").slot = i
                row.operator(f"{OP}.slot_set", text="", icon="EYEDROPPER").slot = i
        col = lay.column(align=True)
        col.prop(s, "part_length")
        col.prop(s, "part_height")
        col.prop(s, "part_width")
        row = lay.row(align=True)
        row.prop(s, "plinth")
        row.prop(s, "steps")
        grid = lay.grid_flow(columns=3, align=True)
        for key, label, _ in PARTS:
            grid.operator(f"{OP}.part", text=label).kind = key
        # the zone's own buildings and pieces, to model next to them or from them
        box = lay.box()
        _, pattern = core.zone_pattern(s.library, s.zone, s.game) if s.zone else (None, None)
        if pattern:
            box.label(text=f"The game's pieces of {s.zone}", icon="HOME")
            box.prop(s, "building", text="")
            box.operator(f"{OP}.building", icon="HOME")
            box.prop(s, "piece", text="")
            box.operator(f"{OP}.piece", icon="ADD")
        elif s.zone:
            box.label(text=f"{s.zone}: its buildings to measure", icon="INFO")
            box.operator(f"{OP}.patterns", icon="VIEWZOOM")


class JSC_PT_uv(_Panel, bpy.types.Panel):
    bl_label = "UV"
    bl_parent_id = "JSC_PT_library"
    bl_options = {"DEFAULT_CLOSED"}

    def draw(self, context):
        s = S(context)
        col = self.layout.column(align=True)
        col.prop(s, "uv_size")
        col.prop(s, "rot90")
        col.operator(f"{OP}.cube_project", icon="MOD_UVPROJECT")
        col.operator(f"{OP}.fit_faces", icon="UV_FACESEL")
        col = self.layout.column(align=True)
        col.prop(s, "uv_jitter")
        col.prop(s, "uv_seed")
        col.operator(f"{OP}.randomize_uv", icon="RNDCURVE")


class JSC_PT_arrange(_Panel, bpy.types.Panel):
    bl_label = "Arrange"
    bl_parent_id = "JSC_PT_library"
    bl_options = {"DEFAULT_CLOSED"}

    def draw(self, context):
        s = S(context)
        lay = self.layout
        lay.operator(f"{OP}.floor", icon="TRIA_DOWN_BAR")
        col = lay.column(align=True)
        col.prop(s, "along_mode", expand=True)
        col.prop(s, "along_count" if s.along_mode == "COUNT" else "along_spacing")
        col.prop(s, "along_align", text="")
        col.operator(f"{OP}.along_curve", icon="CURVE_PATH")
        row = lay.row(align=True)
        row.prop(s, "weather_deg", text="")
        row.operator(f"{OP}.weather", icon="FORCE_TURBULENCE")


class JSC_PT_collision(_Panel, bpy.types.Panel):
    bl_label = "Collision and export"
    bl_parent_id = "JSC_PT_library"

    def draw(self, context):
        s = S(context)
        lay = self.layout
        o = context.object
        if o and o.type == "MESH":
            box = lay.box()
            box.label(text=o.name, icon="OBJECT_DATA")
            box.prop(o, f"{OP}_surface")
            if getattr(o, f"{OP}_surface") != "NONE":
                box.prop(o, f"{OP}_event")
                box.prop(o, f"{OP}_mode")
                box.prop(o, f"{OP}_flags")
        col = lay.column(align=True)
        col.prop(s, "collision_mode", text="")
        col.operator(f"{OP}.collision", icon="MOD_PHYSICS")
        if s.report:
            for part in s.report.split("  "):
                lay.label(text=part.lstrip("!"), icon="ERROR" if part.startswith("!") else "INFO")
        col = lay.column(align=True)
        col.operator(f"{OP}.check", icon="VIEWZOOM")
        for it in s.issues:
            row = col.row(align=True)
            row.alert, row.active = it.red, it.red    # red, else grey
            op = row.operator(f"{OP}.issue", text=it.what, icon="ERROR" if it.red else "INFO", emboss=False)
            op.obj, op.fix = it.obj, it.fix
        lay.prop(s, "export_name")
        lay.prop(s, "export_target", text="")
        row = lay.row(align=True)
        row.prop(s, "replace")
        row.operator(f"{OP}.export", icon="EXPORT")


def _object_props():
    """an object's collision in the game: its surface (what Jak's steps sound like, ice slides...), what
    touching it does, its mode, its flags; only what the level builder writes for this game"""
    names = {"pcmetal": "Precursor metal", "crwood": "Crate wood", "stopproj": "Stops projectiles",
             "waterbottom": "Water bottom", "deepsnow": "Deep snow", "hotcoals": "Hot coals"}
    return {
        "surface": EnumProperty(name="Surface", description="What Jak's steps sound like on it (ice slides, lava burns), "
                                "and whether it collides",
                                items=[("AUTO", "Auto (its texture)", "read from the texture's name")] +
                                      [(m.upper(), names.get(m, m.capitalize()), "") for m in games.materials()] +
                                      [("NONE", "No collision", "Jak goes through it")]),
        "event": EnumProperty(name="Event", description="What touching it does to Jak",
                              items=[(e.upper(), e.capitalize(), "") for e in games.events()]),
        "mode": EnumProperty(name="Mode", items=[("AUTO", "Auto", "ground, walls found from their slope")] +
                             [(m.upper(), m.capitalize(), {"wall": "Jak slides off it"}.get(m, "")) for m in games.modes()]),
        "flags": EnumProperty(name="Flags", options={"ENUM_FLAG"}, items=[
            ("NOEDGE", "No edge", "Jak cannot grab its edges"),
            ("NOCAMERA", "No camera", "the camera goes through it"),
            ("NOENTITY", "No entity", "creatures and pickups go through it"),
            ("NOLINEOFSIGHT", "No line of sight", "it does not hide Jak from the creatures")]),
    }


CLASSES = (JSCTexture, JSCLevel, JSCSlot, JSCIssue, JSCSettings, JSC_UL_textures, JSC_OT_reload, JSC_OT_build_index,
           JSC_OT_previews, JSC_OT_apply, JSC_OT_decal, JSC_OT_slot_apply, JSC_OT_slot_set, JSC_OT_part,
           JSC_OT_cube_project, JSC_OT_fit_faces, JSC_OT_randomize_uv, JSC_OT_floor, JSC_OT_along_curve, JSC_OT_weather,
           JSC_OT_patterns, JSC_OT_building, JSC_OT_piece, JSC_OT_collision, JSC_OT_check, JSC_OT_issue, JSC_OT_export,
           JSC_PT_library, JSC_PT_textures, JSC_PT_uv, JSC_PT_build, JSC_PT_arrange, JSC_PT_collision)


# each add-on its own names: Jak II's and Jak 3's installed side by side never clash
for _c in CLASSES:
    if issubclass(_c, bpy.types.Operator):
        _c.bl_idname = f"{OP}.{_c.bl_idname.split('.')[1]}"
    elif issubclass(_c, (bpy.types.Panel, bpy.types.UIList)):
        _c.bl_idname = PFX + _c.__name__[3:]
        if getattr(_c, "bl_parent_id", ""):
            _c.bl_parent_id = PFX + _c.bl_parent_id[3:]
    else:
        _c.__name__ = PFX + _c.__name__[3:]


def register():
    for c in CLASSES:
        bpy.utils.register_class(c)
    setattr(bpy.types.Scene, OP, PointerProperty(type=JSCSettings))
    for key, prop in _object_props().items():
        setattr(bpy.types.Object, f"{OP}_{key}", prop)
    _PREVIEWS["main"] = bpy.utils.previews.new()
    bpy.app.timers.register(_first_library, first_interval=0.5)


def _first_library():
    for sc in bpy.data.scenes:
        s = getattr(sc, OP, None)
        if s is not None and not s.library:
            s.library = core.editor_library()
    return None


def unregister():
    for p in _PREVIEWS.values():
        bpy.utils.previews.remove(p)
    _PREVIEWS.clear()
    for key in _object_props():
        delattr(bpy.types.Object, f"{OP}_{key}")
    delattr(bpy.types.Scene, OP)
    for c in reversed(CLASSES):
        bpy.utils.unregister_class(c)
