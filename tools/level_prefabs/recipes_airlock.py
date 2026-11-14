"""A bay of Haven's outer wall (ctywide, Jak 3) with Jak II's airlock through it and stairs from its
outer door down into the sea: prefab-j3-ctywide-citywall-airlock.

    python recipes_airlock.py -> .cache/level-prefabs/recipes-airlock.json
    python run_build.py airlock all 1 --headless

Built at the place of Haven's wall it was made for (the world's axes, the wall's face to the city, +z),
its origin PIVOT the wall's line under the airlock's middle: placed at PIVOT, yaw 0, its portals hold
the airlock's doors where the level has them (com-airlock-inner at (1048, 8, -3.5), com-airlock-outer
at (1048, 8, -36.5): objects of the editor, not in the prefab), their 12 x 12 m doorways exactly.
- The bay as ctywide builds it: a pillar at each end, the middle and top bands over it. Its foot
  (citywide-citywall-back-bottom) stops at two posts (the pillar at half its width, on the sea's
  course's pillar like the bay's own, their backs closed: the stairs look at them) framing the
  airlock: no piece of the wall crosses it.
- The airlock, Jak II's to Dead Town (ctyslumb) whole, at its own transforms: its room and portals
  (city-slumwall-05-10, -11), the plates closing its floor's middle and its dome's eye, the gate of
  Jak II's city wall its city portal opens through (citywide-tempwall-9's arch and stone, the wall
  around left out), the vines, posters, stains, grass and pebbles the game puts on them; the portals'
  sides, open in Jak II, closed by panels of its own bands outside (city-slumbase-wall-boarded,
  ruins-endblocks) and city-slumwall-05 inside. Its doors (four in Jak II) and its steam and lamp
  glows are the editor's objects.
- Nothing open: the foot's back (open to the sea in the game: the way under the city) closed by a
  face of its panels, the pillars' and posts' backs closed along their own edges, the wall's band
  closed behind the dome, a plinth under the whole airlock.
- Outside: a plinth under the outer portal, a landing before the door, 30 steps of 0.35 m down to 2 m
  under the sea (its surface y -0.2), in the port's stone (recipes_stairs' j3-ctyport style), a rail
  each side the Jetboard grinds in one go (one collision prism each, its top edges unbroken).
Jak meets the game's pieces by their own triangles (shape_collision; not their vines, decals and
grass), the foot by a prism of its profile, the panels, plinth, landing and steps by boxes. The
pieces keep their levels' lighting (og_tod, tod.py)."""
import json
import numpy as np
from engine import *
import tfrag
from recipes_stairs import Stairs, RISE, DEPTH, WALL, OVER, CAP

NAME = "prefab-j3-ctywide-citywall-airlock"
PIVOT = [1048.0, 0.0, -21.9]
W = "citywide-citywall-back-"
WZ = -21.9369                          # the wall's line (ctywide's copies)
X_W, X_E = 993.8514, 1089.8514         # the bay's pillars
POST = 0.5                             # the posts: the pillar at half its width
P_W, P_E = 1034.2, 1061.8              # their sides just clear of the octagon's niches (x 1038.22, 1057.78)
FLOOR, SEA = 8.0, -0.2                 # the airlock's floor, the sea's surface
DOOR_OUT = -38.52                      # the outer door's face (com-airlock-outer's frame)
K3 = cached("kit-jak3-ctywide", lambda: Kit([("jak3", "ctywide")]))
HALF = float(K3.bounds[W + "bottom"][1][0])       # half the foot's length (44.94 m)
TURN = R(180)                          # the wall's pieces face +z (the city)

pieces, meshes, solids, FOOT = [], [], [], []


def put(p, M, game="jak3", level="ctywide", center=None, src=None, crop=None):
    """a piece of the game: [piece, matrix, game, level, tfrag center, where the level has it (its
    lighting, tod.py), crop (a tfrag chunk's faces in that box of its level)]"""
    pieces.append([p, np.asarray(M).round(5).tolist(), game, level,
                   None if center is None else np.asarray(center).round(4).tolist(),
                   None if src is None else np.asarray(src, float).round(3).tolist(), crop])


def solid(lo, hi):
    lo, hi = np.asarray(lo, float), np.asarray(hi, float)
    solids.append([(hi - lo).round(4).tolist(), T(*((lo + hi) / 2)).round(5).tolist()])


# ---------------------------------------------------------------- the bay
for x in (X_W, X_E):
    put(W + "bottom-pillar", T(x, 0.0005, WZ) @ TURN)
put(W + "mid-optimized", T(1089.8405, 25.0139, -27.2536) @ TURN)
put(W + "top-optimized", T(1089.8441, 48.9659, -30.7246) @ TURN)
for x in (P_W, P_E):
    for y in (0.0005, -25.9995):       # on the sea's course, as the bay's pillars stand on theirs
        put(W + "bottom-pillar", T(x, y, WZ) @ TURN @ S(POST, 1, 1))
# the pillars' backs: the pillar is a shell open to the sea (the game shows it from the city only);
# the posts framing the airlock's way out and the bay's pillars are seen from the stairs, so their backs
# are closed along the shell's own back edges (its vertices and UVs: u round the pillar, v 1 at its
# foot), Jak meeting them as drawn
BACK = [(8.5, 0.0, 6.27, 1.0), (7.44, 11.56, 8.39, 0.5), (6.33, 26.45, 10.38, 0.0), (5.88, 32.58, 6.56, 0.0),
        (5.44, 38.69, 2.73, 0.0)]                  # (half width, y, z, v) of citywide-citywall-back-bottom-pillar
for x, y, sx in ((P_W, 0.0005, POST), (P_W, -25.9995, POST), (P_E, 0.0005, POST), (P_E, -25.9995, POST),
                 (X_W, 0.0005, 1.0), (X_E, 0.0005, 1.0)):    # the posts, the bay's pillars over the sea
    Mp = T(x, y, WZ) @ TURN @ S(sx, 1, 1)
    vs, fs, uvs = [], [], []
    for (w0, y0_, z0, v0), (w1, y1_, z1, v1) in zip(BACK, BACK[1:]):
        q = [(-w0, y0_, z0, 3.0, v0), (w0, y0_, z0, 4.0, v0), (w1, y1_, z1, 4.0, v1), (-w1, y1_, z1, 3.0, v1)]
        fs.append([len(vs) + i for i in range(4)])
        vs += [(Mp @ [a, b, c, 1.0])[:3].round(4).tolist() for a, b, c, _, _ in q]
        uvs.append([(u, 1.0 - v) for *_, u, v in q])        # Blender's v: the glTF's turned
    meshes.append([vs, fs, "citywide-wall-brown-strip", "jak3", "ctywide", uvs, True])
# over the room, between the posts, the wall's band closed behind its dome (seen from the sea over the
# outer portal, from the city between the posts and the dome): the foot's top band (its greydrain,
# 9 m a repeat across, V 1 at its foot as on the foot) from the room's eaves (y 20) to the top band's
# underside (y 26.1, z -30), its ends in the posts; Jak meets it as drawn
LZ, LY0, LY1 = -30.3, 20.0, 26.1
lv = [[1037.0, LY0, LZ], [1059.0, LY0, LZ], [1059.0, LY1, LZ], [1037.0, LY1, LZ]]
meshes.append([lv, [[0, 1, 2, 3]], "citywide-wall-greydrain", "jak3", "ctywide",
               [[(-x / 9.0, 1.0 - (LY1 - y) / 6.56) for x, y, z in lv]], True])
# the foot from pillar to post, its ends in them. A battered face to the city, open behind: from the
# sea under it, between it and the sea's course, the way into the wall's hollow and through under the
# city; its back closed by a face (its grey panels, 18 m a panel across) from the sea's course's top to
# its own, and Jak meets it as a prism of its profile (its face, its top, that back) instead of its sheet
BACKZ = -27.77
# its profile (z, y), convex: its 1.6 m ledge at 18.75 m left out, out of Jak's reach
PROFILE = [(-16.1, 0.0), (-18.94, 9.12), (-21.47, 17.14), (-22.56, 25.31), (BACKZ, 26.08), (BACKZ, 0.08)]
for a, b in ((X_W, P_W), (P_E, X_E)):
    put(W + "bottom", T((a + b) / 2, -0.0043, -21.9351) @ TURN @ S((b - a) / (2 * HALF), 1, 1))
    bv = [[a, 0.08, BACKZ], [b, 0.08, BACKZ], [b, 26.08, BACKZ], [a, 26.08, BACKZ]]
    meshes.append([bv, [[0, 1, 2, 3]], "citywide-wall-grey", "jak3", "ctywide", [[(x / 18.0, y / 6.56) for x, y, z in bv]]])
    n = len(PROFILE)
    pv = [[x, y, z] for x in (a, b) for z, y in PROFILE]
    pf = [[i, (i + 1) % n, n + (i + 1) % n, n + i] for i in range(n)]
    pf += [[0, i, i + 1] for i in range(1, n - 1)] + [[n, n + i + 1, n + i] for i in range(1, n - 1)]
    FOOT.append([pv, pf])

# ---------------------------------------------------------------- the airlock, Jak II's whole
# Jak II's airlock to Dead Town in ctyslumb, as the game composes it: its room (city-slumwall-05-10,
# -11), the plates closing its floor's middle and its dome's eye (city-slumbase-wall-3-29, -30), the
# gate of the city's wall its city portal opens through (citywide-tempwall-9: its timber arch, the
# stone round it; the wall on either side left out, Haven's is here), and what the game hangs on the
# gate and leaves on the portal (vines, posters, stains, grass on the roof, pebbles on the floor).
# Not here: its three doors and its steam, spray and lamp glows (actors of the game, the editor's)
J2 = tfrag.tfrag_chunks("jak2", "ctyslumb")
REF = np.array([(J2["city-slumwall-05-10"][0][0] + J2["city-slumwall-05-10"][1][0]) / 2, J2["city-slumwall-05-10"][0][1],
                (J2["city-slumwall-05-10"][0][2] + J2["city-slumwall-05-10"][1][2]) / 2])   # its room's floor middle
AIR = T(1048.0, FLOOR, -20.0) @ R(90)  # Jak II's x (its city portal -x, Dead Town's +x) along the world's +z
W2 = AIR @ T(*-REF)                    # Jak II's world -> here
for name in ("city-slumwall-05-10", "city-slumwall-05-11", "city-slumbase-wall-3-29", "city-slumbase-wall-3-30"):
    lo, hi, _ = J2[name]
    c = (np.asarray(lo) + np.asarray(hi)) / 2
    put(name, W2 @ T(*c), "jak2", "ctyslumb", c)
GATE = [(REF + [-21.5, -5.0, -11.0]).round(3).tolist(), (REF + [-13.0, 22.0, 11.0]).round(3).tolist()]
lo, hi, _ = J2["citywide-tempwall-9"]
c = (np.asarray(lo) + np.asarray(hi)) / 2
put("citywide-tempwall-9", W2 @ T(*c), "jak2", "ctyslumb", c, crop=GATE)
J2K = cached("kit-jak2-ctyslumb-airlock", lambda: Kit([("jak2", "ctyslumb")]))
DRESS = []
for p, m, lv in J2K.copies:
    q = m[:3, 3] - REF
    # on the gate, the portal and the room: not the slums' ground before the gate
    if -21.5 < q[0] < 18.5 and abs(q[2]) < 11.0 and -1.0 < q[1] < 22.0 and not (q[0] < -18.3 and q[1] < 3.0):
        put(p, W2 @ m, "jak2", "ctyslumb", src=m[:3, 3])
        DRESS.append(p)

# the portals' sides, between their end jambs (x 1039.14..1042, 1054..1056.86; z -10..-2, -38..-30);
# outside the room's bands (6 m a repeat, as on its walls: boarded y 8..14, end blocks 14..20), inside
# its floor's city-slumwall-05; each a solid
TOP = 19.9                             # under the portal's roof (y 19.91..20)


panels = {}                            # texture -> [verts, faces, each face's UVs]


def quad(x, z0, z1, y0, y1, tex, uv):
    vs, fs, uvs = panels.setdefault(tex, ([], [], []))
    q = [[x, y0, z0], [x, y0, z1], [x, y1, z1], [x, y1, z0]]
    fs.append([len(vs) + i for i in range(4)])
    uvs.append([uv(*v) for v in q])
    vs += q


for z0, z1 in ((-9.95, -2.05), (-37.95, -30.05)):
    for x_out, x_in in ((1039.14, 1042.0), (1056.86, 1054.0)):
        # Blender's UVs (the glTF's v turned): the room's boarded band has v 0 at its top, end blocks at its foot
        quad(x_out, z0, z1, FLOOR, 14.0, "city-slumbase-wall-boarded", lambda x, y, z: (z / 6, 1 - (14.0 - y) / 6))
        quad(x_out, z0, z1, 14.0, TOP, "ruins-endblocks", lambda x, y, z: (z / 6, 1 - (y - 14.0) / 6))
        quad(x_in, z0, z1, FLOOR, TOP, "city-slumwall-05", lambda x, y, z: (z / 3.2, y / 3.2))
        solid((min(x_out, x_in), FLOOR, z0), (max(x_out, x_in), TOP, z1))
meshes += [[vs, fs, tex, "jak2", "ctyslumb", uvs] for tex, (vs, fs, uvs) in panels.items()]
solid((1042.0, FLOOR - 1.0, -38.0), (1054.0, FLOOR, -2.0))   # under the way from door to door

# ---------------------------------------------------------------- outside: plinth, landing, stairs
st = Stairs("j3-ctyport")
YB, N, D, WIDE = -26.0, 30, 8.0, 12.0  # blocks from the sea's course's foot; steps; landing; the door's width
y0 = SEA - 2.3 - YB                    # the lowest step's top 2 m under the surface
zf = DOOR_OUT - N * DEPTH - D          # the flight's foot, out at sea; it climbs along +z to the door
M = T(1048.0, YB, zf)
assert abs(YB + y0 + N * RISE - FLOOR) < 1e-6, "the landing at the airlock's floor"
L = st.flight(M, N, y0, WIDE, walls=(False, False))
H = y0 + N * RISE
st.landing(M, -WIDE / 2, WIDE / 2, L, L + D, H)
# the rails: each side's wall drawn whole (as Stairs.wall: the wall, its coping 0.1 m over each face)
# along the flight and the landing up to the portal's jambs; Jak and the Jetboard meet one prism per
# side along the coping's top, its long top edges unbroken from the landing down into the sea: the
# board grinds a collision edge (target-board.gc, edge-grab, target-board-ride-edge) and stops where
# it ends or where something stands in its way (probe-test); a box per step made a stair of short edges

ZE = DOOR_OUT + 0.52 - zf              # the landing's walls end at the jambs' face (z -38)
DEEP = 14.0                            # the prism's depth under the coping (its foot under the sea)
rails = []
for sx in (-1, 1):
    xa, xb = sorted((sx * WIDE / 2, sx * (WIDE / 2 + WALL)))
    t0, t1 = y0 + OVER, H + OVER
    st.sloped("wall", xa, xb, 0, L, (0.0, 0.0), (t0 - CAP, t1 - CAP), M)
    st.sloped("cap", xa - 0.1, xb + 0.1, 0, L, (t0 - CAP, t1 - CAP), (t0, t1), M)
    st.sloped("wall", xa, xb, L, ZE, (0.0, 0.0), (t1 - CAP, t1 - CAP), M)
    st.sloped("cap", xa - 0.1, xb + 0.1, L, ZE, (t1 - CAP, t1 - CAP), (t1, t1), M)
    prof = [(0.0, t0), (L, t1), (ZE, t1)]                       # (z, top) along the rail
    vs = [(M @ [x, t - d, z, 1.0])[:3].round(4).tolist() for z, t in prof for x in (xa, xb) for d in (0.0, DEEP)]
    fs = []
    for k in range(len(prof) - 1):
        a, b = 4 * k, 4 * (k + 1)          # per profile point: (xa top, xa foot, xb top, xb foot)
        fs += [[a, a + 2, b + 2, b], [a + 1, b + 1, b + 3, a + 3], [a, b, b + 1, a + 1], [a + 2, a + 3, b + 3, b + 2]]
    e = 4 * (len(prof) - 1)
    fs += [[0, 1, 3, 2], [e, e + 2, e + 3, e + 1]]
    rails.append([vs, fs])
for sx in (-1, 1):                     # posts ending the landing's walls by the portal's jambs
    st.post(M, sx * (WIDE / 2 + WALL / 2), L + D - 0.9, H + OVER + 0.9, lamp=False)
# the plinth under the whole airlock, from the landing to the inner door, as wide as the posts' feet
# (into them): nothing open under its floor; its top just under the portals' floor
st.block("wall", (1037.3, YB, DOOR_OUT), (1058.7, FLOOR - 0.05, -1.5))
solids += st.solids
meshes += [[vs, fs, tex, "jak3", "ctyport"] for tex, (vs, fs) in st.parts.items()]

R_ = {NAME: dict(
    kind="airlock", zone="j3-ctywide", game="jak3", level="ctywide", pivot=PIVOT, shape_collision=True,
    desc="A bay of Haven's outer wall (96 m between its pillars, 100 m high) with Jak II's airlock to Dead Town nested "
         "through it between two posts (its room, the gate of its city wall, their vines and posters), closed all round, and "
         "30 steps from its outer door down into the sea, their rails grindable. Its portals hold the doors "
         "com-airlock-inner (8 m up, 18.4 m along +z from its pivot) and com-airlock-outer (8 m up, 14.6 m along -z), "
         "which it leaves out",
    pieces=pieces, meshes=meshes, solids=solids, collision_meshes=rails + FOOT,
    drawn_only=[W + "bottom"])}

if __name__ == "__main__":
    with open(recipes_path("airlock"), "w", encoding="utf-8") as f:
        json.dump(R_, f)
    for k, v in R_.items():
        tris = sum(len(fc) - 2 for m in v["meshes"] for fc in m[1])
        print(f"{k}: {len(v['pieces'])} pieces, {tris} modeled triangles, {len(v['solids'])} solids, {len(rails)} rails")
    print("Jak II's dressing:", sorted(set(DRESS)), len(DRESS))
