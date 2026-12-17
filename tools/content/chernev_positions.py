"""Finds Chernev (Logical Chess) comments that explain a strategic concept and turns the master's move into a `move` candidate -> JSON.

Usage: uv run --with chess python3 -I tools/content/chernev_positions.py logical-chess.pgn OUT.json
For each concept the PGN comments are searched with a keyword regex (the book text, personal pack only). A candidate is the position before the
commented move; Stockfish (depth 14, 4 lines) must rate the master's move within 50 cp of the best move. `alts` = other moves within 20 cp.
At most 2 candidates per concept, from different games, shortest comments first (150-1100 characters).
"""
import json
import re
import sys
from pathlib import Path

import chess
import chess.engine
import chess.pgn

KW = {
    "peao-isolado": r"isolated", "peao-dobrado": r"doubled pawn|doubled", "peao-passado": r"passed pawn", "coluna-aberta": r"open (king|queen|rook|bishop|knight)?'?s? ?file|open file",
    "setima-fileira": r"seventh rank|7th rank", "casa-fraca": r"weak square", "posto-avancado": r"outpost", "peao-atrasado": r"backward",
    "peoes-pendentes": r"hanging pawns", "bom-e-mau-bispo": r"bad bishop|good bishop", "par-de-bispos": r"two bishops|bishop pair|pair of bishops",
    "maioria-de-peoes": r"majority", "ataque-de-minoria": r"minority", "espaco": r"\bspace\b|cramp", "vantagem-de-desenvolvimento": r"lead in development|ahead in development",
    "profilaxia": r"prophyla", "melhorar-a-pior-peca": r"improv\w+ the position|worst piece|better square", "sem-pressa": r"no hurry|not hurry|hurry|patient|no need to rush",
    "rei-ativo-meio-jogo": r"king.{0,40}(active|centrali[sz]|march)", "duas-fraquezas": r"second weakness|two weaknesses",
}
pgn, out = sys.argv[1], Path(sys.argv[2])
eng = chess.engine.SimpleEngine.popen_uci("stockfish")
eng.configure({"Threads": 2, "Hash": 128})
cands = {k: [] for k in KW}
with open(pgn, encoding="utf8") as f:
    while game := chess.pgn.read_game(f):
        gid, node = game.headers["Event"].split()[-1], game
        ply = 0
        while node.variations:
            nxt = node.variation(0)
            ply += 1
            text = " ".join(nxt.comments).strip()
            if 150 <= len(text) <= 1100 and ply >= 6:
                for k, r in KW.items():
                    if re.search(r, text, re.I):
                        cands[k].append((len(text), gid, ply, node.board().fen(), nxt.san(), text))
            node = nxt
res = {}
for k, lst in cands.items():
    lst.sort()
    used = set()
    for ln, gid, ply, fen, san, text in lst:
        if gid in used or len(res.get(k, [])) >= 2:
            continue
        b = chess.Board(fen)
        info = eng.analyse(b, chess.engine.Limit(depth=14), multipv=4)
        best = info[0]["score"].pov(b.turn).score(mate_score=10000)
        mv = b.parse_san(nxt_san := san)
        got = next((i for i in info if i["pv"][0] == mv), None)
        if got is None or best - got["score"].pov(b.turn).score(mate_score=10000) > 50 or best > 9000 or abs(best) > 600:
            continue
        alts = [b.san(i["pv"][0]) for i in info if i["pv"][0] != mv and best - i["score"].pov(b.turn).score(mate_score=10000) <= 20]
        used.add(gid)
        res.setdefault(k, []).append({"game": gid, "ply": ply, "fen": fen, "san": san, "alts": alts, "cp": best, "text": text})
eng.quit()
out.write_text(json.dumps(res, ensure_ascii=False, indent=1))
print({k: len(v) for k, v in res.items()})
