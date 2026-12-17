"""Builds the repertoire trees from the Lichess masters opening explorer (https://explorer.lichess.ovh/masters, no auth needed).

Usage: uv run --with chess python3 -I tools/content/repertoire.py CACHE.json OUT_DIR
The user's side plays the forced opening moves, then the move in PREFS if the explorer lists it, else the most played master move.
The opponent branches into its most played replies with >= 5% of the games and >= 20 games (3 at its first free move, 2 for the next
three, 1 afterwards). Depth: MAX_PLIES plies. One request per second; answers are cached in CACHE.json (delete it to refetch).
OUT_DIR gets repertoire.json (trees) and repertoire.pgn (one chapter per tree, [Orientation] = the user's side).
Master games are Lichess data (explorer API); the PGN is therefore kept out of the repo and shipped in the personal pack only.
"""
import json
import sys
import time
import urllib.request
from pathlib import Path

import chess

cache_path, out = Path(sys.argv[1]), Path(sys.argv[2])
cache = json.loads(cache_path.read_text()) if cache_path.exists() else {}
MAX_PLIES = 14
# id: (title, user side, forced opening moves (SAN, both sides), the user's preferred moves after them)
TREES = {
    "ruy-lopez": ("Ruy Lopez (brancas)", "white", "e4 e5 Nf3 Nc6 Bb5".split(), []),
    "siciliana-alapin": ("Siciliana, Alapin 2.c3 (brancas)", "white", "e4 c5 c3".split(), []),
    "francesa-avanco": ("Francesa, Avanço (brancas)", "white", "e4 e6 d4 d5 e5".split(), []),
    "caro-kann-avanco": ("Caro-Kann, Avanço (brancas)", "white", "e4 c6 d4 d5 e5".split(), []),
    "caro-kann": ("Caro-Kann contra 1.e4 (pretas)", "black", ["e4"], ["c6", "d5"]),
    "india-do-rei": ("Índia do Rei contra 1.d4 (pretas)", "black", ["d4", "Nf6"], ["g6", "Bg7", "d6", "O-O"]),
}


def explore(board):
    key = board.epd()
    if key not in cache:
        play = ",".join(m.uci() for m in board.move_stack)
        url = f"https://explorer.lichess.ovh/masters?moves=12&topGames=0&recentGames=0&play={play}"
        for attempt in range(5):
            time.sleep(1.1)
            try:
                cache[key] = json.load(urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "gambito-content/1.0"}), timeout=30))
                break
            except Exception as e:
                print("retry", e, file=sys.stderr)
                time.sleep(10 * (attempt + 1))
        else:
            raise SystemExit("explorer unavailable")
        cache_path.write_text(json.dumps(cache))
    return cache[key]


def build(board, user, forced, prefs, opp_free=0):
    ply = len(board.move_stack)
    if ply >= MAX_PLIES or board.is_game_over():
        return []
    data = explore(board)
    moves = [m for m in data["moves"] if m["white"] + m["draws"] + m["black"] > 0]
    total = sum(m["white"] + m["draws"] + m["black"] for m in moves)
    if not moves:
        return []
    mine = board.turn == (chess.WHITE if user == "white" else chess.BLACK)
    if ply < len(forced):
        picks = [m for m in moves if m["san"] == forced[ply]]
        assert picks, (board.fen(), forced[ply])
        picks = picks[:1]
    elif mine:
        picks = next(([m] for p in prefs for m in moves if m["san"] == p), moves[:1])
    else:
        k = 3 if opp_free == 0 else 2 if opp_free <= 3 else 1
        picks = [m for m in moves if (n := m["white"] + m["draws"] + m["black"]) >= 20 and n / total >= 0.05][:k] or moves[:1]
        if ply >= len(forced):
            opp_free += 1
    out = []
    for m in picks:
        n = m["white"] + m["draws"] + m["black"]
        board.push_san(m["san"])
        out.append({"san": m["san"], "games": n, "share": round(n / total, 3), "white": m["white"], "draws": m["draws"], "black": m["black"],
                    "eco": (m.get("opening") or {}).get("eco", ""), "name": (m.get("opening") or {}).get("name", ""),
                    "children": build(board, user, forced, prefs, opp_free)})
        board.pop()
    return out


def pgn_line(nodes, board, first):
    """Main line (the first child) with the other children as variations."""
    if not nodes:
        return ""
    pre = (f"{board.fullmove_number}. " if board.turn else (f"{board.fullmove_number}... " if first else ""))
    head, rest = nodes[0], nodes[1:]
    s = pre + head["san"] + f' {{ {head["games"]} master games ({round(head["share"] * 100)}%) }} '
    for alt in rest:
        s += "(" + (f"{board.fullmove_number}. " if board.turn else f"{board.fullmove_number}... ") + alt["san"] + f' {{ {alt["games"]} master games ({round(alt["share"] * 100)}%) }} '
        b2 = board.copy()
        b2.push_san(alt["san"])
        s += pgn_line(alt["children"], b2, True) + ") "
    b3 = board.copy()
    b3.push_san(head["san"])
    return s + pgn_line(head["children"], b3, bool(rest))


def count(nodes):
    return sum(1 + count(n["children"]) for n in nodes)


def count_leaves(nodes):
    return sum(1 if not n["children"] else count_leaves(n["children"]) for n in nodes)


trees, pgn = {}, []
for tid, (title, user, forced, prefs) in TREES.items():
    nodes = build(chess.Board(), user, forced, prefs)
    trees[tid] = {"id": tid, "title": title, "side": user, "forced": forced, "tree": nodes}
    n, leaves = count(nodes), count_leaves(nodes)
    print(tid, "nodes", n, "leaves", leaves)
    pgn.append(f'[Event "{title}"]\n[Site "Lichess masters explorer"]\n[Result "*"]\n[Orientation "{user}"]\n\n' + pgn_line(nodes, chess.Board(), False).strip() + " *\n")
out.mkdir(parents=True, exist_ok=True)
(out / "repertoire.json").write_text(json.dumps(trees, ensure_ascii=False, indent=1))
(out / "repertoire.pgn").write_text("\n".join(pgn))
