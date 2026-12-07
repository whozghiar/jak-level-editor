"""An industrial district's set, modeled in Blender at the size of Jak 3's industrial zone (ctyinda,
ctyindb: blocks 14 to 42 m high, storeys of 11 to 13 m, rounded or cut corners, dark bands, bulging tan
panels, red-lit bays, pipes in bundles, catwalks on stilts), in the zone's own textures and the new ones of
inddistrict_textures.py (custom-inddist-*):

- buildings: workshop, factory-hall, tank-tower, warehouse, boundary-block (a tall closed block to line
  the edge of a district);
- raised ways: platform (16 x 8 m, its deck 7 m up), platform-stairs (up to 7 m), catwalk-bridge (24 m);
- street details: pipe-rack, barrels-crates, street-lamp, vent-unit, sign-gantry.

Closed and solid, a collision model per surface, railings met by an invisible wall. Run:

    python tools/level_prefabs/inddistrict_textures.py
    "<blender>" -b --factory-startup --python tools/level_prefabs/inddistrict_build.py -- [names,...]

-> <library>/prefabricated/custom/prefab-j3-ctyind-<name>.glb (the Prefabs panel, Custom, Industrial
zone); prints JLE_PREFAB {name, triangles, collision}. Blender axes: Z up, the front towards -Y (+Z in
the editor). The raised ways' origin is exact (pivot): a platform's middle on the ground under its deck,
the stairs' foot in the middle of their first step, the bridge's middle on the ground."""
import bpy, json, math, os, struct, sys
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import houses_build as H  # noqa: E402  (blender_kit's shapes, the prisms, the custom textures' materials)

LIB = H.LIB
ZONE, PREFIX = "j3-ctyind", "prefab-j3-ctyind-"

# the new textures: meters a repeat covers, or laid once on a face ("fit")
H.CUSTOM.update({
    "custom-inddist-hazard-band": 4.0, "custom-inddist-roof-corrugated": 4.5, "custom-inddist-tank": 3.0,
    "custom-inddist-shutter": "fit", "custom-inddist-sign": "fit", "custom-inddist-window-strip": "fit",
    "custom-inddist-panel-ochre": "fit",
})


def _game_of(tex):
    """Jak 3's own texture first (the zone is Jak 3's), else Jak II's"""
    for game in ("jak3", "jak2"):
        if tex in H.KIT.get("index", {}).get(game, {}):
            return game
    raise KeyError(tex)


def _surface(tex):
    """stone for the plinths and the ground's, metal for the rest of the zone"""
    t = tex.lstrip("@")
    return "stone" if any(w in t for w in ("marble", "wall-base", "cobl", "ground")) else "metal"


H._game_of, H.surface = _game_of, _surface
box, cyl, beam, decal, solid = H.box, H.cyl, H.beam, H.decal, H.solid
prism, quad, outline = H.prism, H.quad, H.outline

# the zone's textures (Jak 3)
WALL_A, WALL_B, WALL_RED = "city-ind-wall-noisy-05", "city-ind-wall-noisy-03", "city-ind-wall-03"
BASE, MARBLE, BORDER = "city-ind-wall-base-03", "city-ind-dark-marble", "city-ind-wall-noisy-border-02"
SIDE, METAL2, METAL3 = "city-ind-metal-green-main-side", "city-ind-metal-02", "city-ind-metal-03"
PIPE, RING, GPIPE = "city-bigpipe-main-02", "city-bigpipe-ring-02", "city-green-pipe01"
DECK, COPING, SLOPE = "cty-ind-catwalk-panels", "city-ind-catwalk-coping-01", "city-ind-catwalk-slope-metal"
GRATE, SUPPORT, VENT, GROUND = "city-ind-grate-01", "city-ind-support-base", "city-base-vent-01", "city-ind-ground-metal"
LIT_Y, LIT_O, LIT_B = ("city-ind-buldge-light-self-illuminated-01", "city-ind-buldge-light-self-illuminated-02",
                       "city-ind-buldge-light-self-illuminated-03")
DOOR_TOP, CRATE = "city-ind-door-top-01", "city-port-cable-quare-01"
STREAKS, STAIN = "city-ind-blotch-withstreaks-01", "city-ind-stain-02"
# the new ones
HAZ, SHUT, ROOF = "custom-inddist-hazard-band", "custom-inddist-shutter", "custom-inddist-roof-corrugated"
TANK, SIGN, WIN, OCHRE = "custom-inddist-tank", "custom-inddist-sign", "custom-inddist-window-strip", "custom-inddist-panel-ochre"


def fp(W, D, c):
    """a footprint W x D cut at its corners by c, grown by g"""
    return lambda g=0.0: outline(-W / 2 - g, W / 2 + g, -D / 2 - g, D / 2 + g, {k: ("cut", c + g * 0.4) for k in ("fl", "fr", "br", "bl")})


def band(f, z0, z1, out=0.4, tex=HAZ, top=METAL3, bottom=METAL3):
    prism(f(out), z0, f(out), z1, tex, top=top, bottom=bottom, vfit=True)


def window(c, n, w, h=2.2):
    """a strip of lit windows laid on a wall of outward normal n, a sill under it, streaks under that"""
    quad(WIN, c, n, w, h)
    x, y, z = c
    box((w + 0.4, 0.5, 0.3), (x + n[0] * 0.25, y + n[1] * 0.25, z - h / 2 - 0.15), rot=(0, 0, H.yaw(n)), tex=METAL3, col=None)
    streaks(x, y, z - h / 2 - 2.4, n, min(w * 0.6, 4.0), 3.6)


def streaks(x, y, z, n, w, h):
    """a wear decal on a wall of normal n (x, y the wall's surface)"""
    face = {(0, -1): "-y", (0, 1): "+y", (1, 0): "+x", (-1, 0): "-x"}[(round(n[0]), round(n[1]))]
    decal(STREAKS, w, h, (x + n[0] * 0.03, y + n[1] * 0.03, z), face)


def shutter_door(x, y, w, h, n=(0, -1), depth=1.2):
    """a roller shutter in a frame standing out of the wall at (x, y), its foot on the ground"""
    t = (-n[1], n[0])
    fw, fh = w + 1.6, h + 1.8
    box((fw, depth, fh), (x + n[0] * depth / 2, y + n[1] * depth / 2, fh / 2), rot=(0, 0, H.yaw(n)), tex=SIDE,
        faces={"+z": METAL3})
    f = (x + n[0] * depth, y + n[1] * depth)
    quad(SHUT, (f[0], f[1], h / 2), n, w, h, out=0.03)
    quad(DOOR_TOP, (f[0], f[1], h + 0.85), n, w, 1.5, out=0.03)
    decal(STAIN, w * 0.8, 1.6, (f[0] + n[0] * 0.06, f[1] + n[1] * 0.06, 0.9),
          {(0, -1): "-y", (0, 1): "+y", (1, 0): "+x", (-1, 0): "-x"}[(round(n[0]), round(n[1]))])


def railing(p0, p1, z, posts=True):
    """a railing from p0 to p1 (x, y) at deck height z: posts, two rails; an invisible wall Jak meets"""
    (x0, y0), (x1, y1) = p0, p1
    L = math.dist(p0, p1)
    a = math.degrees(math.atan2(y1 - y0, x1 - x0))
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    for h in (0.55, 1.1):
        box((L, 0.12, 0.12), (cx, cy, z + h), rot=(0, 0, a), tex=METAL2, col=None)
    if posts:
        n = max(1, round(L / 2.0))
        for k in range(n + 1):
            box((0.16, 0.16, 1.15), (x0 + (x1 - x0) * k / n, y0 + (y1 - y0) * k / n, z + 0.575), tex=SIDE, col=None)
    solid((L, 0.3, 1.3), (cx, cy, z + 0.65), rot=(0, 0, a), col="metal")


def stilt(x, y, top):
    """a post from a foot on the ground up to `top`"""
    box((1.6, 1.6, 1.0), (x, y, 0.5), tex=SUPPORT, faces={"+z": METAL3})
    box((0.8, 0.8, top - 1.0), (x, y, 1.0 + (top - 1.0) / 2), tex=SIDE)


def lamp(x, y, z, h=2.6, toward=(1, 0)):
    """a post on a deck with a lit head"""
    box((0.3, 0.3, h), (x, y, z + h / 2), tex=SIDE, col=None)
    box((1.0, 0.6, 0.45), (x + toward[0] * 0.35, y + toward[1] * 0.35, z + h + 0.2), tex=METAL2, faces={"-z": LIT_Y}, col=None)


# ---------------------------------------------------------------- buildings
def workshop():
    """24 x 16 m, 14 m: one storey, a roller shutter, lit strips, a pipe along its side, a vent and a chimney"""
    W, D = 24.0, 16.0
    f = fp(W, D, 1.5)
    prism(f(0.5), 0.0, f(0.5), 1.4, BASE, top=MARBLE, vfit=True)
    prism(f(), 1.4, f(), 11.0, WALL_A)
    band(f, 11.0, 12.2, 0.35)
    prism(f(), 12.2, f(), 13.4, WALL_A)
    prism(f(0.3), 13.4, f(0.3), 14.2, BORDER, top=ROOF, bottom=METAL3, vfit=True)
    R = 14.2
    shutter_door(-5.0, -8.0, 7.0, 7.2)
    window((5.0, -8.0, 8.2), (0, -1), 8.0)
    window((12.0, 0.0, 8.2), (1, 0), 9.0)
    window((-12.0, 0.0, 8.2), (-1, 0), 9.0)
    window((0.0, 8.0, 8.2), (0, 1), 12.0)
    # a pipe along the right side, down the front corner into the ground
    cyl(0.45, 13.0, (12.55, 0.3, 9.6), rot=(90, 0, 0), tex=GPIPE)
    cyl(0.45, 9.6, (12.55, -6.2, 4.8), tex=GPIPE)
    cyl(0.62, 0.9, (12.55, -6.2, 9.6), tex=RING, col=None)
    for y in (-3.0, 3.0):
        box((0.9, 0.3, 0.6), (12.3, y, 9.6), tex=METAL3, col=None)
    box((1.6, 1.6, 0.8), (12.55, -6.2, 0.4), tex=SUPPORT)
    # on the roof
    box((4.0, 3.0, 2.0), (-5.0, 2.0, R + 1.0), tex=VENT, faces={"+z": GRATE})
    cyl(0.8, 6.0, (6.0, 3.0, R + 3.0), tex=PIPE)
    cyl(1.0, 0.6, (6.0, 3.0, R + 5.7), tex=RING, col=None)
    decal(STAIN, 5.0, 1.8, (8.0, -8.53, 1.6), "-y")


def factory_hall():
    """48 x 28 m, 26 m: two storeys, pilasters, two shutters, ochre bulging panels and lit bays above,
    roof monitors, a chimney"""
    W, D = 48.0, 28.0
    f = fp(W, D, 3.0)
    prism(f(0.6), 0.0, f(0.6), 3.0, BASE, top=MARBLE, vfit=True)
    prism(f(), 3.0, f(), 12.0, WALL_B)
    band(f, 12.0, 13.4, 0.5)
    prism(f(), 13.4, f(), 23.0, WALL_A)
    prism(f(0.4), 23.0, f(0.4), 24.6, BORDER, top=ROOF, bottom=METAL3, vfit=True)
    R = 24.6
    yf = -D / 2
    for x in (-12.0, 0.0, 12.0):
        box((1.8, 1.4, 21.0), (x, yf - 0.5, 13.5), tex=SIDE, taper=0.92, faces={"+z": METAL3})
        quad(LIT_O, (x, yf - 1.2, 18.2), (0, -1), 0.6, 6.0, out=0.04)
    for x in (-18.0, 18.0):
        shutter_door(x, yf, 8.4, 9.2)
    for x in (-6.0, 6.0):
        window((x, yf, 7.5), (0, -1), 8.0, 2.4)
    for x in (-18.0, -6.0, 6.0, 18.0):
        box((8.0, 0.9, 7.0), (x, yf - 0.45, 18.2), tex=OCHRE, fit=True, bevel=0.25,
            faces={"+x": METAL3, "-x": METAL3, "+z": METAL3, "-z": METAL3})
        streaks(x - 2.5, yf, 12.8 - 2.0, (0, -1), 2.6, 3.6)
    for s in (-1, 1):
        for y in (-6.0, 6.0):
            window((s * W / 2, y, 7.5), (s, 0), 8.0, 2.4)
            window((s * W / 2, y, 18.5), (s, 0), 8.0, 2.4)
    for x in (-12.0, 0.0, 12.0):
        window((x, D / 2, 7.5), (0, 1), 8.0, 2.4)
    # roof monitors (sawtooth), a chimney with its rings
    for k in range(3):
        box((40.0, 5.0, 4.0), (0.0, -8.0 + k * 8.0, R + 2.0), tex=ROOF, gable=True, faces={"+x": WALL_A, "-x": WALL_A})
    cyl(1.4, 16.0, (17.0, 7.0, R + 8.0), tex=PIPE, seg=10)
    for z in (R + 4.0, R + 15.5):
        cyl(1.75, 0.8, (17.0, 7.0, z), tex=RING, seg=10, col=None)
    # two pipes along the left side, down into a vent at the front corner
    for z, r in ((15.2, 0.5), (16.6, 0.35)):
        cyl(r, 22.0, (-W / 2 - 0.8, 1.0, z), rot=(90, 0, 0), tex=GPIPE)
        cyl(r, z - 2.4, (-W / 2 - 0.8, -10.0, 2.4 + (z - 2.4) / 2), tex=GPIPE)
    box((3.4, 3.0, 2.4), (-W / 2 - 0.8, -10.0, 1.2), tex=VENT, faces={"+z": GRATE})
    for y in (-6.0, 4.0, 11.0):
        box((1.4, 0.4, 2.0), (-W / 2 - 0.35, y, 15.9), tex=METAL3, col=None)


def tank_tower():
    """22 x 22 m cut at its corners, 38 m and its tanks: three storeys, the top one set back in rust red,
    lit slits, a big pipe up a corner into a tank on the roof"""
    S = 22.0
    f = fp(S, S, 5.0)
    prism(f(0.8), 0.0, f(0.8), 4.0, MARBLE, top=METAL3)
    prism(f(), 4.0, f(), 15.0, WALL_A)
    band(f, 15.0, 16.4, 0.5)
    prism(f(), 16.4, f(), 29.0, WALL_B)
    prism(f(0.45), 29.0, f(0.45), 30.2, BORDER, top=METAL3, bottom=METAL3, vfit=True)
    prism(f(-0.6), 30.2, f(-0.6), 37.0, WALL_RED)
    prism(f(-0.2), 37.0, f(-0.2), 38.2, BORDER, top=ROOF, bottom=METAL3, vfit=True)
    R = 38.2
    for n in ((0, -1), (1, 0), (0, 1), (-1, 0)):
        t = (-n[1], n[0])
        for k in (-4.0, 0.0, 4.0):
            quad(LIT_Y, (n[0] * S / 2 + t[0] * k, n[1] * S / 2 + t[1] * k, 22.5), n, 0.9, 9.0, out=0.04)
        quad(LIT_O, (n[0] * (S / 2 - 0.6) + t[0] * 3.0, n[1] * (S / 2 - 0.6) + t[1] * 3.0, 33.5), n, 4.0, 1.2, out=0.04)
        streaks(n[0] * S / 2 + t[0] * -4.0, n[1] * S / 2 + t[1] * -4.0, 14.0 - 2.2, n, 2.4, 3.6)
    shutter_door(0.0, -S / 2, 6.0, 7.0)
    window((-6.5, -S / 2, 10.0), (0, -1), 4.5, 2.2)
    window((6.5, -S / 2, 10.0), (0, -1), 4.5, 2.2)
    # the big pipe up the front-right corner, its brackets, into the tank
    d = math.sqrt(0.5)
    cx, cy = S / 2 - 2.5 + d * 1.5, -S / 2 + 2.5 - d * 1.5
    cyl(0.9, R + 3.0 - 4.0, (cx, cy, 4.0 + (R + 3.0 - 4.0) / 2), tex=PIPE, seg=10)
    for z in (8.0, 20.0, 32.0):
        cyl(1.15, 0.6, (cx, cy, z), tex=RING, seg=10, col=None)
    box((2.0, 2.0, 4.0), (cx, cy, 2.0), tex=MARBLE)
    # the tanks on their stands, a chimney
    for (x, y), r, h in (((-3.5, 3.0), 4.2, 7.0), ((5.0, -4.0), 3.0, 6.0)):
        box((2 * r + 1.0, 2 * r + 1.0, 0.8), (x, y, R + 0.4), tex=METAL3)
        cyl(r, h, (x, y, R + 0.8 + h / 2), tex=TANK, seg=12)
        cyl(r, 1.4, (x, y, R + 0.8 + h + 0.7), r2=r * 0.45, tex=TANK, seg=12)
        cyl(r + 0.15, 0.4, (x, y, R + 0.8 + h * 0.5), tex=RING, seg=12, col=None)
    beam((cx, cy, R + 3.0), (2.0, -4.0, R + 5.0), 0.9, PIPE)
    cyl(1.0, 10.0, (6.0, 6.5, R + 5.0), tex=PIPE)
    cyl(1.25, 0.6, (6.0, 6.5, R + 9.7), tex=RING, col=None)


def warehouse():
    """36 x 22 m, 15 m at the eaves, a gable roof of corrugated sheets: rust red walls, a loading dock
    under a canopy with three shutters, its steps"""
    W, D = 36.0, 22.0
    f = fp(W, D, 1.0)
    prism(f(0.4), 0.0, f(0.4), 1.5, BASE, top=MARBLE, vfit=True)
    prism(f(), 1.5, f(), 11.0, WALL_RED)
    band(f, 11.0, 12.2, 0.35)
    prism(f(), 12.2, f(), 15.0, WALL_A)
    box((W + 1.4, D + 1.4, 6.0), (0.0, 0.0, 18.0), tex=ROOF, gable=True, faces={"+x": WALL_A, "-x": WALL_A})
    for x in (-10.0, 0.0, 10.0):
        cyl(0.6, 1.8, (x, 0.0, 21.4), tex=PIPE)
        cyl(0.85, 0.4, (x, 0.0, 22.3), tex=RING, col=None)
    yf = -D / 2
    # the dock: 28 x 4 m, 1.4 m up, four steps of 0.35 at its right end
    box((28.0, 4.0, 1.4), (0.0, yf - 2.0, 0.7), tex=BASE, faces={"+z": GROUND})
    for k in (1, 2, 3):
        box((0.45, 3.6, 0.35 * k), (14.0 + 0.45 * (3 - k) + 0.225, yf - 2.0, 0.175 * k), tex=BASE, faces={"+z": GROUND})
    for x in (-9.0, 0.0, 9.0):
        box((7.4, 0.6, 7.8), (x, yf - 0.3, 1.4 + 3.9), tex=SIDE, faces={"+z": METAL3})
        quad(SHUT, (x, yf - 0.63, 1.4 + 3.2), (0, -1), 6.0, 6.4)
        streaks(x + 4.6, yf, 6.0, (0, -1), 1.6, 3.4)
    # the canopy on its struts
    box((30.0, 4.8, 0.35), (0.0, yf - 2.3, 10.0), rot=(-6, 0, 0), tex=ROOF, faces={"-z": METAL3})
    for x in (-13.5, -4.5, 4.5, 13.5):
        beam((x, yf, 8.2), (x, yf - 4.4, 9.7), 0.3, METAL3, col=None)
    for s in (-1, 1):
        window((s * W / 2, -4.0, 8.0), (s, 0), 8.0)
        window((s * W / 2, 5.0, 8.0), (s, 0), 8.0)
    window((-8.0, D / 2, 8.0), (0, 1), 10.0)
    window((8.0, D / 2, 8.0), (0, 1), 10.0)


def boundary_block():
    """40 x 12 m, 32 m: a tall closed block to line a district's edge (its front to the street): pilasters,
    ochre panels, lit bays, vents and a pipe bundle along its foot"""
    W, D = 40.0, 12.0
    f = fp(W, D, 2.0)
    prism(f(0.6), 0.0, f(0.6), 3.5, BASE, top=MARBLE, vfit=True)
    prism(f(), 3.5, f(), 13.0, WALL_B)
    band(f, 13.0, 14.4, 0.5)
    prism(f(), 14.4, f(), 26.0, WALL_A)
    prism(f(0.5), 26.0, f(0.5), 27.2, BORDER, top=METAL3, bottom=METAL3, vfit=True)
    prism(f(-0.5), 27.2, f(-0.5), 31.0, WALL_RED)
    prism(f(-0.1), 31.0, f(-0.1), 32.0, BORDER, top=ROOF, bottom=METAL3, vfit=True)
    yf = -D / 2
    for x in (-10.0, 0.0, 10.0):
        box((1.8, 1.4, 22.5), (x, yf - 0.5, 3.5 + 11.25), tex=SIDE, taper=0.92, faces={"+z": METAL3})
        quad(LIT_O, (x, yf - 1.2, 20.0), (0, -1), 0.6, 6.0, out=0.04)
    for x in (-15.0, -5.0, 5.0, 15.0):
        box((7.0, 0.9, 8.0), (x, yf - 0.45, 20.0), tex=OCHRE, fit=True, bevel=0.25,
            faces={"+x": METAL3, "-x": METAL3, "+z": METAL3, "-z": METAL3})
        box((4.0, 0.8, 2.6), (x, yf - 0.4, 5.6), tex=VENT, faces={"+z": METAL3, "-z": METAL3, "+x": METAL3, "-x": METAL3})
        quad(LIT_B, (x, yf - 0.83, 7.1), (0, -1), 3.6, 0.25, out=0.02)
        window((x, yf, 10.2), (0, -1), 6.0, 1.8)
    # the pipe bundle on brackets along its foot, into the ground at both ends
    for z, r, o in ((2.0, 0.55, 1.0), (3.2, 0.35, 0.8)):
        cyl(r, W - 2.0, (0.0, yf - 0.6 - o, z), rot=(0, 90, 0), tex=GPIPE)
    for x in (-15.0, -5.0, 5.0, 15.0):
        box((0.4, 1.6, 3.6), (x + 2.6, yf - 1.1, 1.8), tex=METAL3, col=None)
    for s in (-1, 1):
        window((s * W / 2, 0.0, 10.2), (s, 0), 6.0, 1.8)


# ---------------------------------------------------------------- raised ways
TOP = 7.0          # the decks' top: two jumps from the street, as ctyind's catwalks


def platform():
    """a deck 16 x 8 m, 7 m up, on six stilts: railings on three sides, its -x end open (the stairs')"""
    L, Wd = 16.0, 8.0
    box((L, Wd, 0.6), (0.0, 0.0, TOP - 0.3), tex=COPING, faces={"+z": DECK, "-z": METAL3})
    for y in (-Wd / 2 + 0.8, Wd / 2 - 0.8):
        box((L, 0.5, 0.6), (0.0, y, TOP - 0.9), tex=METAL3, col=None)
        for x in (-L / 2 + 1.0, 0.0, L / 2 - 1.0):
            stilt(x, y, TOP - 0.6)
        for x0, x1 in ((-L / 2 + 1.0, 0.0), (0.0, L / 2 - 1.0)):
            beam((x0, y, 1.4), (x1, y, TOP - 1.4), 0.25, METAL3, col=None)
    railing((-L / 2 + 0.1, -Wd / 2 + 0.1), (L / 2 - 0.1, -Wd / 2 + 0.1), TOP)
    railing((-L / 2 + 0.1, Wd / 2 - 0.1), (L / 2 - 0.1, Wd / 2 - 0.1), TOP)
    railing((L / 2 - 0.1, -Wd / 2 + 0.1), (L / 2 - 0.1, Wd / 2 - 0.1), TOP)
    lamp(L / 2 - 0.6, -Wd / 2 + 0.6, TOP, toward=(-1, 0))
    lamp(L / 2 - 0.6, Wd / 2 - 0.6, TOP, toward=(-1, 0))
    cyl(0.35, L, (0.0, 1.6, TOP - 1.5), rot=(0, 90, 0), tex=GPIPE, col=None)
    cyl(0.25, L, (0.0, 2.3, TOP - 1.3), rot=(0, 90, 0), tex=GPIPE, col=None)


def platform_stairs():
    """stairs up to 7 m along +y (20 steps of 0.35 m, 3.6 m wide), a landing 2 m deep at the top"""
    n, rise, run, w = 20, 0.35, 0.55, 3.6
    # the steps are seen; Jak walks one ramp through their middle (20 step boxes are more collision
    # than the game gathers under him at once), the top step solid where the ramp meets the landing
    for k in range(1, n + 1):
        box((w, run + 0.05, 0.2), (0.0, (k - 0.5) * run, k * rise - 0.1), tex=SLOPE, faces={"+z": SLOPE, "other": METAL3},
            col="metal" if k == n else None)
    Ls = n * run
    a = math.degrees(math.atan2(n * rise, Ls))
    t, ar = 0.3, math.radians(a)
    solid((w, math.hypot(Ls, n * rise), t), (0.0, (Ls - run) / 2 + math.sin(ar) * t / 2, n * rise / 2 - math.cos(ar) * t / 2),
          rot=(a, 0, 0), col="metal")
    for s in (-1, 1):
        box((0.3, Ls / math.cos(math.radians(a)) + 0.6, 0.7), (s * (w / 2 + 0.15), Ls / 2, n * rise / 2 - 0.15),
            rot=(a, 0, 0), tex=COPING)
        beam((s * (w / 2 + 0.15), 0.0, 1.1), (s * (w / 2 + 0.15), Ls, n * rise + 1.1), 0.12, METAL2, col=None)
        for k in range(0, n + 1, 5):
            box((0.16, 0.16, 1.1), (s * (w / 2 + 0.15), k * run, k * rise + 0.55), tex=SIDE, col=None)
        solid((0.3, Ls / math.cos(math.radians(a)), 1.3), (s * (w / 2 + 0.15), Ls / 2, n * rise / 2 + 0.65), rot=(a, 0, 0))
    box((w + 0.6, 2.0, 0.5), (0.0, Ls + 1.0, TOP - 0.25), tex=COPING, faces={"+z": DECK, "-z": METAL3})
    for s in (-1, 1):
        stilt(s * (w / 2 - 0.2), Ls + 1.4, TOP - 0.5)
        stilt(s * (w / 2 - 0.2), Ls * 0.5, n * rise * 0.5 - 0.3)
        railing((s * (w / 2 + 0.15), Ls), (s * (w / 2 + 0.15), Ls + 1.9), TOP, posts=False)


def catwalk_bridge():
    """a catwalk 24 x 3.6 m along x, 7 m up, on a frame of two stilts at each end; railings both sides"""
    L, Wd = 24.0, 3.6
    box((L, Wd, 0.5), (0.0, 0.0, TOP - 0.25), tex=COPING, faces={"+z": DECK, "-z": METAL3})
    for y in (-Wd / 2 + 0.2, Wd / 2 - 0.2):
        box((L, 0.35, 0.8), (0.0, y, TOP - 0.9), tex=METAL3, col=None)
        for x in (-L / 2 + 1.0, L / 2 - 1.0):
            stilt(x, y, TOP - 0.5)
    for x in (-L / 2 + 1.0, L / 2 - 1.0):
        beam((x, -Wd / 2 + 0.2, 1.5), (x, Wd / 2 - 0.2, TOP - 1.5), 0.25, METAL3, col=None)
    railing((-L / 2, -Wd / 2 + 0.1), (L / 2, -Wd / 2 + 0.1), TOP)
    railing((-L / 2, Wd / 2 - 0.1), (L / 2, Wd / 2 - 0.1), TOP)
    lamp(0.0, -Wd / 2 + 0.3, TOP, toward=(0, 1))
    cyl(0.3, L, (0.0, 0.0, TOP - 1.1), rot=(0, 90, 0), tex=GPIPE, col=None)


# ---------------------------------------------------------------- street details
def pipe_rack():
    """three pipes 18 m along x on three stands 5 m high, the big one down into the ground at its end"""
    for x in (-7.0, 0.0, 7.0):
        for y in (-1.3, 1.3):
            box((1.2, 1.2, 0.6), (x, y, 0.3), tex=SUPPORT)
            box((0.5, 0.5, 4.3), (x, y, 0.6 + 2.15), tex=SIDE)
        box((0.7, 3.4, 0.5), (x, 0.0, 4.65), tex=METAL3)
    cyl(0.65, 18.0, (0.0, -0.6, 5.55), rot=(0, 90, 0), tex=PIPE, seg=10)
    for x in (-6.0, 0.0, 6.0):
        cyl(0.85, 0.5, (x + 1.8, -0.6, 5.55), rot=(0, 90, 0), tex=RING, seg=10, col=None)
    for z, r in ((5.25, 0.32), (5.95, 0.26)):
        cyl(r, 18.0, (0.0, 0.8, z), rot=(0, 90, 0), tex=GPIPE)
    cyl(0.65, 5.55, (9.0, -0.6, 5.55 / 2), tex=PIPE, seg=10)
    cyl(0.9, 1.0, (9.0, -0.6, 5.55), tex=RING, seg=10, col=None)
    box((2.0, 2.0, 0.8), (9.0, -0.6, 0.4), tex=MARBLE)


def barrels_crates():
    """a pallet of crates (one on another) and a group of rusty drums, 6 x 4 m"""
    box((3.6, 2.4, 0.25), (-1.2, 0.0, 0.125), tex=METAL3)
    for x, y, z in ((-2.0, -0.2, 0.25), (-0.4, 0.2, 0.25), (-1.3, 0.0, 1.85)):
        box((1.6, 1.6, 1.6), (x, y, z + 0.8), rot=(0, 0, 7 * x), tex=CRATE, fit=True)
    for x, y in ((1.6, -0.9), (2.7, -0.4), (1.9, 0.5), (3.0, 0.8)):
        cyl(0.55, 1.3, (x, y, 0.65), tex=TANK, seg=10)
        cyl(0.6, 0.12, (x, y, 0.9), tex=RING, seg=10, col=None)


def street_lamp():
    """a lamp post 8.5 m high, its arm over the street (+x... its front)"""
    box((1.0, 1.0, 0.8), (0.0, 0.0, 0.4), tex=SUPPORT, faces={"+z": METAL3})
    box((0.45, 0.45, 7.2), (0.0, 0.0, 0.8 + 3.6), tex=SIDE, taper=0.75)
    box((0.35, 2.4, 0.35), (0.0, -1.1, 7.8), tex=METAL3, col=None)
    box((0.8, 1.3, 0.5), (0.0, -2.2, 7.65), tex=METAL2, faces={"-z": LIT_Y}, col=None)


def vent_unit():
    """a ground vent 4.2 x 3 m, grilles on two sides, a fan on top, a duct, a blue strip light"""
    box((4.2, 3.0, 2.4), (0.0, 0.0, 1.2), tex=METAL3, faces={"-y": VENT, "+y": VENT, "+z": GRATE})
    quad(LIT_B, (0.0, -1.5, 2.15), (0, -1), 3.6, 0.22, out=0.03)
    cyl(1.1, 0.8, (0.8, 0.0, 2.8), tex=RING, seg=10)
    cyl(0.5, 2.8, (-1.4, 0.4, 3.8), tex=PIPE)
    cyl(0.5, 1.6, (-0.6, 0.4, 5.2), rot=(0, 90, 0), tex=PIPE, col=None)
    cyl(0.65, 0.5, (-1.4, 0.4, 5.2), tex=RING, col=None)


def sign_gantry():
    """a gantry 22 m across a street: two posts, a truss 9 m up, the sign of the district on both faces"""
    for s in (-1, 1):
        box((1.8, 1.8, 1.2), (s * 10.5, 0.0, 0.6), tex=SUPPORT, faces={"+z": METAL3})
        box((0.9, 0.9, 10.2), (s * 10.5, 0.0, 1.2 + 5.1), tex=SIDE, taper=0.85)
        lamp(s * 9.0, 0.0, 10.95, h=0.6, toward=(0, -1))
    box((22.4, 0.8, 0.8), (0.0, 0.0, 9.0), tex=METAL3)
    box((22.4, 0.6, 0.6), (0.0, 0.0, 10.6), tex=METAL3)
    for k in range(-5, 5):
        beam((k * 2.0, 0.0, 9.3), (k * 2.0 + 2.0, 0.0, 10.4), 0.2, METAL2, col=None)
    quad(HAZ, (0.0, -0.4, 9.0), (0, -1), 22.0, 0.8, out=0.02)
    quad(HAZ, (0.0, 0.4, 9.0), (0, 1), 22.0, 0.8, out=0.02)
    box((7.0, 0.3, 3.5), (0.0, 0.0, 11.9), tex=METAL3)
    quad(SIGN, (0.0, -0.15, 11.9), (0, -1), 6.6, 3.3, out=0.02)
    quad(SIGN, (0.0, 0.15, 11.9), (0, 1), 6.6, 3.3, out=0.02)


SET = [
    ("workshop", workshop, None, "A small workshop of the industrial zone, 25 x 18 m, 14 m: one storey of grey metal on a "
     "dark base, a roller shutter, lit window strips, a pipe down its side, a vent and a chimney on its roof"),
    ("factory-hall", factory_hall, None, "A factory hall, 50 x 30 m, 26 m and its chimney: two storeys, pilasters with "
     "red-lit bays, ochre bulging panels, two roller shutters, three roof monitors, pipes into a vent"),
    ("tank-tower", tank_tower, None, "A tall block cut at its corners, 24 x 24 m, 38 m and two rusty tanks on its roof: "
     "lit slits, a rust red top storey set back, a big pipe up a corner"),
    ("warehouse", warehouse, None, "A warehouse, 37 x 28 m, 21 m: rust red walls, a gable roof of corrugated sheets, a "
     "loading dock 1.4 m up (four steps) under a canopy, three roller shutters"),
    ("boundary-block", boundary_block, None, "A tall closed block, 41 x 15 m, 32 m, to line the edge of a district: "
     "pilasters, ochre panels, lit bays, vents with blue lights, a pipe bundle along its foot"),
    ("platform", platform, (0.0, 0.0, 0.0), "A raised platform 16 x 8 m, its deck 7 m up as the zone's catwalks, on six "
     "stilts: railings on three sides, its -x end open for platform-stairs. Origin: under the deck's middle"),
    ("platform-stairs", platform_stairs, (0.0, 0.0, 0.0), "Stairs up to 7 m, 3.6 m wide (20 steps of 0.35 m), a landing "
     "at the top: they climb towards -z, the landing's edge 13 m from the foot. Origin: the foot's middle"),
    ("catwalk-bridge", catwalk_bridge, (0.0, 0.0, 0.0), "A catwalk 24 x 3.6 m, 7 m up, on two stilts at each end, "
     "railings both sides: from a platform to another over a street. Origin: under its middle"),
    ("pipe-rack", pipe_rack, None, "Three pipes 18 m long on three stands 6 m high, the big one going down into the "
     "ground at its end"),
    ("barrels-crates", barrels_crates, None, "A pallet of crates and four rusty drums, 6 x 4 m"),
    ("street-lamp", street_lamp, None, "A lamp post 8.5 m high, its lit head over the street in front of it"),
    ("vent-unit", vent_unit, None, "A ground vent 4 x 3 m: grilles, a fan, a duct and a blue strip light"),
    ("sign-gantry", sign_gantry, None, "A gantry 22 m across a street, 13 m high: a truss with hazard stripes, the "
     "district's sign (a gear and an arrow) on both faces, two lamps"),
]


def patch(path, meta):
    """houses_build's patch (names, the prefab's meta), then the new textures doubled as the game's (their
    images are at the game's stored brightness)"""
    H.patch(path, meta)
    data = open(path, "rb").read()
    magic, ver, _ = struct.unpack("<III", data[:12])
    jl, jt = struct.unpack("<II", data[12:20])
    j = json.loads(data[20:20 + jl])
    for m in j.get("materials", []):
        if str(m.get("extras", {}).get("jle_tex", "")).startswith("custom-inddist"):
            m.setdefault("pbrMetallicRoughness", {})["baseColorFactor"] = [2, 2, 2, 2]
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * ((4 - len(js) % 4) % 4)
    rest = data[20 + jl:]
    with open(path, "wb") as f:
        f.write(struct.pack("<III", magic, ver, 20 + len(js) + len(rest)) + struct.pack("<II", len(js), jt) + js + rest)


def build(key, make, pivot, desc):
    name = PREFIX + key
    H.kit_begin("jle-" + name, LIB)
    H.KIT["scene"] = bpy.context.scene
    make()
    objs = H.kit_objects("".join(p.capitalize() for p in name.split("-")))
    visual = objs["visual"][0]
    cols = []
    for k, (ob, _) in objs.items():
        if k != "visual":
            ob["jsc_collision"] = k[4:]
            cols.append(ob)
    path = H._core.export_prefab([visual], cols, name, LIB, replace=True, pivot=Vector(pivot) if pivot else None)
    dest = os.path.join(LIB, "prefabricated", "custom", f"{name}.glb")
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    os.replace(path, dest)
    patch(dest, {"kind": "custom", "name": name, "game": "jak3", "level": "ctyinda", "zone": ZONE, "description": desc})
    lo = [min((visual.matrix_world @ Vector(c))[i] for c in visual.bound_box) for i in range(3)]
    hi = [max((visual.matrix_world @ Vector(c))[i] for c in visual.bound_box) for i in range(3)]
    print("JLE_PREFAB", json.dumps({"name": name, "triangles": objs["visual"][1], "size": [round(h - l, 2) for l, h in zip(lo, hi)],
                                    "collision": {k[4:]: t for k, (o, t) in objs.items() if k != "visual"}}))
    for ob, _ in objs.values():
        bpy.data.objects.remove(ob, do_unlink=True)


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    only = set(args[0].split(",")) if args else None
    for key, make, pivot, desc in SET:
        if not only or key in only:
            build(key, make, pivot, desc)
