"""The editor in its two ways of running, each with fresh preferences: standalone, and as the OpenGOAL
Launcher starts it (--default-library, --game-install). Each time it must start, show its interface,
and find the games installed where it should (the engine's game_installs, library_setup):

- standalone: no game given by a host; the games the Launcher installed on this computer found in
  its settings.json, marked from_launcher; with the Launcher, its library (<installationDir>/
  jak-level-editor) taken without asking, else the first-run assistant to come;
- in the Launcher: the folder it gives for Jak 3, marked from_host; its library, taken without
  asking.

    python tools/smoke_hosts.py                 # the editor of target/release, else target/debug
    python tools/smoke_hosts.py --editor <exe>  # another one (a copy, the portable zip's)

Build the editor first (the build-and-test skill). Exits 1 when a check fails.
"""

import argparse
import json
import os
import shutil
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import capture_docs as cd  # noqa: E402

GAMES = ('jak1', 'jak2', 'jak3')
failures = []


def check(ok, what):
    print('  ok    ' if ok else '  FAIL  ', what)
    if not ok:
        failures.append(what)


def same(a, b):
    return bool(a) and bool(b) and os.path.normcase(os.path.normpath(a)) == os.path.normcase(os.path.normpath(b))


def launcher_settings():
    """The folder the OpenGOAL Launcher of this computer installed its games in, and those games"""
    base = os.environ.get('APPDATA') if os.name == 'nt' else None
    if not base:
        home = os.path.expanduser('~')
        base = (os.path.join(home, 'Library', 'Application Support') if sys.platform == 'darwin'
                else os.environ.get('XDG_CONFIG_HOME') or os.path.join(home, '.config'))
    try:
        with open(os.path.join(base, 'OpenGOAL-Launcher', 'settings.json'), encoding='utf-8') as f:
            s = json.load(f)
    except (OSError, ValueError):
        return '', set()
    games = {g for g, v in (s.get('games') or {}).items() if isinstance(v, dict) and v.get('isInstalled')}
    return s.get('installationDir') or '', games


def installs(e):
    return {g['game']: g for g in e.web.engine('game_installs')}


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--editor', default='', help='the program (by default target/release, else target/debug)')
    ap.add_argument('--port', type=int, default=47990, help="the remote control's port (the second start: +1)")
    ap.add_argument('--devtools', type=int, default=9390, help="the web view's DevTools (the second start: +1)")
    args = ap.parse_args()
    exe = os.path.abspath(args.editor) if args.editor else cd.find_editor()
    work = tempfile.mkdtemp(prefix='jle-smoke-')
    folder, installed = launcher_settings()
    print('OpenGOAL Launcher:', folder or 'none', sorted(installed))
    try:
        print('standalone')
        e = cd.Editor(exe, args.port, args.devtools, os.path.join(work, 'standalone'), None,
                      os.path.join(work, 'wv2-standalone'))
        try:
            check(e.web.evaluate('!!document.querySelector("canvas")'), 'the interface is up')
            got = installs(e)
            check(sorted(got) == list(GAMES), 'the three games listed')
            for g in GAMES:
                i = got.get(g, {})
                check(not i.get('from_host'), '%s: given by no host' % g)
                if folder and g in installed:
                    check(same(i.get('folder'), folder) and i.get('from_launcher'),
                          "%s: found in the Launcher's settings" % g)
            setup = e.web.engine('library_setup')
            if folder:
                check(setup.get('chosen') and same(setup.get('root'), os.path.join(folder, 'jak-level-editor')),
                      "the Launcher's library, without asking")
            else:
                check(not setup.get('chosen'), 'the first-run assistant asks where the library goes')
        finally:
            e.close()

        print('started by the OpenGOAL Launcher')
        given = folder or os.path.join(work, 'OpenGOAL')
        library = os.path.join(work, 'OpenGOAL', 'jak-level-editor')
        e = cd.Editor(exe, args.port + 1, args.devtools + 1, os.path.join(work, 'launcher'), None,
                      os.path.join(work, 'wv2-launcher'),
                      args=['--default-library=' + library, '--game-install=jak3=' + given])
        try:
            check(e.web.evaluate('!!document.querySelector("canvas")'), 'the interface is up')
            jak3 = installs(e).get('jak3', {})
            check(same(jak3.get('folder'), given) and jak3.get('from_host') and not jak3.get('from_launcher'),
                  'jak3: the folder the Launcher gives')
            setup = e.web.engine('library_setup')
            check(setup.get('chosen') and same(setup.get('root'), library), "the Launcher's library, without asking")
        finally:
            e.close()
    finally:
        shutil.rmtree(work, ignore_errors=True)
    print('%d check(s) failed' % len(failures) if failures else 'all checks passed')
    sys.exit(1 if failures else 0)


if __name__ == '__main__':
    main()
