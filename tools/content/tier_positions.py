"""Samples the Lichess puzzle DB and the tablebase for the Praticar / Dominar / checkpoint / contrast content -> JSON.

Usage: uv run --with chess python3 -I tools/content/tier_positions.py lichess_db_puzzle.csv.zst COURSE_DIR OUT.json

Pass 1 streams the puzzle DB once (popularity >= 85, plays >= 500, rating 500-2300, at most 7 plies after the opponent's setup move)
and keeps a seeded reservoir of 30 puzzles per concept and 100-point rating bucket (seed 2026, so the output is reproducible).
Tactic and mate concepts match on their Lichess theme; endgame concepts on ENDGAME_THEMES (all listed themes at once).
Pass 2 asks https://tablebase.lichess.ovh (one call every 0.6 s) about the endgame concepts' example positions plus mirrored / colour-swapped
variants of Lucena and Philidor: the result-keeping first moves, used as `alts` (positions with 1-4 of them only).
build_course.py consumes OUT.json; nothing here is read at runtime.
"""
import csv
import json
import random
import subprocess
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

import chess

zst, course, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
concepts = json.loads((course / "concepts.json").read_text())
ENDGAME_THEMES = {
    "mate-com-dama": ["queenEndgame", "mate"], "mate-com-torre": ["rookEndgame", "mate"], "oposicao": ["pawnEndgame"],
    "regra-do-quadrado": ["pawnEndgame", "advancedPawn"], "casas-chave": ["pawnEndgame"], "lucena": ["rookEndgame", "advancedPawn"],
    "philidor": ["rookEndgame", "defensiveMove"], "rei-ativo": ["pawnEndgame", "endgame"], "zugzwang": ["zugzwang"],
    "bispo-errado": ["bishopEndgame"], "dama-contra-peao-na-setima": ["queenEndgame", "advancedPawn"], "lado-curto-e-lado-longo": ["rookEndgame", "long"],
    "peao-passado-afastado": ["pawnEndgame", "crushing"], "triangulacao": ["pawnEndgame", "zugzwang"], "casas-correspondentes": ["pawnEndgame", "zugzwang"],
    "fortaleza": ["endgame", "defensiveMove"], "vancura": ["rookEndgame", "defensiveMove"],
}
# concept id -> Lichess theme(s) that must all be present ("sobrecarga" uses deflection; build_course.py checks the overload itself)
WANT = {c["id"]: [c["theme"]] if c["area"] != "endgame" and c["theme"] else ENDGAME_THEMES.get(c["id"], ["deflection"] if c["id"] == "sobrecarga" else []) for c in concepts}
WANT = {k: v for k, v in WANT.items() if v}
RES, rnd = 30, random.Random(2026)
BIG = {"sobrecarga": 200}  # the overload test rejects most deflection puzzles: keep more of them
pools, seen = {}, {}
proc = subprocess.Popen(["zstdcat", zst], stdout=subprocess.PIPE, text=True)
for row in csv.DictReader(proc.stdout):
    if int(row["Popularity"]) < 85 or int(row["NbPlays"]) < 500 or not 500 <= int(row["Rating"]) <= 2300 or len(row["Moves"].split()) > 8:
        continue
    themes = set(row["Themes"].split())
    for cid, need in WANT.items():
        if all(t in themes for t in need):
            key = (cid, int(row["Rating"]) // 100)
            n = seen[key] = seen.get(key, 0) + 1
            lst = pools.setdefault(key, [])
            keep = {k: row[k] for k in ("PuzzleId", "FEN", "Moves", "Rating", "Themes")}
            cap = BIG.get(cid, RES)
            if len(lst) < cap:
                lst.append(keep)
            elif (j := rnd.randrange(n)) < cap:
                lst[j] = keep
proc.kill()
result = {"puzzles": {}, "tablebase": {}}
for (cid, b), lst in sorted(pools.items()):
    result["puzzles"].setdefault(cid, []).extend(lst)
print("puzzle pools:", {cid: len(v) for cid, v in result["puzzles"].items()})


def tb(fen):
    time.sleep(0.6)
    url = "https://tablebase.lichess.ovh/standard?fen=" + urllib.parse.quote(fen)
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "gambito-content"}), timeout=30) as r:
        return json.load(r)


def variants(fen):
    """The position, its mirror image (files), and the colour-swapped versions: same result, different diagram."""
    b = chess.Board(fen)
    mirror = b.transform(chess.flip_horizontal)
    return [fen, mirror.fen(), b.mirror().fen(), mirror.mirror().fen()]


for c in concepts:
    if c["area"] != "endgame":
        continue
    fens = [e["fen"] for e in c["examples"]]
    if c["id"] in ("lucena", "philidor"):
        fens = [v for f in fens for v in variants(f)]
    for fen in fens:
        try:
            d = tb(fen)
        except Exception as e:  # network or 404: the position is simply not offered as a move step
            print("tablebase failed", fen, e)
            continue
        want = {"win": "loss", "draw": "draw"}.get(d["category"])
        keep = [m for m in d["moves"] if m["category"] == want] if want else []
        result["tablebase"].setdefault(c["id"], []).append({"fen": fen, "category": d["category"], "keep": [{"uci": m["uci"], "san": m["san"]} for m in keep]})
out.write_text(json.dumps(result, ensure_ascii=False))
print("tablebase:", {k: [len(x["keep"]) for x in v] for k, v in result["tablebase"].items()})
