"""New textures for the industrial district set (inddistrict_build.py), derived from Jak 3's own images of
the industrial zone (ctyinda, ctyindb) at the game's definition (32 to 128 pixels, a palette of 64 to
256 colors) and at its stored brightness (the PS2's: the prefab's materials double them, as the game's):

- a dark band with hazard stripes, a roller shutter, corrugated roof sheets, a rusty tank's plates,
  a sign plate (a gear and an arrow, no words), a strip of lit windows, an ochre bulging panel.

    python tools/level_prefabs/inddistrict_textures.py            # -> <library>/textures-cache/custom/custom-inddist-*.png
    python tools/level_prefabs/inddistrict_textures.py --sheet    # and sheet-inddist.png there

They stay in the library, out of git (made from the game's images)."""
import os, sys
import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import house_textures as H  # noqa: E402  (the game's images and the painting helpers)
from house_textures import repaint, size, seam, rivet, stripes, shade, fill, luma, save, OUT  # noqa: E402

LEVELS = ("ctyinda", "ctyindb")


def game(name):
    """Jak 3's image `name` (stored brightness, RGB 0..1), extracted from the industrial zone the first time"""
    p = os.path.join(H.LIB, "textures-cache", "jak3", f"{name}.png")
    if not os.path.exists(p):
        for level in LEVELS:
            H._extract("jak3", level)
    return np.asarray(Image.open(p).convert("RGB"), dtype=np.float32) / 255.0


def mean(name):
    return game(name).reshape(-1, 3).mean(0)


YELLOW, BLACK = (0.42, 0.33, 0.06), (0.06, 0.06, 0.055)       # hazard stripes, at the stored brightness


def make():
    out = []
    grey = mean("city-ind-wall-noisy-05")
    rust = mean("city-ind-wall-03")
    # the dark band between the floors: Jak 3's band, laid along, hazard stripes along its foot
    band = size(np.rot90(game("city-ind-band-dark-01"), 1), 128, 32).copy()
    stripes(band, 0, 22, 128, 30, YELLOW, BLACK, 6, band)
    shade(band, 0, 21, 128, 22, 0.5); shade(band, 0, 30, 128, 32, 0.5); seam(band, 0, 0, 128, 21, 0.7, 1.25)
    out.append(save(band, "custom-inddist-hazard-band"))
    # a roller shutter: the large door's metal in slats, a frame, stripes at its foot, a red lamp
    d = size(game("city-ind-door-large-01"), 64, 128)
    a = repaint(d, grey * 1.15, 0.9)
    for y in range(6, 112, 7):
        shade(a, 3, y, 61, y + 1, 0.55); shade(a, 3, y + 1, 61, y + 2, 1.35)
    stripes(a, 0, 114, 64, 128, YELLOW, BLACK, 5, d)
    shade(a, 0, 0, 64, 5, 0.5); shade(a, 0, 0, 3, 128, 0.55); shade(a, 61, 0, 64, 128, 0.55)
    fill(a, 28, 1, 36, 4, (0.6, 0.1, 0.02))
    out.append(save(a, "custom-inddist-shutter"))
    # corrugated roof sheets: the ground metal's grain, ridges every 8 pixels, a sheet's seam every 64
    r = repaint(game("city-ind-wall-noisy-05"), mean("city-ind-dark-marble") * 1.15, 0.6)
    for x in range(0, 128, 8):
        shade(r, x, 0, x + 2, 128, 1.35); shade(r, x + 5, 0, x + 7, 128, 0.7)
    for y in (0, 64):
        shade(r, 0, y, 128, y + 2, 0.55)
    out.append(save(r, "custom-inddist-roof-corrugated"))
    # a rusty tank: the big pipes' plates repainted in the zone's rust, a weld ring, rivets
    t = repaint(size(game("city-bigpipe-main-02"), 64, 64), rust * 0.95, 1.4)
    shade(t, 0, 30, 64, 33, 0.55); shade(t, 0, 33, 64, 34, 1.3)
    for x in range(2, 64, 8):
        rivet(t, x, 27); rivet(t, x, 36)
    out.append(save(t, "custom-inddist-tank"))
    # a sign plate: dark metal, a yellow border, a gear and an arrow pointing on (no words: the game's
    # signs of the zone are pictures)
    s = repaint(size(game("city-ind-metal-03"), 128, 64), mean("city-ind-band-dark-01") * 0.9, 0.8)
    pic = Image.new("L", (128, 64), 0)
    g = ImageDraw.Draw(pic)
    g.rectangle((3, 3, 124, 60), outline=255, width=3)
    cx, cy = 38, 32
    for k in range(8):
        a0 = k * np.pi / 4
        g.polygon([(cx + 17 * np.cos(a0 - .22), cy + 17 * np.sin(a0 - .22)), (cx + 17 * np.cos(a0 + .22), cy + 17 * np.sin(a0 + .22)),
                   (cx + 11 * np.cos(a0 + .3), cy + 11 * np.sin(a0 + .3)), (cx + 11 * np.cos(a0 - .3), cy + 11 * np.sin(a0 - .3))], fill=255)
    g.ellipse((cx - 13, cy - 13, cx + 13, cy + 13), fill=255)
    g.ellipse((cx - 5, cy - 5, cx + 5, cy + 5), fill=0)
    g.polygon([(64, 26), (96, 26), (96, 16), (118, 32), (96, 48), (96, 38), (64, 38)], fill=255)
    m = (np.asarray(pic, dtype=np.float32) / 255.0)[..., None]
    paint = np.clip(np.asarray(YELLOW, np.float32) * (0.85 + 0.3 * luma(s) / max(luma(s).mean(), 1e-3))[..., None], 0, 1)
    s = s * (1 - m) + paint * m
    seam(s, 0, 0, 128, 64, 0.5, 1.3)
    out.append(save(s, "custom-inddist-sign"))
    # a strip of lit windows: four panes of the zone's warm light behind a thick frame
    f = repaint(size(game("city-ind-metal-02"), 128, 32), grey * 0.9, 1.0)
    glow = np.linspace(0.58, 0.32, 20, dtype=np.float32)[:, None, None] * np.array([1.0, 0.72, 0.16], np.float32)
    dirt = luma(size(game("city-ind-wall-noisy-05"), 128, 32))[6:26]
    dirt = (0.85 + 0.3 * dirt / dirt.mean())[..., None]
    for x0 in (5, 36, 67, 98):
        f[6:26, x0:x0 + 25] = np.clip(glow * dirt[:, x0:x0 + 25], 0, 1)
        shade(f, x0, 6, x0 + 25, 8, 0.7)
    seam(f, 0, 0, 128, 32, 0.55, 1.3)
    out.append(save(f, "custom-inddist-window-strip"))
    # the ochre bulging panel: the rusted wall's panel cleaned and repainted the zone's tan
    o = repaint(game("city-ind-wall-07"), mean("city-ind-wall-07") * 0.92, 1.2, clean=0.3)
    seam(o, 0, 0, 128, 128, 0.55, 1.3)
    for x, y in ((5, 5), (120, 5), (5, 120), (120, 120)):
        rivet(o, x, y)
    out.append(save(o, "custom-inddist-panel-ochre"))
    return out


if __name__ == "__main__":
    names = make()
    for n in names:
        im = Image.open(os.path.join(OUT, f"{n}.png"))
        assert max(im.size) <= 128 and len(im.getcolors(1 << 16)) <= 256, n
        print(n, im.size)
    if "--sheet" in sys.argv:
        # shown at the game's brightness (doubled)
        cell, cols = 132, 4
        S = Image.new("RGB", (cols * cell, ((len(names) + cols - 1) // cols) * (cell + 14)), (40, 40, 40))
        D = ImageDraw.Draw(S)
        for i, n in enumerate(names):
            im = np.asarray(Image.open(os.path.join(OUT, f"{n}.png")).convert("RGB"), np.float32) * 2
            im = Image.fromarray(np.clip(im, 0, 255).astype(np.uint8))
            k = min(128 / im.width, 128 / im.height)
            x, y = (i % cols) * cell, (i // cols) * (cell + 14)
            D.text((x + 2, y), n.replace("custom-inddist-", ""), fill=(220, 220, 220))
            S.paste(im.resize((int(im.width * k), int(im.height * k)), Image.NEAREST), (x + 2, y + 14))
        S.save(os.path.join(OUT, "sheet-inddist.png"))
        print(os.path.join(OUT, "sheet-inddist.png"))
