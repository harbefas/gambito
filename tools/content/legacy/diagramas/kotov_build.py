"""Kotov 376 -> calculation PGN.  Run after recognize_kotov.py features.
Usage: kotov_build.py <pdf> <work> <templates_dir> <out.pgn> [--no-engine]
Solution = the longest line decodable (solparse) from OCR text of the same/adjacent spread that starts with a legal,
check/capture-consistent move for the diagram's side to move and runs >= MINPLY plies. Engine checks the first move.
"""
import sys, re, json, random
from pathlib import Path
import numpy as np, pymupdf, chess, chess.pgn, chess.engine
from PIL import Image
sys.path.insert(0, str(Path(__file__).parent))
import dlib, solparse

pdf, work, tdir, out = sys.argv[1:5]
work, tdir = Path(work), Path(tdir)
MINPLY = 4
meta = json.load(open(work / "meta.json"))
for m_ in meta: m_["stm"] = m_["stm"].lower() if m_["stm"] else None
texts = {int(k): v for k, v in json.load(open(work / "texts.json")).items()}
X = np.load(work / "feats.npz")["X"]
T = np.load(tdir / "template.npz"); labels = json.load(open(tdir / "labels.json"))
lab_list = [labels.get(str(j), ".") for j in range(len(T["C"]))]
lab, d, mg = dlib.classify(X.reshape(-1, 256), T["C"], lab_list)
lab, d, mg = lab.reshape(-1, 64), d.reshape(-1, 64), mg.reshape(-1, 64)
dthr, mthr = float(np.quantile(d, 0.997)), float(np.quantile(mg, 0.003))
doc = pymupdf.open(pdf)
recs = []
for i, m in enumerate(meta):
    pl = dlib.fen_placement(list(lab[i]))
    flg = [(k // 8, k % 8) for k in range(64) if mg[i, k] < mthr or (lab[i, k] != "." and d[i, k] > dthr)]
    recs.append(dict(m=m, pl=pl, flg=flg))
    recs[-1]["issues"] = dlib.validate(pl, m["stm"] or "w")
print("boards", len(recs), "legal", sum(not r["issues"] for r in recs), "flagged", sum(bool(r["flg"]) for r in recs))

def best_line(pl, stm, pg):
    sides = [stm] if stm else ["w", "b"]
    txt = "\n".join(texts.get(p, "") for p in (pg - 1, pg, pg + 1)).replace("\n", " ")
    best = (0, None, None)
    for s in sides:
        fen = f"{pl} {s} - - 0 1"
        try: chess.Board(fen)
        except ValueError: continue
        for h in list(solparse.HEAD2.finditer(txt)):
            r = solparse.decode(fen, txt[h.start():], maxply=30, nodots=True, strict_first=True)
            if len(r["moves"]) > best[0]:
                best = (len(r["moves"]), s, r["moves"])
    return best

for r in recs:
    r["line"] = best_line(r["pl"], r["m"]["stm"], r["m"]["page"]) if not r["issues"] else (0, None, None)
good = [r for r in recs if r["line"][0] >= MINPLY]
print("with >=%d-ply line:" % MINPLY, len(good))

def crop(r):
    x, y, w, h = r["m"]["box"]; k = 72 / 300
    pm = doc[r["m"]["page"]].get_pixmap(clip=pymupdf.Rect((x - 90) * k, (y - 6) * k, (x + w + 6) * k, (y + h + 6) * k), dpi=170, colorspace=pymupdf.csGRAY)
    return Image.frombytes("L", (pm.width, pm.height), pm.samples)
random.seed(5)
pool = random.sample(range(len(recs)), 36)
for n in range(0, 36, 6):
    dlib.review_sheet([(crop(recs[i]), recs[i]["pl"], f"p{recs[i]['m']['page']} stm={recs[i]['m']['stm']} {','.join(recs[i]['issues'])}", recs[i]["flg"]) for i in sorted(pool)[n:n + 6]], str(work / f"spot_{n // 6}.png"), cols=2, size=440)
gi = [i for i, r in enumerate(recs) if r["line"][0] >= MINPLY]
for n in range(0, min(len(gi), 36), 12):
    dlib.review_sheet([(crop(recs[i]), recs[i]["pl"], f"p{recs[i]['m']['page']} line={recs[i]['line'][0]}", recs[i]["flg"]) for i in gi[n:n + 12]], str(work / f"good_{n // 12}.png"))
if "--no-engine" in sys.argv: sys.exit()

eng = chess.engine.SimpleEngine.popen_uci("stockfish"); eng.configure({"Threads": 4, "Hash": 512})
LIM = chess.engine.Limit(depth=20, time=10)
cp = lambda sc, me: sc.pov(me).score(mate_score=100000)
games, dropped = [], []
for r in recs:
    pgno = r["m"]["page"]; tag = f"pdf p{pgno} diagram {r['m']['k']}"
    if r["issues"]: dropped.append((tag, "illegal position " + ",".join(r["issues"]))); continue
    n, s, mv = r["line"]
    if n < MINPLY: dropped.append((tag, "no book line matched (%d plies)" % n)); continue
    b = chess.Board(f"{r['pl']} {s} - - 0 1"); me = b.turn
    if not b.is_valid(): dropped.append((tag, "invalid with side " + s + ": " + ",".join(f.name for f in chess.Status if f in b.status() and f != chess.Status.VALID))); continue
    try:
        info = eng.analyse(b, LIM, multipv=2); top = info[0]; bc = cp(top["score"], me)
    except chess.engine.EngineError as ex_:
        print("engine died on", b.fen(), flush=True)
        eng = chess.engine.SimpleEngine.popen_uci("stockfish"); eng.configure({"Threads": 4, "Hash": 512})
        dropped.append((tag, "engine crashed on this position (malformed)")); continue
    first = chess.Move.from_uci(mv[0]); note = ""
    if top["pv"][0] != first:
        bi = eng.analyse(b, LIM, root_moves=[first]); bk = cp(bi["score"], me)
        if bk < bc - 25: dropped.append((tag, f"engine prefers {b.san(top['pv'][0])} ({bc}) over book {b.san(first)} ({bk})")); continue
        note = f"; book move equal-strength ({bk} vs {bc})"
    g = chess.pgn.Game()
    g.headers.update({"Event": "Kotov - Think Like a Grandmaster", "Site": "?", "Date": "????.??.??", "Round": "?", "White": "?", "Black": "?", "Result": "*",
                      "Title": f"Kotov · calculation · pdf p{pgno} d{r['m']['k'] + 1}", "Theme": "calculation", "SetUp": "1", "FEN": b.fen(),
                      "Source": tag, "SideToMoveSource": "W/B marker beside diagram" if r["m"]["stm"] else "inferred from book line legality",
                      "Eval": f"Stockfish d20: {'mate' if abs(bc) > 90000 else bc} cp for side to move{note}"})
    node = g; bb = b.copy(); used = 0
    for u in mv:
        mm = chess.Move.from_uci(u)
        if mm not in bb.legal_moves: break
        node = node.add_main_variation(mm); bb.push(mm); used += 1
    g.headers["Plies"] = str(used)
    games.append(str(g) + "\n\n")
eng.quit()
Path(out).write_text("".join(games))
json.dump(dict(kept=len(games), dropped=dropped), open(work / "result.json", "w"))
print("kept", len(games), "dropped", len(dropped))
