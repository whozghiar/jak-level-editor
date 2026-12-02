"""Build the three Blender add-ons, one per game, from the one shared package
tools/blender/jak_structure_creation_helper/: each its own extension (id, name, manifest) and a
_game.py naming its game (games/<game>.py: its surfaces, events, scale, textures).

  python tools/blender/build_addons.py                 # target/blender-addons/jak1_object_helper-<version>.zip, jak2_..., jak3_...
  python tools/blender/build_addons.py --validate      # then `blender --command extension validate` each
  python tools/blender/build_addons.py --selftest      # the profiles against ../jak-project's pat-h.gc, the build
  python tools/blender/build_addons.py --measure       # the profiles' MPR and surface words against library/textures-index.json
  python tools/blender/build_addons.py --test          # the three zips installed side by side in a throwaway Blender,
                                                       # each game end to end, headless (about 30 s; --games, --keep)

Install a zip in Blender: Edit > Preferences > Get Extensions, the arrow at the top right, Install from Disk."""
import argparse, glob, importlib.util, os, re, shutil, subprocess, sys, zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "jak_structure_creation_helper")
REPO = os.path.dirname(os.path.dirname(HERE))
VERSION = "1.0.0"
GAMES = ("jak1", "jak2", "jak3")

MANIFEST = '''schema_version = "1.0.0"

id = "{game}_object_helper"
version = "{version}"
name = "{name} Object Helper"
tagline = "Objects and collision for Jak Level Editor in {name}'s textures"
maintainer = "Jak Level Editor contributors"
type = "add-on"
website = "https://github.com/whozghiar/jak-level-editor"
tags = ["Modeling", "Material", "Import-Export"]

blender_version_min = "4.2.0"

license = ["SPDX:ISC"]

[permissions]
files = "Read the extracted levels, write models and prefabs"
'''


def profile(game):
    """games/<game>.py, without Blender"""
    spec = importlib.util.spec_from_file_location(f"jsc_{game}", os.path.join(SRC, "games", f"{game}.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def sources():
    """(path, name in the zip) of the shared package's files"""
    for path in sorted(glob.glob(os.path.join(SRC, "**", "*.py"), recursive=True)):
        yield path, os.path.relpath(path, SRC).replace(os.sep, "/")


def build(out_dir):
    os.makedirs(out_dir, exist_ok=True)
    out = []
    for game in GAMES:
        zpath = os.path.join(out_dir, f"{game}_object_helper-{VERSION}.zip")
        with zipfile.ZipFile(zpath, "w", zipfile.ZIP_DEFLATED) as z:
            for path, name in sources():
                z.write(path, name)
            z.writestr("_game.py", f'GAME = "{game}"   # written by tools/blender/build_addons.py\n')
            z.writestr("blender_manifest.toml", MANIFEST.format(game=game, version=VERSION, name=profile(game).NAME))
        out.append(zpath)
        print(zpath)
    return out


def find_blender():
    """blender on PATH, else the newest under Program Files"""
    found = shutil.which("blender")
    if found:
        return found
    paths = glob.glob(os.path.join(os.environ.get("ProgramFiles", r"C:\Program Files"), "Blender Foundation", "*", "blender.exe"))
    return max(paths, key=lambda p: [int(x) if x.isdigit() else 0 for x in os.path.basename(os.path.dirname(p)).split()[-1].split(".")],
               default=None)


def validate(zips):
    blender = find_blender()
    if not blender:
        print("no Blender found: not validated")
        return True
    ok = True
    for z in zips:
        r = subprocess.run([blender, "--factory-startup", "--command", "extension", "validate", z], capture_output=True, text=True)
        print(os.path.basename(z), "valid" if r.returncode == 0 else "INVALID", (r.stdout + r.stderr).strip()[-300:])
        ok &= r.returncode == 0
    return ok


def games_package():
    """games/ (the profiles) as a package, without Blender"""
    d = os.path.join(SRC, "games")
    spec = importlib.util.spec_from_file_location("games", os.path.join(d, "__init__.py"), submodule_search_locations=[d])
    games = importlib.util.module_from_spec(spec)
    sys.modules["games"] = games
    spec.loader.exec_module(games)
    return games


def measure(library):
    """what the profiles' MPR and SURFACE_WORDS rest on, printed from the library's textures-index.json"""
    import json
    with open(os.path.join(library, "textures-index.json"), encoding="utf-8") as f:
        index = json.load(f)
    for g, (mpr, caught, rest) in sorted(games_package().measure(index).items()):
        p = profile(g)
        print(f"{g}: {len(index[g])} textures; MPR measured {mpr}, profile {p.MPR}; "
              + ", ".join(f"{s} {k}" for s, k in sorted(caught.items(), key=lambda x: -x[1])) + f", default ({p.DEFAULT_SURFACE}) {rest}")


def selftest(goal_src):
    """the profiles (against the games' pat-h.gc when an OpenGOAL checkout is found), then the build"""
    import tempfile
    games_package().selftest(goal_src if goal_src and os.path.isdir(goal_src) else None)
    with tempfile.TemporaryDirectory() as d:
        zips = build(d)
        for game, z in zip(GAMES, zips):
            names = zipfile.ZipFile(z).namelist()
            assert {"__init__.py", "core.py", "patterns.py", "games/__init__.py", f"games/{game}.py", "_game.py",
                    "blender_manifest.toml"} <= set(names), names
            assert not any("__pycache__" in n for n in names)
            text = zipfile.ZipFile(z).read("blender_manifest.toml").decode()
            assert f'id = "{game}_object_helper"' in text and profile(game).NAME in text
            assert zipfile.ZipFile(z).read("_game.py").decode().startswith(f'GAME = "{game}"')
    print("build_addons selftest ok")


ZONES = {"jak1": "village1", "jak2": "ctyslumc", "jak3": "ctysluma"}   # the --test's zone of each game


def test(library, games, keep=None):
    """the three add-ons built and installed side by side into a throwaway Blender user folder (yours is untouched),
    then, headless, for each of `games`: a texture of its own applied to a deck, Cube project, a post set on it,
    railings copied along a curve, the collision made, the prefab checked and exported into a temporary library, the
    prefab read back (texture names, og_decor as the editor reads it, pivot, collision nodes); `keep`: a folder the
    exported prefabs are copied into"""
    import tempfile
    blender = find_blender()
    assert blender, "no Blender found"
    scratch = tempfile.mkdtemp(prefix="jsc-test-")
    try:
        env = dict(os.environ, BLENDER_USER_RESOURCES=os.path.join(scratch, "user"))
        for z in build(os.path.join(scratch, "zips")):
            subprocess.run([blender, "--factory-startup", "--command", "extension", "install-file", "-r", "user_default", z], env=env,
                           check=True, capture_output=True)
        r = subprocess.run([blender, "-b", "--factory-startup", "--python-exit-code", "1", "--python", os.path.abspath(__file__), "--",
                            "--inside", scratch, "--library", library, "--games", ",".join(games)], env=env,
                           capture_output=True, text=True, encoding="utf-8", errors="replace")
        lines = (r.stdout + r.stderr).splitlines()
        # the glTF exporter's chatter left out, unless it failed
        print("\n".join(lines[-60:] if r.returncode else [ln for ln in lines if re.match(r"(jak\d: |inside ok|selftest ok)", ln)]))
        if keep and r.returncode == 0:
            os.makedirs(keep, exist_ok=True)
            for f in glob.glob(os.path.join(scratch, "library", "prefabricated", "*.glb")):
                shutil.copy(f, keep)
                print("kept", os.path.join(keep, os.path.basename(f)))
        print("addon test", "ok" if r.returncode == 0 else "FAILED")
        return r.returncode == 0
    finally:
        shutil.rmtree(scratch, ignore_errors=True)


def inside(scratch, library, games):
    """run by Blender for `test`: the three add-ons enabled side by side, then each game's scenario"""
    import addon_utils, bmesh, bpy, importlib, itertools, re
    from mathutils import Matrix, Quaternion, Vector
    rs = open(os.path.join(REPO, "crates", "core", "src", "io", "decor_behaviors.rs"), encoding="utf-8").read()
    rust = lambda start: re.findall(r'"(\w+)"', rs[rs.index(start):].split("}")[0].split("];")[0])
    MATS, EVENTS = rust("pub const COLLISION_MATERIALS"), rust("pub const COLLISION_EVENTS")
    MODES = ["auto"] + rust("pub fn builder_mode")
    assert len(MATS) == 23 and len(EVENTS) == 7 and MODES == ["auto", "ground", "wall", "obstacle"], (MATS, EVENTS, MODES)
    mods = {}
    for g in GAMES:
        addon_utils.enable(f"bl_ext.user_default.{g}_object_helper", default_set=True)
        mods[g] = importlib.import_module(f"bl_ext.user_default.{g}_object_helper")
    # side by side: each its own operators, settings, sidebar tab, index of its game only
    assert len({m.OP for m in mods.values()}) == 3
    for g, m in mods.items():
        assert hasattr(bpy.types.Scene, m.OP) and hasattr(bpy.types, f"{m.OP.upper()}_PT_library"), g
        getattr(getattr(bpy.ops, m.OP), "export").get_rna_type()
        assert m.JSC_PT_library.bl_category == m.GAME.NAME and m.games.GAME == g, g
    mods["jak3"].core.selftest()   # the collision, UV, arrange and check tools on boxes

    def box(name, size, at):
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation(at) @ Matrix.Diagonal((*size, 1)))
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me)
        bm.free()
        ob = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(ob)
        return ob

    def select(objs, active=None):
        for o in bpy.context.scene.objects:
            o.select_set(o in objs)
        bpy.context.view_layer.objects.active = active or (objs[0] if objs else None)

    def bounds(objs):
        bpy.context.view_layer.update()
        pts = [o.matrix_world @ Vector(c) for o in objs for c in o.bound_box]
        return Vector([min(p[i] for p in pts) for i in range(3)]), Vector([max(p[i] for p in pts) for i in range(3)])

    for g in games:
        m = mods[g]
        core, prof = m.core, m.GAME
        cache = os.path.join(scratch, "cache")
        core.cache_dir = lambda library_, game: os.makedirs(os.path.join(cache, game), exist_ok=True) or os.path.join(cache, game)
        for o in list(bpy.data.objects):
            bpy.data.objects.remove(o)
        for c in list(bpy.data.collections):
            bpy.data.collections.remove(c)
        S, op = getattr(bpy.context.scene, m.OP), getattr(bpy.ops, m.OP)
        S.library = library
        idx = core.load_index(library)
        assert idx.get(g), f"{g}: not in {library}/textures-index.json: Build the index"
        assert list(core.games(idx)) == [g]
        zone = ZONES[g]
        # the zone's buildings: measured here (not into the library) when its game's prefabs are there unmeasured
        measured = ""
        if not core.load_patterns(library).get(g, {}).get(zone) and                 glob.glob(os.path.join(library, "prefabricated", "game", g, zone, "*.glb")):
            path = os.path.join(scratch, f"patterns-{g}.json")
            m.patterns.build(library, (g,), path)
            core.patterns_path, measured = (lambda library_, p=path: p), " (measured by the test)"
        # a texture of the game: the zone's stone first, one with its own repeat, laid repeated (not once on a face)
        tex = None
        for _, name in core.query(idx, g, zone, "stone", None, "OPAQUE", n=60):
            if idx[g][name].get("mpr") and not core.texture_rule(library, g, name).get("fit"):
                try:
                    core.image_file(library, idx, g, name)
                    tex = name
                    break
                except KeyError:
                    pass
        assert tex, f"{g}: no stone texture of {zone} to try"
        S.search = tex
        S.active = next(i for i, r in enumerate(S.results) if r.name == tex)
        # applied to a deck 8 x 10 m, 1 m high, then stretched to 10 m and Cube projected
        deck = box("deck", (8, 10, 1), (0, 0, 0.5))
        select([deck])
        assert op.apply() == {"FINISHED"}
        mat = deck.data.materials[0]
        assert mat["jle_tex"] == tex and mat["jle_game"] == g and core._image(mat).name == prof.IMAGE_PREFIX + tex
        mpr = mat["jle_mpr"]
        deck.scale.x = 1.25
        bpy.context.view_layer.update()
        assert max(core.repeat_on(deck, 0)) / mpr > 1.1
        assert op.cube_project() == {"FINISHED"}
        assert all(abs(r / mpr - 1) < 0.01 for r in core.repeat_on(deck, 0)), (core.repeat_on(deck, 0), mpr)
        # the zone: its palette (the game's textures), its pieces when its buildings are measured
        S.zone = zone
        palette = [(it.name, it.game, it.tex) for it in S.palette]
        assert palette and all(t == "" or gg == g for _, gg, t in palette), palette
        _, pattern = core.zone_pattern(library, zone)
        # a post, 3 m, set to the floor: onto the deck
        S.part_height, S.part_length = 3.0, 2.0
        bpy.context.scene.cursor.location = (3, 3, 6)
        assert op.part(kind="POST") == {"FINISHED"}
        posts = list(bpy.context.selected_objects)
        lo, hi = bounds(posts)
        for o in posts:
            o.location += Vector((3 - (lo.x + hi.x) / 2, 3 - (lo.y + hi.y) / 2, 0))   # a piece of the game: its middle there
        if not posts[0].get("jsc_role"):
            assert abs(posts[0].dimensions.x - prof.PARTS["POST"]) < 1e-3, posts[0].dimensions
        select(posts)
        assert op.floor() == {"FINISHED"}
        assert abs(bounds(posts)[0].z - 1.0) < 1e-3, bounds(posts)
        # a railing, 2 m long, copied along a curve on the deck's front edge: three
        bpy.context.scene.cursor.location = (0, 0, 10)
        assert op.part(kind="RAILING") == {"FINISHED"}
        rails = list(bpy.context.selected_objects)
        if not rails[0].get("jsc_role"):
            assert abs(bounds(rails)[1].z - 10 - prof.PARTS["RAILING"]) < 1e-3
        cu = bpy.data.curves.new("edge", "CURVE")
        sp = cu.splines.new("POLY")
        sp.points.add(1)
        sp.points[0].co, sp.points[1].co = (-4, -4.5, 1, 1), (4, -4.5, 1, 1)
        curve = bpy.data.objects.new("edge", cu)
        bpy.context.scene.collection.objects.link(curve)
        select(rails + [curve], active=curve)
        S.along_mode, S.along_count, S.along_align = "COUNT", 3, "TURN"
        assert op.along_curve() == {"FINISHED"}
        copies = list(bpy.context.selected_objects)
        assert len(copies) == 3 * len(rails) and abs(bounds(copies)[0].z - 1.0) < 1e-3, bounds(copies)
        # the collision, then the check: nothing red; a post moved: red; the collision again: nothing red
        select([])
        assert op.collision() == {"FINISHED"}
        labels = [c["jsc_label"] for c in m._collision(bpy.context)]
        assert labels and all(c["jsc_collision"] in MATS for c in m._collision(bpy.context)), labels
        grey = ("no collision made yet", "under 0.25 m", "faces of over 4 sides", "a plain colour", "a repeat every",
                "triangles drawn")
        op.check()
        rows = [(it.red, it.obj, it.what) for it in S.issues]
        assert not any(r for r, _, _ in rows) and all(any(k in w for k in grey) for _, _, w in rows), rows
        posts[0].location.x += 0.5
        op.check()
        red = [(it.obj, it.what) for it in S.issues if it.red]
        assert red == [(posts[0].name, "moved or changed since its collision")], red
        op.collision()
        assert not any(it.red for it in S.issues)
        # the export, into a temporary library
        name = f"jle-addon-test-{g}"
        S.export_name, S.export_target, S.replace = name, "PREFAB", True
        S.library = os.path.join(scratch, "library")
        select([])
        assert op.export() == {"FINISHED"}
        S.library = library
        if pattern:   # one of the zone's buildings and one of its pieces, as the game made them, in its textures
            S.building = pattern["buildings"][0]["file"]
            S.piece = m._piece_items(S, bpy.context)[0][0]
            for o in [op.building(), op.piece()]:
                got = list(bpy.context.selected_objects)
                assert o == {"FINISHED"} and got and all(x.get("jsc_role") for x in got), (o, got)
                names = {core._image(mt).name for x in got for mt in x.data.materials if mt and core._image(mt)}
                assert names and all(n.startswith(prof.IMAGE_PREFIX) if prof.IMAGE_PREFIX else not re.match(r"jak[12]-", n)
                                     for n in names), names
        j, _ = core._read_glb(os.path.join(scratch, "library", "prefabricated", f"{name}.glb"))
        # its textures named as the editor names the game's
        images = [im.get("name", "") for im in j.get("images", []) if im.get("name") != "jle-collision"]
        assert prof.IMAGE_PREFIX + tex in images, images
        assert all(n.startswith(prof.IMAGE_PREFIX) for n in images) if prof.IMAGE_PREFIX else \
            not any(re.match(r"jak[12]-", n) for n in images), images
        # og_decor: the collision models met, not drawn, with surfaces and events the editor reads; the rest drawn
        nodes = j["nodes"]
        decor = lambda n: (n.get("extras") or {}).get("og_decor", {}).get("collision", {})
        coll = [i for i, n in enumerate(nodes) if "-collision-" in (n.get("extras") or {}).get("og_model", "")]
        vis = [i for i, n in enumerate(nodes) if "mesh" in n and i not in coll]
        assert coll and vis
        for i in coll:
            c = decor(nodes[i])
            assert c["kind"] == "invisible" and c["material"] in MATS and c["event"] in EVENTS and c["mode"] in MODES, c
        assert all(decor(nodes[i]).get("kind") == "none" for i in vis)
        # the pivot at the bottom middle of what is drawn (glTF: Y up)
        parent = {c: i for i, n in enumerate(nodes) for c in n.get("children", [])}

        def world(i):
            n = nodes[i]
            if "matrix" in n:
                mm = Matrix([n["matrix"][k:k + 4] for k in range(0, 16, 4)]).transposed()
            else:
                x, y, z, w = n.get("rotation", (0, 0, 0, 1))
                mm = Matrix.Translation(n.get("translation", (0, 0, 0))) @ Quaternion((w, x, y, z)).to_matrix().to_4x4() \
                    @ Matrix.Diagonal((*n.get("scale", (1, 1, 1)), 1))
            return world(parent[i]) @ mm if i in parent else mm
        pts = []
        for i in vis:
            for p in j["meshes"][nodes[i]["mesh"]]["primitives"]:
                a = j["accessors"][p["attributes"]["POSITION"]]
                pts += [world(i) @ Vector(c) for c in itertools.product(*zip(a["min"], a["max"]))]
        lo = Vector([min(p[k] for p in pts) for k in range(3)])
        hi = Vector([max(p[k] for p in pts) for k in range(3)])
        assert abs(lo.y) < 1e-3 and abs(lo.x + hi.x) < 2e-3 and abs(lo.z + hi.z) < 2e-3, (lo, hi)
        print(f"{g}: {tex} on the deck ({mpr:g} m a repeat), zone {zone}: "
              f"{'its buildings measured' + measured if pattern else 'no buildings measured: the parts of the add-on'}; palette "
              + ", ".join(f"{n} {t or '-'}" for n, _, t in palette) + f"; collision {labels}; "
              f"check {[w for _, _, w in rows] or 'nothing'}; {name}.glb: {len(images)} textures, {len(coll)} collision "
              f"models, {lo.y:.3f}..{hi.y:.2f} m high")
    print("inside ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out", default=os.path.join(REPO, "target", "blender-addons"))
    ap.add_argument("--validate", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--measure", action="store_true")
    ap.add_argument("--test", action="store_true")
    ap.add_argument("--games", default=",".join(GAMES), help="the games --test tries (jak1,jak2,jak3)")
    ap.add_argument("--keep", help="--test: a folder the prefabs it exported are copied into")
    ap.add_argument("--inside", help=argparse.SUPPRESS)   # run by Blender itself (--test)
    ap.add_argument("--library", default=os.path.join(REPO, "library"), help="the editor's library (--measure, --test)")
    ap.add_argument("--goal-src", default=os.path.join(os.path.dirname(REPO), "jak-project", "goal_src"),
                    help="an OpenGOAL checkout's goal_src: the profiles checked against its pat-h.gc")
    a = ap.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else None)
    if a.inside:
        return inside(a.inside, a.library, a.games.split(","))
    if a.test:
        sys.exit(0 if test(a.library, a.games.split(","), a.keep) else 1)
    if a.selftest:
        return selftest(a.goal_src)
    if a.measure:
        return measure(a.library)
    zips = build(a.out)
    if a.validate and not validate(zips):
        sys.exit(1)


if __name__ == "__main__":
    main()
