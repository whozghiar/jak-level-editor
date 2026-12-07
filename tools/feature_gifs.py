#!/usr/bin/env python3
"""Animated pictures (GIF) of the editor's main features, one each, in docs/gifs/: the editor driven
as tools/capture_docs.py drives it (its Editor: the remote control and the web view's DevTools), the
window captured frame by frame (800 x 450), the mouse cursor drawn where the script moved it, then
ffmpeg makes each GIF (one palette for the whole clip, so that the still parts cost nothing).

  python tools/feature_gifs.py [--only levels,editing,...] [--out <folder>] [--editor <program>]

Needs what capture_docs.py needs (Jak 3 and Jak II extracted, the prefabs of yours its pictures use)
and ffmpeg on the PATH. The GIFs show levels of Jak 3 extracted from a copy of the game. Jak 3
belongs to Sony Interactive Entertainment and was developed by Naughty Dog."""

import argparse
import base64
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import capture_docs as cd  # noqa: E402

OUT = os.path.join(cd.REPO, 'docs', 'gifs')
SCALE = 0.5                      # 1600 x 900 -> 800 x 450
ARROW = [(0, 0), (0, 17), (4.5, 13), (7.5, 20), (10.5, 18.8), (7.5, 12.2), (13, 12.2)]


class Rec:
    """The frames of one clip: each a picture of the window and how long it shows."""

    def __init__(self, e):
        self.e = e
        self.frames = []
        self.at = None           # the cursor, in the page's pixels (None: not drawn)
        self.down = False
        self.caption = None
        e.web.mouse('moved', (cd.SIZE[0] - 4, cd.SIZE[1] - 4))     # no label of the clip before
        time.sleep(0.2)

    def grab(self):
        r = self.e.web.send('Page.captureScreenshot', format='jpeg', quality=90,
                            clip={'x': 0, 'y': 0, 'width': cd.SIZE[0], 'height': cd.SIZE[1], 'scale': SCALE})
        im = Image.open(io.BytesIO(base64.b64decode(r['data']))).convert('RGB')
        d = ImageDraw.Draw(im, 'RGBA')
        if self.caption:
            font = ImageFont.truetype('arial.ttf', 15) if os.path.exists('C:/Windows/Fonts/arial.ttf') else None
            w = d.textlength(self.caption, font=font)
            x0, y0 = 14, im.height - 44
            d.rounded_rectangle((x0, y0, x0 + w + 24, y0 + 30), 8, fill=(18, 22, 28, 225), outline=(249, 115, 22, 255))
            d.text((x0 + 12, y0 + 7), self.caption, fill=(240, 240, 240, 255), font=font)
        if self.at:
            x, y = self.at[0] * SCALE, self.at[1] * SCALE
            if self.down:
                d.ellipse((x - 11, y - 11, x + 11, y + 11), outline=(249, 115, 22, 255), width=3)
            pts = [(x + px, y + py) for px, py in ARROW]
            d.polygon(pts, fill=(255, 255, 255, 255), outline=(0, 0, 0, 255))
        return im

    def frame(self, ms=100, n=1, wait=0.0):
        for _ in range(n):
            if wait:
                time.sleep(wait)
            self.frames.append([self.grab(), ms])

    def hold(self, ms):
        """the last frame shown `ms` longer"""
        self.frames[-1][1] += ms

    def still(self, seconds, every=0.25):
        """frames over `seconds` (the view drawing what a call made)"""
        for _ in range(max(1, int(seconds / every))):
            time.sleep(every)
            self.frames.append([self.grab(), int(every * 1000)])

    def move(self, to, steps=10, ms=60, button='none', buttons=0, modifiers=0):
        """the mouse moved to `to` in steps, a frame each"""
        a = self.at or to
        for k in range(1, steps + 1):
            p = (a[0] + (to[0] - a[0]) * k / steps, a[1] + (to[1] - a[1]) * k / steps)
            self.e.web.mouse('moved', p, button, buttons, modifiers)
            self.at = p
            time.sleep(0.03)
            self.frames.append([self.grab(), ms])

    def press(self, button='left', ms=120):
        self.e.web.mouse('pressed', self.at, button, cd.LEFT if button == 'left' else cd.RIGHT, 0, 1)
        self.down = True
        self.frame(ms, wait=0.05)

    def release(self, button='left', ms=120):
        self.e.web.mouse('released', self.at, button, 0, 0, 1)
        self.down = False
        self.frame(ms, wait=0.1)

    def click(self, ms=150):
        self.press(ms=80)
        self.release(ms=ms)

    def drag(self, to, steps=16, ms=70, button='left'):
        self.press(button)
        self.move(to, steps, ms, button, cd.LEFT if button == 'left' else cd.RIGHT)
        self.release(button)

    def save(self, path):
        """the GIF, by ffmpeg: one palette made from the whole clip, 12 frames a second"""
        tmp = tempfile.mkdtemp(prefix='jle-gif-')
        try:
            with open(os.path.join(tmp, 'list.txt'), 'w') as f:
                for i, (im, ms) in enumerate(self.frames):
                    name = 'f%04d.png' % i
                    im.save(os.path.join(tmp, name))
                    f.write("file '%s'\nduration %.3f\n" % (name, ms / 1000))
                f.write("file '%s'\n" % name)          # the concat demuxer drops the last duration
            os.makedirs(os.path.dirname(path), exist_ok=True)
            subprocess.run(['ffmpeg', '-y', '-loglevel', 'error', '-f', 'concat', '-safe', '0', '-i', 'list.txt',
                            '-vf', 'fps=12,split[a][b];[a]palettegen=max_colors=200:stats_mode=full[p];'
                                   '[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle',
                            '-loop', '0', os.path.abspath(path)], cwd=tmp, check=True)
        finally:
            shutil.rmtree(tmp, ignore_errors=True)
        print('%s: %d frames, %.1f s, %.1f MB' % (os.path.basename(path), len(self.frames),
                                                  sum(ms for _, ms in self.frames) / 1000, os.path.getsize(path) / 1e6),
              flush=True)


def gif(name):
    return os.path.join(OUT, name + '.gif')


def search(e, text, custom=False):
    """the Prefabs panel's search field of the game's prefabs (or of the custom ones), as typed"""
    e.web.evaluate('''(() => {
      const i = [...document.querySelectorAll('aside input[placeholder^="Search"]')][%d];
      i.value = %s; i.dispatchEvent(new Event("input", {bubbles: true})); i.blur();
    })()''' % (1 if custom else 0, json.dumps(text)))
    time.sleep(0.5)


def card(e, text):
    """the middle of the Prefabs panel's first entry showing `text`"""
    return e.web.evaluate('''(() => {
      const el = [...document.querySelectorAll("aside button, aside [role=button], aside li")]
        .find((b) => b.offsetParent && b.textContent.includes(%r));
      if (!el) return null;
      el.scrollIntoView({block: "center"});
      const r = el.getBoundingClientRect();
      return [r.x + r.width / 2, r.y + r.height / 2];
    })()''' % text)


# ---------------------------------------------------------------- the clips
def levels(e):
    """The game's levels as the game draws them: the port from noon into the night, then its weathers."""
    cd.open_level(e, 'ctyport')
    e.call('set_view', {'game_view': True, 'hour': 6, 'weather': 'clear'})
    cd.camera(e, 60, 30, 1560, -52.4, -10.4)
    e.web.tab('Levels')
    time.sleep(5)
    r = Rec(e)
    r.frame(1200)
    yaw = -52.4
    for k in range(34):
        e.call('set_view', {'hour': 6 + k * 0.45})
        yaw += 0.35
        cd.camera(e, 60, 30, 1560, yaw, -10.4)
        r.frame(110, wait=0.12)
    for hour, w in ((16, 'few_clouds'), (14, 'rain'), (21, 'storm_rain'), (10, 'clear')):
        e.call('set_view', {'hour': hour, 'weather': w})
        r.still(1.2, 0.3)
    r.hold(800)
    r.save(gif('levels'))


def editing(e):
    """Select, move, turn, undo: a click on a building takes the whole prefab (its models and their
    collision), dragged, turned with the rotate gizmo's ring (E), undone step by step."""
    cd.street_of_prefabs(e)
    e.call('set_camera', {'position': [10, 40, 95], 'look_at': [-20, 12, -10]})
    time.sleep(3)
    r = Rec(e)
    r.at = e.web.center(320, 200)
    r.frame(600)
    r.move(e.web.center(), 14)                      # its label: a click selects all of it
    r.hold(900)
    r.click(500)                                    # the whole prefab
    r.drag(e.web.center(-170, -50), steps=18)       # moved, see-through where it was
    r.still(1.0, 0.25)
    e.web.key('e')                                  # the rotate gizmo: rings, view ring, trackball
    r.frame(800, wait=0.5)
    ring = gizmo_ring(e)
    if ring:
        r.move(ring, 14)
        r.hold(400)
        r.drag((ring[0] + 14, ring[1] + 3), steps=14)           # about 45 degrees
        r.still(1.0, 0.25)
    e.web.key('w')
    r.frame(400, wait=0.3)
    e.web.key('z', ctrl=True)                       # undone, step by step
    r.frame(500, wait=0.5)
    e.web.key('z', ctrl=True)
    r.frame(500, wait=0.5)
    r.hold(900)
    e.call('select', {'ids': []})
    r.save(gif('editing'))


def gizmo_ring(e):
    """A point on the rotate gizmo's green ring (turning about the vertical), found in a picture of
    the view: on its front half, 45 degrees off its middle, where no other ring crosses it (its
    sides cross the blue ring, its front the red one)"""
    tmp = os.path.join(tempfile.gettempdir(), 'jle-gif-ring.png')
    e.web.mouse('moved', (cd.SIZE[0] - 4, cd.SIZE[1] - 4))
    time.sleep(0.4)
    e.web.shot(tmp)
    im = Image.open(tmp).convert('RGB')
    green = []
    for y in range(120, im.height - 120, 2):
        for x in range(420, im.width - 340, 2):
            r_, g, b = im.getpixel((x, y))
            if g - max(r_, b) > 120:
                green.append((x, y))
    if len(green) < 10:
        return None
    xs = [p[0] for p in green]
    cx, half = (min(xs) + max(xs)) / 2, (max(xs) - min(xs)) / 2
    cy = sum(p[1] for p in green) / len(green)
    front = [p for p in green if p[1] > cy]
    return min(front, key=lambda p: abs(p[0] - (cx - 0.7 * half))) if front else None


def prefabs(e):
    """A prefab picked in its panel, placed where the cursor is; another variant of a building (V)."""
    cd.new_street(e)
    e.call('set_view', {'game_view': True, 'hour': 11, 'weather': 'few_clouds'})
    e.call('set_camera', {'position': [0, 45, 95], 'look_at': [0, 4, 0]})
    e.call('select', {'ids': []})
    e.web.tab('Prefabs')
    search(e, 'house-hq', custom=True)
    time.sleep(3)
    r = Rec(e)
    r.at = e.web.center(200, 150)
    r.frame(700)
    c = card(e, 'house-hq')
    if not c:
        raise SystemExit('prefabs: no card of prefab-j3-ctyslum-house-hq')
    r.move(c, 14)
    r.click()
    r.move(e.web.center(-160, 40), 18)
    r.hold(400)
    r.click(300)
    r.move(e.web.center(40, 60), 14)
    e.web.key('r')                                  # turned
    r.frame(300, wait=0.3)
    r.click(300)
    e.web.key('Escape')
    search(e, '', custom=True)
    search(e, 'slum house')
    time.sleep(3)
    c = card(e, 'lum')
    if c:
        r.move(c, 14)
        r.click()
        r.move(e.web.center(230, 40), 16)
        for _ in range(3):                          # other variants of it
            e.web.key('v')
            r.frame(600, wait=0.6)
        r.click(300)
        e.web.key('Escape')
    search(e, '')
    r.at = e.web.center(300, 200)
    r.still(1.5, 0.5)
    r.save(gif('prefabs'))


def terrain(e):
    """Two of the slums' grounds painted (each one texture: their flagstones, then the cracked ones),
    picked among the Terrain tab's grounds of Haven City's districts; a hill raised with the right
    button."""
    cd.new_level(e)
    e.loaded()
    e.call('set_view', {'game_view': False})
    e.web.tab('Terrain')
    cd.brush(e, style_level='ctysluma', floor_texture='slum-ground-01', mode='paint', size=16)
    for _ in range(120):
        g = e.web.engine('level_style', {'level': 'ctysluma'})
        if g and g.get('floor'):
            break
        time.sleep(0.5)
    # the slums' zone opened: their levels' grounds, a picture and a texture's name each
    e.web.evaluate('''(() => { for (const s of document.querySelectorAll("summary"))
        if (s.textContent.trim().startsWith("Slums")) { if (!s.parentElement.open) s.click(); return; } })()''')
    for _ in range(60):
        time.sleep(1)
        if not e.web.evaluate('document.body.innerText.includes("Reading its decor")'):
            break
    e.call('set_camera', {'position': [0, 30, 44], 'look_at': [0, 0, 0]})
    time.sleep(1.5)
    tile = lambda name: e.web.evaluate('''(() => { const b = Array.from(document.querySelectorAll("button[title]"))
        .find(b => b.title === %r); if (!b) return null; const r = b.getBoundingClientRect();
        return [r.x + r.width / 2, r.y + r.height / 2]; })()''' % name)
    r = Rec(e)
    r.at = tile('Slum flagstones') or e.web.center(-300, 20)
    e.web.mouse('moved', r.at)
    r.frame(600, wait=0.3)
    r.click(300)
    r.move(e.web.center(-300, 20), 10)
    r.drag(e.web.center(300, 20), steps=26, ms=70)
    r.still(2.0, 0.25)
    at = tile('Cracked slum flagstones')
    if at:
        r.move(at, 12)
        r.hold(300)
        r.click(300)
    r.move(e.web.center(-300, 100), 12)
    r.drag(e.web.center(300, 100), steps=26, ms=70)
    r.still(2.5, 0.25)
    cd.brush(e, mode='raise', size=14)
    r.move(e.web.center(-80, 60), 10)
    r.drag(e.web.center(-80, -40), steps=16, button='right')
    r.still(2.0, 0.25)
    r.hold(800)
    e.web.tab('Levels')
    r.save(gif('terrain'))


def arrows(e):
    """A death zone's orange arrows dragged: larger that way, its other side kept."""
    cd.new_street(e)
    e.call('set_view', {'game_view': True, 'hour': 11, 'weather': 'few_clouds'})
    z = e.call('place', {'kind': 'gameplay', 'name': 'death_zone', 'position': [-8, 0.5, 0], 'size': [24, 8, 8]})
    e.call('select', {'ids': [z['nodes'][0]['id']]})
    e.call('set_camera', {'position': [2, 20, 52], 'look_at': [-2, 5, 0]})
    time.sleep(4)
    tmp = os.path.join(tempfile.gettempdir(), 'jle-gif-discs.png')
    e.web.mouse('moved', (cd.SIZE[0] - 4, cd.SIZE[1] - 4))
    time.sleep(0.5)
    e.web.shot(tmp)
    discs = cd.view_discs(e, tmp)
    r = Rec(e)
    r.at = e.web.center(250, 200)
    r.frame(800)
    if discs:
        right = max(discs, key=lambda d: d[0])
        r.move(right, 12)
        r.hold(500)
        r.drag((right[0] + 190, right[1] + 6), steps=24, ms=70)
        r.still(3.0, 0.3)
        top = min(discs, key=lambda d: d[1])
        e.web.mouse('moved', (cd.SIZE[0] - 4, cd.SIZE[1] - 4))
        time.sleep(0.5)
        e.web.shot(tmp)
        discs = cd.view_discs(e, tmp)
        top = min(discs, key=lambda d: d[1]) if discs else top
        r.move(top, 12)
        r.drag((top[0], top[1] - 110), steps=18, ms=70)
        r.still(3.0, 0.3)
    r.hold(800)
    e.web.key('w')
    e.call('select', {'ids': []})
    r.save(gif('arrows'))


def eraser(e):
    """The eraser: what the cursor points at outlined red, taken away by a click; swept over several."""
    cd.street_of_prefabs(e)
    e.call('set_camera', {'position': [10, 40, 95], 'look_at': [-20, 12, -10]})
    trees = cd.place_prefabs(e, ['haven-tree', 'haven-tree'], [-30, 0.5, 30], step=18)
    e.call('select', {'ids': []})
    time.sleep(3)
    r = Rec(e)
    r.at = e.web.center(320, 220)
    r.frame(600)
    e.web.key('x')
    r.frame(300, wait=0.3)
    r.move(e.web.center(), 14)
    r.hold(700)
    r.click(400)
    r.still(1.0, 0.25)
    # the trees, swept with the button held
    r.move(e.web.center(-240, 170), 14)
    r.press()
    r.move(e.web.center(-20, 150), 20, 70, 'left', cd.LEFT)
    r.move(e.web.center(240, 120), 16, 70, 'left', cd.LEFT)
    r.release()
    r.still(1.0, 0.25)
    e.web.key('Escape')
    e.web.key('z', ctrl=True)
    r.frame(1200, wait=0.6)
    del trees
    r.save(gif('eraser'))


def gameplay(e):
    """A jumping course made playable: where Jak starts, a checkpoint, a creature, a death zone; then
    where creatures walk: Create a nav mesh, a rectangle dragged over the square."""
    cd.new_level(e)
    e.loaded()
    e.call('set_view', {'game_view': False})
    e.call('set_camera', {'position': [12, 14, 30], 'look_at': [16, -2, 0]})
    e.web.tab('Gameplay')
    time.sleep(2)
    r = Rec(e)
    r.frame(500)
    for x, y in ((0, 0), (8, 1), (16, 2), (24, 3), (32, 3)):
        e.call('place', {'kind': 'object', 'name': 'plat', 'position': [x, y + 0.5, 0]})
        r.frame(250, wait=0.3)
    e.call('select', {'ids': []})
    for args in ({'name': 'start', 'position': [0, 1, 0], 'yaw_deg': 90},
                 {'name': 'checkpoint', 'position': [16, 3, 0], 'yaw_deg': 90},
                 {'name': 'creature', 'creature': 'grunt', 'position': [32, 4, 0], 'yaw_deg': -90},
                 {'name': 'death_zone', 'position': [16, -12, 0], 'size': [60, 1, 30]}):
        e.call('place', dict(args, kind='gameplay'))
        e.call('select', {'ids': []})
        r.frame(700, wait=0.6)
    r.hold(800)
    cd.new_street(e)
    cd.place_prefabs(e, ['main-town-building-b'], [-35, 0.5, -35])
    cd.place_prefabs(e, ['haven-tree'], [28, 0.5, 10])
    e.call('select', {'ids': []})
    e.call('set_camera', {'position': [0, 75, 105], 'look_at': [0, 0, -10]})
    e.web.tab('Nav-mesh')
    time.sleep(2)
    r.frame(600)
    at = e.web.evaluate('''(() => { const b = [...document.querySelectorAll("aside button")]
      .find((b) => b.offsetParent && b.textContent.trim() === "Create a nav mesh");
      if (!b) return null; const q = b.getBoundingClientRect(); return [q.x + q.width / 2, q.y + q.height / 2]; })()''')
    if at:
        r.at = e.web.center(200, 150)
        r.move(at, 14)
        r.click()
        r.frame(500, wait=0.5)
        # the palette's Surface: a rectangle dragged over the square
        r.move(e.web.center(-150, -110), 14)
        r.drag(e.web.center(280, 180), steps=22, ms=70)
    r.still(6.0, 0.4)
    e.call('select', {'ids': []})
    r.at = None
    r.frame(1500, wait=0.5)
    e.web.key('Escape')
    r.save(gif('gameplay'))


def zones(e):
    """Zones known at a glance: one made with the Zones tab's button, given a color and a name in the
    inspector, written over it in the view; a second one in another color."""
    cd.new_street(e)
    e.call('set_view', {'game_view': False})
    e.call('set_camera', {'position': [0, 20, 32], 'look_at': [0, 2, -2]})
    e.call('select', {'ids': []})
    e.web.tab('Zones')
    time.sleep(2)

    def at(js):
        return e.web.evaluate("""(() => { const b = %s; if (!b) return null; b.scrollIntoView({block: "center"});
            const q = b.getBoundingClientRect(); return [q.x + q.width / 2, q.y + q.height / 2]; })()""" % js)

    name_field = """[...document.querySelectorAll("aside input")].find((i) => i.title && i.title.startsWith("Written over"))"""
    create = """[...document.querySelectorAll("aside button")].find((b) => b.textContent.trim() === "Create a zone")"""
    r = Rec(e)
    r.at = e.web.center(250, 150)
    r.frame(600)
    for spot, size, color, name in ((e.web.center(-150, 40), [16, 7, 16], '22c55e', 'Market music'),
                                    (e.web.center(110, 0), [12, 6, 12], '3b82f6', 'Port loading')):
        before = {n['id'] for n in e.call('find_nodes', {'name': 'zone', 'limit': 50})['nodes']}
        button = at(create)
        if button:
            r.move(button, 12)
            r.click(300)
        r.move(spot, 14)
        r.click(400)                                # the zone placed where the cursor is
        e.web.key('Escape')
        made = [n['id'] for n in e.call('find_nodes', {'name': 'zone', 'limit': 50})['nodes'] if n['id'] not in before]
        if not made:
            continue
        z = made[0]
        e.call('set_shape', {'id': z, 'size': size})
        e.call('select', {'ids': [z]})
        r.frame(500, wait=0.6)
        swatch = at("""document.querySelector('aside button[aria-label="#%s"]')""" % color)
        if swatch:
            r.move(swatch, 12)
            r.click(500)
        field = at(name_field)
        if field:
            r.move(field, 10)
            r.click(200)
            for k in range(1, len(name) + 1):           # typed
                e.web.evaluate("""(() => { const i = %s; i.value = %s; })()""" % (name_field, json.dumps(name[:k])))
                r.frame(60)
            e.web.evaluate("""(() => { const i = %s; i.dispatchEvent(new Event("change", {bubbles: true})); })()""" % name_field)
            r.still(1.0, 0.25)
    e.call('select', {'ids': []})
    r.at = None
    r.still(1.5, 0.5)
    r.hold(800)
    r.save(gif('zones'))


def assistant(e):
    """What an AI assistant builds through the MCP server, call by call, in the window you see."""
    cd.new_street(e)
    e.call('set_view', {'game_view': True, 'hour': 16, 'weather': 'few_clouds'})
    e.call('set_camera', {'position': [60, 70, 110], 'look_at': [0, 5, -10]})
    e.call('select', {'ids': []})
    time.sleep(3)
    r = Rec(e)
    r.caption = 'You: "a small square of Haven City: houses around a fountain, trees"'
    r.frame(2200)
    steps = [
        ('place  main-town-building-a', lambda: cd.place_prefabs(e, ['main-town-building-a'], [-45, 0.5, -20])),
        ('place  main-town-building-c', lambda: cd.place_prefabs(e, ['main-town-building-c'], [-3, 0.5, -20])),
        ('place  main-town-building-d', lambda: cd.place_prefabs(e, ['main-town-building-d'], [39, 0.5, -20])),
        ('place  Slum building (two floors)  variant: 2', lambda: e.call('place', {'kind': 'prefab', 'name': 'Slum building (two floors)',
                                                                                    'variant': 2, 'position': [-48, 0.5, 40]})),
        ('place  small-fountain', lambda: cd.place_prefabs(e, ['small-fountain'], [0, 0.5, 18])),
        ('place  haven-tree  x2', lambda: cd.place_prefabs(e, ['haven-tree', 'haven-tree'], [-25, 0.5, 30], step=50)),
    ]
    for text, do in steps:
        r.caption = 'Assistant: ' + text
        do()
        e.call('select', {'ids': []})
        r.frame(500, wait=0.4)
        r.still(0.9, 0.3)
    r.caption = 'Assistant: capture_view  (looks at it from 1.6 m above the ground)'
    e.call('set_camera', {'position': [8, 2.1, 48], 'look_at': [-4, 10, -10]})
    r.still(2.0, 0.4)
    r.hold(1200)
    r.save(gif('assistant'))



TUTORIAL_STEPS = ('A new level, for Jak 3', "The street: the slums' flagstones, painted",
                  "Two of the game's buildings, two variants", 'A footbridge modeled in Blender, placed',
                  "Jak's start, a checkpoint, a guard's robot", 'The ground creatures walk on, in one click',
                  "A zone playing the slums' music", 'The check: nothing missing',
                  'F5: Jak on the footbridge, in the game', 'Exported for the game')


def tutorial(e):
    """The README's tutorial in one picture: its steps one after the other, a caption each, from
    docs/captures/tutorial/ (capture_docs.py --only tutorial, and the game's window by hand)."""
    folder = os.path.join(cd.REPO, 'docs', 'captures', 'tutorial')
    files = sorted(f for f in os.listdir(folder) if f.endswith('.png'))
    r = Rec.__new__(Rec)
    r.frames = []
    font = ImageFont.truetype('arial.ttf', 17) if os.path.exists('C:/Windows/Fonts/arial.ttf') else None
    for i, f in enumerate(files):
        im = Image.open(os.path.join(folder, f)).convert('RGB').resize((800, 450), Image.LANCZOS)
        d = ImageDraw.Draw(im, 'RGBA')
        text = '%d. %s' % (i + 1, TUTORIAL_STEPS[i] if i < len(TUTORIAL_STEPS) else f)
        w = d.textlength(text, font=font)
        d.rounded_rectangle((14, 392, 14 + w + 26, 426), 8, fill=(18, 22, 28, 230), outline=(249, 115, 22, 255))
        d.text((27, 400), text, fill=(240, 240, 240, 255), font=font)
        r.frames.append([im, 2200])
    r.save(gif('tutorial'))


def lighting(e):
    """The Lighting tab: a slum street's light computed, its lamps placed, then the hour going round:
    the shadows turning with the sun, the lamps lit at night (capture_docs.lighting_level)."""
    cd.lighting_level(e)
    cd.lighting_lamps(e)
    e.call('bake_light', {})
    e.call('set_view', {'game_view': True, 'hour': 7, 'weather': 'clear'})
    e.call('set_camera', {'position': [55, 30, 0], 'look_at': [0, 3, 0]})
    e.web.tab('Lighting')
    time.sleep(3)
    r = Rec(e)
    for k in range(33):                             # 7:00 to 23:00, half an hour a frame
        e.call('set_view', {'hour': 7 + 0.5 * k})
        r.frame(220, wait=0.3)
    r.frame(1600)
    r.save(gif('lighting'))


def button_at(e, text):
    """the middle of the first shown button whose text is `text` (None: none shown)"""
    return e.web.evaluate('''(() => { const b = [...document.querySelectorAll("button")]
      .find((b) => b.offsetParent && b.textContent.trim() === %s);
      if (!b) return null; const q = b.getBoundingClientRect(); return [q.x + q.width / 2, q.y + q.height / 2]; })()'''
                          % json.dumps(text))


def navmesh(e):
    """Where the guards walk, on the README tutorial's street (docs/zones-navmesh-lighting.md): Create
    a nav mesh, a Surface dragged over the ground, then a Path clicked along the street, Enter."""
    e.call('set_view', {'gameplay': False, 'zones': False, 'navmesh': False, 'lights': False})
    cd.tutorial_level(e, upto='gameplay')
    e.call('set_view', {'game_view': True, 'hour': 10})
    e.call('select', {'ids': []})
    cam, look = [-33, 55, 50], [-33, 0, 0]
    e.call('set_camera', {'position': cam, 'look_at': look})
    e.web.tab('Nav-mesh')
    e.call('set_view', {'navmesh': True})      # the tab may have been open already, its view unchecked
    time.sleep(2)
    r = Rec(e)
    r.frame(500)
    at = button_at(e, 'Create a nav mesh')
    r.at = e.web.center(200, 150)
    r.caption = 'Create a nav mesh'
    r.move(at, 14)
    r.click()
    r.frame(500, wait=0.5)
    r.caption = 'Surface: a rectangle over the ground'
    r.move(cd.to_view(e, cam, look, (-52, 0.5, -13)), 14)
    r.drag(cd.to_view(e, cam, look, (-14, 0.5, 13)), steps=20, ms=70)
    r.still(4.0, 0.4)
    r.caption = 'Path: points along the street'
    r.move(button_at(e, 'Path'), 14)
    r.click()
    cam, look = [85, 50, 35], [5, 0, 0]
    e.call('set_camera', {'position': cam, 'look_at': look})
    r.still(1.0, 0.25)
    for p in cd.HOWTO_PATH:
        r.move(cd.to_view(e, cam, look, p), 12)
        r.click(ms=300)
    r.caption = 'Enter: the path is made'
    e.web.key('Enter')
    r.at = None
    r.still(2.0, 0.4)
    e.call('select', {'ids': []})
    e.call('set_camera', {'position': [85, 65, 0], 'look_at': [-12, 0, 0]})
    r.caption = 'A surface and a path: where the guards walk'
    r.still(3.0, 0.4)
    r.hold(1500)
    e.web.key('Escape')
    r.save(gif('navmesh'))


CLIPS = (('levels', levels), ('editing', editing), ('prefabs', prefabs), ('terrain', terrain),
         ('arrows', arrows), ('eraser', eraser), ('gameplay', gameplay), ('navmesh', navmesh), ('zones', zones),
         ('assistant', assistant), ('tutorial', tutorial), ('lighting', lighting))


def main():
    global OUT
    ap = argparse.ArgumentParser()
    ap.add_argument('--port', type=int, default=47941, help="the editor's remote control")
    ap.add_argument('--devtools', type=int, default=9341, help="its web view's DevTools")
    ap.add_argument('--only', default='', help=', '.join(n for n, _ in CLIPS))
    ap.add_argument('--out', default=OUT)
    ap.add_argument('--editor', default='')
    ap.add_argument('--work', default=os.path.join(tempfile.gettempdir(), 'jle-gifs'))
    args = ap.parse_args()
    OUT = args.out
    only = set(filter(None, args.only.split(',')))
    exe = os.path.abspath(args.editor) if args.editor else cd.find_editor()
    e = cd.Editor(exe, args.port, args.devtools, os.path.join(args.work, 'prefs'),
                  {'library_root': cd.LIBRARY.replace('\\', '/'), 'library_chosen': True, 'guide_seen': True,
                   'language': 'en', 'game_installs': {}}, os.path.join(args.work, 'wv2'))
    try:
        for name, f in CLIPS:
            if not only or name in only:
                print(name, flush=True)
                try:
                    f(e)
                except (Exception, SystemExit) as x:     # the next clip all the same
                    print('%s failed: %r' % (name, x), flush=True)
                    for _ in range(2):
                        e.web.key('Escape')
    finally:
        e.close()


if __name__ == '__main__':
    main()
