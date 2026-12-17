"""Silman, Complete Endgame Course (Calibre 370). Usage:
  recognize_silman370.py features <epub> <work>      # extract squares + k-means + contact sheet
  recognize_silman370.py run <epub> <work> <out.pgn> # classify with <work>/template.npz + labels.json
Diagrams: 400x400 JPEG, 'Diagram N' title, coordinates, hatched dark squares, dashed-line overlays.
"""
import sys, io, json, re, zipfile, pickle
from pathlib import Path
import numpy as np
from PIL import Image
sys.path.insert(0, str(Path(__file__).parent))
import dlib, epub_extract

STM = re.compile(r"\b(White|Black) to (?:move|play)\b", re.I)


def board_box(g):
    a = np.asarray(g) < 110
    xs = np.where(a.sum(0) > 0.65 * a.shape[0] * 0.8)[0]
    ys = np.where(a.sum(1) > 0.65 * a.shape[1] * 0.8)[0]
    if len(xs) < 2 or len(ys) < 2:
        return None
    x0, x1, y0, y1 = xs.min(), xs.max(), ys.min(), ys.max()
    if x1 - x0 < 250 or y1 - y0 < 250:
        return None
    return x0 + 4, y0 + 4, x1 - 3, y1 - 3  # skip double frame


MOVE = re.compile(r"(?<![\w.])(\d{1,2})(\.\.\.|\.)\s*([KQRBN]?[a-h]?[1-8]?x?[a-h][1-8](?:=[QRBN])?|O-O(?:-O)?)")


def stm_from_move(pl, text):
    """Unknown side to move: the first move quoted after the diagram must be legal for exactly one side."""
    import chess
    m = MOVE.search(text[:250])
    if not m:
        return None
    ok = []
    for s in "wb":
        try:
            b = chess.Board(pl + f" {s} - - 0 1")
            if (m.group(2) == "...") == (s == "b") and b.is_valid():
                b.parse_san(m.group(3)); ok.append(s)
        except ValueError:
            pass
    return ok[0] if len(ok) == 1 else None


def load(epub):
    z = zipfile.ZipFile(epub)
    its = epub_extract.items(epub)
    recs, X = [], []
    for it in its:
        im = Image.open(io.BytesIO(z.read(it["img"]))).convert("L")
        bb = board_box(im) if im.size == (400, 400) else None
        if not bb:
            continue
        m = STM.search(it["after"][:140])
        recs.append(dict(img=it["img"], doc=it["doc"], bbox=[int(v) for v in bb], after=it["after"],
                         stm=("w" if m.group(1).lower() == "white" else "b") if m else None))
        X.append(dlib.sq_feats(im, *bb))
    return z, recs, np.stack(X)


def main():
    mode, epub, work = sys.argv[1:4]
    work = Path(work); work.mkdir(parents=True, exist_ok=True)
    z, recs, X = load(epub)
    print(len(recs), "diagrams")
    flat = X.reshape(-1, dlib.F * dlib.F)
    if mode == "features":
        C, a = dlib.kmeans(flat, 90)
        np.savez(work / "cluster.npz", C=C, a=a)
        dlib.contact_sheet(flat, C, a, str(work / "clusters.png"))
        return
    out = sys.argv[4]
    T = np.load(work / "template.npz")
    labels = json.load(open(work / "labels.json"))
    lab_list = [labels.get(str(j), ".") for j in range(len(T["C"]))]
    lab, d, mg = dlib.classify(flat, T["C"], lab_list)
    lab, d, mg = lab.reshape(-1, 64), d.reshape(-1, 64), mg.reshape(-1, 64)
    dthr = float(np.quantile(d, 0.997))
    mthr = float(np.quantile(mg, 0.003))
    print("flag thresholds: dist>%.3f or margin<%.3f" % (dthr, mthr))
    from PIL import Image as I
    results = []
    for i, r in enumerate(recs):
        pl = dlib.fen_placement(list(lab[i]))
        flg = [(k // 8, k % 8) for k in range(64) if mg[i, k] < mthr or (lab[i, k] != "." and d[i, k] > dthr)]
        r["stm_src"] = "text 'X to move'" if r["stm"] else None
        if not r["stm"]:
            r["stm"] = stm_from_move(pl, r["after"])
            r["stm_src"] = "first move in text (legal for that side only)" if r["stm"] else None
        issues, fstm = dlib.check_pos(pl, r["stm"])
        results.append(dict(pl=pl, flg=flg, issues=issues, fstm=fstm))
    # solution matching: same placement appears again on a 'solution' page (text contains 'Go back')
    sol = {}
    for r, x in zip(recs, results):
        if "Go back" in r["after"] or "Go back" in r["doc"]:
            sol.setdefault(x["pl"], []).append(r)
    zf = z
    games, flagged, nsol, nstm = [], [], 0, 0
    for i, (r, x) in enumerate(zip(recs, results)):
        m = re.search(r"(\d+)\.jpeg", r["img"]); num = int(m.group(1))
        comment = r["after"][:700]
        extra = {}
        if "See solution" in r["after"] and x["pl"] in sol:
            s = [q for q in sol[x["pl"]] if q is not r]
            if s:
                txt = re.sub(r"<<\s*Go back.*$", "", s[0]["after"]).strip()
                extra["SolutionMatch"] = "best-effort: same position found on solutions page"
                comment = "QUESTION: " + comment + " || SOLUTION: " + txt[:1500]
                nsol += 1
        if r["stm"]: nstm += 1
        games.append(dlib.pgn_game("Silman - Complete Endgame Course", x["pl"], r["stm"], f"image {Path(r['img']).name}", comment,
                                   dict(extra, **({"SideToMoveSource": r["stm_src"]} if r["stm_src"] else {}), **({"Review": "FLAGGED " + ";".join(x["issues"] + ["low-confidence-squares"] * bool(x["flg"]))} if (x["flg"] or x["issues"]) else {})), x["fstm"]))
        if x["flg"] or x["issues"]:
            flagged.append(i)
    Path(out).write_text("".join(games))
    print(f"diagrams={len(recs)} flagged={len(flagged)} (illegal={sum(bool(x['issues']) for x in results)}) stm={nstm} solutions_matched={nsol}")
    # review sheets
    def crop(i):
        return I.open(io.BytesIO(zf.read(recs[i]["img"]))).convert("RGB")
    def title(i):
        return f"{Path(recs[i]['img']).name} stm={recs[i]['stm']} {','.join(results[i]['issues'])}"
    for n in range(0, len(flagged), 12):
        dlib.review_sheet([(crop(i), results[i]["pl"], title(i), results[i]["flg"]) for i in flagged[n:n + 12]], str(work / f"review_{n // 12:02d}.png"))
    import random
    random.seed(7)
    sp = sorted(random.sample(range(len(recs)), 24))
    for n in range(0, 24, 12):
        dlib.review_sheet([(crop(i), results[i]["pl"], title(i), []) for i in sp[n:n + 12]], str(work / f"spot_{n // 12}.png"))
    json.dump(dict(spot=sp, flagged=flagged), open(work / "review_index.json", "w"))


if __name__ == "__main__":
    main()
