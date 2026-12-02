"""The game an add-on is built for (tools/blender/build_addons.py writes _game.py into each package),
and what the editor and the level builder can write of its collision surfaces.

The level builder takes every surface in Jak 1's layout and converts it to Jak II's or Jak 3's
(jak-project goalc/build_level/common/gltf_mesh_extract.cpp, collide/common/collide_common.h jak2_pat,
jak3_pat), and the editor keeps only those names in og_decor (crates/core/src/io/decor_behaviors.rs
COLLISION_MATERIALS, COLLISION_EVENTS, builder_mode): a game's other surfaces and events cannot be set."""
from . import jak1, jak2, jak3

PROFILES = {p.GAME: p for p in (jak1, jak2, jak3)}
BUILDER_MATERIALS, BUILDER_EVENTS, BUILDER_MODES = jak1.MATERIALS, jak1.EVENTS, jak1.MODES

try:
    from .._game import GAME
except ImportError:   # the source folder (tools/blender_kit.py, tools/capture_blender.py): every game
    GAME = None
ACTIVE = PROFILES.get(GAME)
OP = ACTIVE.OP if ACTIVE else "jsc"     # operators' and properties' prefix: two add-ons side by side never clash


def materials(game=None):
    """the surfaces of `game` (else the active one's, else Jak 1's layout) the editor can write"""
    p = PROFILES.get(game) or ACTIVE or jak1
    return [m for m in p.MATERIALS if m in BUILDER_MATERIALS]


def events(game=None):
    p = PROFILES.get(game) or ACTIVE or jak1
    return [e for e in p.EVENTS if e in BUILDER_EVENTS]


def modes(game=None):
    p = PROFILES.get(game) or ACTIVE or jak1
    return [m for m in p.MODES if m in BUILDER_MODES]


def repeat(game=None):
    """meters one repeat of a texture of `game` covers when the game's own is unknown (its walls')"""
    return (PROFILES.get(game) or ACTIVE or jak3).MPR


def surface_of(name, game=None):
    """the surface a texture's name says, by the game's words (Jak II's when no game is given)"""
    p = PROFILES.get(game) or ACTIVE or jak2
    t = (name or "").lower()
    for surface, words in p.SURFACE_WORDS:
        if any(w in t for w in words):
            return surface
    return p.DEFAULT_SURFACE


def measure(index):
    """what the profiles' guesses rest on, from the library's textures-index.json: {game: (MPR measured: the
    median repeat of the game's textures named *wall*, not blended; {surface: textures its words catch},
    textures left to the default)}"""
    out = {}
    for g, tex in index.items():
        if g not in PROFILES:
            continue
        walls = sorted(e["mpr"] for n, e in tex.items() if "wall" in n.lower() and e.get("mpr") and e["alpha"] != "BLEND")
        caught = {}
        for n in tex:
            t = n.lower()
            s = next((s for s, words in PROFILES[g].SURFACE_WORDS if any(w in t for w in words)), None)
            caught[s] = caught.get(s, 0) + 1
        mpr = (walls[len(walls) // 2] + walls[(len(walls) - 1) // 2]) / 2 if walls else None
        out[g] = (mpr, {s: k for s, k in caught.items() if s}, caught.get(None, 0))
    return out


def selftest(pat_h_root=None):
    """each profile: its lists non-empty, the editor's surfaces among them; with `pat_h_root` (an
    OpenGOAL checkout's goal_src), its surfaces, modes and events exactly pat-h.gc's, in order"""
    import os, re
    for g, p in PROFILES.items():
        assert p.MATERIALS and p.EVENTS and p.MODES and p.JUMP and p.SURFACE_WORDS and 0.2 < p.STEP < 0.39, g
        assert 2.0 <= p.MPR <= 8.0 and repeat(g) == p.MPR, g
        assert set(p.PARTS) == {"DOOR", "WINDOW", "POST", "RAILING"} and 1.5 <= p.PARTS["RAILING"] <= 3.0, g
        assert set(BUILDER_MATERIALS) <= set(p.MATERIALS) and set(BUILDER_EVENTS) <= set(p.EVENTS), g
        assert all(s in p.MATERIALS for s, _ in p.SURFACE_WORDS) and p.DEFAULT_SURFACE in p.MATERIALS, g
        assert "stone" in materials(g) and "unknown" not in materials(g) and events(g)[0] == "none", g
        if pat_h_root:
            src = open(os.path.join(pat_h_root, g, "engine", "collide", "pat-h.gc"), encoding="utf-8").read()
            for enum, mine in (("pat-material", p.MATERIALS), ("pat-mode", p.MODES), ("pat-event", p.EVENTS)):
                names = []
                for ln in src[src.index(f"(defenum {enum}\n"):].splitlines()[2:]:   # after its :type line
                    m = re.match(r"\s*\(([\w-]+)", ln)
                    if not m:
                        break
                    names.append(m.group(1))
                assert tuple(names) == mine, (g, enum, names)
    assert surface_of("snow-icewall", "jak1") == "ice" and surface_of("bch-beachgrass", "jak1") == "grass"
    assert surface_of("city-slumwall-06", "jak2") == "stone" and surface_of("city-dirtywood", "jak3") == "wood"
    # "can" no longer: canals, candles, canopies, the whole mincan level were metal
    assert surface_of("city-canal-top", "jak3") != "metal" and surface_of("mincan-grass", "jak2") == "grass"
    assert surface_of("des-low-sand", "jak3") == "sand" and surface_of("city-farm-dirt-small-01", "jak2") == "dirt"
    assert surface_of("vil-rice", "jak1") != "ice" and surface_of("vil-beachrock", "jak1") == "stone"
    assert surface_of("cit-precursor-metal-floor", "jak1") == "pcmetal" == surface_of("mtn-precursor-floor-01", "jak2")
    assert len(materials("jak1")) == 23 and "hdwood" not in materials("jak2") and "slime" not in events("jak3")
    print("games selftest ok" + (" (checked against pat-h.gc)" if pat_h_root else ""))


if __name__ == "__main__":
    import sys
    selftest(sys.argv[1] if len(sys.argv) > 1 else None)
