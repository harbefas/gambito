"""Decode OCR'd book solution text (figurine glyphs lost/garbled) into legal moves, constrained by the position.
A move word is matched on destination square + capture flag + check flag; ambiguity is reported, never guessed
(except by the caller, which may disambiguate the *first* move with an engine)."""
import re
import chess

RANK = {**{c: c for c in "12345678"}, "S": "5", "s": "5", "B": "8", "l": "1", "I": "1", "|": "1", "?": "7"}
HEAD = re.compile(r"(?<![\w.])(\d(?: ?\d){0,2}) *((?:\. *){1,4})")
TAIL = re.compile(r"[!?+#;,.:)\]]+$")


def _cands(board, word):
    w = word.strip()
    if re.fullmatch(r"[0O]-[0O](-[0O])?[+#t!?]*", w):
        want = "O-O-O" if w.count("-") == 2 else "O-O"
        return [m for m in board.legal_moves if board.is_castling(m) and board.san(m).startswith(want)]
    check = bool(re.search(r"t[!?]*$", w)) or "+" in w
    mate = "#" in w
    c = re.sub(r"[!?+#]+", "", w)
    c = re.sub(r"t$", "", c)
    c = TAIL.sub("", c)
    if len(c) < 2:
        return []
    f, r = c[-2], RANK.get(c[-1])
    if f not in "abcdefgh" or not r:
        return []
    dest = chess.parse_square(f + r)
    pre = c[:-2]
    cap = "x" in pre
    srcfile = pre[0] if pre and pre[0] in "abcdefgh" and cap else None
    clean_pawn = re.fullmatch(r"[a-h]?x?", pre) is not None
    base = [m for m in board.legal_moves if m.to_square == dest]
    def flt(ms, strict):
        out = []
        for m in ms:
            if board.is_capture(m) != cap and (strict or "x" in pre):
                continue
            pawn = board.piece_type_at(m.from_square) == chess.PAWN
            if clean_pawn != pawn and strict:
                continue
            if srcfile and chess.square_file(m.from_square) != "abcdefgh".index(srcfile):
                continue
            if check or mate:
                board.push(m); ok = board.is_checkmate() if mate else board.is_check(); board.pop()
                if not ok:
                    continue
            out.append(m)
        return out
    for strict in (True, False):
        r_ = flt(base, strict)
        if r_:
            return r_
    return []


HEAD2 = re.compile(r"(?<![\w.])(\d{1,3})((?: ?\.\.\.| ?\.\.| ?\.)|(?: +(?=\S)))")


def decode(fen, text, maxply=20, nodots=False, strict_first=False):
    """-> dict(moves=[uci...], first_cands=[uci...], note=str). moves is the longest unambiguous line."""
    board = chess.Board(fen)
    heads = list((HEAD2 if nodots else HEAD).finditer(text))
    moves, note, first = [], "", []
    expect = None  # (number, color)
    for i, h in enumerate(heads):
        n = int(h.group(1).replace(" ", "")); color = chess.BLACK if h.group(2).count(".") >= 2 else chess.WHITE
        if not moves:
            if color != board.turn:
                note = "text starts with other side than FEN"
                if strict_first:
                    break
                continue
        else:
            if (n, color) != expect and not (color == chess.BLACK and (n, chess.BLACK) == expect):
                break
        end = heads[i + 1].start() if i + 1 < len(heads) else len(text)
        words = text[h.end():end].split()
        if not words:
            break
        seq = []
        cur = color
        for w in words[:2]:  # the move after the number, then maybe the reply without number
            if board.turn != cur:
                break
            cs = _cands(board, w)
            if len(cs) == 1:
                seq.append(cs[0]); board.push(cs[0]); cur = not cur
            else:
                if not moves and not seq:
                    first = [m.uci() for m in cs]
                note = f"stopped at '{w}' ({len(cs)} candidates)"
                break
        moves += [m.uci() for m in seq]
        if not seq:
            break
        if len(seq) == 1 and cur == chess.BLACK or len(seq) == 2:
            expect = (n + (1 if cur == chess.WHITE else 0), cur) if len(seq) == 2 or color == chess.WHITE else (n + 1, chess.WHITE)
        else:
            expect = (n + 1, cur)
        if note or len(moves) >= maxply:
            break
    return dict(moves=moves, first_cands=first, note=note)
