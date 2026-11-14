#!/usr/bin/env python3
"""Generates data/jak3/zones.json: what a zone of the editor can play in Jak 3 (io/zones.rs).

  musics   the game's musics: the :music-bank of its levels and the 'music its code sets
  voices   the game's voice lines with a hint (*talker-speech*, engine/ambient/ambient-h.gc):
           name, who speaks, the hint's text id
  sounds   the ambient loops the game's regions play (sound-play-loop), with the level that plays
           them and the sound banks that level loads (its first continue point's :want-sound)

Usage: python tools/gen_zone_data.py <jak-project>/goal_src <library>
       (the library: the levels extracted by the editor, <library>/jak3/<level>/level.json)
"""

import glob
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(os.path.dirname(HERE), 'data', 'jak3', 'zones.json')


def read(path):
    with open(path, encoding='utf-8') as f:
        return f.read()


def musics(src):
    found = set()
    for path in glob.glob(os.path.join(src, 'jak3', '**', '*.gc'), recursive=True):
        found |= set(re.findall(r"(?:set-setting! 'music|:music-bank) '([a-z0-9-]+)", read(path)))
    return sorted(found)


def voices(src):
    text = read(os.path.join(src, 'jak3', 'engine', 'ambient', 'ambient-h.gc'))
    out = []
    for block in text.split("(new 'static 'talker-speech-class")[1:]:
        name = re.search(r':name "([^"]+)"', block)
        if not name or name.group(1) == 'none':
            continue
        who = re.search(r':channel \(gui-channel ([a-z0-9-]+)\)', block)
        hint = re.search(r':text-message \(text-id ([a-z0-9-]+)\)', block)
        out.append({'name': name.group(1), 'who': who.group(1) if who else '',
                    'text': hint.group(1) if hint else ''})
    return out


def level_banks(src):
    """level -> the sound banks of its first continue point that loads some"""
    text = read(os.path.join(src, 'jak3', 'engine', 'level', 'level-info.gc'))
    banks = {}
    for block in re.split(r'\n\(define ', text)[1:]:
        level = block.split()[0]
        for want in re.findall(r":want-sound \(new 'static 'array symbol 3 ([^)]*)\)", block):
            names = [w.lstrip("'") for w in want.split() if w != '#f']
            if names:
                banks[level] = names
                break
    return banks


def sounds(src, library):
    banks = level_banks(src)
    found = {}
    for path in sorted(glob.glob(os.path.join(library, 'jak3', '*', 'level.json'))):
        level = os.path.basename(os.path.dirname(path))
        try:
            trees = json.loads(read(path)).get('region_trees') or {}
        except ValueError:
            continue
        for tree in trees.values() if isinstance(trees, dict) else []:
            for region in tree.get('regions', []):
                for key in ('on-enter', 'on-inside', 'on-exit'):
                    for name in re.findall(r'sound-play-loop "([^"]+)"', str(region.get(key, ''))):
                        found.setdefault(name, level)
    return [{'name': n, 'level': lv, 'banks': banks.get(lv, [])} for n, lv in sorted(found.items())]


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    src, library = sys.argv[1], sys.argv[2]
    data = {'format': 1, 'musics': musics(src), 'voices': voices(src), 'sounds': sounds(src, library)}
    with open(OUT, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(data, f, indent=1)
        f.write('\n')
    print(f"{OUT}: {len(data['musics'])} musics, {len(data['voices'])} voices, "
          f"{len(data['sounds'])} sounds")


if __name__ == '__main__':
    main()
