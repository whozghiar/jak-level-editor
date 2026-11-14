"""Stairs of seven shapes for five zones of Jak 3, in each zone's own textures and pieces.

    python recipes_stairs.py -> .cache/level-prefabs/recipes-stairs.json
    python run_build.py stairs all 1 --headless          # never --shots (it hung Blender)
    python editor.py start                                # then look at each in the private editor

prefab-<zone>-stairs-<shape>, each going up along +z from its origin, the foot of its first flight in
the middle of its width, at y 0:
- straight: one flight between its side walls, a landing at the top;
- l-turn: a flight, a square landing, a flight turning right;
- u-turn: two flights back to back round a half landing (a switchback), a wall between them;
- spiral: steps round a central pillar, a turn and a quarter, a landing at the top;
- fan: a flight, five steps fanning round a newel post (a curved quarter turn right), a flight;
- imperial: a wide flight to a landing, two flights going back on either side to a gallery over its foot;
- pyramid: a platform 6 m up, a flight up each of its four sides (a cross 46 m across).

The game's measures: steps 0.35 m high and 1.0 m deep (the slums' road stairs climb 0.39 m a step, 1 m
deep; Jak walks up those, a 0.5 m step stops him: checked in the game 2026-11-07), flights 6 m wide (the imperial's 8 and 5), landings as deep as their flight is wide, side
walls 0.8 m thick standing 1.2 m over the steps' line, capped.

How they are made: every step, landing and wall is a block from the ground, so nothing floats and
nothing is hollow underneath, but where a structure holds them up: the spiral's steps, 1 m deep, by
its pillar and a few posts; the imperial's return flights and gallery, open underneath, by posts,
beams and a sloped slab under each flight.
The blocks are modeled in the zone's textures (`meshes`, drawn only, their UVs at the meters the game
repeats each texture) and Jak meets them as exact boxes (`solids`: a step, a length of wall, a
landing, a post each). The zone's own pieces dress them: its lamps on the posts, its newels."""
import json, math
from collections import defaultdict
import numpy as np
from engine import *

RISE, DEPTH, WIDTH = 0.35, 1.0, 6.0     # a step (Jak walks up 0.39 m, not 0.5 m: he must jump those); a flight's width
WALL, OVER, CAP, SLAB = 0.8, 1.2, 0.3, 0.4   # side walls: thick, over the steps' line, their coping; a landing's floor
POST = WALL + 0.4                        # a post: wider than the wall it ends (no face of it in the wall's plane)
E = POST / 2 - 0.2                       # an end post's middle from the end: it stands 0.2 m out of it
FACES = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
I = np.eye(4)

# each zone: its level, whose textures they are, the textures of its steps, walls, copings, posts and landings'
# floors (all the level's own), the piece set on top of each post (None: none) and its scale (a brazier
# of Spargus at half its size: a torch on a post), the piece standing
# for a post (None: a post modeled in the post's texture)
STYLES = {
    "j3-ctysluma": dict(level="ctysluma", whose="the fortress's blue", step="city-fort-column", wall="city-fort-red",
                        cap="city-fort-grey-trim", post="fort-exhaust-body", floor="city-fort-column", lamp=None,
                        newel="city-slum-fortress-wall-column-bot"),
    "j3-ctyslum": dict(level="ctyslumc", whose="the rebuilt slums'", step="ctyslumc-floor-base", wall="ctyslumc-wall",
                       cap="ctyslumc-railing-trim", post="cityslumc-purple-column", floor="ctyslumc-floor-base",
                       lamp="ctyslumc-light-point", lamp_scale=1.0, newel=None),
    "j3-wascity": dict(level="wascitya", whose="Spargus'", step="wascitya-stone-top", wall="wascity-stucco-wall-bleached-01",
                       cap="wascity-stone-plain-wall-3", post="wascity-outerwall-metal-b", floor="wascity-cement-road",
                       lamp="wascity-torch-tank-01", lamp_scale=0.5, newel=None),
    # the industrial walls: city-ind-wall-05, the light panels of its facades (ctyindb's third texture),
    # not their darkest, city-ind-wall-noisy-03, under which the stairs read darker than the walls by them
    "j3-ctyind": dict(level="ctyinda", whose="the industrial zone's", step="city-ind-catwalk-slope-metal", wall="city-ind-wall-05",
                      cap="city-ind-catwalk-coping-01", post="city-ind-metal-green-main-side", floor="cty-ind-catwalk-panels",
                      lamp="city-ind-redlight-base-01", lamp_scale=0.5, newel=None),
    "j3-ctyport": dict(level="ctyport", whose="the port's", step="city-port-metal-block-01", wall="city-port-seawalll-front",
                       cap="city-port-bridge-brace01", post="city-port-bigpipe-siding", floor="city-port-pavmnt-01",
                       lamp="city-port-tower-landing-light", lamp_scale=0.6, newel=None),
}
_KITS = {}


def kit(level):
    if level not in _KITS:
        _KITS[level] = cached(f"kit-jak3-{level}", lambda: Kit([("jak3", level)]))
    return _KITS[level]


def turned(C, a):
    """the frame at the point C turned by a degrees: local +z along the way round C, local -x outward
    (a point r m out at angle a is at local x -r)"""
    return T(*C) @ R(a)


class Stairs:
    """one prefab: its blocks by texture (drawn), its solids (met), the zone's pieces, Jak's checks"""

    def __init__(self, zone):
        self.zone, self.st = zone, STYLES[zone]
        self.parts = defaultdict(lambda: ([], []))
        self.solids, self.pieces, self.checks = [], [], []

    # ---------------------------------------------------------------- blocks
    def hexa(self, role, pts):
        v, f = self.parts[self.st[role]]
        o = len(v)
        v += [[round(float(c), 4) for c in p[:3]] for p in pts]
        f += [[o + i for i in q] for q in FACES]

    def block(self, role, lo, hi, M=I, solid=True):
        """a box from lo to hi (x, y, z of the frame M), met by Jak unless solid is False"""
        lo, hi = np.asarray(lo, float), np.asarray(hi, float)
        G = M @ T(*((lo + hi) / 2))
        h = (hi - lo) / 2
        self.hexa(role, [G @ [x, y, z, 1] for x in (-h[0], h[0]) for y in (-h[1], h[1]) for z in (-h[2], h[2])])
        if solid:
            self.solids.append([(hi - lo).round(4).tolist(), G.round(5).tolist()])

    def sloped(self, role, xa, xb, z0, z1, bottom, top, M=I):
        """a block from z0 to z1 whose bottom and top lines go from bottom[0] to bottom[1], top[0] to top[1]"""
        self.hexa(role, [M @ [x, (bottom if y == 0 else top)[0 if z == z0 else 1], z, 1]
                         for x in (xa, xb) for y in (0, 1) for z in (z0, z1)])

    def prism(self, role, n, r, y0, y1, C, M=I):
        """an upright n-sided prism of radius r round the point C (a pillar)"""
        v, f = self.parts[self.st[role]]
        o = len(v)
        ring = [(C[0] + r * math.cos(2 * math.pi * (k + 0.5) / n), C[2] + r * math.sin(2 * math.pi * (k + 0.5) / n)) for k in range(n)]
        v += [[round(float(c), 4) for c in (M @ [x, y, z, 1])[:3]] for y in (y0, y1) for x, z in ring]
        f += [[o + k for k in range(n)][::-1], [o + n + k for k in range(n)]]
        f += [[o + k, o + (k + 1) % n, o + n + (k + 1) % n, o + n + k] for k in range(n)]

    # ---------------------------------------------------------------- the zone's pieces
    def piece(self, name, x, y, z, yaw=0.0, M=I, size=None, scale=1.0):
        """the zone's piece, the middle of its foot at (x, y, z) of M (size: its box made x, y, z m;
        scale: the same way every way)"""
        k = kit(self.st["level"])
        lo, hi = k.bounds[name]
        sc = S(*(np.asarray(size) / np.maximum(hi - lo, 0.01))) if size is not None else S(scale)
        m = M @ T(x, y, z) @ R(yaw) @ sc @ T(-(lo[0] + hi[0]) / 2, -lo[1], -(lo[2] + hi[2]) / 2)
        self.pieces.append([name, m.round(5).tolist(), "jak3", self.st["level"]])

    # ---------------------------------------------------------------- stairs
    def wall(self, M, xa, xb, z0, z1, a, b, bottom=0.0):
        """a side wall from z0 to z1 of M, x from xa to xb, its top 1.2 m over a line rising from a to b,
        capped, its foot at `bottom` (or a line from bottom[0] to bottom[1]); met as one solid per step's
        length"""
        b0, b1 = bottom if isinstance(bottom, tuple) else (bottom, bottom)
        t0, t1 = a + OVER, b + OVER
        self.sloped("wall", xa, xb, z0, z1, (b0, b1), (t0 - CAP, t1 - CAP), M)
        self.sloped("cap", xa - 0.1, xb + 0.1, z0, z1, (t0 - CAP, t1 - CAP), (t0, t1), M)
        k = max(1, round((z1 - z0) / DEPTH))
        for i in range(k):
            za, zb = z0 + i * (z1 - z0) / k, z0 + (i + 1) * (z1 - z0) / k
            mid = t0 + (t1 - t0) * (i + 0.5) / k
            lo = min(b0 + (b1 - b0) * i / k, b0 + (b1 - b0) * (i + 1) / k)    # the lower end's foot
            self.solids.append([[xb - xa, mid - lo, zb - za], (M @ T((xa + xb) / 2, (lo + mid) / 2, (za + zb) / 2)).round(5).tolist()])

    def flight(self, M, n, y0=0.0, w=WIDTH, walls=(True, True)):
        """n steps up along +z of M from its origin (their foot, y0 high), w wide; a side wall on the
        left (-x) and the right (+x) where `walls` says"""
        for i in range(n):
            top = y0 + (i + 1) * RISE
            self.block("step", (-w / 2, 0, i * DEPTH), (w / 2, top, (i + 1) * DEPTH), M)
            self.checks.append([*(M @ [0, 0, (i + 0.5) * DEPTH, 1])[[0, 2]].round(3).tolist(), top])
        for side, on in zip((-1, 1), walls):
            if on:
                xa, xb = sorted((side * w / 2, side * (w / 2 + WALL)))
                self.wall(M, xa, xb, 0, n * DEPTH, y0, y0 + n * RISE)
        return n * DEPTH

    def raised(self, M, n, y0, w, thick=1.0):
        """n steps up along +z of M from y0 high, w wide, held up, open underneath: each step a block
        `thick` deep, a sloped slab under them, a balustrade on each side, and every third step a post
        under each balustrade with a beam across between them"""
        L, xo = n * DEPTH, w / 2 + WALL
        yb = lambda z: y0 + z * RISE / DEPTH - thick - 0.4     # the slab's underside
        for i in range(n):
            top = y0 + (i + 1) * RISE
            self.block("step", (-w / 2, top - thick, i * DEPTH), (w / 2, top, (i + 1) * DEPTH), M)
            self.checks.append([*(M @ [0, 0, (i + 0.5) * DEPTH, 1])[[0, 2]].round(3).tolist(), top])
        # the slab: from 0.4 m under the steps' undersides to just under their treads (a clean slope)
        up = thick + 0.4 - RISE / 2
        self.sloped("wall", -xo, xo, 0, L, (yb(0), yb(L)), (yb(0) + up, yb(L) + up), M)
        th = math.atan2(n * RISE, L)
        self.solids.append([[2 * xo, up * math.cos(th), math.hypot(L, n * RISE)],
                            (M @ T(0, (yb(0) + yb(L) + up) / 2, L / 2) @ RX(-math.degrees(th))).round(5).tolist()])
        for sx in (-1, 1):
            xa, xb = sorted((sx * w / 2, sx * xo))
            self.wall(M, xa, xb, 0, L, y0, y0 + n * RISE, bottom=(yb(0), yb(L)))
        for j in range(2, n, 3):
            z = j * DEPTH
            for sx in (-1, 1):
                self.post(M, sx * (w / 2 + WALL / 2), z, yb(z) + 0.3, w=1.0, lamp=False)
            self.block("post", (-xo - 0.1, yb(z) - 0.7, z - 0.4), (xo + 0.1, yb(z) + 0.15, z + 0.4), M)
        return L

    def landing(self, M, x0, x1, z0, z1, y, walls=()):
        """a landing x0..x1, z0..z1 of M, its floor at y; walls ("-x", "+x", "-z", "+z") round it, outside
        its floor (the "-z"/"+z" ones over the corners)"""
        self.block("wall", (x0, 0, z0), (x1, y - SLAB, z1), M, solid=False)
        self.block("floor", (x0, y - SLAB, z0), (x1, y, z1), M, solid=False)
        self.solids.append([[x1 - x0, y, z1 - z0], (M @ T((x0 + x1) / 2, y / 2, (z0 + z1) / 2)).round(5).tolist()])
        self.checks.append([*(M @ [(x0 + x1) / 2, 0, (z0 + z1) / 2, 1])[[0, 2]].round(3).tolist(), y])
        X0 = x0 - WALL if "-x" in walls else x0
        X1 = x1 + WALL if "+x" in walls else x1
        for side in walls:
            if side == "-x":
                self.wall(M, x0 - WALL, x0, z0, z1, y, y)
            elif side == "+x":
                self.wall(M, x1, x1 + WALL, z0, z1, y, y)
            else:   # along x: the wall turned so that its length runs along local z
                z = z0 - WALL / 2 if side == "-z" else z1 + WALL / 2
                self.wall(M @ T((X0 + X1) / 2, 0, z) @ R(90), -WALL / 2, WALL / 2, -(X1 - X0) / 2, (X1 - X0) / 2, y, y)

    def post(self, M, x, z, top, w=POST, lamp=True):
        """a post w x w m round (x, z) of M up to `top`, capped, the zone's lamp on it; or its newel"""
        if self.st["newel"]:
            self.piece(self.st["newel"], x, 0, z, 0, M, size=(w + 0.3, top, w + 0.3))
            return
        self.block("post", (x - w / 2, 0, z - w / 2), (x + w / 2, top - CAP, z + w / 2), M)
        self.block("cap", (x - w / 2 - 0.15, top - CAP, z - w / 2 - 0.15), (x + w / 2 + 0.15, top, z + w / 2 + 0.15), M)
        if lamp:
            self.lamp(M, x, top, z)

    def lamp(self, M, x, y, z):
        if self.st["lamp"]:
            self.piece(self.st["lamp"], x, y, z, 0, M, scale=self.st["lamp_scale"])

    def wedge(self, role, C, a0, a1, ra, rb, bottom, top, solid=True):
        """the block between the angles a0 and a1 round C, ra to rb m from it; met as boxes about 2 m long
        radially, each as wide as the wedge at its outer end (a box's corners overlap its neighbours a
        little, never leave a gap between them)"""
        pt = lambda a, r: C + r * np.array([-math.cos(math.radians(a)), 0.0, math.sin(math.radians(a))])
        self.hexa(role, [pt(a, r) + [0, y, 0] for r in (ra, rb) for y in (bottom, top) for a in (a0, a1)])
        if solid:
            M = turned(C, (a0 + a1) / 2)
            k = max(1, math.ceil((rb - ra) / 2.0))
            for i in range(k):
                r0, r1 = ra + i * (rb - ra) / k, ra + (i + 1) * (rb - ra) / k
                w = 2 * r1 * math.sin(math.radians(abs(a1 - a0) / 2)) + 0.02
                self.solids.append([[r1 - r0, top - bottom, w], (M @ T(-(r0 + r1) / 2, (bottom + top) / 2, 0)).round(5).tolist()])

    def winders(self, C, a0, n, da, ri, ro, y0, thick=None, wall=True, rise=RISE):
        """n steps turning round the point C by da degrees each from the angle a0 (0: across +z, going up
        along +z, C on their right), ri to ro m from C, the first one's top y0 + rise; each a block from
        the ground (thick None) or `thick` m deep; a wall round their outside (rise 0: a landing)"""
        for k in range(n):
            a = a0 + k * da
            top = y0 + (k + 1) * rise
            bottom = 0.0 if thick is None else max(0.0, top - thick)
            self.wedge("step", C, a, a + da, ri, ro, bottom, top)
            self.checks.append([*(turned(C, a + da / 2) @ [-(ri + ro) / 2, 0, 0, 1])[[0, 2]].round(3).tolist(), top])
            if wall:
                self.wedge("wall", C, a, a + da, ro, ro + WALL, bottom, top + OVER - CAP)
                self.wedge("cap", C, a, a + da, ro - 0.1, ro + WALL + 0.1, top + OVER - CAP, top + OVER, solid=False)

    def recipe(self, shape, desc):
        v = np.array([p for vs, _ in self.parts.values() for p in vs])
        lo, hi = v.min(0), v.max(0)
        size = hi - lo
        st = self.st
        return dict(kind="stairs", zone=self.zone, game="jak3", level=st["level"], pivot=[0.0, 0.0, 0.0],
                    desc=f"{desc}, in {st['whose']} textures: {size[0]:.0f} x {size[2]:.0f} m, {self.top:g} m up. "
                         "Its origin is the foot of its first flight, in the middle of its width; it goes up along +z",
                    pieces=self.pieces, meshes=[[vs, fs, tex, "jak3", st["level"]] for tex, (vs, fs) in self.parts.items()],
                    solids=self.solids, checks=self.checks)


# ================================================================ the shapes
def straight(zone):
    s = Stairs(zone)
    n, w = 14, WIDTH
    L = s.flight(I, n)
    H = s.top = n * RISE
    s.landing(I, -w / 2, w / 2, L, L + w, H, ("-x", "+x"))
    for sx in (-1, 1):
        x = sx * (w / 2 + WALL / 2)
        s.post(I, x, E, OVER + 0.9)
        s.post(I, x, L + w - E, H + OVER + 0.9)
    return s.recipe("straight", f"A straight flight of {n} steps between its side walls, to a landing that leads on ahead")


def l_turn(zone):
    s = Stairs(zone)
    n1, n2, w = 8, 8, WIDTH
    L1 = s.flight(I, n1)
    H1 = n1 * RISE
    s.landing(I, -w / 2, w / 2, L1, L1 + w, H1, ("-x", "+z"))
    F2 = T(w / 2, 0, L1 + w / 2) @ R(90)          # the second flight along +x
    L2 = s.flight(F2, n2, H1)
    H = s.top = H1 + n2 * RISE
    s.landing(F2, -w / 2, w / 2, L2, L2 + w, H, ("-x", "+x"))
    e = WALL / 2
    for sx in (-1, 1):
        s.post(I, sx * (w / 2 + e), E, OVER + 0.9)
    s.post(I, -w / 2 - e, L1 + w + e, H1 + OVER + 0.9)                 # the landing's outer corner
    s.post(I, w / 2 + e, L1 - e, H1 + OVER + 0.9)                      # the inner corner
    for sx in (-1, 1):
        s.post(F2, sx * (w / 2 + e), L2 + w - E, H + OVER + 0.9)
    return s.recipe("l-turn", f"Stairs turning right round a square landing {H1:g} m up: {n1} steps, then {n2} more along +x "
                              "to a landing that leads on along +x")


def u_turn(zone):
    s = Stairs(zone)
    n, w, g = 8, WIDTH, WALL
    L = s.flight(I, n, walls=(True, False))
    H1 = n * RISE
    H = s.top = 2 * H1
    xr = w + g                                       # the second flight's middle
    s.wall(I, w / 2, w / 2 + g, 0, L, H, H1)         # the wall between them, over the higher one
    s.landing(I, -w / 2, xr + w / 2, L, L + w, H1, ("-x", "+x", "+z"))
    F2 = T(xr, 0, L) @ R(180)                        # the second flight back along -z
    s.flight(F2, n, H1, walls=(True, False))
    s.landing(F2, -w / 2, w / 2, L, L + w, H, ("-x", "+x"))
    e = WALL / 2
    s.post(I, -w / 2 - e, E, OVER + 0.9)
    for x in (-w / 2 - e, xr + w / 2 + e):
        s.post(I, x, L + w + e, H1 + OVER + 0.9)
    for sx in (-1, 1):
        s.post(F2, sx * (w / 2 + e), L + w - E, H + OVER + 0.9)
    return s.recipe("u-turn", f"A switchback: {n} steps to a half landing {H1:g} m up, {n} more back beside them to a landing "
                              "over the foot's side that leads on along -z")


def spiral(zone):
    s = Stairs(zone)
    rp, ro = 1.8, 7.0                          # the pillar's radius, the steps' outer one
    rm = (rp + ro) / 2                         # the walking line: the origin is on it
    per_turn, N = 20, 25
    da = 360.0 / per_turn
    C = np.array([rm, 0.0, 0.0])
    s.winders(C, 0.0, N, da, rp - 0.2, ro, 0.0, thick=1.0)
    H = s.top = N * RISE
    s.winders(C, N * da, 3, da, rp - 0.2, ro, H, thick=1.0, rise=0.0)   # the landing: three steps' room, open at its end
    s.prism("post", 12, rp, 0.0, H + OVER + 1.5, C)
    s.prism("cap", 12, rp + 0.35, H + OVER + 1.5, H + OVER + 1.9, C)
    for k in range(2):                          # Jak meets the pillar: two squares turned 45 degrees apart
        s.solids.append([[2 * rp * 0.92, H + OVER + 1.9, 2 * rp * 0.92], (T(C[0], (H + OVER + 1.9) / 2, C[2]) @ R(45 * k)).round(5).tolist()])
    s.lamp(I, C[0], H + OVER + 1.9, C[2])
    # posts under the first turn's outer edge, where no step passes under them
    for k in (6, 11, 16):
        a = (k + 0.5) * da
        x, z = (turned(C, a) @ [-(ro + WALL / 2), 0, 0, 1])[[0, 2]]
        s.post(I, x, z, (k + 1) * RISE - 1.0, w=1.0, lamp=False)
    return s.recipe("spiral", f"A spiral stair of {N} steps round a pillar, a turn and a quarter, {ro:g} m in radius, "
                              "its balustrade round the outside, to a landing that leads on from its end")


def fan(zone):
    s = Stairs(zone)
    n1, n2, n3, w = 5, 5, 5, WIDTH
    L1 = s.flight(I, n1)
    C = np.array([w / 2, 0.0, L1])               # the newel: the fan turns right round it
    s.winders(C, 0.0, n2, 90.0 / n2, 0.4, w, n1 * RISE)
    F3 = T(w / 2, 0, L1 + w / 2) @ R(90)
    y3 = (n1 + n2) * RISE
    L3 = s.flight(F3, n3, y3)
    H = s.top = y3 + n3 * RISE
    s.landing(F3, -w / 2, w / 2, L3, L3 + w, H, ("-x", "+x"))
    s.prism("post", 10, 0.9, 0.0, y3 + OVER + 0.9 - CAP, C)
    s.prism("cap", 10, 1.15, y3 + OVER + 0.9 - CAP, y3 + OVER + 0.9, C)
    s.solids.append([[1.6, y3 + OVER + 0.9, 1.6], T(C[0], (y3 + OVER + 0.9) / 2, C[2]).round(5).tolist()])
    s.lamp(I, C[0], y3 + OVER + 0.9, C[2])
    e = WALL / 2
    for sx in (-1, 1):
        s.post(I, sx * (w / 2 + e), E, OVER + 0.9)
        s.post(F3, sx * (w / 2 + e), L3 + w - E, H + OVER + 0.9)
    return s.recipe("fan", f"Stairs turning right in a curve: {n1} steps, {n2} fanning round a newel post, {n3} along +x "
                           "to a landing that leads on along +x")


def imperial(zone):
    s = Stairs(zone)
    W1, W2 = 8.0, 5.0
    n1, n2 = 10, 10
    L1 = s.flight(I, n1, w=W1)
    H1 = n1 * RISE
    H = s.top = H1 + n2 * RISE
    D = W1                                        # the half landing, as deep as the wide flight
    xs = W1 / 2 + 2 * WALL + W2 / 2               # the return flights' middles, their balustrade beside its wall
    X = xs + W2 / 2
    Xo = X + WALL
    s.landing(I, -X, X, L1, L1 + D, H1, ("-x", "+x", "+z"))
    for sx in (-1, 1):                            # the return flights, on posts and beams
        s.raised(T(sx * xs, 0, L1) @ R(180), n2, H1, W2)
    # the gallery at the top, over the wide flight's foot: a slab on posts and beams, open underneath
    B = H - 1.0
    s.block("wall", (-Xo, B, -W2), (Xo, H - SLAB, 0), solid=False)
    s.block("floor", (-Xo, H - SLAB, -W2), (Xo, H, 0), solid=False)
    s.solids.append([[2 * Xo, H - B, W2], T(0, (B + H) / 2, -W2 / 2).round(5).tolist()])
    s.checks += [[x, -W2 / 2, H] for x in (-xs, 0.0, xs)]
    s.wall(T(0, 0, -W2 - WALL / 2) @ R(90), -WALL / 2, WALL / 2, -Xo, Xo, H, H, bottom=B)          # before it
    s.wall(T(0, 0, WALL / 2) @ R(90), -WALL / 2, WALL / 2, -W1 / 2 - WALL, W1 / 2 + WALL, H, H, bottom=B)  # over the flight
    for x in (-Xo + WALL / 2, -W1 / 2 - WALL / 2, W1 / 2 + WALL / 2, Xo - WALL / 2):
        s.block("post", (x - 0.4, B - 0.7, -W2 - WALL), (x + 0.4, B + 0.15, 0.4))                  # beams under it
    s.block("post", (-Xo, B - 0.7, -W2 - WALL), (Xo, B + 0.15, -W2))
    e = WALL / 2
    for sx in (-1, 1):
        s.post(I, sx * (X + e), L1 + D + e, H1 + OVER + 0.9)
        s.post(I, sx * (Xo - e), -W2 - e, H + OVER + 0.9)
        s.post(I, sx * (W1 / 2 + e), -W2 - e, H + OVER + 0.9, lamp=False)
        s.post(I, sx * (W1 / 2 + e), E, H + OVER + 0.9)
    return s.recipe("imperial", f"An imperial stair: an {W1:g} m wide flight of {n1} steps to a landing {H1:g} m up, two flights of "
                                f"{n2} going back on either side, on posts and beams, to a gallery on pillars over its foot, open "
                                "at both ends")


def pyramid(zone):
    s = Stairs(zone)
    n, P, w = 12, 12.0, WIDTH                     # steps a flight, the platform's side, a flight's width
    H = s.top = n * RISE
    L = n * DEPTH
    zc = L + P / 2                                # the platform's middle
    s.landing(I, -P / 2, P / 2, L, L + P, H)
    # a flight up each side to its edge, the front one's foot at the origin
    for F in (I, T(0, 0, 2 * zc) @ R(180), T(-zc, 0, zc) @ R(90), T(zc, 0, zc) @ R(-90)):
        s.flight(F, n)
        for sx in (-1, 1):
            s.post(F, sx * (w / 2 + WALL / 2), E, OVER + 0.9, lamp=False)
            # the platform's edge on either side of the flight: a wall from its side wall to the corner
            a, b = sorted((sx * (w / 2 + WALL), sx * P / 2))
            s.wall(F @ T(0, 0, L + WALL / 2) @ R(90), -WALL / 2, WALL / 2, a, b, H, H, bottom=H)
    for sx in (-1, 1):
        for sz in (-1, 1):
            s.post(I, sx * (P / 2 - WALL / 2), zc + sz * (P / 2 - WALL / 2), H + OVER + 0.9)
    return s.recipe("pyramid", f"A platform {P:g} m square, a flight of {n} steps up each of its four sides, "
                               "a post at each corner")


SHAPES = {"straight": straight, "l-turn": l_turn, "u-turn": u_turn, "spiral": spiral, "fan": fan,
          "imperial": imperial, "pyramid": pyramid}
R_ = {f"prefab-{zone}-stairs-{shape}": make(zone) for zone in STYLES for shape, make in SHAPES.items()}

if __name__ == "__main__":
    with open(recipes_path("stairs"), "w", encoding="utf-8") as f:
        json.dump(R_, f)
    for k, v in R_.items():
        tris = sum(len(f) - 2 for m in v["meshes"] for f in m[1])
        print(f"{k:42s} {tris:5d} modeled triangles, {len(v['solids']):3d} solids, {len(v['pieces']):2d} pieces")
    print(len(R_), "stairs")
