"""The library the tools read and write by default: the one the editor uses (its preferences'
library_root: on a computer with the OpenGOAL Launcher, the Launcher's jak-level-editor folder), else
library/ of the repository. Each tool's --library gives another.

    import editor_library; editor_library.library()
"""
import json
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def prefs_file():
    """The editor's prefs.json (crates/core/src/prefs.rs: Prefs::dir)"""
    if os.name == 'nt':
        base = os.environ.get('APPDATA', '')
    elif sys.platform == 'darwin':
        base = os.path.expanduser('~/Library/Application Support')
    else:
        base = os.environ.get('XDG_DATA_HOME') or os.path.expanduser('~/.local/share')
    return os.path.join(base, 'OpenGOAL', 'level-editor', 'prefs.json')


def library():
    try:
        with open(prefs_file(), encoding='utf-8') as f:
            root = json.load(f).get('library_root') or ''
    except (OSError, ValueError):
        root = ''
    return root if root and os.path.isdir(root) else os.path.join(REPO, 'library')


if __name__ == '__main__':
    print(library())
