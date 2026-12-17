"""Weteschnik 315 -> Woodpecker PGN.  Run after recognize_weteschnik.py features.
Usage: weteschnik_build.py <pdf> <work> <templates_dir> <out.pgn> [--no-engine]
"""
import sys, re, json, io, random
from pathlib import Path
import numpy as np, pymupdf, chess, chess.pgn, chess.engine
from PIL import Image
sys.path.insert(0, str(Path(__file__).parent))
import dlib, solparse

pdf, work, tdir, out = sys.argv[1:5]
work, tdir = Path(work), Path(tdir)
meta = json.load(open(work / "meta.json"))
X = np.load(work / "feats.npz")["X"]
T = np.load(tdir / "template.npz"); labels = json.load(open(tdir / "labels.json"))
lab_list = [labels.get(str(j), ".") for j in range(len(T["C"]))]
keep = [j for j, l in enumerate(lab_list) if l != "?"]  # '?' = contaminated cluster (rank-1 frame bleed), not used
lab_list = [lab_list[j] for j in keep]
flat = X.reshape(-1, 256)
lab, d, mg = dlib.classify(flat, T["C"][keep], lab_list)
lab, d, mg = lab.reshape(-1, 64), d.reshape(-1, 64), mg.reshape(-1, 64)
dthr, mthr = float(np.quantile(d, 0.997)), float(np.quantile(mg, 0.003))
doc = pymupdf.open(pdf)

NUM = {"S": "5", "s": "5", "O": "0", "o": "0", "I": "1", "l": "1"}
sol = {}
for pg in range(237, 336, 2):
    t = doc[pg].get_text()
    parts = re.split(r"^\(\s*([\dSsOoIl][\dSsOoIl ]{0,4})\)[ \t]*", t, flags=re.M)
    for k in range(1, len(parts) - 1, 2):
        n = int("".join(NUM.get(c, c) for c in parts[k] if c != " "))
        body = parts[k + 1]
        hdr, _, rest = body.partition("\n")
        sol[n] = dict(hdr=hdr.strip(), text=re.sub(r"\s+", " ", rest))

recs = []
for i, m in enumerate(meta):
    pl = dlib.fen_placement(list(lab[i]))
    flg = [(k // 8, k % 8) for k in range(64) if mg[i, k] < mthr or (lab[i, k] != "." and d[i, k] > dthr)]
    issues, _ = dlib.check_pos(pl, m["stm"])
    recs.append(dict(m=m, pl=pl, flg=flg, issues=issues))
print("positions", len(recs), "legal-with-marker-stm", sum(not r["issues"] for r in recs), "flagged", sum(bool(r["flg"]) for r in recs))

# --- solutions
for r in recs:
    m = r["m"]; s = sol.get(m["ex"]); r["dec"] = None
    if not s or not m["stm"] or r["issues"]:
        continue
    r["dec"] = solparse.decode(f"{r['pl']} {m['stm']} - - 0 1", s["text"])
    r["hdr"] = s["hdr"]
print("with decoded first move:", sum(1 for r in recs if r["dec"] and (r["dec"]["moves"] or r["dec"]["first_cands"])))

# --- review sheets (spot-check 30 random + flagged)
def crop(r):
    c = r["m"]["clip"]; p = doc[r["m"]["page"]]
    pix = p.get_pixmap(clip=pymupdf.Rect(*c), dpi=110, colorspace=pymupdf.csGRAY)
    return Image.frombytes("L", (pix.width, pix.height), pix.samples)
random.seed(11)
spot = sorted(random.sample(range(len(recs)), 30))
for n in range(0, 30, 12):
    dlib.review_sheet([(crop(recs[i]), recs[i]["pl"], f"ex{recs[i]['m']['ex']} stm={recs[i]['m']['stm']}", []) for i in spot[n:n + 12]], str(work / f"spot_{n // 12}.png"))
fl = [i for i, r in enumerate(recs) if r["flg"] or r["issues"]]
for n in range(0, min(len(fl), 24), 12):
    dlib.review_sheet([(crop(recs[i]), recs[i]["pl"], f"ex{recs[i]['m']['ex']} {','.join(recs[i]['issues'])}", recs[i]["flg"]) for i in fl[n:n + 12]], str(work / f"flag_{n // 12}.png"))
json.dump(dict(spot=[recs[i]["m"]["ex"] for i in spot], flagged=[recs[i]["m"]["ex"] for i in fl]), open(work / "review_index.json", "w"))
if "--no-engine" in sys.argv:
    sys.exit()

# --- engine verification + PGN
eng = chess.engine.SimpleEngine.popen_uci("stockfish"); eng.configure({"Threads": 4, "Hash": 512})
LIM = chess.engine.Limit(depth=20, time=10)
def cp(sc, me):
    return sc.pov(me).score(mate_score=100000)
games, dropped, kept = [], [], 0
for r in recs:
    m = r["m"]; ex = m["ex"]
    if r["issues"]: dropped.append((ex, "illegal/invalid position " + ",".join(r["issues"]))); continue
    if not r["dec"]: dropped.append((ex, "no solution text matched")); continue
    dec = r["dec"]; b = chess.Board(f"{r['pl']} {m['stm']} - - 0 1")
    mv = dec["moves"]; why = ""
    if not mv and dec["first_cands"]:
        cands = [chess.Move.from_uci(u) for u in dec["first_cands"]]
        best = eng.analyse(b, LIM, root_moves=cands) if len(cands) > 1 else None
        if best:
            mv = [best["pv"][0].uci()]; why = "first move chosen by engine among text-matching candidates"
        else:
            mv = [dec["first_cands"][0]]
    if not mv: dropped.append((ex, "solution text not decodable: " + dec["note"])); continue
    me = b.turn
    info = eng.analyse(b, LIM, multipv=2)
    top = info[0]; best_cp = cp(top["score"], me)
    first = chess.Move.from_uci(mv[0])
    if top["pv"][0] != first:
        bi = eng.analyse(b, LIM, root_moves=[first]); bcp = cp(bi["score"], me)
        if bcp < best_cp - 25:
            dropped.append((ex, f"engine prefers {b.san(top['pv'][0])} ({best_cp}) over book {b.san(first)} ({bcp})")); continue
        why = (why + "; " if why else "") + f"book move equal-strength to engine best ({bcp} vs {best_cp})"
    elif len(info) > 1 and cp(info[1]["score"], me) > best_cp - 200 and abs(best_cp) < 90000 and best_cp < 200:
        pass  # engine-best but not clearly better than second; still kept (book move is the engine's pick)
    g = chess.pgn.Game()
    g.headers.update({"Event": "Weteschnik - Chess Tactics from Scratch", "Site": "?", "Date": "????.??.??", "Round": "?", "White": "?", "Black": "?", "Result": "*",
                      "Title": f"Weteschnik · {m['chapter']} · Ex {ex}", "Theme": m["chapter"].lower(), "SetUp": "1", "FEN": b.fen(),
                      "Source": f"300 Test Positions, ex {ex}, pdf p{m['page']}", "Game": r.get("hdr", ""),
                      "Eval": f"Stockfish d20: {'mate' if abs(best_cp) > 90000 else best_cp} cp for solver" + (f"; {why}" if why else "")})
    node = g; bb = b.copy(); used = 0
    for u in mv:
        mm = chess.Move.from_uci(u)
        if mm not in bb.legal_moves: break
        node = node.add_main_variation(mm); bb.push(mm); used += 1
    g.headers["Plies"] = str(used)
    games.append(str(g) + "\n\n"); kept += 1
eng.quit()
Path(out).write_text("".join(games))
json.dump(dict(kept=kept, dropped=dropped), open(work / "result.json", "w"))
print("kept", kept, "dropped", len(dropped))
from collections import Counter
print(Counter(re.sub(r"[\d()-]+", "", x[1])[:40] for x in dropped).most_common(8))
