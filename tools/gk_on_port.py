#!/usr/bin/env python3
"""A copy of OpenGOAL's gk that listens for goalc on another port than the game's own.

gk listens on 8111 + the game's number (8112 Jak 1, 8113 Jak II, 8114 Jak 3) whatever its --port
says (game/runtime.cpp, deci2_runner): two games cannot run at once, and an agent's game takes the
port of another session's. In gk's code that is `mov edi, 8111` then `add edi, [g_game_version]`
(bytes bf af 1f 00 00 03 3d): the copy has 8111 changed so that it listens on PORT. The gk given is
only read. The editor's Try in the game does the same by itself (editor/game_test.rs, gk_on_port).

  python tools/gk_on_port.py <gk.exe> <port> [--game jak3] [--out <folder>]

Then start the copy as you start gk, and tell goalc where it listens:

  <copy>/gk.exe -v --game jak3 --proj-path <data> -- -boot -fakeiso -debug
  goalc:  (lt "127.0.0.1" <port>)
"""

import argparse
import os
import sys

GAMES = ['jak1', 'jak2', 'jak3']
LISTENER, THEN = bytes([0xbf, 0xaf, 0x1f]), bytes([0x00, 0x00, 0x03, 0x3d])


def gk_on_port(gk, port, game, out):
    code = bytearray(open(gk, 'rb').read())
    at = [i + 1 for i in range(len(code) - 6) if code[i:i + 3] == LISTENER and code[i + 3:i + 7] == THEN]
    if len(at) != 1:
        sys.exit(f"{gk}: its listener's port not found ({len(at)} places): another build of gk")
    code[at[0]:at[0] + 4] = (port - (GAMES.index(game) + 1)).to_bytes(4, 'little')
    os.makedirs(out, exist_ok=True)
    copy = os.path.join(out, os.path.basename(gk))
    with open(copy, 'wb') as f:
        f.write(code)
    return copy


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument('gk')
    a.add_argument('port', type=int)
    a.add_argument('--game', default='jak3', choices=GAMES)
    a.add_argument('--out', help='the folder of the copy (default: gk-<port> next to this script\'s repository .cache)')
    o = a.parse_args()
    out = o.out or os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), '.cache', f'gk-{o.port}')
    copy = gk_on_port(o.gk, o.port, o.game, out)
    print(copy)
    print(f'goalc: (lt "127.0.0.1" {o.port})')


if __name__ == '__main__':
    main()
