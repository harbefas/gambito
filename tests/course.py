#!/usr/bin/env python3
"""Real socket test for the course: isolated daemon, one full tactic lesson and one endgame lesson (with its drill) played to the end.
Usage: tests/course.py [path/to/gambito]   Answers come from content/courses/xadrez/lessons.json; Stockfish plays the drill."""
import json, os, socket, subprocess, sys, tempfile, time

binary = sys.argv[1] if len(sys.argv) > 1 else "target/release/gambito"
lessons = {l["id"]: l for l in json.load(open("content/courses/xadrez/lessons.json"))}
tmp = tempfile.mkdtemp(); sock_dir = os.path.join(tmp, "run"); os.mkdir(sock_dir, 0o700)
env = dict(os.environ, XDG_DATA_HOME=os.path.join(tmp, "data"), XDG_CONFIG_HOME=os.path.join(tmp, "config"), GAMBITO_SOCKET=os.path.join(sock_dir, "socket"))
daemon = subprocess.Popen([binary, "daemon"], env=env, stderr=subprocess.DEVNULL)
try:
    for _ in range(50):
        if os.path.exists(env["GAMBITO_SOCKET"]): break
        time.sleep(0.1)
    s = socket.socket(socket.AF_UNIX); s.connect(env["GAMBITO_SOCKET"]); f = s.makefile("rw")
    n = 0
    def call(cmd, **kw):
        global n; n += 1
        req = dict(cmd=cmd, request_id=str(n), **kw); print(">", json.dumps(req)[:160]); f.write(json.dumps(req) + "\n"); f.flush()
        while True:
            r = json.loads(f.readline())
            if r.get("request_id") == str(n):
                print("<", json.dumps(r)[:260]); assert r["ok"], r; return r["data"]
    helper = subprocess.Popen(["stockfish"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    def best(fen):
        helper.stdin.write(f"position fen {fen}\ngo movetime 200\n"); helper.stdin.flush()
        for l in helper.stdout:
            if l.startswith("bestmove"): return l.split()[1]
    c = call("course_list"); assert not c["errors"] and c["concepts"] >= 61, c
    assert call("concept_get", concept="oposicao")["backlinks"], "Zugzwang links to Oposição"
    assert len(call("concept_list", area="mate", search="mate do")["concepts"]) >= 2
    xp0 = call("xp_status")["today"]
    def play_drill(sid, src):
        v = call("drill_start", fen=src["fen"], side=src["side"], goal=src["goal"], moves=src["moves"], title="t")
        try:
            call("lesson_answer", session=sid, answer={"drill_session": v["session"], "drill_outcome": "success"}); raise SystemExit("forged drill outcome accepted")
        except AssertionError: print("forged drill outcome rejected")
        while v["status"] == "playing": v = call("drill_move", session=v["session"], notation=best(v["fen"]))
        return call("lesson_answer", session=sid, answer={"drill_session": v["session"]})
    for lid in ("l-garfo", "l-lucena"):
        d = call("lesson_start", lesson=lid); sid, r, L = d["session"], {"next": d["step"]}, lessons[lid]
        while r["next"]:
            src = L["steps"][r["next"]["index"]]
            if src["type"] == "explain": r = call("lesson_answer", session=sid, answer={})
            elif src["type"] == "choice": r = call("lesson_answer", session=sid, answer={"choice": src["answer"]})
            elif src["type"] in ("tap", "place"): r = call("lesson_answer", session=sid, answer={"square": src["answers"][0]})
            elif src["type"] == "move":
                for k in range(0, len(src["line"]), 2):
                    r = call("lesson_answer", session=sid, answer={"move": src["line"][k]}); assert r["correct"], r
            else: r = play_drill(sid, src)
        fin = call("lesson_finish", session=sid); print("FINISH", lid, fin["correct"], fin["total"], fin["xp"])
        assert fin["xp"]["gained"] >= 10
    print("course progress:", json.dumps(call("course_get", course="xadrez")["course"]["stages"][0]["units"][0]["lessons"][:2])[:200])
    print("xp today", xp0, "->", call("xp_status")["today"])
finally:
    daemon.terminate(); daemon.wait()
