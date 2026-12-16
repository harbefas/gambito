#!/usr/bin/env python3
"""Real socket test for drills: isolated daemon, real Stockfish playing both the user's side and the opponent.
Usage: tests/drills.py [path/to/gambito]  (plays every drill of the sample set to a detected result)"""
import json, os, socket, subprocess, sys, tempfile, time

binary = sys.argv[1] if len(sys.argv) > 1 else "target/release/gambito"
tmp = tempfile.mkdtemp(); sock_dir = os.path.join(tmp, "run"); os.mkdir(sock_dir, 0o700)
env = dict(os.environ, XDG_DATA_HOME=os.path.join(tmp, "data"), XDG_CONFIG_HOME=os.path.join(tmp, "config"), GAMBITO_SOCKET=os.path.join(sock_dir, "socket"), GAMBITO_DRILL_MOVETIME="150")
daemon = subprocess.Popen([binary, "daemon"], env=env, stderr=subprocess.DEVNULL)
try:
    for _ in range(50):
        if os.path.exists(env["GAMBITO_SOCKET"]): break
        time.sleep(0.1)
    s = socket.socket(socket.AF_UNIX); s.connect(env["GAMBITO_SOCKET"]); f = s.makefile("rw")
    n = 0
    def call(cmd, **kw):
        global n; n += 1
        req = dict(cmd=cmd, request_id=str(n), **kw); print(">", json.dumps(req)[:200]); f.write(json.dumps(req) + "\n"); f.flush()
        while True:
            r = json.loads(f.readline())
            if r.get("request_id") == str(n):
                print("<", json.dumps(r)[:300]); assert r["ok"], r; return r["data"]
    helper = subprocess.Popen(["stockfish"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    def best(fen):
        helper.stdin.write(f"position fen {fen}\ngo movetime 200\n"); helper.stdin.flush()
        for l in helper.stdout:
            if l.startswith("bestmove"): return l.split()[1]
    call("drill_examples")
    sets = call("drill_sets")["sets"]; sid = sets[0]["id"]
    drills = call("drill_set", set=sid)["drills"]
    for d in drills:
        v = call("drill_start", drill=d["id"])
        while v["status"] == "playing":
            v = call("drill_move", session=v["session"], notation=best(v["fen"]))
        print("RESULT", d["title"], "->", v["result"], "in", v["user_moves"], "moves\n")
    print(json.dumps(call("drill_set", set=sid)["set"]))
    v = call("drill_start", fen="rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1", goal="play", elo=1350, title="Sparring")
    v = call("drill_move", session=v["session"], notation="e5")
    print("analyse:", call("drill_analyse", session=v["session"])); print("study:", str(call("drill_study", session=v["session"]))[:120])
finally:
    daemon.terminate(); daemon.wait()
