"""Sandover Village (Jak II's village1 and sagehut, the village of The Precursor Legacy rebuilt): 40 prefabs
of the level's own pieces, ties and tfrag chunks.

    python recipes_sandover.py -> .cache/level-prefabs/recipes-sandover.json

Sandover's huts are not facade modules: each hut is one assembly (tfrag walls, roof underside, floor and
spire, unique to it; a cone of ~150 tile ties, beams, windows, door, deck ring or stone base). So the huts
are lifted whole, and new prefabs come from moving those assemblies and the level's repeatable pieces
(the pier's planks and piles, lamps, bales, barrels, palms)."""
import re
import numpy as np
from engine import lift, T, R, S, save_set, recipes_path, cached
from tfrag import TKit, tie_tris, tfrag_chunks

K = cached("sandover", lambda: TKit([("jak2", "village1"), ("jak2", "sagehut")]))

# the ground, the cliffs and what grows on them (never in a prefab: it floats once lifted)
GROUND = (r"boulder|^wall(large|med|tall|small)|^cliff|^ground|lil-bigrock|lil-rock|sand-rocks|^grass$|bushpalm|shrub-grass|"
          r"leafy-plant|cattail|beachrock|palm-leaf|palmtree|leafyground|vil-beach|rice|^sage-(wall|cliff|ground)|rob-grass|sage-grass|"
          r"jng-leafyground|beachrock-hole|haybale-tuft|sage-stain|^palm-01$")
# what furnishes a hut inside (hidden by its walls: left out to keep the triangles in budget)
INSIDE = (r"pillow|rug-01|bookrow|singlebook|map-0|picture-frame|shelfitems|shelfbooks|sagebookcase|bed-01|bedsheet|bedframe|"
          r"curtain|fireplace|cupsmall|bedpost|chisel|trunk-01|shelf-01|mayordesk|bookcover|roundpillow")
# the small things a hut has around it (props of their own here)
CLUTTER = r"feedbag|plantflower|bucket|barrel|planterbox|exotic-plant|palmplant|windowplanter|warpgate|portal"
NOIN = GROUND + "|" + INSIDE


def lifted(center, r, keep=None, drop=GROUND, height=40.0, below=3.0, level="village1"):
    return lift(K, center, r, keep=keep, drop=drop, height=height, below=below, level=level)


def moved(pieces, x=0.0, z=0.0, yaw=0.0, y=0.0):
    return [(p, T(x, y, z) @ R(yaw) @ m) for p, m in pieces]


def centred(pieces):
    """the pieces moved so that their box's middle is at x = z = 0, its bottom at y = 0"""
    lo, hi = K.box(pieces)
    c = (lo + hi) / 2
    return moved(pieces, -c[0], -c[2], 0, -lo[1])


def only(pieces, fn):
    return [(p, m) for p, m in pieces if fn(p, m)]


def on_floor(pieces, depth=2.5):
    """without what reaches more than `depth` m under the lowest wooden floor (poles standing on the rock
    under the hut): the hut stands on its own floor"""
    floor = min(K.box([(p, m)])[0][1] for p, m in pieces if "woodfloor" in p)
    return [(p, m) for p, m in pieces if K.box([(p, m)])[0][1] >= floor - depth]


R_ = {"_level": "village1"}


def add(name, kind, desc, pieces):
    R_[name] = dict(kind=kind, desc=desc, pieces=pieces)


# ---------------------------------------------------------------- the huts, as the village has them
HUTS = {  # the floor's middle (the stone base's foot) of the five huts of red tiles
    "a": (-58, 9, 33), "b": (-62, 9, -29), "c": (-21, 1, -75), "d": (-70, 9, 69), "e": (-128, 9, -19)}
HUT = {k: lifted(c, 18, drop=NOIN) for k, c in HUTS.items()}
add("sandover-hut-maps", "building", "A round hut of Sandover: white walls, red tiled roof and spire, its plank deck ring, barrels", HUT["a"])
add("sandover-hut-bird-keeper", "building", "A round hut of Sandover on its stone base, birdcages under its roof and potted palms", HUT["b"])
add("sandover-hut-farmer", "building", "The farmer's round hut of Sandover with its hay bales, barrels and feed sacks", HUT["c"])
add("sandover-hut-fisherman", "building", "The fisherman's round hut of Sandover: plank deck ring, fishing poles, nets, shark jaws, fish", HUT["d"])
add("sandover-hut-sculptor", "building", "The sculptor's round hut of Sandover: plank deck ring, stools and benches", HUT["e"])
add("sandover-windmill-house", "building", "Sandover's windmill: a tall plastered tower on a stone base, its sails, two small huts against it",
    lifted((-111, 9, 43), 24, height=48, drop=NOIN))
add("sandover-samos-hut", "building", "Samos' hut: stone walls under two thatched roofs, its decks, the sage's bamboo machine and the lookout pole",
    on_floor(lifted((-129, 33, 210), 26, height=75, below=2, drop=NOIN + "|" + CLUTTER)))
add("sandover-samos-hut-weathered", "building", "Samos' hut as Jak II found it: torn thatch, its decks, machine and scaffold (sagehut)",
    on_floor(lifted((1063, 37, -558), 30, height=75, below=4, drop=NOIN + "|" + CLUTTER + "|vil-bucket", level="sagehut")))

# ---------------------------------------------------------------- bridges, stairs
BRIDGE = r"plankwood|vil-rope|nubarrel|metalband|sages-rope"
add("sandover-rope-bridge", "decor", "A rope bridge of Sandover: planks hung between two pairs of banded posts, rope rails, 27 m",
    lifted((-95, 6, 112), 18, keep=BRIDGE, height=15, below=3))
add("sandover-rope-bridge-b", "decor", "The rope bridge to Samos' island: planks rising between banded posts, rope rails, 33 m",
    lifted((-108, 13, 160), 18, keep=BRIDGE, height=15, below=3))
add("sandover-steps-lamps", "decor", "A little arched footbridge of planks over a stream, a lamp at each corner",
    lifted((-68, 8, 8), 9, height=12, below=4))
add("sandover-steps-lamps-b", "decor", "A flat plank footbridge, a lamp at each corner",
    lifted((-99, 8, 9), 9, height=12, below=4))
PIER_C = (-36, 0, 78)
# (added after the piles' helpers below: the pier's piles shortened as the runs')

# ---------------------------------------------------------------- props
_boat = K.of("^fishermanboat$")[0]
add("sandover-fishing-boat", "decor", "The fisherman's boat, upright", [(_boat[0], S(float(np.linalg.norm(_boat[1][:3, 0]))))])
add("sandover-fountain", "decor", "The village's stone fountain with its ring of wooden posts", lifted((-105, 8, 73), 7, height=10, below=3))
add("sandover-oracle", "decor", "The Precursor oracle: the carved head with its glowing eyes (set it against a cliff)",
    lifted((89, 15, 20), 12, height=25, below=5, keep=r"precursor|oracle"))
add("sandover-rice-paddy", "decor", "Sandover's terraced rice paddies: rice plants in their soil, wooden edgings",
    lifted((65, -5, -142), 40, height=40, below=10, keep=r"plank3|riceplant|rice-soil", drop=r"^$"))
HAY = r"haybale-block"
add("sandover-haystack", "decor", "Hay bales in a row and a stack, by the farmer's hut", lifted((-6, 0, -74), 6, height=8, below=3, keep=HAY))
add("sandover-haystack-b", "decor", "Hay bales stacked in a small pyramid", lifted((-26, 2, -81), 6, height=8, below=3, keep=HAY))
add("sandover-barrels", "decor", "Barrels grouped by the farmer's hut", lifted((-28, 1, -72), 4, height=3, below=3, keep=r"barrel"))
add("sandover-feed-sacks", "decor", "Feed sacks piled on Samos' deck", lifted((-156, 32, 207), 5, height=8, below=3, keep=r"feedbag|barrel"))
add("sandover-fish-drying-rack", "decor", "Fish hung to dry on a rope between wooden posts",
    lifted((-54.5, 9, 87), 5, height=8, below=2, keep=r"hut-post|fish"))
add("sandover-potted-palms", "decor", "Potted palms and planters on Samos' deck",
    lifted((-109, 33, 216), 5, height=8, below=3, keep=r"palmplant|planterbox|exotic|plantflower"))
LAMP = lifted((-37, 10, -6), 5, height=10, below=3, keep=r"outdoor-light|pegs")
LAMP1 = [(p, T(1.43, 0, -2.5) @ m) for p, m in LAMP if m[2, 3] > 0]   # one lamp on its stake, at the origin
add("sandover-path-lamps", "decor", "Four lamps on wooden stakes lining a path, 6 m across and 18 m long",
    sum((moved(LAMP1, x, z, yaw) for x in (-3, 3) for z, yaw in ((0, 0), (9, 0), (18, 0))), []))


# ---------------------------------------------------------------- palms: the level's tfrag palms (trunk, fronds, beard)
def palm_trees():
    items = [(p, m) for p, m, lv in K.copies if lv == "village1" and re.search(r"palm-leaf|palmtree|^palm-01$", p)]
    boxes = [K.box([x]) for x in items]
    lab = list(range(len(items)))

    def f(i):
        while lab[i] != i:
            i = lab[i]
        return i
    for i in range(len(items)):
        for j in range(i):
            a, b = boxes[i], boxes[j]
            if np.all(a[0] - 0.3 <= b[1]) and np.all(b[0] - 0.3 <= a[1]):
                lab[f(i)] = f(j)
    g = {}
    for i in range(len(items)):
        g.setdefault(f(i), []).append(items[i])
    return list(g.values())


PALMS = palm_trees()


def palm(lo):
    return min(PALMS, key=lambda c: np.linalg.norm(K.box(c)[0] - np.array(lo)))


add("sandover-palm-tree", "decor", "A palm tree of Sandover: a curved trunk, its fronds", palm((-116, 9, 59)))
add("sandover-palm-tree-b", "decor", "Two palm trees of Sandover growing from one spot", palm((-136, 8, 85)))
add("sandover-palm-tree-tall", "decor", "A tall palm tree of Sandover, its trunk bent", palm((-177, 32, 211)))
add("sandover-palm-tree-leaning", "decor", "A palm tree of Sandover, its crown leaning", palm((-105, 51, -73)))
add("sandover-palm-grove", "decor", "A grove of three palm trees of Sandover, 25 m across",
    centred(palm((-116, 9, 59))) + moved(centred(palm((-136, 8, 85))), 13, 6, 120) + moved(centred(palm((-177, 32, 211))), -4, 14, 200))


# ---------------------------------------------------------------- composed: the pier's straight run, repeated
# its run (planks across every 2.09 m, two stringers, piles in pairs 6 to 9 m apart) as the pier lays it at
# the sea's level: 8 planks a module, 16.72 m; a module's first pile pair is the previous one's last
_pier = lifted(PIER_C, 24, keep=r"^vil1-plank1$|^vil1-plank2$|^vil1-roofsupport$", height=20, below=11)
RUN = [(p, m) for p, m in _pier if 6.0 < m[2, 3] < 22.5 and -1 < m[0, 3] < 9 and m[1, 3] < 3]
FIRST_PILES = [(p, T(0, 0, 5.76 - m[2, 3]) @ m) for p, m in RUN if p == "vil1-roofsupport" and 11 < m[2, 3] < 13]
MOD, WIDE = 16.72, 6.4


def short_pile(p, m, bottom=-2.3):
    """a pile of the pier shortened along its own length to stand `bottom` m under the water's level (the
    pier's go 11 m down, under the sea): its top kept, 1 m above the planks"""
    lo, hi = K.box([(p, m)])
    k = int(np.argmax(np.abs(m[1, :3])))                  # its local axis along the height
    f = (hi[1] - bottom) / (hi[1] - lo[1])
    sk = np.eye(4); sk[k, k] = f
    m2 = m @ sk
    return T(0, hi[1] - K.box([(p, m2)])[1][1], 0) @ m2


def walk(n, x=0.0, piles_left=True, short=True):
    """n modules of the pier's run along +z (piles_left: the left row of piles, x of about 0.3); short:
    its piles 4.8 m under the planks' top (a walk on land or in shallows), else 11 m as the pier's"""
    out = []
    for k in range(n):
        out += [(p, T(x, 0, k * MOD) @ m) for p, m in RUN]
    out += [(p, T(x, 0, 0) @ m) for p, m in FIRST_PILES]
    if not piles_left:
        out = [(p, m) for p, m in out if not (p == "vil1-roofsupport" and m[0, 3] < 3)]
    if short:
        out = [(p, short_pile(p, m) if p == "vil1-roofsupport" else m) for p, m in out]
    return out


def platform(nx, nz):
    return sum((walk(nz, i * WIDE, i == 0) for i in range(nx)), [])


_pier_all = only(lifted(PIER_C, 24, keep=r"^vil1-plank|planktie|roofsupport", height=13, below=11), lambda p, m: -18 < m[0, 3] < 10)
add("sandover-pier", "decor", "Sandover's fishing pier: planks on pointed piles stepping down in a zigzag from an 11 m bank to the water",
    [(p, short_pile(p, m) if p == "vil1-roofsupport" and K.box([(p, m)])[0][1] < -2.3 else m) for p, m in _pier_all])
add("sandover-boardwalk", "decor", "A straight run of Sandover's pier: planks across on pointed piles, 17 m, the deck 4.8 m up", walk(1))
add("sandover-boardwalk-long", "decor", "A long straight run of Sandover's pier, 33 m", walk(2))
add("sandover-boardwalk-very-long", "decor", "A very long straight run of Sandover's pier, 50 m", walk(3))
def branch(n, side):
    """n modules leaving the end of walk(1) sideways (side +1: toward +x, -1: toward -x), on the last
    6.4 m of that run: its first planks butt against the run's planks"""
    run = walk(1)
    planks = [(p, m) for p, m in run if p == "vil1-plank1"]
    plo, phi = K.box(planks)
    zc = phi[2] - WIDE / 2 - 0.3                 # the middle of the run's last 6.4 m
    b = [(p, m) for p, m in walk(n) if not (p == "vil1-roofsupport" and m[2, 3] < 7)]   # its first piles: the run's
    blo, bhi = K.box([(p, m) for p, m in b if p == "vil1-plank1"])
    bx = (blo[0] + bhi[0]) / 2
    b = [(p, T(-bx, 0, -blo[2]) @ m) for p, m in b]
    return moved(b, phi[0] - 0.2, zc, 90) if side > 0 else moved(b, plo[0] + 0.2, zc, -90)


add("sandover-boardwalk-corner", "decor", "A corner of Sandover's pier: a run of planks on piles turning at a right angle, 17 + 17 m",
    walk(1) + branch(1, 1))
add("sandover-boardwalk-t", "decor", "A T of Sandover's pier: a run of planks on piles branching both ways at its end",
    walk(1) + branch(1, 1) + branch(1, -1))
add("sandover-stilt-platform", "decor", "A platform on stilts: three runs of the pier side by side, 19 x 17 m", platform(3, 1))
add("sandover-stilt-platform-large", "decor", "A large platform on stilts: three runs of the pier side by side, 19 x 33 m", platform(3, 2))

# a hut on stilts: the bird keeper's hut, without its stone base and props, on a platform of the pier
DECK_Y = 2.16 + 0.35            # the planks' top
_hb = only(HUT["b"], lambda p, m: not re.search(r"stonebase|plank-ramp|" + CLUTTER + r"|birdcage|binoculars|bench-01|stool", p))
_hb_floor = min(m[1, 3] for p, m in _hb if p.startswith("vil-woodfloor"))
_plat = platform(4, 2)
_pc = (K.box(_plat)[0] + K.box(_plat)[1]) / 2
_hut_on = moved(centred(_hb), _pc[0], _pc[2], 0, DECK_Y - (_hb_floor - K.box(_hb)[0][1]))
add("sandover-stilt-hut", "building", "A round hut of Sandover on a platform of planks on pointed piles, 4.8 m up",
    _plat + _hut_on)

# a fishing dock: a long run of the pier, the boat moored along it, fish drying, barrels at its head
_dock = walk(2)
_boat_up = R_["sandover-fishing-boat"]["pieces"]
add("sandover-fishing-dock", "decor", "A fishing dock: a run of the pier on pointed piles, the fisherman's boat moored along it, fish drying, barrels on the planks",
    _dock + moved(centred(_boat_up), 12.5, 20, 0, -1.0)
    + moved(centred(R_["sandover-fish-drying-rack"]["pieces"]), 4, 28, 90, DECK_Y)
    + moved(centred(R_["sandover-barrels"]["pieces"]), 4, 8, 0, DECK_Y))

# a farmyard: the farmer's bales, barrels and sacks gathered on 20 m
add("sandover-farmyard", "decor", "A farmyard: hay bales in rows and stacked, barrels and feed sacks",
    moved(centred(R_["sandover-haystack"]["pieces"]), -6, 0) + moved(centred(R_["sandover-haystack-b"]["pieces"]), 5, -3, 30)
    + moved(centred(R_["sandover-barrels"]["pieces"]), 6, 7) + moved(centred(R_["sandover-feed-sacks"]["pieces"]), -3, 9, 60))

# a village square: the fountain, lamps at its corners, potted palms
add("sandover-village-square", "decor", "A village square: the stone fountain, a lamp on a stake at each corner, potted palms",
    centred(R_["sandover-fountain"]["pieces"]) + sum((moved(LAMP1, x, z) for x in (-9, 9) for z in (-9, 9)), [])
    + moved(centred(R_["sandover-potted-palms"]["pieces"]), 0, 13))

# ---------------------------------------------------------------- the beach's grassy rocks and boulders, fences, stone bases
# (added: what the village has that the first prefabs lacked)
SOIL = (r"vil-beach|rice|sand-rocks|lil-rock-|cattail|beachrock-hole|haybale-tuft|^vil1-plank|planktie|roofsupport|"
        r"plankwood|vil-rope|nubarrel|metalband|sages-rope|outdoor-light|pegs|bamboo|hut-post|fishermanboat|"
        r"palm-leaf|palmtree|^palm-01$")


PLANT = r"^grass$|shrub|leafy-plant|exotic|plantflower|palmplant|bushpalm"


def islet(c, r, height=30.0, below=15.0, drop=""):
    """a rock of the beach where the village has it: its cliff pieces, the grass and plants on it (not
    those of the ground around, left in the air once lifted)"""
    out = lifted(c, r, drop=SOIL + drop, height=height, below=below)
    rocks = [K.box([x]) for x in out if not re.search(PLANT, x[0])]

    def on_rock(x):
        lo, hi = K.box([x])
        cx, cz = (lo[0] + hi[0]) / 2, (lo[2] + hi[2]) / 2
        return any(rl[0] - 0.5 < cx < rh[0] + 0.5 and rl[2] - 0.5 < cz < rh[2] + 0.5 and rl[1] - 0.5 < lo[1] < rh[1] + 1.0
                   for rl, rh in rocks)
    return [x for x in out if not re.search(PLANT, x[0]) or on_rock(x)]


add("sandover-grassy-rock", "decor", "A rock of Sandover's beach in three ledges, grass and plants on each, 20 m high",
    islet((63, 4, -80), 13))
add("sandover-grassy-rock-b", "decor", "A wide rock of Sandover's beach, two grassy ledges and potted plants on top",
    islet((-113, 2, -42), 12))
add("sandover-grassy-rock-c", "decor", "A rock of Sandover's beach, low and wide, its grassy top in steps",
    islet((-22, 2, -7), 12, drop=r"|exotic-plant"))
add("sandover-grassy-rock-low", "decor", "A low rock of Sandover's beach, two grassy steps by the shore",
    islet((-68, 2, 97), 10))
add("sandover-grassy-rock-d", "decor", "A rock of Sandover's beach by the stream, two grassy ledges",
    islet((-92, 2, -7), 10))
add("sandover-mossy-boulders", "decor", "Round boulders of Sandover's beach piled in a heap at the foot of the cliffs, 13 m",
    lifted((10, -2, 7), 8, keep=r"^lil-bigrock", drop=r"^$", height=10, below=3))

# fences: wooden posts and rails along the path to Samos' bridge; posts and crossed poles along the rice paddies
add("sandover-wooden-fence", "decor", "A wooden fence of Sandover: posts and rails along a path, as on the way to Samos' bridge, 22 m",
    lifted((-150, 33, 166), 12, keep=r"^vil1-hut-post$", height=6, below=6))
add("sandover-paddy-fence", "decor", "A fence of Sandover's rice paddies: wooden posts and crossed poles along the edge of the field, 40 m",
    lifted((21, 1, -113), 19, keep=r"^vil1-hut-post$|^vil1-roofsupport$", height=6, below=2))

# the huts' foundations: the farmer's ring of stones, its wooden floor and deck ring; the windmill's terrace
add("sandover-hut-stone-base", "decor", "The round stone base of a Sandover hut, its wooden floor and the planks of its deck ring, 30 m across",
    lifted((-21, 1, -75), 12, keep=r"stonebase|woodfloor|upperdeck-trim", drop=r"^$", height=4, below=3))
add("sandover-stone-terrace", "decor", "The wide stone terrace the windmill stands on: a ring of stones, its wooden floor, deck planks and two ramps, 45 m across",
    lifted((-111, 9, 43), 20, keep=r"stonebase|woodfloor|upperdeck-trim|plank-ramp", drop=r"^$", height=4, below=3))


if __name__ == "__main__":
    out = {k: v for k, v in R_.items() if not k.startswith("_")}
    for k, v in out.items():
        v["pieces"] = centred(v["pieces"])
    save_set(out, K, recipes_path("sandover"))
    TT = {**tie_tris("jak2", "village1"), **tie_tris("jak2", "sagehut")}
    TF = {**{k: v[2] for k, v in tfrag_chunks("jak2", "village1").items()}, **{k: v[2] for k, v in tfrag_chunks("jak2", "sagehut").items()}}
    for k, v in out.items():
        lo, hi = K.box(v["pieces"]) if v["pieces"] else (np.zeros(3), np.zeros(3))
        tr = sum(TT.get(p) or TF.get(p, 0) for p, _ in v["pieces"])
        print(f"{k:34s} {v['kind']:9s} {len(v['pieces']):4d} pieces {tr:6d} tris size {(hi - lo).round(1)}")
    print(len(out), "prefabs")
