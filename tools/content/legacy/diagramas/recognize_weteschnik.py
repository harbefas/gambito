"""Weteschnik, Chess Tactics from Scratch (Calibre 315): the 300 test positions (PDF pages 236..334 even, 6 per page).
  recognize_weteschnik.py features <pdf> <work>   # extract boards, features, k-means + contact sheet
Cached: <work>/feats.npz + meta.json. Later stages in weteschnik_build.py.
Board images: gray, ~1450px, frame = long dark lines, side-to-move marker right of the frame (filled triangle down = Black, outline up = White).
"""
import sys, io, json, re
from pathlib import Path
import numpy as np
import pymupdf
from PIL import Image
sys.path.insert(0, str(Path(__file__).parent))
import dlib


def frame(a):
    h, w = a.shape
    for fr in (0.55, 0.4, 0.3):  # lower thresholds cope with slightly skewed scans
        xs = np.where(a.sum(0) > fr * h * 0.8)[0]
        ys = np.where(a.sum(1) > fr * w * 0.8)[0]
        if len(xs) > 1 and len(ys) > 1 and xs.max() - xs.min() > 1000 and ys.max() - ys.min() > 1000:
            return (xs.min(), ys.min(), xs.max(), ys.max())
    return None


def marker(a, box):
    x0, y0, x1, y1 = box
    reg = a[y0:y1, x1 + 12:]
    third = (y1 - y0) // 3
    top, bot = reg[:third].sum(), reg[-third:].sum()
    if max(top, bot) < 300:
        return None
    return "b" if top > bot else "w"


def pages():
    return range(236, 335, 2)


def main():
    pdf, work = sys.argv[2:4]
    work = Path(work); work.mkdir(parents=True, exist_ok=True)
    d = pymupdf.open(pdf)
    meta, F = [], []
    for pi, pg in enumerate(pages()):
        p = d[pg]
        chap = re.sub(r"\s+", " ", p.get_text().split("\n")[0] + " " + p.get_text().split("\n")[1])
        m = re.search(r"Test Positions\s*[-–]\s*(.+?)(?:\s+\d+\s*)?$", chap)
        chap = (m.group(1) if m else chap).strip()
        cells = [(cx, cy) for cx in ((30, 300), (330, 603)) for cy in ((56, 332), (346, 620), (638, 912))]
        for k, (cx, cy) in enumerate(cells):
            for dy in (0, 8, -8, 14, -14, 20, -20, 26, -26, 34, -34, 42):
                pix = p.get_pixmap(clip=pymupdf.Rect(cx[0], cy[0] + dy, cx[1], cy[1] + dy), dpi=400, colorspace=pymupdf.csGRAY)
                g = Image.frombytes("L", (pix.width, pix.height), pix.samples)
                a = np.asarray(g) < 110
                box = frame(a)
                if box and box[2] - box[0] > 1000 and box[3] - box[1] > 1000 and box[1] > 4 and box[3] < a.shape[0] - 4:
                    break
            ex = pi * 6 + k + 1
            if not box or box[2] - box[0] < 800 or box[3] - box[1] < 800:
                print("no frame ex", ex); continue
            x0, y0, x1, y1 = box
            F.append(dlib.sq_feats(g, x0 + 6, y0 + 6, x1 - 5, y1 - 5))
            meta.append(dict(clip=[cx[0], cy[0] + dy, cx[1], cy[1] + dy], ex=ex, page=pg, chapter=chap, stm=marker(a, box), box=[int(v) for v in box]))
            if len(meta) in (1, 150):
                g.save(work / f"sample{len(meta)}.png")
    X = np.stack(F)
    np.savez(work / "feats.npz", X=X)
    json.dump(meta, open(work / "meta.json", "w"))
    print(len(meta), "boards; stm known", sum(m["stm"] is not None for m in meta))
    flat = X.reshape(-1, dlib.F * dlib.F)
    C, a = dlib.kmeans(flat, 150, seed=3)
    np.savez(work / "cluster.npz", C=C, a=a)
    # 15 cols x 10 rows sheet, 64px cells
    from PIL import ImageDraw
    cols, cell = 15, 64
    img = Image.new("RGB", (cols * cell, 10 * (cell + 12)), "white"); dr = ImageDraw.Draw(img)
    for j in range(150):
        mm = np.where(a == j)[0]
        if not len(mm): continue
        rep = mm[((flat[mm] - C[j]) ** 2).sum(1).argmin()]
        x, y = (j % cols) * cell, (j // cols) * (cell + 12)
        img.paste(Image.fromarray((flat[rep].reshape(16, 16) * 255).astype(np.uint8)).resize((cell - 4, cell - 4)).convert("RGB"), (x + 2, y))
        dr.rectangle((x + 1, y - 1, x + cell - 2, y + cell - 4), outline="red")
        dr.text((x + 2, y + cell - 3), f"{j} {len(mm)}", fill="black")
    img.save(work / "clusters.png")


if __name__ == "__main__":
    main()
