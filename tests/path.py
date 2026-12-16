#!/usr/bin/env python3
"""Real socket test for the course path, mastery and review: isolated daemon, pinned clock (GAMBITO_XP_NOW_MS), restarted to jump forward.
Test-out of unit 1 through its checkpoint, a concept taken Learn > Practice > Master (mastery 4), the clock jumps 36 days: the concept is cracked,
quick_start brings its position, a correct review restores it; the next jump + a review lesson crowns it (mastery 5, bonus XP).
Usage: tests/path.py [path/to/gambito]   No Stockfish needed (no drill step is played)."""
import json, os, socket, subprocess, sys, tempfile, time

binary = sys.argv[1] if len(sys.argv) > 1 else "target/release/gambito"
lessons = {l["id"]: l for l in json.load(open("content/courses/xadrez/lessons.json"))}
tmp = tempfile.mkdtemp(); sock_dir = os.path.join(tmp, "run"); os.mkdir(sock_dir, 0o700)
DAY = 86_400_000; T0 = 1_800_000_000_000
env = dict(os.environ, XDG_DATA_HOME=os.path.join(tmp, "data"), XDG_CONFIG_HOME=os.path.join(tmp, "config"), GAMBITO_SOCKET=os.path.join(sock_dir, "socket"))
daemon = f = n = None
def boot(now):
    global daemon, f, n
    if daemon: daemon.terminate(); daemon.wait()
    if os.path.exists(env["GAMBITO_SOCKET"]): os.unlink(env["GAMBITO_SOCKET"])
    daemon = subprocess.Popen([binary, "daemon"], env=dict(env, GAMBITO_XP_NOW_MS=str(now)), stderr=subprocess.DEVNULL)
    for _ in range(50):
        if os.path.exists(env["GAMBITO_SOCKET"]): break
        time.sleep(0.1)
    s = socket.socket(socket.AF_UNIX); s.connect(env["GAMBITO_SOCKET"]); f = s.makefile("rw"); n = 0
def call(cmd, **kw):
    global n; n += 1
    req = dict(cmd=cmd, request_id=str(n), **kw); f.write(json.dumps(req) + "\n"); f.flush()
    while True:
        r = json.loads(f.readline())
        if r.get("request_id") == str(n): assert r["ok"], r; return r["data"]
def answer_for(src, step):
    if src["type"] == "explain": return {}
    if src["type"] == "choice": return {"choice": src["answer"]}
    if src["type"] in ("tap", "place"): return {"square": src["answers"][0]}
def play(start, finish_src=None):
    d = call("lesson_start", **start); sid, r = d["session"], {"next": d["step"]}
    pool = [finish_src] if finish_src else [lessons[start["lesson"]]]
    while r["next"]:
        v = r["next"]
        src = next(s for L in pool for s in L["steps"] if s["type"] == v["type"] and s.get("fen") == v.get("fen") and s.get("prompt", s.get("text")) == v.get("prompt", v.get("text")))
        if src["type"] == "move":
            for k in range(0, len(src["line"]), 2): r = call("lesson_answer", session=sid, answer={"move": src["line"][k]}); assert r["correct"], r
        else: r = call("lesson_answer", session=sid, answer=answer_for(src, v))
    return call("lesson_finish", session=sid)
def course(): return call("course_get", course="xadrez")
def node(c, lid):
    return next(l for s in c["course"]["stages"] for u in s["units"] for l in u["lessons"] if l["id"] == lid)
try:
    boot(T0)
    c = course()["course"]
    assert c["new_seasons"] == ["1"] and c["stages"][0]["season"] == "Era Romântica" and c["stages"][0]["intro"], c["stages"][0]
    assert c["current"]["lesson"] == "l-mate-com-dama" and not c["due"], c["current"]
    u1, u2 = c["stages"][0]["units"][:2]
    assert [l["state"] for l in u1["lessons"][:3]] == ["available", "locked", "locked"] and u1["lessons"][-1]["state"] == "available" and u1["lessons"][-1]["testout"]
    assert not u2["unlocked"] and u2["lessons"][-1]["testout"] and u2["lessons"][0]["state"] == "locked", u2["lessons"][0]
    call("course_season_seen", stage="1"); assert course()["course"]["new_seasons"] == []
    # test-out: pass unit 1's checkpoint (every answer right) > unit 2 opens, unit 1's lessons all open
    fin = play({"lesson": "cp-e1-endgame"}); assert fin["percent"] >= 80, fin["percent"]
    c = course()["course"]; u1, u2 = c["stages"][0]["units"][:2]
    assert u2["unlocked"] and u2["lessons"][0]["state"] == "available" and u2["lessons"][1]["state"] == "locked", u2["lessons"][:2]
    assert u1["lessons"][1]["state"] == "available" and u1["lessons"][-1]["state"] == "done" and not u1["complete"]
    # unit 2, first concept: Learn > Practice > Master
    learn, prac, mast = "l-mate-do-canto", "l-mate-do-canto-praticar", "l-mate-do-canto-dominar"; cid = lessons[learn]["concepts"][0]
    fin = play({"lesson": learn}); assert fin["concepts"][0]["mastery"] == 2 and fin["perfect"], fin["concepts"]
    c = course(); assert node(c, learn)["state"] == "done" and node(c, prac)["state"] == "available" and node(c, mast)["state"] == "locked"
    play({"lesson": prac}); play({"lesson": mast})
    p = call("concept_get", concept=cid)["progress"]; assert (p["level"], p["mastery"], p["cracked"]) == (4, 4, False), p
    # the clock jumps 36 days (interval of level 4 is 35): cracked, shown one level lower
    boot(T0 + 36 * DAY)
    p = call("concept_get", concept=cid)["progress"]; assert (p["level"], p["mastery"], p["cracked"]) == (4, 3, True), p
    c = course(); assert node(c, mast)["state"] == "cracked" and node(c, mast)["cracked"] == [cid] and [d["id"] for d in c["course"]["due"]] == [cid], node(c, mast)
    q = call("quick_start")["items"]; item = next(i for i in q if i.get("concept") == cid)
    assert item["type"] == "position" and item["answer_san"] and item["title"], item
    chk = call("train_vis_check", kind="next", fen=item["fen"], answer=item["answer"], answer_san=item["answer_san"], input=item["answer_san"]); assert chk["correct"]
    r = call("course_review", concept=cid, ok=True); assert r["progress"]["cracked"] is False and r["progress"]["mastery"] == 4 and not r["mastered"], r
    assert not [d for d in course()["course"]["due"] if d["id"] == cid] and node(course(), mast)["state"] == "done"
    # a second jump: a review lesson built from the concept's own positions crowns it
    boot(T0 + 72 * DAY)
    rl = [lessons[l] for l in (learn, prac, mast)]; xp0 = call("xp_status")["today"]
    fin = play({"review": cid}, finish_src={"steps": [s for L in rl for s in L["steps"]]})
    assert fin["review"] and fin["mastered"] == [cid] and fin["concepts"][0]["level"] == 5 and fin["xp"]["gained"] == 25, fin
    p = call("concept_get", concept=cid)["progress"]; assert (p["mastery"], p["cracked"]) == (5, False), p
    assert node(course(), mast)["state"] in ("mastered", "done") and call("xp_status")["today"] == xp0 + 25
    print("path test ok")
finally:
    if daemon: daemon.terminate(); daemon.wait()
