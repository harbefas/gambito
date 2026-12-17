"""Shared helpers for chess-diagram -> FEN recognition (cluster + label approach).

Workflow per book (see recognize-<book>.py):
  1. squares(): 64 feature vectors per diagram
  2. cluster(): k-means over all squares  -> contact sheet PNG -> a human/agent labels the clusters
  3. labels JSON {cluster_id: 'wP'|'bk'|'.'...}  + centers saved as template (.npz + .json)
  4. classify(): nearest labelled centre; confidence flag via distance / margin
"""
import json
import numpy as np
from PIL import Image, ImageDraw

F = 16  # feature side


def sq_feats(gray, x0, y0, x1, y1, inset=0.10):
    """gray: PIL 'L' image. Board box (x0,y0,x1,y1) -> (64, F*F) float32, a8..h1 order (rank 8 first)."""
    out = []
    w, h = (x1 - x0) / 8, (y1 - y0) / 8
    for r in range(8):
        for c in range(8):
            box = (x0 + c * w + inset * w, y0 + r * h + inset * h,
                   x0 + (c + 1) * w - inset * w, y0 + (r + 1) * h - inset * h)
            s = gray.resize((F, F), Image.BILINEAR, box=box)
            out.append(np.asarray(s, dtype=np.float32).ravel() / 255.0)
    return np.stack(out)


def kmeans(X, k, iters=40, seed=0):
    rng = np.random.default_rng(seed)
    # k-means++ init
    C = [X[rng.integers(len(X))]]
    d = ((X - C[0]) ** 2).sum(1)
    for _ in range(k - 1):
        C.append(X[rng.choice(len(X), p=d / d.sum())])
        d = np.minimum(d, ((X - C[-1]) ** 2).sum(1))
    C = np.stack(C)
    for _ in range(iters):
        D = (X ** 2).sum(1)[:, None] - 2 * X @ C.T + (C ** 2).sum(1)[None]
        a = D.argmin(1)
        for j in range(k):
            m = a == j
            if m.any():
                C[j] = X[m].mean(0)
    D = (X ** 2).sum(1)[:, None] - 2 * X @ C.T + (C ** 2).sum(1)[None]
    return C, D.argmin(1)


def contact_sheet(X, C, a, path, cols=10, cell=96, extra=None):
    """One representative (closest to centre) per cluster, id + count under it."""
    k = len(C)
    rows = (k + cols - 1) // cols
    img = Image.new("RGB", (cols * cell, rows * (cell + 14)), "white")
    dr = ImageDraw.Draw(img)
    for j in range(k):
        m = np.where(a == j)[0]
        if not len(m):
            continue
        rep = m[((X[m] - C[j]) ** 2).sum(1).argmin()]
        t = Image.fromarray((X[rep].reshape(F, F) * 255).astype(np.uint8)).resize((cell - 16, cell - 16), Image.NEAREST)
        x, y = (j % cols) * cell, (j // cols) * (cell + 14)
        img.paste(t.convert("RGB"), (x + 8, y + 2))
        dr.rectangle((x + 7, y + 1, x + cell - 8, y + cell - 14), outline="red")
        dr.text((x + 8, y + cell - 12), f"{j} n={len(m)}", fill="black")
    img.save(path)


def classify(X, C, labels):
    """C: centres, labels: list[str] per centre. Returns (label, dist, margin) arrays.
    margin = distance to nearest centre with a *different* label minus nearest distance."""
    D = (X ** 2).sum(1)[:, None] - 2 * X @ C.T + (C ** 2).sum(1)[None]
    D = np.maximum(D, 0)
    lab = np.array(labels)
    n1 = D.argmin(1)
    d1 = D[np.arange(len(X)), n1]
    D2 = np.where(lab[None, :] == lab[n1][:, None], np.inf, D)
    d2 = D2.min(1)
    return lab[n1], d1, d2 - d1


PIECE = {"wP": "P", "wN": "N", "wB": "B", "wR": "R", "wQ": "Q", "wK": "K",
         "bP": "p", "bN": "n", "bB": "b", "bR": "r", "bQ": "q", "bK": "k", ".": ""}


def fen_placement(labs64):
    rows = []
    for r in range(8):
        s, e = "", 0
        for c in range(8):
            p = PIECE[labs64[r * 8 + c]]
            if p:
                s += (str(e) if e else "") + p
                e = 0
            else:
                e += 1
        rows.append(s + (str(e) if e else ""))
    return "/".join(rows)


def validate(placement, stm="w"):
    import chess
    try:
        b = chess.Board(placement + f" {stm} - - 0 1")
    except ValueError as ex:
        return [f"parse: {ex}"]
    st = b.status()
    return [f.name for f in chess.Status if f in st and f != chess.Status.VALID]


# ---------- rendering / review / PGN ----------
def render_board(placement, size=240, ann=None):
    """Simple PIL render (letters; white pieces = white disc, black = black disc)."""
    sq = size // 8
    img = Image.new("RGB", (sq * 8, sq * 8), "white")
    d = ImageDraw.Draw(img)
    rows = placement.split("/")
    for r in range(8):
        c = 0
        for ch in rows[r]:
            if ch.isdigit():
                c += int(ch)
                continue
            c += 1
        c = 0
        for ch in rows[r]:
            if ch.isdigit():
                c += int(ch); continue
            x, y = c * sq, r * sq
            d.ellipse((x + 3, y + 3, x + sq - 3, y + sq - 3), fill="white" if ch.isupper() else "black", outline="gray")
            d.text((x + sq // 2 - 3, y + sq // 2 - 5), ch.upper(), fill="black" if ch.isupper() else "white")
            c += 1
    for r in range(8):
        for c in range(8):
            if (r + c) % 2:
                d.rectangle((c * sq, r * sq, (c + 1) * sq - 1, (r + 1) * sq - 1), outline="#999")
            else:
                d.rectangle((c * sq, r * sq, (c + 1) * sq - 1, (r + 1) * sq - 1), outline="#ddd")
    return img


def review_sheet(items, path, cols=3, size=300):
    """items: list of (crop PIL, placement, title, flagged_squares[(r,c)]) -> crop | render pairs."""
    n = len(items)
    rows = (n + cols - 1) // cols
    cw = size * 2 + 20
    img = Image.new("RGB", (cols * cw, rows * (size + 20)), "white")
    d = ImageDraw.Draw(img)
    for i, (crop, pl, title, flg) in enumerate(items):
        x, y = (i % cols) * cw, (i // cols) * (size + 20)
        cr = crop.convert("RGB"); cr.thumbnail((size, size))
        img.paste(cr, (x, y + 16))
        rb = render_board(pl, size - size % 8)
        if flg:
            sq = rb.width // 8; dd = ImageDraw.Draw(rb)
            for r, c in flg:
                dd.rectangle((c * sq, r * sq, (c + 1) * sq - 1, (r + 1) * sq - 1), outline="red", width=3)
        img.paste(rb, (x + size + 10, y + 16))
        d.text((x + 2, y + 2), title, fill="blue")
    img.save(path)


def pgn_game(event, fen_pl, stm, diagram, comment=None, extra=None, fen_stm=None):
    hdr = [("Event", event), ("Site", "?"), ("Date", "????.??.??"), ("Round", "?"), ("White", "?"), ("Black", "?"), ("Result", "*"),
           ("SetUp", "1"), ("FEN", f"{fen_pl} {stm or fen_stm or 'w'} - - 0 1"), ("Diagram", diagram),
           ("SideToMove", {"w": "White", "b": "Black", None: "unknown (assumed White in FEN)"}[stm])]
    for k, v in (extra or {}).items():
        hdr.append((k, v))
    s = "\n".join(f'[{k} "{str(v).replace(chr(34), chr(39))}"]' for k, v in hdr) + "\n\n"
    if comment:
        s += "{" + comment.replace("{", "(").replace("}", ")") + "} "
    return s + "*\n\n"


def check_pos(pl, stm):
    """Return (issues, stm_used). If stm unknown, pick the side making position legal (prefer w)."""
    if stm:
        return validate(pl, stm), stm
    iw = validate(pl, "w")
    if not iw:
        return [], None
    ib = validate(pl, "b")
    return (ib if not ib else iw), ("b" if not ib else None)
