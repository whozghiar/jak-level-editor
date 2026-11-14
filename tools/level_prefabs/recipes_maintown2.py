"""Haven City's Main Town in Jak II, its streets of ctygena and ctygenc: 5 structures and 5 street
pieces, each lifted whole where the level builds it, or composed of such lifts. Their names say what
they are and their game (prefab-jak2-main-town-glass-arcade).

    python recipes_maintown2.py -> .cache/level-prefabs/recipes-maintown2.json
    python run_build.py maintown2 all 1 --headless --shots

Main Town's buildings are not one mesh each: the level assembles them of its ctyn- modules (walls of
24 x 12 m, the upper storey set back and overhanging, floor dividers, fortified pillars, overhang
trims and their ribs, archway walls, gap fillers 12 m wide and 48 m high, storefronts, glass roofs)
along continuous streets, on two levels (the street at 8 m, walkways at 30 to 45 m). So a structure
here is a stretch of that street wall as the level dresses it, with its stains and lamps, or two
such stretches back to back closed by the level's gap fillers (as its blocks end). The district's
charter (.claude/skills/skill-zone-design/haven-city-jak2.md, Main Town) gives its budgets."""
from engine import *
import tfrag

K = cached("kit-j2-ctygenac", lambda: Kit([("jak2", "ctygena"), ("jak2", "ctygenc")]))
# the upper storeys' walls, the bevels and the windows of the buildings are the levels' tfrag (their
# ground mesh), not pieces: a lift takes the faces of those chunks inside its box too
CHUNKS = {lv: tfrag.tfrag_chunks("jak2", lv) for lv in ("ctygena", "ctygenc")}
TF_DROP = r"ground|bridge-walk|cty-step|city-railing|pal-ground"
TF = {}            # a chunk's name in a prefab -> (its chunk, its level, its center, its crop)
STREET = 8.0
# never in a prefab: the ground, the canals, the wires crossing a street to the other side
DROP = r"ground|canal|bridgeseam|bridge-span|bridge-walk|city-mark-wire|seam-cover|dirt-patch|stdmb"


def rigid(m):
    r = np.array(m, float).copy()
    r[:3, :3] = r[:3, :3] / scale_of(r)
    return r


def box_lift(M, lo, hi, keep=None, drop=DROP, max_size=110.0, level=None, chunks=None):
    """the level's pieces whose origin lies in the box lo..hi of the frame M, moved into it; with
    `chunks`, the faces of the levels' tfrag chunks inside the box too"""
    inv = np.linalg.inv(rigid(M))
    lo, hi = np.asarray(lo, float), np.asarray(hi, float)
    out = []
    for p, m, lv in K.copies:
        if (level and lv != level) or (keep and not re.search(keep, p)) or re.search(drop, p):
            continue
        r = inv @ m
        if np.all(r[:3, 3] >= lo) and np.all(r[:3, 3] <= hi) and float(np.max(K.size(p, m))) < max_size:
            out.append((p, r))
    if chunks:
        F = rigid(M)
        corners = np.array([[x, y, z, 1.0] for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])])
        w = (F @ corners.T).T[:, :3]
        wlo, whi = w.min(0), w.max(0)
        for lv, table in CHUNKS.items():
            for name, (clo, chi, tris) in table.items():
                if re.search(TF_DROP, name) or np.any(chi < wlo) or np.any(clo > whi):
                    continue
                c = (np.asarray(clo) + np.asarray(chi)) / 2
                key = f"{name}@{len(TF)}"
                TF[key] = (name, lv, c.round(4).tolist(), [wlo.round(3).tolist(), whi.round(3).tolist()])
                out.append((key, inv @ T(*c)))
    return out


def box_of(pieces):
    """the bounds of pieces and cropped chunks (a chunk: its crop's corners)"""
    los, his = [], []
    for p, m in pieces:
        if p in TF:
            _, _, c, (a, b) = TF[p]
            q = np.array([[x - c[0], y - c[1], z - c[2], 1.0] for x in (a[0], b[0]) for y in (a[1], b[1]) for z in (a[2], b[2])])
            v = (m @ q.T).T[:, :3]
        else:
            v = K.corners(p, m)
        los.append(v.min(0))
        his.append(v.max(0))
    return np.min(los, 0), np.max(his, 0)


def moved(pieces, M):
    return [(p, M @ m) for p, m in pieces]


def grounded(pieces, foot=None):
    """centered on x z, its foot at y 0: `foot` (the street in the frame), else its lowest point"""
    lo, hi = box_of(pieces)
    return moved(pieces, T(-(lo[0] + hi[0]) / 2, -(lo[1] if foot is None else foot), -(lo[2] + hi[2]) / 2))


def at(rx, x, z, level=None):
    """the copy of rx nearest x z"""
    cs = K.of(rx, level)
    return min(cs, key=lambda c: np.hypot(c[1][0, 3] - x, c[1][2, 3] - z))[1]


def frame(x, y, z, yaw):
    return T(x, y, z) @ R(yaw)


R_ = {}

# ---------------------------------------------------------------- structures
# the great glass storefront of ctygena: 96 m of shops under an arched glass roof, lamps under it
SF = at(r"^ctyn-storefront-w-arch-roof-96x30-a$", -363.9, -359.2)
R_["prefab-jak2-main-town-glass-arcade"] = dict(
    kind="wall", desc="Main Town's glass arcade: 96 m of shop fronts under an arched glass roof, the lamps hung under it, its end towers. Front only: against a wall or the level's edge",
    pieces=grounded(box_lift(frame(SF[0, 3], STREET, SF[2, 3], yaw_of(SF)), (-52, -1, -16), (52, 50, 16), chunks=True), 0.0))

# the round tower of ctygena: two half cylinders stacked against the street wall, their braces
HC = at(r"^ctyn-half-cylinder$", -104.0, -236.3)
R_["prefab-jak2-main-town-round-tower"] = dict(
    kind="wall", desc="A round tower of Main Town: two banded half cylinders stacked against a street wall, braced to it, 60 m high. Front only (its round side)",
    pieces=grounded(box_lift(frame(HC[0, 3], STREET, HC[2, 3], yaw_of(HC)), (-14, -1, -14), (14, 62, 14), chunks=True), 0.0))

# the corner tower crowned by the stock ticker (ctygena, 56 m up), from the street to its top
TK = at(r"^ctyn-stock-ticker-48x12-a$", -23.3, -14.5)
R_["prefab-jak2-main-town-ticker-tower"] = dict(
    kind="building", desc="A Main Town tower crowned by the city's stock ticker, 62 m: its storeys of red-brown panels and overhangs from the street up, the ticker's band and end pieces at the top",
    pieces=grounded(box_lift(frame(TK[0, 3], STREET, TK[2, 3], yaw_of(TK)), (-30, -1, -34), (30, 64, 10), chunks=True), 0.0))

# an archway of the street wall between the walkway towers either side (ctygena), 48 m
AW = at(r"^ctyn-archway-24-wall-a$", -57.7, -99.1)
R_["prefab-jak2-main-town-archway"] = dict(
    kind="wall", desc="An archway of Main Town's street wall between two walkway towers, the walkway's joiner over it, 48 m high. Front only",
    pieces=grounded(box_lift(frame(AW[0, 3], STREET, AW[2, 3], yaw_of(AW)), (-15, -1, -12), (15, 50, 6), chunks=True), 0.0))


def street_run(x, z, length, depth=14):
    """a stretch of the street wall along a lower wall module of the level"""
    W = at(r"^ctyn-wall-lower-24-plain-a$", x, z)
    F = frame(W[0, 3], STREET, W[2, 3], yaw_of(W))
    return box_lift(F, (-length / 2, -1, -depth), (length / 2, 40, 6),
                    drop=DROP + r"|streetlight|stickout|archway-24|storefront|walkway", chunks=True)


# a block: that stretch back to back with itself turned round, the ends closed by the level's gap
# fillers (12 m wide, 48 m high), as the level ends its blocks
run = street_run(-46.4, -19.5, 72)
lo, hi = box_of(run)
run = moved(run, T(-(lo[0] + hi[0]) / 2, 0, -hi[2]))          # its front face at z 0
lo, hi = box_of(run)
depth = hi[2] - lo[2]
block = run + moved(run, T(0, 0, -2 * depth) @ R(180))
glo, ghi = K.bounds["ctyn-wall-gapfill-12-a"]
half = (hi[0] - lo[0]) / 2
for sx in (-1, 1):
    block.append(("ctyn-wall-gapfill-12-a", T(sx * (half + 6.0), -glo[1], -depth) @ R(90 * sx)))
R_["prefab-jak2-main-town-street-block"] = dict(
    kind="building", desc="A Main Town block: two 72 m stretches of its street wall back to back (shop floor, the storey set back above, overhang trims, fortified pillars, doors), closed at both ends by the level's 48 m gap fillers",
    pieces=grounded(block, 0.0))

# ---------------------------------------------------------------- street pieces
SL = [m for p, m in K.of(r"^ctyn-streetlight-green$") if abs(scale_of(m)[0] - 1) < 0.05]
s0 = SL[0]
R_["prefab-jak2-main-town-streetlight"] = dict(
    kind="decor", desc="A Main Town street light: a green lamp on its curved post, 10 m",
    pieces=grounded(box_lift(frame(s0[0, 3], s0[1, 3], s0[2, 3], yaw_of(s0)), (-1, -1, -1), (1, 1, 1), keep=r"streetlight")))

# the covered walkway over the archway (ctygena, 41 m up): its floor, walls, ribs and slats, 72 m
WB = at(r"^ctyn-walkway-bottom$", -82.2, -95.1)
R_["prefab-jak2-main-town-covered-walkway"] = dict(
    kind="decor", desc="A covered walkway of Main Town's upper level: its floor, slatted walls and ribs between two buildings, 72 m. Rests on towers or walls at both ends",
    pieces=grounded(box_lift(frame(-82.2, WB[1, 3], WB[2, 3], 0), (-37, -8, -9), (37, 12, 9), keep=r"walkway")))

BU = [m for p, m in K.of(r"^ctyc-bush-a$", "ctygenc") if abs(m[0, 3] - 221.9) < 2]
cb = np.mean([m[:3, 3] for m in BU], 0)
R_["prefab-jak2-main-town-planter"] = dict(
    kind="decor", desc="A planter of ctygenc's terrace: a row of rounded bushes in their bed, 40 m",
    pieces=grounded(box_lift(T(cb[0], cb[1], cb[2]), (-4, -3, -24), (4, 8, 24), keep=r"bush|planter|raised|flower|ledge")))

DO = at(r"^ctyn-door-a$", -130.0, -112.0)
R_["prefab-jak2-main-town-shop-door"] = dict(
    kind="decor", desc="A Main Town shop door: the door in its metal frame, the square canopies over it, the lamps beside it, 10 m. On a wall",
    pieces=grounded(box_lift(frame(DO[0, 3], DO[1, 3], DO[2, 3], yaw_of(DO)), (-7, -1, -4), (7, 14, 4),
                             keep=r"door|canopy|redlight|yellowlight|window-angled|window-stain")))

R_["prefab-jak2-main-town-stock-ticker"] = dict(
    kind="decor", desc="The city's stock ticker: its 48 m band of lit figures and its end pieces, as it crowns Main Town's towers",
    pieces=grounded(box_lift(frame(TK[0, 3], TK[1, 3], TK[2, 3], yaw_of(TK)), (-28, -6, -12), (28, 8, 12), keep=r"ticker")))

if __name__ == "__main__":
    out = {}
    for k, v in R_.items():
        rows = []
        for p, m in v["pieces"]:
            if p in TF:      # [chunk, matrix, game, level, its center, no source, its crop]
                name, lv, c, crop = TF[p]
                rows.append([name, np.asarray(m).round(5).tolist(), "jak2", lv, c, None, crop])
            else:
                rows.append([p, np.asarray(m).round(5).tolist(), *K.game_of[p]])
        out[k] = {**{a: b for a, b in v.items() if a != "pieces"}, "pieces": rows}
        lo, hi = box_of(v["pieces"])
        print(f"{k:28s} {v['kind']:9s} {len(v['pieces']):4d} pieces ({sum(p in TF for p, _ in v['pieces'])} chunks) size {(hi - lo).round(1)}")
    with open(recipes_path("maintown2"), "w", encoding="utf-8") as f:
        json.dump(out, f)
