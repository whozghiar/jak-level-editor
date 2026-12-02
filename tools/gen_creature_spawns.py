#!/usr/bin/env python3
"""Fills the `spawn` of the creatures of Jak 1 and Jak II in data/creatures.json: the code files
(.o stems, in their DGO's order) and the art groups a level's DGO needs for the type it places
(`spawn.type`), read from the game's decompiled code (a jak-project checkout's goal_src). Jak 3's
come from data/jak3/game-data.json (tools/gen_game_data.py).

The code: the file defining the type and, of the files before it in a DGO that has it (not the
common code, GAME.CGO and KERNEL.CGO, always loaded), those defining what it uses (types,
functions, globals, skeleton groups, particle groups by id), then what those use; the DGO giving
the fewest files. The art groups: those of the skeleton groups the code names, but the common ones.

Usage: python tools/gen_creature_spawns.py <jak-project>/goal_src
"""

import glob
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
JSON = os.path.join(REPO, 'data', 'creatures.json')

RX_DEF = re.compile(r'^\((?:deftype|defun|defun-debug|defbehavior|define|define-perm|defskelgroup|defpartgroup)\s+([^\s()]+)', re.M)
RX_TOKEN = re.compile(r"[a-z0-9*][a-z0-9*\-!?<>=+/%_.]*")
RX_GROUP_ID = re.compile(r'\(defpartgroup\s+\S+.*?:id\s+(\d+)', re.S)
RX_PART_ID = re.compile(r'^\(defpart\s+(\d+)', re.M)
RX_GROUP_REF = re.compile(r'\*part-group-id-table\*\s+(\d+)')
RX_PART_REF = re.compile(r'\(sp-item\s+(\d+)')
RX_SKEL = re.compile(r'^\(defskelgroup\s+([^\s()]+)\s+([^\s()]+)', re.M)


def read(path):
    with open(path, encoding='utf-8', errors='replace') as f:
        return f.read()


class Source:
    def __init__(self, text):
        self.defs = set(RX_DEF.findall(text))
        self.tokens = set(RX_TOKEN.findall(text))
        self.groups = set(RX_GROUP_ID.findall(text))
        self.parts = set(RX_PART_ID.findall(text))
        self.group_refs = set(RX_GROUP_REF.findall(text))
        self.part_refs = set(RX_PART_REF.findall(text))


def game_tables(root):
    dgos = {}
    for gd in sorted(glob.glob(os.path.join(root, 'dgos', '*.gd'))):
        text = read(gd)
        dgos[os.path.basename(gd)] = (re.findall(r'"([^"]+)\.o"', text), re.findall(r'"([^"]+)\.go"', text))
    common = set(dgos.get('game.gd', ([], []))[0]) | set(dgos.get('kernel.gd', ([], []))[0])
    common_art = set(dgos.get('game.gd', ([], []))[1])
    paths = {}
    for p in glob.glob(os.path.join(root, '**', '*.gc'), recursive=True):
        paths.setdefault(os.path.splitext(os.path.basename(p))[0], p)
    art_known = {a for _, (_, gos) in dgos.items() for a in gos}
    return dgos, common, common_art, paths, art_known


def needs(stem, pool, sources):
    """The files of `pool` (in order) the file `stem` needs, with it, in pool order."""
    taken = [stem]
    changed = True
    while changed:
        changed = False
        tokens = set().union(*(sources[s].tokens for s in taken))
        group_refs = set().union(*(sources[s].group_refs for s in taken))
        part_refs = set().union(*(sources[s].part_refs for s in taken))
        for g in pool:
            if g in taken:
                continue
            src = sources[g]
            if src.defs & tokens or src.groups & group_refs or src.parts & part_refs:
                taken.append(g)
                changed = True
    return [g for g in pool + [stem] if g in taken]


def spawn_of(etype, tables, cache):
    dgos, common, common_art, paths, art_known = tables

    def source(stem):
        if stem not in cache:
            cache[stem] = Source(read(paths[stem])) if stem in paths else Source('')
        return cache[stem]

    home = None
    for stem, p in paths.items():
        if re.search(r'^\(deftype %s\s' % re.escape(etype), read(p), re.M):
            home = stem
            break
    if home is None:
        raise SystemExit(f'{etype}: no deftype')
    best = []
    if home not in common:
        for name, (code, _) in dgos.items():
            if home in code and name not in ('game.gd', 'kernel.gd'):
                pool = [s for s in code[:code.index(home)] if s not in common]
                for s in pool:
                    source(s)
                files = needs(home, pool, cache | {home: source(home)})
                if not best or len(files) < len(best):
                    best = files
    # the art groups of the skeleton groups the code names (the common code's own too)
    skels = {}
    for stem in list(paths):
        if stem in common or stem in best or stem == home:
            for name, ag in RX_SKEL.findall(read(paths[stem])):
                skels.setdefault(name, ag)
    tokens = set().union(*(source(s).tokens for s in (best or [home])))
    art = []
    for name, ag in skels.items():
        go = ag + '-ag'
        if name in tokens and go in art_known and go not in common_art and go not in art:
            art.append(go)
    if home in common:
        # the type of the common code: the skeleton groups its own file names
        art = [ag + '-ag' for name, ag in RX_SKEL.findall(read(paths[home]))
               if ag + '-ag' in art_known and ag + '-ag' not in common_art]
    return best, sorted(set(art), key=art.index)


def main():
    if len(sys.argv) != 2:
        print(__doc__)
        return
    with open(JSON, encoding='utf-8') as f:
        data = json.load(f)
    for game in ('jak1', 'jak2'):
        tables = game_tables(os.path.join(sys.argv[1], game))
        cache = {}
        for c in data[game]:
            spawn = c.get('spawn')
            if not spawn:
                continue
            code, art = spawn_of(spawn['type'], tables, cache)
            spawn['code'] = code
            spawn['art'] = art
            print(f"{game} {spawn['type']}: {len(spawn['code'])} code files {spawn['code']}, art {art}")
    with open(JSON, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(data, f, ensure_ascii=False, indent=4)


if __name__ == '__main__':
    main()
