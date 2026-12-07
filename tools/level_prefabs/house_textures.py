"""New textures for the custom houses (houses_build.py), derived from Jak II's own images at Jak II's
definition: the same sizes (32 to 128 pixels), the same few colors (a palette of 64 to 256, as the
PS2's indexed images), each repainted, cleaned or composed for its house:

- the industrial house (Jak II's industrial section, ctyinda/ctyindb): riveted plating, a dark band
  with hazard stripes, an ochre plinth, roof plates, a sliding door, lit windows, a pipe, louvers;
- the house of the rebuilt slums by the HQ (Jak 3's ctyslumb/ctyslumc, Jak II's slums repaired):
  Jak II's plaster, stones, planks, door and roof sheets cleaned of their dirt and repainted in the
  colors of Jak 3's rebuilt slums (cream and terracotta plaster, varnished wood, teal roofs).

    python tools/level_prefabs/house_textures.py            # -> library/textures-cache/custom/*.png
    python tools/level_prefabs/house_textures.py --sheet    # and a picture of them all (sheet.png there)

They come from the game's images (library/textures-cache/<game>/, extracted from the levels by the
Blender add-on or here): they stay in the library, out of git. Their alpha is a model's (255 opaque),
not the PS2's (128)."""
import glob, json, os, struct, sys
import numpy as np
from PIL import Image, ImageDraw

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(REPO, "tools"))
import editor_library  # noqa: E402
LIB = editor_library.library()
OUT = os.path.join(LIB, "textures-cache", "custom")


# ---------------------------------------------------------------- the game's images
def _read_glb(path):
    with open(path, "rb") as f:
        f.read(12)
        jl, _ = struct.unpack("<II", f.read(8))
        j = json.loads(f.read(jl))
        head = f.read(8)
        b = f.read(struct.unpack("<II", head)[0]) if len(head) == 8 else b""
    return j, b


def _extract(game, level):
    d = os.path.join(LIB, "textures-cache", game)
    os.makedirs(d, exist_ok=True)
    for path in glob.glob(os.path.join(LIB, game, level, "decor", "*.glb")) + \
            glob.glob(os.path.join(LIB, game, level, "models", "*.glb")):
        j, b = _read_glb(path)
        for im in j.get("images", []):
            out = os.path.join(d, f"{im.get('name')}.png")
            if im.get("name") and "bufferView" in im and not os.path.exists(out):
                bv = j["bufferViews"][im["bufferView"]]
                o = bv.get("byteOffset", 0)
                with open(out, "wb") as f:
                    f.write(b[o:o + bv["byteLength"]])


SOURCES = {"jak2": ["ctyinda", "ctyindb", "ctysluma", "ctyslumb", "ctygenb", "ctymarka", "ctyfarma"],
           "jak3": ["ctyslumb", "ctyslumc"]}


def game(name, gm="jak2"):
    """the game's image `name` as floats 0..1 (RGB), extracted from its levels the first time"""
    p = os.path.join(LIB, "textures-cache", gm, f"{name}.png")
    if not os.path.exists(p):
        for level in SOURCES[gm]:
            _extract(gm, level)
    return np.asarray(Image.open(p).convert("RGB"), dtype=np.float32) / 255.0


def game_alpha(name, gm="jak2"):
    """its alpha as a model's (the PS2's 128 doubled to 1)"""
    game(name, gm)
    a = np.asarray(Image.open(os.path.join(LIB, "textures-cache", gm, f"{name}.png")).convert("RGBA"))[..., 3]
    return np.clip(a.astype(np.float32) * 2.0 / 255.0, 0, 1)


def mean(name, gm="jak3"):
    return game(name, gm).reshape(-1, 3).mean(0)


# ---------------------------------------------------------------- paint
def luma(a):
    return a @ np.array([0.299, 0.587, 0.114], dtype=np.float32)


def size(a, w, h):
    """resampled to w x h as the game's images are (box filter, then the nearest pixels)"""
    im = Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8))
    return np.asarray(im.resize((w, h), Image.BOX), dtype=np.float32) / 255.0


def repaint(a, color, contrast=1.0, clean=0.0):
    """the image's light and shade in `color` (its mean becomes `color`); `clean` lifts the darks (the
    dirt, the stains, the cracks) towards the mean, 0 to 1: a wall repaired"""
    l = luma(a)
    m = float(l.mean()) or 1.0
    d = (l - m) / m
    d = np.where(d < 0, d * (1.0 - clean), d) * contrast
    return np.clip(np.asarray(color, np.float32)[None, None, :] * (1.0 + d[..., None]), 0, 1)


def blur(a, r=1):
    """a wrapped box blur: the image still repeats without a seam"""
    out = np.zeros_like(a)
    n = 0
    for dy in range(-r, r + 1):
        for dx in range(-r, r + 1):
            out += np.roll(np.roll(a, dy, 0), dx, 1)
            n += 1
    return out / n


def shade(a, x0, y0, x1, y1, k):
    """the rectangle [x0, x1) x [y0, y1) lit (k > 1) or shaded (k < 1)"""
    a[y0:y1, x0:x1] = np.clip(a[y0:y1, x0:x1] * k, 0, 1)


def fill(a, x0, y0, x1, y1, color, grain=None, amount=0.25):
    """the rectangle painted `color`, with the light and shade of `grain` (an image of the same size)"""
    c = np.asarray(color, np.float32)
    if grain is None:
        a[y0:y1, x0:x1] = c
        return
    g = luma(grain[y0:y1, x0:x1])
    g = (g - g.mean()) * amount
    a[y0:y1, x0:x1] = np.clip(c[None, None, :] + g[..., None], 0, 1)


def seam(a, x0, y0, x1, y1, dark=0.55, light=1.25):
    """a panel's outline: a dark line on its top and left, a light one under and right of it (the
    game's pressed metal, lit from above)"""
    shade(a, x0, y0, x1, y0 + 1, dark); shade(a, x0, y0, x0 + 1, y1, dark)
    shade(a, x0, y1 - 1, x1, y1, light); shade(a, x1 - 1, y0, x1, y1, light)


def rivet(a, x, y):
    shade(a, x, y, x + 2, y + 1, 1.45); shade(a, x, y + 1, x + 2, y + 2, 0.6)


def stripes(a, x0, y0, x1, y1, c0, c1, width=6, grain=None):
    """hazard stripes, diagonal, c0 and c1 in turn"""
    for y in range(y0, y1):
        for x in range(x0, x1):
            a[y, x] = c0 if ((x + y) // width) % 2 == 0 else c1
    if grain is not None:
        g = luma(grain[y0:y1, x0:x1])
        a[y0:y1, x0:x1] = np.clip(a[y0:y1, x0:x1] * (0.75 + 0.5 * (g / max(g.mean(), 1e-3)))[..., None] * 0.8, 0, 1)


def save(a, name, colors=None, alpha=None):
    """written as the game's images are: its palette at most `colors` (256 for 128 pixels, 64 under)"""
    h, w = a.shape[:2]
    colors = colors or (256 if max(w, h) >= 128 else 64)
    im = Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8))
    im = im.quantize(colors=colors, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).convert("RGBA")
    if alpha is not None:
        im.putalpha(Image.fromarray((np.clip(alpha, 0, 1) * 255).astype(np.uint8)))
    os.makedirs(OUT, exist_ok=True)
    im.save(os.path.join(OUT, f"{name}.png"))
    return name


# ---------------------------------------------------------------- the industrial house
def industrial():
    out = []
    green = mean("city-ind-metal-green-main-side", "jak2") * 1.05
    # riveted plating: the noisy metal of the factories cut into four panels, rivets in the corners
    a = repaint(game("city-ind-wall-noisy-05"), green, 1.1)
    for x0, y0 in ((0, 0), (64, 0), (0, 64), (64, 64)):
        seam(a, x0, y0, x0 + 64, y0 + 64)
        for x, y in ((x0 + 4, y0 + 4), (x0 + 58, y0 + 4), (x0 + 4, y0 + 58), (x0 + 58, y0 + 58), (x0 + 31, y0 + 4), (x0 + 31, y0 + 58)):
            rivet(a, x, y)
    shade(a, 6, 40, 58, 44, 0.8); shade(a, 70, 104, 122, 108, 0.8)          # pressed ribs
    out.append(save(a, "custom-indhouse-metal-wall"))
    # the dark band between the floors, hazard stripes along its foot
    band = np.rot90(game("city-ind-band-dark-01"), 1)                      # 128 x 32, along the length
    a = size(band, 128, 32).copy()
    stripes(a, 0, 24, 128, 31, (0.78, 0.62, 0.16), (0.12, 0.12, 0.11), 6, band)
    shade(a, 0, 23, 128, 24, 0.5); shade(a, 0, 31, 128, 32, 0.5); seam(a, 0, 0, 128, 23, 0.7, 1.2)
    out.append(save(a, "custom-indhouse-metal-band"))
    # the coping: the same band, plain
    a = size(band, 128, 32).copy()
    seam(a, 0, 0, 128, 32, 0.6, 1.3)
    out.append(save(a, "custom-indhouse-metal-coping"))
    # the ochre plinth: the factories' base panels in the ochre of their rusted walls
    a = repaint(game("city-ind-wall-base-07"), mean("city-ind-wall-07", "jak2") * 0.95, 1.15)
    out.append(save(a, "custom-indhouse-rust-plinth"))
    # the roof: dark blue-grey plates
    a = repaint(game("city-ind-wall-noisy-01"), (0.25, 0.29, 0.33), 0.8)
    for x0 in (0, 32, 64, 96):
        seam(a, x0, 0, x0 + 32, 128, 0.6, 1.2)
    out.append(save(a, "custom-indhouse-metal-roof"))
    # the sliding door: two leaves of the airlocks' metal, ribbed, stripes at its foot, a frame
    d = size(game("city-door-02"), 64, 128)
    a = repaint(d, green * 0.9, 1.2)
    seam(a, 0, 0, 32, 128); seam(a, 32, 0, 64, 128)
    for y in range(16, 104, 22):
        shade(a, 4, y, 28, y + 3, 0.7); shade(a, 36, y, 60, y + 3, 0.7)
    stripes(a, 0, 112, 64, 128, (0.78, 0.62, 0.16), (0.12, 0.12, 0.11), 5, d)
    shade(a, 0, 0, 64, 4, 0.45); shade(a, 0, 0, 3, 128, 0.5); shade(a, 61, 0, 64, 128, 0.5)
    fill(a, 26, 6, 38, 10, (1.0, 0.72, 0.25))                              # its lit sign
    out.append(save(a, "custom-indhouse-metal-door"))
    # a lit window: a thick metal frame, two panes of warm light
    frame = repaint(size(game("city-ind-metal-02"), 64, 64), green * 0.75, 1.0)
    a = frame.copy()
    glow = np.linspace(1.0, 0.55, 46, dtype=np.float32)[:, None, None] * np.array([1.0, 0.68, 0.24], np.float32)
    grain = luma(size(game("city-ind-wall-noisy-05"), 64, 64))[9:55, :21]
    grain = (0.8 + 0.4 * grain / grain.mean())[..., None]                 # dirty glass
    a[9:55, 9:30] = np.clip(glow * grain, 0, 1)
    a[9:55, 34:55] = np.clip(glow * grain[:, ::-1], 0, 1)
    seam(a, 0, 0, 64, 64, 0.5, 1.3); seam(a, 8, 8, 56, 56, 1.3, 0.5)
    shade(a, 9, 9, 55, 13, 0.75); shade(a, 9, 30, 55, 33, 0.6)            # the frame's shadow, a bar
    out.append(save(a, "custom-indhouse-window-lit"))
    # the big pipe: the factories' pipe metal, a ring every half repeat
    a = repaint(size(game("city-bigpipe-main-02"), 64, 64), green * 1.1, 1.0)
    for y in (0, 32):
        shade(a, 0, y, 64, y + 3, 0.55); shade(a, 0, y + 3, 64, y + 4, 1.3)
    out.append(save(a, "custom-indhouse-pipe"))
    # louvers of the roof's vents
    a = repaint(size(game("city-ind-metal-03"), 64, 64), green * 0.8, 1.0)
    for y in range(4, 60, 8):
        shade(a, 3, y, 61, y + 4, 0.35); shade(a, 3, y + 4, 61, y + 5, 1.4)
    seam(a, 0, 0, 64, 64, 0.5, 1.3)
    out.append(save(a, "custom-indhouse-metal-vent"))
    return out


# ---------------------------------------------------------------- the house of the rebuilt slums
def slums():
    out = []
    cream = mean("ctyslumc-wall")                    # Jak 3's rebuilt slums: their colors
    terracotta = mean("cityslumc-pinkish-purple")
    varnish = mean("cityslumc-purple-column") * 0.9
    teal = mean("ctyslumc-roof")
    steel = mean("ctyslumc-window-panes")
    # Jak II's plaster, its stains and cracks filled, repainted
    out.append(save(repaint(game("city-slumwall-05"), cream, 1.1, clean=0.65), "custom-slumhq-plaster"))
    out.append(save(repaint(game("city-slumwall-07"), terracotta, 1.0, clean=0.6), "custom-slumhq-plaster-terracotta"))
    # Jak II's stones, pointed again: a warm grey
    out.append(save(repaint(game("city-slum-stonewall-bricks"), cream * 0.78, 1.0, clean=0.35), "custom-slumhq-stone-base"))
    # Jak II's planks, varnished; two rows of them (the second shifted), square as the box mapping wants
    w = repaint(game("city-slum-wood-plain"), varnish, 1.0, clean=0.4)
    out.append(save(np.concatenate([w, np.roll(w, 32, 1)], 0), "custom-slumhq-wood-trim"))
    # the band between the floors: cream plaster, a terracotta stripe, a dark line under it
    p = size(repaint(game("city-slumwall-05"), cream, 1.0, clean=0.7), 128, 32)
    a = p.copy()
    fill(a, 0, 14, 128, 22, terracotta, p, 0.4)
    shade(a, 0, 13, 128, 14, 1.25); shade(a, 0, 22, 128, 23, 0.6); shade(a, 0, 29, 128, 32, 0.55)
    shade(a, 0, 0, 128, 2, 1.2)
    out.append(save(a, "custom-slumhq-plaster-band"))
    # a window: a varnished frame, four panes of steel blue, a light on the glass
    wood = size(repaint(game("city-slum-wood-plain"), varnish, 1.0, clean=0.4), 64, 64)
    a = wood.copy()
    for x0, y0 in ((7, 7), (34, 7), (7, 34), (34, 34)):
        g = np.linspace(1.25, 0.8, 23, dtype=np.float32)[:, None, None] * steel[None, None, :]
        a[y0:y0 + 23, x0:x0 + 23] = np.clip(g * np.ones((1, 23, 1), np.float32), 0, 1)
        shade(a, x0, y0, x0 + 23, y0 + 1, 0.6); shade(a, x0, y0, x0 + 1, y0 + 23, 0.6)
        shade(a, x0 + 4, y0 + 3, x0 + 6, y0 + 15, 1.5)                       # the light on the glass
    seam(a, 0, 0, 64, 64, 0.55, 1.25)
    out.append(save(a, "custom-slumhq-window"))
    # Jak II's slum door, its rust cleaned, varnished, its straps kept
    d = size(game("city-slum-door-01"), 64, 128)
    a = repaint(d, varnish * 1.1, 1.15, clean=0.5)
    out.append(save(a, "custom-slumhq-door"))
    # Jak II's corrugated roof sheets, new: teal, without rust
    out.append(save(repaint(game("city-slum-roof"), teal, 1.0, clean=0.55), "custom-slumhq-metal-roof"))
    # Jak II's market awning (red and white) repainted terracotta and cream
    s = game("city-mark-awning-01")
    r = s[..., 0] - (s[..., 1] + s[..., 2]) / 2               # how red each pixel is
    k = np.clip(r * 4.0, 0, 1)[..., None]
    a = (1 - k) * repaint(s, cream * 1.08, 0.8, clean=0.7) + k * repaint(s, terracotta * 1.05, 0.8, clean=0.7)
    out.append(save(a, "custom-slumhq-awning"))
    # flowers of Haven's gardens for the window boxes, cut out
    f = game("city-farm-flowers")
    a = f[:64].copy()
    hue = (a[..., 2] > a[..., 1]) & (a[..., 0] > a[..., 1])
    a[hue] = np.clip(a[hue] * np.array([1.25, 0.85, 1.05], np.float32), 0, 1)        # magenta, as by the HQ
    out.append(save(a, "custom-slumhq-plant-flowers", alpha=game_alpha("city-farm-flowers")[:64]))
    return out


def sheet(names, path, cell=128):
    cols = 6
    rows = (len(names) + cols - 1) // cols
    S = Image.new("RGB", (cols * cell, rows * (cell + 14)), (40, 40, 40))
    D = ImageDraw.Draw(S)
    for i, n in enumerate(names):
        im = Image.open(os.path.join(OUT, f"{n}.png")).convert("RGB")
        w, h = im.size
        k = min((cell - 4) / w, (cell - 4) / h)
        x, y = (i % cols) * cell, (i // cols) * (cell + 14)
        D.text((x + 2, y), n.replace("custom-", "")[:22], fill=(220, 220, 220))
        S.paste(im.resize((max(1, int(w * k)), max(1, int(h * k))), Image.NEAREST), (x + 2, y + 14))
    S.save(path)


if __name__ == "__main__":
    names = industrial() + slums()
    for n in names:
        im = Image.open(os.path.join(OUT, f"{n}.png"))
        print(n, im.size, len(im.getcolors(1 << 16)), "colors")
        assert max(im.size) <= 128 and len(im.getcolors(1 << 16)) <= 256
    if "--sheet" in sys.argv:
        sheet(names, os.path.join(OUT, "sheet.png"))
