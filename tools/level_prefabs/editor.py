"""A private Jak Level Editor for looking at levels and prefabs, apart from the user's own:

    python editor.py start | stop | call <tool> '<json args>' [picture.png]

It runs the built editor (JLE_EXE, else target/release, else target/debug) with preferences, a WebView2 folder and
a remote-control port of its own (JLE_PORT, 47911 by default: give each agent its own), on the
repository's library. call sends one of the editor's MCP tools (open_level, place, set_camera,
capture_view...) and saves the picture capture_view returns."""
import base64, json, os, socket, subprocess, sys, time
from engine import REPO, LIB, WORK

sys.path.insert(0, os.path.join(REPO, "tools"))
import capture_docs as cd  # noqa: E402  (the DevTools client of the documentation's pictures)

PORT = int(os.environ.get("JLE_PORT", "47911"))
DEVTOOLS = PORT - 38560          # 9351 for the default port
HOME = os.path.join(WORK, f"editor-{PORT}")
EXE = os.environ.get("JLE_EXE") or next(
    p for p in (os.path.join(REPO, "target", b, "jak-level-editor.exe") for b in ("release", "debug")) if os.path.exists(p))


def start():
    prefs = os.path.join(HOME, "prefs")
    os.makedirs(prefs, exist_ok=True)
    with open(os.path.join(prefs, "prefs.json"), "w", encoding="utf-8") as f:
        json.dump({"library_root": LIB.replace("\\", "/"), "library_chosen": True, "guide_seen": True, "language": "en",
                   "game_installs": {}}, f)
    env = dict(os.environ, WEBVIEW2_USER_DATA_FOLDER=os.path.join(HOME, "wv2"), JLE_PREFS_DIR=prefs,
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=%d" % DEVTOOLS)
    p = subprocess.Popen([EXE, "--lang", "en", "--remote-port", str(PORT)], env=env, stdout=subprocess.DEVNULL,
                         stderr=subprocess.DEVNULL, creationflags=0x00000008 | 0x00000200)   # detached
    with open(os.path.join(HOME, "pid"), "w") as f:
        f.write(str(p.pid))
    for _ in range(300):
        try:
            socket.create_connection(("127.0.0.1", PORT), timeout=1).close()
            break
        except OSError:
            time.sleep(0.2)
    # the 3D view at 1600 x 900, drawn, and answering
    w = cd.DevTools(DEVTOOLS)
    w.send("Emulation.setDeviceMetricsOverride", width=1600, height=900, deviceScaleFactor=1, mobile=False)
    for _ in range(300):
        if w.evaluate('!!document.querySelector("canvas")'):
            break
        time.sleep(0.2)
    for _ in range(20):
        if "error" not in call("capture_view", {"width": 64, "height": 64}, check=False):
            break
        time.sleep(0.5)
    print("started", p.pid)


def stop():
    with open(os.path.join(HOME, "pid")) as f:
        pid = int(f.read())
    subprocess.run(["taskkill", "/PID", str(pid), "/T", "/F"], capture_output=True)   # only the editor this file started
    print("stopped", pid)


def call(tool, args=None, image=None, check=True):
    with open(os.path.join(HOME, "prefs", "remote.json"), encoding="utf-8") as f:
        token = json.load(f)["token"]
    s = socket.create_connection(("127.0.0.1", PORT), timeout=900)
    f = s.makefile("rwb")
    f.write((json.dumps({"id": 1, "tool": tool, "args": args or {}, "token": token}) + "\n").encode())
    f.flush()
    while True:
        a = json.loads(f.readline())
        if a.get("id") == 1:
            break
    s.close()
    if not a.get("ok"):
        if check:
            raise SystemExit("%s: %s" % (tool, a.get("error")))
        return {"error": a.get("error")}
    if image and a.get("image"):
        os.makedirs(os.path.dirname(os.path.abspath(image)), exist_ok=True)
        with open(image, "wb") as g:
            g.write(base64.b64decode(a["image"]))
    return a.get("result")


def loaded():
    """waits for the level the editor is opening"""
    for _ in range(900):
        if not call("get_status")["document"]["loading"]:
            return
        time.sleep(0.2)


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "start":
        start()
    elif cmd == "stop":
        stop()
    elif cmd == "call":
        r = call(sys.argv[2], json.loads(sys.argv[3]) if len(sys.argv) > 3 else {}, sys.argv[4] if len(sys.argv) > 4 else None)
        if sys.argv[2] in ("open_level", "add_level", "new_level", "open_project"):
            loaded()
        print(json.dumps(r, indent=1)[:6000])
