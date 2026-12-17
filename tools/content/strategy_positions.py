"""Samples real positions from the Lichess puzzle DB (CC0) whose strategic features python-chess can compute exactly -> JSON.

Usage: uv run --with chess python3 -I tools/content/strategy_positions.py lichess_db_puzzle.csv.zst OUT.json
The position is the one the puzzle shows (after the opponent's setup move). Rows: popularity >= 75, rating 600-2200, 1 row in 3 (seeded).
Every feature below is also the definition written in the lessons (concepts_estrategia.py), so a tap/choice answer is a computed fact:
 isolated: no friendly pawn on an adjacent file.   doubled: two friendly pawns on one file.   passed: no enemy pawn ahead on the same or adjacent files.
 backward: friendly pawns on an adjacent file, none of them level with it or behind it; its stop square is empty and attacked by an enemy pawn; relative rank 2-5.
 outpost: empty or non-pawn square on relative ranks 5-6, defended by a friendly pawn, and no enemy pawn on an adjacent file can ever attack it (none ahead of it).
 open file: no pawn of either colour.  half-open (for a side): no pawn of that side, at least one enemy pawn.
 7th rank: rook on the relative 7th rank.  bishop pair: two bishops of the side, the opponent has fewer than two.
 bad bishop: >= 4 friendly pawns on its colour of squares and more of them than on the other colour; good bishop: <= 2 friendly pawns on its colour.
 majority: more pawns than the opponent on a wing (queenside a-d, kingside e-h).
 hanging pawns: two friendly pawns on adjacent files, both on relative rank 4 or 5, with no friendly pawn on the two files beside them.
 development lead: fewer minor pieces still on their starting squares, by 2 or more (fullmove <= 14, at least 28 pieces on the board; knights and bishops on b1 g1 c1 f1 / b8 g8 c8 f8).
 minority: on a-c, one side has exactly one pawn less than the other (and at least one).
"""
import csv
import json
import random
import subprocess
import sys
from pathlib import Path

import chess

from strategy_features import *

zst, out = sys.argv[1], Path(sys.argv[2])
rnd = random.Random(2026)
CAP = 60

pools = {}


def add(kind, row, fen, **data):
    lst = pools.setdefault(kind, [])
    n = pools.setdefault("_n_" + kind, 0) + 1
    pools["_n_" + kind] = n
    item = {"id": row["PuzzleId"], "fen": fen, "rating": int(row["Rating"]), **data}
    if len(lst) < CAP:
        lst.append(item)
    elif (j := rnd.randrange(n)) < CAP:
        lst[j] = item


C = {chess.WHITE: "white", chess.BLACK: "black"}
proc = subprocess.Popen(["zstdcat", zst], stdout=subprocess.PIPE, text=True)
for row in csv.DictReader(proc.stdout):
    if int(row["Popularity"]) < 75 or not 600 <= int(row["Rating"]) <= 2200 or rnd.random() > 1 / 3:
        continue
    b = chess.Board(row["FEN"])
    b.push_uci(row["Moves"].split()[0])
    fen = b.fen()
    if b.is_game_over() or len(b.pieces(chess.PAWN, chess.WHITE)) + len(b.pieces(chess.PAWN, chess.BLACK)) < 8:
        continue
    for color in (chess.WHITE, chess.BLACK):
        c = C[color]
        if (s := isolated(b, color)) and len(s) <= 2:
            add("isolated", row, fen, color=c, answers=[chess.square_name(x) for x in s])
        if (s := doubled(b, color)) and len(s) == 2:
            add("doubled", row, fen, color=c, answers=[chess.square_name(x) for x in s])
        if (s := passed(b, color)) and len(s) <= 2 and len(pawns(b, not color)) >= 2:
            add("passed", row, fen, color=c, answers=[chess.square_name(x) for x in s])
        if (s := backward(b, color)) and len(s) == 1:
            add("backward", row, fen, color=c, answers=[chess.square_name(x) for x in s])
        if (s := outposts(b, color)) and len(s) <= 3:
            add("outpost", row, fen, color=c, answers=[chess.square_name(x) for x in s])
        if len(s := rooks_7th(b, color)) == 1:
            add("rook7", row, fen, color=c, answers=[chess.square_name(x) for x in s])
        if (s := hanging(b, color)):
            add("hanging", row, fen, color=c, answers=[chess.square_name(x) for x in s])
        if (st := bishop_state(b, color)) and len(list(b.pieces(chess.BISHOP, not color))) <= 1:
            add("bishop-" + st[1], row, fen, color=c, answers=[chess.square_name(st[0])], same=st[2], other=st[3])
        if len(list(b.pieces(chess.BISHOP, color))) == 2 and len(list(b.pieces(chess.BISHOP, not color))) < 2 and len(b.piece_map()) >= 14:
            add("bishop-pair", row, fen, color=c)
        if minority(b, color):
            add("minority", row, fen, color=c)
    opens = [f for f in FILES if file_status(b, f) == "open"]
    if len(opens) == 1:
        add("open-file", row, fen, file="abcdefgh"[opens[0]])
    for f in FILES:
        st = file_status(b, f)
        if st.startswith("half") and len(b.piece_map()) >= 12:
            add("file-status", row, fen, file="abcdefgh"[f], status=st)
    mw, mb = majority(b, chess.WHITE), majority(b, chess.BLACK)
    if len(pawns(b, chess.WHITE)) + len(pawns(b, chess.BLACK)) >= 10 and (mw or mb):
        add("majority", row, fen, white=mw, black=mb)
    if b.fullmove_number <= 14 and len(b.piece_map()) >= 28:
        dw, db = undeveloped(b, chess.WHITE), undeveloped(b, chess.BLACK)
        if abs(dw - db) >= 2:
            add("dev-lead", row, fen, white=dw, black=db)
proc.kill()
out.write_text(json.dumps({k: v for k, v in pools.items() if not k.startswith("_n_")}))
print({k: (len(v), pools["_n_" + k]) for k, v in pools.items() if not k.startswith("_n_")})
