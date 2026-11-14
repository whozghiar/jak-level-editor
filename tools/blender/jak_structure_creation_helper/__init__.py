"""Jak Structure Creation Helper: build structures for Jak Level Editor in Blender with the game's own
textures. The sidebar's Jak tab (N): the game's textures filtered by game, level, role, name, alpha
and color, applied at the game's scale; a zone's palette (the texture the game gives each kind of
part there); parts at the game's sizes; collision on every part; the export as a prefab of the
editor's library, ready to place, or as models of "My models"."""
import math, os, random, subprocess, sys

import bpy
import bpy.utils.previews
import bmesh
from bpy.props import (BoolProperty, CollectionProperty, EnumProperty, FloatProperty, FloatVectorProperty,
                       IntProperty, PointerProperty, StringProperty)
from mathutils import Euler, Matrix, Vector

from . import core, patterns

_PREVIEWS = {}
_ENUMS = {}


def S(context):
    return context.scene.jsc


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


def _game_items(self, context):
    items = [("ALL", "All games", "")] + [(g, {"jak2": "Jak II", "jak3": "Jak 3"}.get(g, g), "") for g in sorted(core.games(index(context)))]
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
            layout.label(text={"jak2": "II", "jak3": "3"}.get(item.game, item.game))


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
    bl_description = "tools/game_textures.py --build: every texture of the extracted levels (a few minutes)"

    def execute(self, context):
        s = S(context)
        script = os.path.join(os.path.dirname(os.path.normpath(s.library)), "tools", "game_textures.py")
        if not os.path.isfile(script):
            self.report({"ERROR"}, f"no {script}: run tools/game_textures.py --build from the editor's repository")
            return {"CANCELLED"}
        r = subprocess.run([s.python, "-I", script, "--build", "--library", s.library], capture_output=True, text=True)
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


def _assign(context, obj, mat, faces_only=False):
    """`mat` on `obj`: on its selected faces in edit mode, else on all; mapped at the game's scale"""
    s = S(context)
    me = obj.data
    if mat.name not in [m.name for m in me.materials if m]:
        me.materials.append(mat)
    mi = [m.name if m else "" for m in me.materials].index(mat.name)
    mpr = float(mat.get("jle_mpr", 4.0))
    if obj.mode == "EDIT":
        bm = bmesh.from_edit_mesh(me)
        faces = [f for f in bm.faces if f.select]
        for f in faces:
            f.material_index = mi
        if s.uv_game and not mat.get("jle_decal"):
            core.box_uv(bm, faces, mpr, scale=obj.scale, rot90=s.rot90)
        bmesh.update_edit_mesh(me)
    else:
        bm = bmesh.new()
        bm.from_mesh(me)
        bm.normal_update()
        for f in bm.faces:
            f.material_index = mi
        if s.uv_game and not mat.get("jle_decal"):
            core.box_uv(bm, bm.faces, mpr, scale=obj.scale, rot90=s.rot90)
        bm.to_mesh(me)
        bm.free()
        me.update()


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
        ob.jsc_surface = "NONE"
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
        return bpy.ops.jsc.apply(game=it.game, tex=it.tex)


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


PARTS = [("WALL", "Wall", "a wall of the zone's plaster on a stone base, as long and high as set"),
         ("SLAB", "Floor slab", "a slab of the zone's floor, 0.4 m thick, Length by Width/Depth"),
         ("POST", "Post", "a post as high as set, wider at its foot, as the slums'"),
         ("BEAM", "Beam", "a beam as long as set"),
         ("STAIRS", "Stairs", "steps Jak climbs: 0.6 m high, 0.95 m deep, 3 m wide"),
         ("RAILING", "Railing", "a rail on balusters, 2 m high, as long as set"),
         ("DOOR", "Door", "the game's door: 4.5 x 7.5 m in a thick frame"),
         ("WINDOW", "Window", "the game's window: 3.8 x 5 m of the window texture behind an H-shaped frame"),
         ("JAK", "Jak's size", "a cylinder of Jak's size to judge the scale, never exported: radius 0.7 m, 1.6 m")]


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
                z = (i + 1) * 0.6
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
        elif me.materials:
            core.game_uv(ob, rot90=k in ("POST",))
        for o in context.selected_objects:
            o.select_set(False)
        ob.select_set(True)
        context.view_layer.objects.active = ob
        return {"FINISHED"}


class JSC_OT_game_uv(bpy.types.Operator):
    bl_idname = "jsc.game_uv"
    bl_label = "Game scale UV"
    bl_description = "Map the selected objects again at the scale of their textures (after scaling or editing them)"
    bl_options = {"REGISTER", "UNDO"}

    def execute(self, context):
        for o in context.selected_objects:
            if o.type == "MESH" and o.data.materials:
                core.game_uv(o, rot90=S(context).rot90)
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
        S(context).report = "  ".join(("!" if a > 460 else "") + f"{n[14:]}: {t} triangles, ~{a:.0f} near Jak"
                                      for n, t, a in rows)
        if any(a > 460 for _, _, a in rows):
            self.report({"WARNING"}, "over 460 triangles around Jak: use boxes, or join small parts")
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
        return {"FINISHED"}


# ---------------------------------------------------------------- panels
class _Panel:
    bl_space_type = "VIEW_3D"
    bl_region_type = "UI"
    bl_category = "Jak"


class JSC_PT_library(_Panel, bpy.types.Panel):
    bl_label = "Jak Structure Creation Helper"

    def draw(self, context):
        s = S(context)
        col = self.layout.column()
        col.prop(s, "library")
        idx = index(context)
        if idx:
            col.label(text="  ".join(f"{g}: {len(idx[g])}" for g in core.games(idx)) + " textures", icon="CHECKMARK")
            col.operator("jsc.reload", icon="FILE_REFRESH")
        else:
            col.label(text="No index of the game's textures here", icon="ERROR")
            col.prop(s, "python")
            col.operator("jsc.build_index", icon="IMPORT")
            col.operator("jsc.reload", icon="FILE_REFRESH")


class JSC_PT_textures(_Panel, bpy.types.Panel):
    bl_label = "Textures of the game"
    bl_parent_id = "JSC_PT_library"

    def draw(self, context):
        s = S(context)
        lay = self.layout
        row = lay.row(align=True)
        row.prop(s, "game", text="")
        row.prop(s, "role", text="")
        lay.prop_search(s, "level", s, "levels", text="Level")
        lay.prop(s, "search", text="", icon="VIEWZOOM")
        row = lay.row(align=True)
        row.prop(s, "alpha", text="")
        row.prop(s, "use_color", text="", icon="COLOR")
        if s.use_color:
            row.prop(s, "color", text="")
        lay.template_list("JSC_UL_textures", "", s, "results", s, "active", rows=8)
        row = lay.row(align=True)
        row.label(text=f"{len(s.results)} textures")
        row.operator("jsc.previews", icon="IMAGE_DATA")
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
            col.operator("jsc.apply", icon="MATERIAL")
            col.operator("jsc.decal", icon="IMAGE_PLANE")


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
                    row.operator("jsc.slot_apply", text="", icon="MATERIAL").slot = i
                row.operator("jsc.slot_set", text="", icon="EYEDROPPER").slot = i
        col = lay.column(align=True)
        col.prop(s, "part_length")
        col.prop(s, "part_height")
        col.prop(s, "part_width")
        row = lay.row(align=True)
        row.prop(s, "plinth")
        row.prop(s, "steps")
        grid = lay.grid_flow(columns=3, align=True)
        for key, label, _ in PARTS:
            grid.operator("jsc.part", text=label).kind = key
        lay.operator("jsc.game_uv", icon="UV")
        row = lay.row(align=True)
        row.prop(s, "weather_deg", text="")
        row.operator("jsc.weather", icon="FORCE_TURBULENCE")
        # the zone's own buildings and pieces, to model next to them or from them
        box = lay.box()
        _, pattern = core.zone_pattern(s.library, s.zone, s.game) if s.zone else (None, None)
        if pattern:
            box.label(text=f"The game's pieces of {s.zone}", icon="HOME")
            box.prop(s, "building", text="")
            box.operator("jsc.building", icon="HOME")
            box.prop(s, "piece", text="")
            box.operator("jsc.piece", icon="ADD")
        elif s.zone:
            box.label(text=f"{s.zone}: its buildings are not measured", icon="INFO")
            box.operator("jsc.patterns", icon="VIEWZOOM")


class JSC_PT_collision(_Panel, bpy.types.Panel):
    bl_label = "Collision and export"
    bl_parent_id = "JSC_PT_library"

    def draw(self, context):
        s = S(context)
        lay = self.layout
        if context.object and context.object.type == "MESH":
            lay.prop(context.object, "jsc_surface", text=f"{context.object.name}")
        col = lay.column(align=True)
        col.prop(s, "collision_mode", text="")
        col.operator("jsc.collision", icon="MOD_PHYSICS")
        if s.report:
            for part in s.report.split("  "):
                lay.label(text=part.lstrip("!"), icon="ERROR" if part.startswith("!") else "INFO")
        lay.prop(s, "export_name")
        lay.prop(s, "export_target", text="")
        row = lay.row(align=True)
        row.prop(s, "replace")
        row.operator("jsc.export", icon="EXPORT")


CLASSES = (JSCTexture, JSCLevel, JSCSlot, JSCSettings, JSC_UL_textures, JSC_OT_reload, JSC_OT_build_index, JSC_OT_previews,
           JSC_OT_apply, JSC_OT_decal, JSC_OT_slot_apply, JSC_OT_slot_set, JSC_OT_part, JSC_OT_game_uv, JSC_OT_weather,
           JSC_OT_patterns, JSC_OT_building, JSC_OT_piece,
           JSC_OT_collision, JSC_OT_export, JSC_PT_library, JSC_PT_textures, JSC_PT_build, JSC_PT_collision)


def register():
    for c in CLASSES:
        bpy.utils.register_class(c)
    bpy.types.Scene.jsc = PointerProperty(type=JSCSettings)
    bpy.types.Object.jsc_surface = EnumProperty(
        name="Surface", description="What Jak's steps sound like on it, and whether it collides",
        items=[("AUTO", "Auto (its texture)", ""), ("STONE", "Stone", ""), ("WOOD", "Wood", ""), ("METAL", "Metal", ""),
               ("NONE", "No collision", "")])
    _PREVIEWS["main"] = bpy.utils.previews.new()
    bpy.app.timers.register(_first_library, first_interval=0.5)


def _first_library():
    for sc in bpy.data.scenes:
        if hasattr(sc, "jsc") and not sc.jsc.library:
            sc.jsc.library = core.editor_library()
    return None


def unregister():
    for p in _PREVIEWS.values():
        bpy.utils.previews.remove(p)
    _PREVIEWS.clear()
    del bpy.types.Object.jsc_surface
    del bpy.types.Scene.jsc
    for c in reversed(CLASSES):
        bpy.utils.unregister_class(c)
