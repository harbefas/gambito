"""Kotov, Think Like a Grandmaster (Calibre 376): scanned spreads (no text layer), diagrams drawn on the page.
  recognize_kotov.py features <pdf> <work>   # render spreads, detect boards (OpenCV contours), OCR text (tesseract), features + k-means
Per spread: boards masked out, tesseract --psm 3 for the text (figurines come out garbled -> solparse.py decodes by destination square).
"""
import sys, json, subprocess, re
from pathlib import Path
import numpy as np, cv2, pymupdf
from PIL import Image, ImageDraw
sys.path.insert(0, str(Path(__file__).parent))
import dlib


TMP = Path(sys.argv[3]) if len(sys.argv) > 3 else Path(".")


def boards(gray):
    b = (gray < 120).astype(np.uint8)
    cs, _ = cv2.findContours(b, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
    out = []
    for c in cs:
        x, y, w, h = cv2.boundingRect(c)
        if 380 < w < 620 and 380 < h < 620 and abs(w - h) < 50 and len(c) > 150:
            out.append((x, y, w, h))
    return sorted(out, key=lambda r: (r[0] > gray.shape[1] // 2, r[1], r[0]))


def marker(gray, x, y, w, h):
    """Letter W/B printed left (or right) of the diagram."""
    for x0, x1 in ((max(0, x - 95), x - 4), (x + w + 4, min(gray.shape[1], x + w + 95))):
        reg = gray[y:y + h // 2, x0:x1]
        if reg.size and (reg < 110).sum() > 120:
            Image.fromarray(reg).resize((reg.shape[1] * 2, reg.shape[0] * 2)).save(str(TMP / "m.png"))
            t = subprocess.run(["tesseract", str(TMP / "m.png"), "-", "--psm", "10", "-c", "tessedit_char_whitelist=WB"], capture_output=True, text=True).stdout.strip()
            if t[:1] in ("W", "B"):
                return t[:1]
    return None


def main():
    pdf, work = sys.argv[2:4]
    work = Path(work); work.mkdir(parents=True, exist_ok=True)
    d = pymupdf.open(pdf)
    meta, F, texts = [], [], {}
    for pg in range(len(d)):
        pm = d[pg].get_pixmap(dpi=300, colorspace=pymupdf.csGRAY)
        g = np.frombuffer(pm.samples, np.uint8).reshape(pm.height, pm.width).copy()
        bs = boards(g)
        masked = g.copy()
        for (x, y, w, h) in bs:
            masked[max(0, y - 2):y + h + 3, max(0, x - 100):x + w + 10] = 255
        Image.fromarray(masked).save(str(TMP / "page.png"))
        txt = subprocess.run(["tesseract", str(TMP / "page.png"), "-", "--psm", "3"], capture_output=True, text=True).stdout
        texts[pg] = re.sub(r"[ \t]+", " ", txt)
        for k, (x, y, w, h) in enumerate(bs):
            gi = Image.fromarray(g)
            F.append(dlib.sq_feats(gi, x + 7, y + 7, x + w - 6, y + h - 6))
            meta.append(dict(page=pg, k=k, box=[x, y, w, h], stm=marker(g, x, y, w, h)))
        print(pg, len(bs), flush=True)
    X = np.stack(F)
    np.savez(work / "feats.npz", X=X)
    json.dump(meta, open(work / "meta.json", "w"))
    json.dump(texts, open(work / "texts.json", "w"))
    flat = X.reshape(-1, 256)
    C, a = dlib.kmeans(flat, 120, seed=3)
    np.savez(work / "cluster.npz", C=C, a=a)
    print(len(meta), "boards; stm", sum(m["stm"] is not None for m in meta))


if __name__ == "__main__":
    main()
