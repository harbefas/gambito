"""Gambito drill PGN for Silman Parts 1-2 (tests + explicit-goal lesson diagrams), verified with python-chess + Stockfish.
Usage: silman_drills.py pgn/silman-370-endgame-course.pgn pgn/silman-drills-parts1-2.pgn
"""
import sys, chess, chess.pgn, chess.engine

# image no. -> (part, label, topic, goal, moves)   goal from Silman's text (tests: solution text; lessons: caption)
D = {
 32: ("Part One", "Test 1", "Staircase mate in four, two rooks", "win", 4),
 33: ("Part One", "Test 2", "Queen+rook mate, avoid 1.Rc7 stalemate", "win", None),
 34: ("Part One", "Test 3", "Rook box vs lone king", "win", None),
 35: ("Part One", "Test 4", "Rook and king mate, avoid stalemate", "win", None),
 36: ("Part One", "Test 5", "Queen mate, avoid 1.Qxf6 stalemate", "win", None),
 37: ("Part One", "Test 6", "Mate in one vs stalemate", "win", 1),
 31: ("Part One", "Lesson", "Queen mate on the back rank", "win", 2),
 39: ("Part One", "Lesson", "Queen vs bishop, promote at once", "win", None),
 50: ("Part Two", "Test 1", "Queen vs bishop, avoid stalemate", "win", None),
 51: ("Part Two", "Test 2", "Queen vs knight, avoid the fork", "win", None),
 52: ("Part Two", "Test 3", "King vs pawn, defender keeps opposition", "draw", None),
 53: ("Part Two", "Test 4", "King vs rook-pawn defence", "draw", None),
 54: ("Part Two", "Test 5", "Two knights cannot win", "draw", None),
 45: ("Part Two", "Lesson", "Extra pawn, opposition: defender draws", "draw", None),
 48: ("Part Two", "Lesson", "Rook-pawn always draws", "draw", None),
 49: ("Part Two", "Lesson", "King and pawn, White to move wins", "win", None),
}

src, out = sys.argv[1:3]
games = {}
with open(src) as f:
    while (g := chess.pgn.read_game(f)):
        n = int(g.headers["Diagram"].split()[-1].split(".")[0])
        games[n] = g
eng = chess.engine.SimpleEngine.popen_uci("stockfish")
res, dropped, kept = [], [], {}
for n, (part, label, topic, goal, moves) in sorted(D.items()):
    g = games[n]; fen = g.headers["FEN"]; b = chess.Board(fen)
    if g.headers["SideToMove"].startswith("unknown") or not b.is_valid():
        dropped.append((n, "side unknown / illegal")); continue
    me = b.turn
    info = eng.analyse(b, chess.engine.Limit(depth=22, time=8))
    sc = info["score"].pov(me)
    cp = sc.score(mate_score=100000)
    ok = (cp >= 300) if goal == "win" else abs(cp) <= 50
    if ok and moves and goal == "win":
        mt = sc.mate()
        if not (mt and 0 < mt <= moves):
            ok = False
    verdict = f"mate in {sc.mate()}" if sc.is_mate() else f"{cp} cp"
    if not ok:
        dropped.append((n, f"engine {verdict} vs goal {goal}")); continue
    kept[n] = verdict
    h = {"Event": f"Silman Complete Endgame Course - {part}", "Title": f"Silman {part} · Diagram {n} · {topic}",
         "FEN": fen, "SetUp": "1", "Side": "white" if me else "black", "Goal": goal, "Source": label,
         "Eval": f"Stockfish depth>=22: {verdict} for the reader"}
    if moves: h["Moves"] = str(moves)
    res.append("".join(f'[{k} "{v}"]\n' for k, v in h.items()) + "\n*\n\n")
eng.quit()
open(out, "w").write("".join(res))
print("kept", {n: (D[n][0], v) for n, v in kept.items()})
print("dropped", dropped)
