"""Strategic features computed with python-chess (shared by strategy_positions.py and build_2d.py). Definitions: see strategy_positions.py."""
import chess

FILES = range(8)


def rel(sq, color):
    return chess.square_rank(sq) if color == chess.WHITE else 7 - chess.square_rank(sq)


def pawns(b, color):
    return list(b.pieces(chess.PAWN, color))


def isolated(b, color):
    fs = {chess.square_file(s) for s in pawns(b, color)}
    return [s for s in pawns(b, color) if not ({chess.square_file(s) - 1, chess.square_file(s) + 1} & fs)]


def doubled(b, color):
    out = []
    for f in FILES:
        col = [s for s in pawns(b, color) if chess.square_file(s) == f]
        if len(col) == 2:
            out += col
    return out


def passed(b, color):
    en = pawns(b, not color)
    return [s for s in pawns(b, color) if not any(abs(chess.square_file(e) - chess.square_file(s)) <= 1 and rel(e, color) > rel(s, color) for e in en)]


def backward(b, color):
    mine, en = pawns(b, color), pawns(b, not color)
    out = []
    for s in mine:
        r, f = rel(s, color), chess.square_file(s)
        if not 1 <= r <= 4:
            continue
        nb = [p for p in mine if abs(chess.square_file(p) - f) == 1]
        if not nb or any(rel(p, color) <= r for p in nb):
            continue
        stop = s + (8 if color == chess.WHITE else -8)
        if b.piece_at(stop) is None and any(p.piece_type == chess.PAWN for sq in b.attackers(not color, stop) if (p := b.piece_at(sq))):
            out.append(s)
    return out


def outposts(b, color):
    out = []
    en = pawns(b, not color)
    for sq in chess.SQUARES:
        r, f = rel(sq, color), chess.square_file(sq)
        if r not in (4, 5):
            continue
        p = b.piece_at(sq)
        if p and (p.piece_type == chess.PAWN or p.color != color):
            continue
        if not any(q.piece_type == chess.PAWN for a in b.attackers(color, sq) if (q := b.piece_at(a))):
            continue
        if any(abs(chess.square_file(e) - f) == 1 and rel(e, color) > r for e in en):
            continue
        out.append(sq)
    return out


def file_status(b, f):
    w = any(chess.square_file(s) == f for s in pawns(b, chess.WHITE))
    k = any(chess.square_file(s) == f for s in pawns(b, chess.BLACK))
    return "open" if not w and not k else "half-white" if not w else "half-black" if not k else "closed"


def rooks_7th(b, color):
    return [s for s in b.pieces(chess.ROOK, color) if rel(s, color) == 6]


def bishop_state(b, color):
    bs = list(b.pieces(chess.BISHOP, color))
    if len(bs) != 1:
        return None
    s = bs[0]
    dark = (chess.square_file(s) + chess.square_rank(s)) % 2 == 0
    same = sum(1 for p in pawns(b, color) if ((chess.square_file(p) + chess.square_rank(p)) % 2 == 0) == dark)
    other = len(pawns(b, color)) - same
    if same >= 4 and same > other:
        return s, "bad", same, other
    if same <= 2:
        return s, "good", same, other
    return None


def wing(b, color, files):
    return sum(1 for s in pawns(b, color) if chess.square_file(s) in files)


def majority(b, color):
    """The wings (q: a-d, k: e-h) where color has more pawns than the opponent."""
    q, k = range(0, 4), range(4, 8)
    return [n for n, fs in (("q", q), ("k", k)) if wing(b, color, fs) > wing(b, not color, fs)]


def hanging(b, color):
    mine = pawns(b, color)
    fs = {chess.square_file(s) for s in mine}
    for f in range(7):
        a = [s for s in mine if chess.square_file(s) == f]
        c = [s for s in mine if chess.square_file(s) == f + 1]
        if len(a) == 1 and len(c) == 1 and rel(a[0], color) in (3, 4) and rel(c[0], color) in (3, 4) and not ({f - 1, f + 2} & fs) and f in range(1, 6):
            return [a[0], c[0]]
    return []


def undeveloped(b, color):
    home = [chess.B1, chess.G1, chess.C1, chess.F1] if color == chess.WHITE else [chess.B8, chess.G8, chess.C8, chess.F8]
    return sum(1 for s in home if (p := b.piece_at(s)) and p.color == color and p.piece_type in (chess.KNIGHT, chess.BISHOP))


def minority(b, color):
    a, c = wing(b, color, range(0, 3)), wing(b, not color, range(0, 3))
    return a >= 1 and c == a + 1
