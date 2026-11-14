"""Builds a set's prefabs in Blender and exports them to the editor's library:

    python run_build.py <set> all|name,name [export 0|1]

Reads .cache/level-prefabs/recipes-<set>.json (written by recipes_<set>.py) and sends
blender_build.py to the open Blender through Blender Lab's MCP server (Blender must run with its
MCP extension listening on port 9877), 5 prefabs per call: the MCP client gives up after about
5 minutes while Blender goes on running the script. With export 1 (the default) each prefab is
written to library/prefabricated/custom/prefab-<zone>-<name>.glb (the set's zone, engine.ZONES:
the Custom part of the editor's Prefabs panel), its buildings and walls made solid
(blender_fill.py); with 0 only its size and triangles are printed.

Several agents may share one Blender: a lock folder lets one build run at a time, and it is
released only once Blender answers a ping again (a timed-out call may still be running).

    python run_build.py <set> all|names [export] --headless [--shots]

builds the whole set in a Blender of its own, without a window (blender -b): no MCP, no lock, several
sets at once in parallel; --shots writes a picture of each (three quarters, from above) to
.cache/level-prefabs/review-custom/."""
import json, os, subprocess, sys, time
from engine import REPO, WORK, custom_meta, custom_name, recipes_path

MCP = ["uvx", "--from", "git+https://projects.blender.org/lab/blender_mcp.git@v1.0.3#subdirectory=mcp",
       "blender-mcp", "--transport", "stdio"]
MCP_ENV = {"BLENDER_MCP_PORT": "9877", "BLENDER_PATH": "C:/Program Files/Blender Foundation/Blender 5.2/blender.exe"}
LOCK = os.path.join(WORK, "blender.lock")
BLENDER = MCP_ENV["BLENDER_PATH"]
BUILD = os.path.join(os.path.dirname(os.path.abspath(__file__)), "blender_build.py")


def blender(code):
    """runs code in Blender (the MCP tool execute_blender_code), returns what it printed"""
    p = subprocess.Popen(MCP, stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=dict(os.environ, **MCP_ENV))
    n = 0

    def rpc(method, params=None, notify=False):
        nonlocal n
        msg = {"jsonrpc": "2.0", "method": method, **({"params": params} if params is not None else {})}
        if not notify:
            n += 1
            msg["id"] = n
        p.stdin.write((json.dumps(msg) + "\n").encode())
        p.stdin.flush()
        while not notify:
            line = p.stdout.readline()
            if not line:
                return {"error": "the MCP server closed"}
            a = json.loads(line)
            if a.get("id") == n:
                return a

    try:
        rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "run_build", "version": "1"}})
        rpc("notifications/initialized", notify=True)
        r = rpc("tools/call", {"name": "execute_blender_code", "arguments": {"code": code}})
    finally:
        p.stdin.close()
        p.terminate()
    if "error" in r:
        return "RPC ERROR " + json.dumps(r["error"])
    out = "\n".join(c.get("text", "") for c in r["result"]["content"])
    try:
        d = json.loads(out)
        return d.get("stdout", "") + ("\nSTDERR " + d["stderr"] if d.get("stderr") else "")
    except ValueError:
        return out


def headless(code, name):
    """code run by a Blender without a window (blender -b): what it printed"""
    os.makedirs(WORK, exist_ok=True)
    path = os.path.join(WORK, f"_headless-{name}.py")
    with open(path, "w", encoding="utf-8") as f:
        f.write(code)
    r = subprocess.run([BLENDER, "-b", "--factory-startup", "--python", path], capture_output=True, text=True,
                       encoding="utf-8", errors="replace")
    return r.stdout + ("\nSTDERR " + r.stderr[-3000:] if r.returncode else "")


def reports(out):
    """the JLE_REPORT lines of a build's output, merged"""
    rep = {}
    for line in out.splitlines():
        if line.startswith("JLE_REPORT"):
            rep.update(json.loads(line[11:]))
    return rep


def locked(fn):
    os.makedirs(WORK, exist_ok=True)
    while True:
        try:
            os.mkdir(LOCK)
            break
        except FileExistsError:
            if time.time() - os.path.getmtime(LOCK) > 3600:   # held an hour: its holder crashed
                os.rmdir(LOCK)
            time.sleep(5)
    try:
        return fn()
    finally:
        for _ in range(60):   # until Blender is free again
            if "JLE_PONG" in blender("print('JLE_PONG')"):
                break
            time.sleep(10)
        os.rmdir(LOCK)


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    s, names = args[0], args[1].split(",")
    export = len(args) < 3 or args[2] == "1"
    path = recipes_path(s)
    with open(path, encoding="utf-8") as f:
        rec = json.load(f)
    if names == ["all"]:
        names = [k for k in rec if not k.startswith("_")]
    if "--headless" in sys.argv:
        out = {n: [f"custom/{custom_name(s, n)}", custom_meta(s, n, rec[n], rec.get("_level", s))] for n in names}
        shots = f"SHOTS = {os.path.join(WORK, 'review-custom')!r}\n" if "--shots" in sys.argv else ""
        code = (f"REPO = {REPO!r}\nRECIPES = {path!r}\nSET = {s!r}\nNAMES = {names!r}\nEXPORT = {export}\n{shots}"
                f"OUT = {json.dumps(out)}\nexec(open({BUILD!r}, encoding='utf-8').read())\n")
        text = headless(code, s)
        for k, v in reports(text).items():
            print(f"{k:40s} {v}", flush=True)
        if "JLE_REPORT" not in text:
            print("NO REPORT", text[-3000:])
        sys.exit()
    for i in range(0, len(names), 5):
        batch = names[i:i + 5]
        # where each goes and what it says it is
        out = {n: [f"custom/{custom_name(s, n)}", custom_meta(s, n, rec[n], rec.get("_level", s))] for n in batch}
        code = (f"REPO = {REPO!r}\nRECIPES = {path!r}\nSET = {s!r}\nNAMES = {batch!r}\nEXPORT = {export}\n"
                f"OUT = {json.dumps(out)}\nexec(open({BUILD!r}, encoding='utf-8').read())\n")
        out = locked(lambda: blender(code))
        j = out.find("JLE_REPORT")
        if j < 0:
            print("NO REPORT for", batch, out[-2000:], flush=True)
            continue
        for k, v in json.loads(out[j + 11:].splitlines()[0]).items():
            print(f"{k:40s} {v}", flush=True)
