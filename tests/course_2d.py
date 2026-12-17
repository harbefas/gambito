#!/usr/bin/env python3
"""Socket test of the phase 2d content: isolated daemon, every lesson of the strategy / openings / practical-play units (and, with PACK_DIR, the
repertoire and Chernev lessons of the personal pack) is played to the end with the stored answers and must score 100%.
Usage: tests/course_2d.py [path/to/gambito] [PACK_DIR]   PACK_DIR is a content root (contains courses/xadrez-2d/)."""
import json, os, socket, subprocess, sys, tempfile, time

binary = sys.argv[1] if len(sys.argv) > 1 else "target/release/gambito"
pack = sys.argv[2] if len(sys.argv) > 2 else None
tmp = tempfile.mkdtemp(); sock_dir = os.path.join(tmp, "run"); os.mkdir(sock_dir, 0o700)
env = dict(os.environ, XDG_DATA_HOME=os.path.join(tmp, "data"), XDG_CONFIG_HOME=os.path.join(tmp, "config"), GAMBITO_SOCKET=os.path.join(sock_dir, "socket"))
if pack: env["GAMBITO_CONTENT_DIR"] = pack
daemon = subprocess.Popen([binary, "daemon"], env=env, stderr=subprocess.DEVNULL)
try:
    for _ in range(50):
        if os.path.exists(env["GAMBITO_SOCKET"]): break
        time.sleep(0.1)
    s = socket.socket(socket.AF_UNIX); s.connect(env["GAMBITO_SOCKET"]); f = s.makefile("rw"); n = 0
    def call(cmd, **kw):
        global n; n += 1
        f.write(json.dumps(dict(cmd=cmd, request_id=str(n), **kw)) + "\n"); f.flush()
        while True:
            r = json.loads(f.readline())
            if r.get("request_id") == str(n):
                assert r["ok"], r; return r["data"]
    c = call("course_list"); assert not c["errors"], c["errors"]
    course = call("course_get", course="xadrez")["course"]
    want = {"e1-aberturas", "e2-estrutura", "e2-pratica", "e3-estrategia"} | ({"e2-repertorio"} if pack else set())
    units = [u for st in course["stages"] for u in st["units"] if u["id"] in want]
    assert {u["id"] for u in units} == want, [u["id"] for u in units]
    lessons = {l["id"]: l for l in json.load(open("content/courses/xadrez/lessons.json"))}
    if pack: lessons.update({l["id"]: l for l in json.load(open(os.path.join(pack, "courses/xadrez-2d/lessons.json")))})
    count = 0
    for u in units:
        for node in u["lessons"]:
            lid = node["id"]; L = lessons[lid]
            d = call("lesson_start", lesson=lid); sid, r = d["session"], {"next": d["step"]}
            while r["next"]:
                src = L["steps"][r["next"]["index"]]
                if src["type"] == "explain": r = call("lesson_answer", session=sid, answer={})
                elif src["type"] == "choice": r = call("lesson_answer", session=sid, answer={"choice": src["answer"]})
                elif src["type"] == "tap":
                    for a in src["answers"][1:]: pass  # every listed square is accepted; the first is enough here
                    r = call("lesson_answer", session=sid, answer={"square": src["answers"][-1]})
                elif src["type"] == "move":
                    for k in range(0, len(src["line"]), 2): r = call("lesson_answer", session=sid, answer={"move": src["line"][k]}); assert r["correct"], (lid, r)
                else: raise SystemExit(f"{lid}: unexpected step {src['type']}")
            fin = call("lesson_finish", session=sid); assert fin["percent"] == 100, (lid, fin); count += 1
    print(f"ok: {count} lessons in {len(units)} units played at 100%")
finally:
    daemon.terminate(); daemon.wait()
