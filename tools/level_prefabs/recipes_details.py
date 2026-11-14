"""The ground's details as prefabs: the pebbles, the damage of a road (dirt patches, cracks,
stains), the craters, the rubble and the tufts of grass each level lays on its own ground, taken
as the level groups them. The terrain tool lays a plain ground in a level's textures; these are
placed on it.

    python recipes_details.py -> .cache/level-prefabs/recipes-details.json
    python run_build.py details all 1 --headless --shots

Each prefab is one group of the level's own detail pieces (their meshes, textures, light), the
densest the level makes of that kind within a few meters, its foot at y 0. Names say what it is and
the game it comes from (prefab-jak3-old-slums-pebbles); its zone files it in the Prefabs panel."""
from engine import *

# (game, level, its zone in the Prefabs panel, its name's words) -> [(what, description, the pieces
# it gathers (regex), how far apart the level's copies of a group stand, how wide at most)]
SETS = [
    (("jak3", "ctysluma", "j3-ctysluma", "jak3-old-slums"), [
        ("pebbles", "Pebbles and small rocks of the old slums' streets, as they lie in the dirt",
         r"dirt-pebbles|crater-rock-02", 5.0, 14.0),
        ("road-damage", "The old slums' worn street: dirt patches, pebbles and the stains of a broken road",
         r"dirt-patch|dirt-pebbles|recessed-ground", 5.0, 18.0),
        ("grass-tufts", "Tufts of the old slums' dry cattail grass, growing where the street breaks",
         r"cattail-grass", 3.5, 12.0),
    ]),
    (("jak3", "ctyport", "j3-ctyport", "jak3-port"), [
        ("crater", "A blast crater of the port: its broken paving plates around the hole and the bits thrown out",
         r"ground-crater|crater-plates|ground-broken-bits", 9.0, 24.0),
        ("broken-ground", "Broken paving of the port: bits of its ground plates lying about",
         r"ground-broken-bits", 6.0, 14.0),
        ("palace-shards", "Shards of the fallen palace strewn on the port's quays",
         r"fallen-palace-shards?$|fallen-palace-bits", 8.0, 24.0),
    ]),
    (("jak3", "wascitya", "j3-wascity", "jak3-spargus"), [
        ("road-rocks", "Stones of Spargus' dirt roads, half sunk in the track",
         r"road-rocks", 7.0, 18.0),
        ("ground-rocks", "Rocks and pebbles of Spargus' ground, some broken",
         r"ground-rocks", 6.0, 14.0),
        ("cracked-ground", "Spargus' cracked ground: dirt patches and cracks",
         r"overlay-cracked|ground-dirt", 6.0, 14.0),
        ("grass-tufts", "Tufts of Spargus' orange grass",
         r"grass-orange", 3.5, 12.0),
    ]),
    (("jak3", "desertb", "j3-desert", "jak3-desert"), [
        ("rock-cluster", "A cluster of the desert's flat rocks and stone shrubs in the sand",
         r"rock-cluster|stone-shrub|pebbles", 5.0, 16.0),
        ("pathside-rocks", "Rocks along a desert track",
         r"pathside-(small)?rocks|painted-rocks", 12.0, 32.0),
        ("sand-grass", "Tufts of the desert's sand grass",
         r"sand-grass", 5.0, 14.0),
    ]),
    (("jak2", "ctysluma", "j2-ctyslum", "jak2-slums"), [
        ("pebbles", "Pebbles of the slums' dirt streets (Jak II)",
         r"dirt-pebbles", 5.0, 14.0),
    ]),     # its worn streets and grass are the old slums' of Jak 3, piece for piece
    (("jak2", "ctygenb", "j2-ctygen", "jak2-main-town"), [
        ("dirt-patches", "Dirt patches and the dirt along a curb on Main Town's paving",
         r"city-dirt-(patch|straight)", 6.0, 16.0),
    ]),
    (("jak1", "village1", "j1-village1", "jak1-sandover"), [
        ("beach-rocks", "Small rocks of Sandover's sand, among its shrubs",
         r"^sand-rocks$|^shrubrocks$", 4.0, 12.0),
        ("grass", "Sandover's grass and shrubs, as they grow between its huts",
         r"^grass$|^shrub-grass|cattail", 3.0, 12.0),
        ("big-rocks", "Sandover's big rounded rocks",
         r"^lil-bigrock|^lil-rock", 8.0, 18.0),
    ]),
]


def densest_group(kit, rx, r, width):
    """the level's copies of rx in the group it makes most of: those within `width` m of the copy
    with the most neighbours, on its ground (1.5 m above or below it: not a roof's grass)"""
    pts = [(p, m) for p, m, lv in kit.copies if re.search(rx, p)]
    if not pts:
        return []
    xz = np.array([[m[0, 3], m[2, 3]] for _, m in pts])
    y = np.array([m[1, 3] for _, m in pts])
    near = (((xz[:, None, :] - xz[None, :, :]) ** 2).sum(-1) < (width / 2) ** 2) & (np.abs(y[:, None] - y[None, :]) < 1.5)
    c = int(np.argmax(near.sum(1)))
    keep = [pts[i] for i in np.nonzero(near[c])[0]]
    return keep


R_ = {}
for (game, level, zone, words), kinds in SETS:
    K = cached(f"kit-{game}-{level}", lambda g=game, l=level: Kit([(g, l)]))
    for what, desc, rx, r, width in kinds:
        g = densest_group(K, rx, r, width)
        if len(g) < 2:
            print("none:", words, what)
            continue
        c = np.mean([m[:3, 3] for _, m in g], 0)
        y0 = min(m[1, 3] for _, m in g)
        pieces = [(p, T(-c[0], -y0, -c[2]) @ m) for p, m in g]
        R_[f"prefab-{words}-{what}"] = dict(kind="decor", zone=zone, game=game, desc=desc, pieces=pieces,
                                            _kit=K)

if __name__ == "__main__":
    out = {}
    for k, v in R_.items():
        K = v["_kit"]
        out[k] = {a: b for a, b in v.items() if a not in ("pieces", "_kit")}
        out[k]["pieces"] = [[p, np.asarray(m).round(5).tolist(), *K.game_of[p]] for p, m in v["pieces"]]
        lo, hi = K.box(v["pieces"])
        print(f"{k:42s} {len(v['pieces']):3d} pieces size {(hi - lo).round(1)}")
    with open(recipes_path("details"), "w", encoding="utf-8") as f:
        json.dump(out, f)
