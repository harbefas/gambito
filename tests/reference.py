#!/usr/bin/env python3
"""Real socket test of the reference screens: stage exam (auto/manual), timeline, notes, search, and the book reader with a throwaway pack.
Usage: tests/reference.py [path/to/gambito]   Isolated daemon (XDG_DATA_HOME + GAMBITO_SOCKET in a 0700 temp dir)."""
import json, os, socket, subprocess, sys, tempfile, time

binary = sys.argv[1] if len(sys.argv) > 1 else "target/release/gambito"
tmp = tempfile.mkdtemp(); sock_dir = os.path.join(tmp, "run"); os.mkdir(sock_dir, 0o700)
book = os.path.join(tmp, "data/gambito/content/books/tb"); os.makedirs(os.path.join(book, "img"))
json.dump({"id": "tb", "title": "Test Book", "author": "A", "chapters": [{"id": "01", "title": "Game 1 — X – Y", "file": "01.md", "game": 1}]}, open(os.path.join(book, "book.json"), "w"))
open(os.path.join(book, "01.md"), "w").write("# Game 1\n\nA quiet zwischenzug.\n\n![[d1.jpg]]\n\nEnd.\n"); open(os.path.join(book, "img/d1.jpg"), "wb").write(b"x")
env = dict(os.environ, XDG_DATA_HOME=os.path.join(tmp, "data"), XDG_CONFIG_HOME=os.path.join(tmp, "config"), GAMBITO_SOCKET=os.path.join(sock_dir, "socket"))
daemon = subprocess.Popen([binary, "daemon"], env=env, stderr=subprocess.DEVNULL)
try:
    for _ in range(50):
        if os.path.exists(env["GAMBITO_SOCKET"]): break
        time.sleep(0.1)
    s = socket.socket(socket.AF_UNIX); s.connect(env["GAMBITO_SOCKET"]); f = s.makefile("rw"); n = 0
    def call(cmd, ok=True, **kw):
        global n; n += 1
        f.write(json.dumps(dict(cmd=cmd, request_id=str(n), **kw)) + "\n"); f.flush()
        while True:
            r = json.loads(f.readline())
            if r.get("request_id") == str(n):
                assert r["ok"] == ok, r; return r["data"] if ok else r["error"]
    assert not call("course_list")["errors"]
    st = call("ref_list")["stages"]; assert len(st) == 6 and st[0]["season"] == "Era Romântica", st[0]
    s1 = call("ref_stage", stage="1")["stage"]
    assert len(s1["goals"]) == 5 and len(s1["books"]) == 8 and len(s1["concepts"]) == 11 and s1["exam"][0]["auto"] and s1["exam"][0]["ok"] is None, s1["exam"][0]
    assert all(not b["calibre"] for b in s1["books"]), "no Calibre ids in the open content"
    manual = [e for e in s1["exam"] if not e["auto"]]; assert [e["id"] for e in manual] == ["e4"], manual
    call("ref_exam_set", stage="1", item="e4", checked=True)
    assert call("ref_stage", stage="1")["stage"]["exam_done"] == 1
    call("ref_exam_set", ok=False, stage="1", item="nope", checked=True)
    assert len(call("ref_about")["about"]) == 4
    eras = call("ref_timeline")["eras"]; imm = next(g for e in eras for g in e["games"] if g["id"] == "immortal")
    assert len(eras) == 7 and len(imm["fens"]) == len(imm["moves"]) + 1 == 46, len(imm["fens"])
    call("note_set", key="concept:garfo", text="uma nota sobre zwischenzug")
    assert call("note_get", key="concept:garfo")["text"].startswith("uma nota")
    kinds = {r["kind"] for r in call("search_all", q="zwischenzug", studies=[])["results"]}
    assert {"book", "note"} <= kinds, kinds
    assert any(r["kind"] == "concept" and r["id"] == "garfo" for r in call("search_all", q="garfo")["results"])
    assert any(r["kind"] == "stage" for r in call("search_all", q="Hipermodernos")["results"])
    b = call("book_list")["books"]; assert b[0]["id"] == "tb" and b[0]["bookmark"] is None
    ch = call("book_chapter", book="tb", chapter="01"); assert [x["t"] for x in ch["blocks"]] == ["text", "img", "text"] and ch["blocks"][1]["src"].startswith("file://")
    call("book_bookmark", book="tb", chapter="01", pos=0.25); assert call("book_list")["books"][0]["bookmark"] == {"chapter": "01", "pos": 0.25}
    call("book_chapter", ok=False, book="tb", chapter="../x")
    print("PASS reference: stages, exam, timeline, notes, search, books")
finally:
    daemon.terminate()
