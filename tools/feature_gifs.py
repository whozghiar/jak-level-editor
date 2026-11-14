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
    """Select, move, undo: what the cursor points at, a box, the button held on a building, dragged."""
    cd.street_of_prefabs(e)
    e.call('set_camera', {'position': [10, 40, 95], 'look_at': [-20, 12, -10]})
    time.sleep(3)
    r = Rec(e)
    r.at = e.web.center(320, 200)
    r.frame(600)
    r.move(e.web.center(), 14)                      # its label, the building outlined
    r.hold(700)
    r.press()                                       # held still: the ring fills, then the prefab
    r.still(1.0, 0.15)
    r.release()
    r.hold(500)
    r.drag(e.web.center(-170, -50), steps=18)       # moved, see-through where it was
    r.still(1.0, 0.25)
    e.web.key('d', ctrl=True)                       # a copy, moved right
    r.frame(300, wait=0.4)
    r.at = e.web.center(-170, -50)
    r.drag(e.web.center(80, -40), steps=16)
    r.still(1.0, 0.25)
    e.web.key('z', ctrl=True)
    r.frame(500, wait=0.5)
    e.web.key('z', ctrl=True)
    r.frame(500, wait=0.5)
    r.hold(900)
    e.call('select', {'ids': []})
    r.save(gif('editing'))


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
    """Two of the slums' grounds painted (each one texture: their cobbles, then the dirt of their
    ditches), picked in the Terrain tab's Ground; a hill raised with the right button."""
    e.call('new_level', {'discard_changes': True})
    e.loaded()
    e.call('set_view', {'game_view': False})
    e.web.tab('Terrain')
    e.web.click('Ground')
    cd.brush(e, style_level='ctysluma', floor_texture='slum-ground-01', mode='paint', size=16)
    for _ in range(120):
        g = e.web.engine('terrain_ground', {'level': 'ctysluma'})
        if g and not g.get('reading') and g.get('grounds'):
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
    r.at = tile('slum-ground-01') or e.web.center(-300, 20)
    e.web.mouse('moved', r.at)
    r.frame(600, wait=0.3)
    r.click(300)
    r.move(e.web.center(-300, 20), 10)
    r.drag(e.web.center(300, 20), steps=26, ms=70)
    r.still(2.0, 0.25)
    at = tile('city-slum-ground-2-ditch-03')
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


def walls(e):
    """The industrial zone wall drawn with the mouse from the Terrain tab's Walls: held where a wall
    starts, dragged, let go, turned; a gate put in place of a wall, a watchtower of a corner."""
    cd.new_street(e)
    e.call('set_view', {'game_view': True, 'hour': 11, 'weather': 'few_clouds'})
    e.call('set_camera', {'position': [0, 55, 70], 'look_at': [0, 0, -5]})
    e.web.tab('Terrain')
    e.web.click('Walls')
    time.sleep(1)
    card = e.web.evaluate('''(() => { const b = Array.from(document.querySelectorAll("button[aria-pressed]"))
        .find(b => b.textContent.includes("Industrial zone wall")); if (!b) return null;
        const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()''')
    r = Rec(e)
    r.at = card or e.web.center(-300, 200)
    r.frame(600)
    if card:
        r.click(300)
    else:
        e.web.engine('start_build', {'what': 'wall', 'kit': 'j3-ctyind'})
    time.sleep(2)
    a, b, c = e.web.center(-260, 120), e.web.center(200, 120), e.web.center(200, -120)
    r.move(a, 12)
    r.drag(b, steps=20, ms=70)
    e.call('select', {'ids': []})
    r.still(1.2, 0.3)
    r.drag(c, steps=16, ms=70)
    e.call('select', {'ids': []})
    r.still(1.2, 0.3)
    e.web.engine('start_build', {'what': 'gate', 'kit': 'j3-ctyind'})
    r.move(e.web.center(-30, 118), 14)
    r.hold(500)
    r.click(300)
    e.call('select', {'ids': []})
    r.still(1.5, 0.3)
    e.web.engine('start_build', {'what': 'tower', 'kit': 'j3-ctyind'})
    r.move(b, 14)
    r.hold(500)
    r.click(300)
    e.call('select', {'ids': []})
    r.still(1.5, 0.3)
    e.web.key('Escape')
    e.web.key('Escape')
    r.at = e.web.center(300, 220)
    r.frame(1200, wait=0.5)
    e.web.tab('Levels')
    r.save(gif('walls'))


def arrows(e):
    """A wall's orange arrows (the Scale mode, R) dragged: more of its pieces, never stretched."""
    cd.new_street(e)
    e.call('set_view', {'game_view': True, 'hour': 11, 'weather': 'few_clouds'})
    e.call('build_structure', {'kind': 'wall', 'level': 'ctysluma', 'position': [-8, 0, 0], 'length': 24})
    e.call('set_camera', {'position': [2, 20, 52], 'look_at': [-2, 5, 0]})
    e.web.key('r')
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
    where creatures walk, made in one click."""
    e.call('new_level', {'discard_changes': True})
    e.loaded()
    e.call('set_view', {'game_view': False})
    e.call('set_camera', {'position': [12, 14, 30], 'look_at': [16, -2, 0]})
    e.web.tab('Gameplay')
    time.sleep(2)
    r = Rec(e)
    r.frame(500)
    for x, y in ((0, 0), (8, 1), (16, 2), (24, 3), (32, 3)):
        e.call('place', {'kind': 'shape', 'name': 'box', 'style': 'ctyport', 'position': [x, y, 0], 'size': [4, 1, 4]})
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
    for x, z in ((-12, -6), (6, 4), (14, -10)):
        e.call('place', {'kind': 'shape', 'name': 'box', 'position': [x, 0.5, z], 'size': [4, 3, 4]})
    e.call('select', {'ids': []})
    e.call('set_camera', {'position': [0, 34, 48], 'look_at': [0, 0, -4]})
    e.web.tab('Nav-mesh')
    time.sleep(2)
    r.frame(600)
    at = e.web.evaluate('''(() => { const b = [...document.querySelectorAll("aside button")]
      .find((b) => b.offsetParent && b.textContent.trim() === "Make it for the whole level");
      if (!b) return null; const q = b.getBoundingClientRect(); return [q.x + q.width / 2, q.y + q.height / 2]; })()''')
    if at:
        r.at = e.web.center(200, 150)
        r.move(at, 14)
        r.click()
    r.still(6.0, 0.4)
    e.call('select', {'ids': []})
    r.at = None
    r.frame(1500, wait=0.5)
    r.save(gif('gameplay'))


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
        ('build_house  level: ctysluma', lambda: e.call('build_house', {'level': 'ctysluma', 'position': [-48, 0.5, 40],
                                                                         'seed': 2})),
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


CLIPS = (('levels', levels), ('editing', editing), ('prefabs', prefabs), ('terrain', terrain), ('walls', walls),
         ('arrows', arrows), ('eraser', eraser), ('gameplay', gameplay), ('assistant', assistant))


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
