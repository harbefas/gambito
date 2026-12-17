"""Teste de nivelamento de xadrez para o Gambito (train_test_import): 60 posições, 12 por área.

Uso: uv run --with chess python3 -I Ferramentas/xadrez/placement.py lichess_db_puzzle.csv.zst "Livros/Logical Chess/logical-chess.pgn" saida.pgn

- tactics / calculation / endgame: puzzles do banco público do Lichess (populares, rating estável), em faixas de rating
  de ~600 a ~1800. Resposta = o lance da solução (e qualquer outro mate, quando o tema é mate em 1).
- opening / strategy: posições das partidas do Chernev, do lado vencedor. Respostas = todos os lances a até 30 cp do
  melhor (Stockfish, multipv). Só entram posições em que o lance do Chernev é aceito e há no máximo 3 respostas.
Semente fixa: rodar de novo dá o mesmo teste.
"""
import csv
import io
import random
import subprocess
import sys

import chess
import chess.engine
import chess.pgn

puzzles_zst, chernev_pgn, out = sys.argv[1:4]
random.seed(2026)
DEPTH, MARGIN = 16, 30

AREAS = {  # area: (themes — any of, required themes, rating bands, per band, seconds)
    "tactics": ({"fork", "pin", "skewer", "discoveredAttack", "hangingPiece", "mateIn1", "mateIn2", "backRankMate", "doubleCheck"},
                {"short"}, [(600, 800), (900, 1100), (1200, 1400), (1500, 1700)], 3, 60),
    "calculation": ({"long", "veryLong", "mateIn3"}, set(), [(1000, 1200), (1300, 1500), (1600, 1800)], 4, 180),
    "endgame": ({"pawnEndgame", "rookEndgame", "queenEndgame", "knightEndgame", "bishopEndgame"}, {"endgame"},
                [(600, 800), (900, 1100), (1200, 1400), (1500, 1700)], 3, 120),
}


def sample_puzzles():
    want = {(a, b): [] for a, (_, _, bands, _, _) in AREAS.items() for b in bands}
    zst = subprocess.Popen(["zstdcat", puzzles_zst], stdout=subprocess.PIPE, text=True)
    seen = 0
    for row in csv.DictReader(zst.stdout):
        if int(row["Popularity"]) < 90 or int(row["NbPlays"]) < 2000 or int(row["RatingDeviation"]) > 80:
            continue
        themes, rating = set(row["Themes"].split()), int(row["Rating"])
        for area, (anyof, required, bands, _, _) in AREAS.items():
            if themes & anyof and required <= themes:
                for band in bands:
                    if band[0] <= rating <= band[1] and len(want[(area, band)]) < 400:
                        want[(area, band)].append(row)
        seen += 1
        if all(len(v) >= 400 for v in want.values()) or seen > 2_000_000:
            break
    zst.kill()
    picked = []
    for area, (_, _, bands, per, secs) in AREAS.items():
        for band in bands:
            for row in random.sample(want[(area, band)], per):
                board = chess.Board(row["FEN"])
                moves = row["Moves"].split()
                board.push_uci(moves[0])   # the opponent's move that sets the puzzle up
                answer = chess.Move.from_uci(moves[1])
                answers = [answer]
                if "mateIn1" in row["Themes"]:
                    for m in board.legal_moves:
                        board.push(m)
                        if board.is_checkmate() and m != answer:
                            answers.append(m)
                        board.pop()
                picked.append((area, band[0], board.fen(), answers, secs, f"Lichess puzzle {row['PuzzleId']} · {row['Rating']}"))
    return picked


def chernev_positions(engine):
    games = []
    with open(chernev_pgn) as f:
        while g := chess.pgn.read_game(f):
            games.append(g)
    cands = {"opening": [], "strategy": []}
    for g in games:
        winner = {"1-0": chess.WHITE, "0-1": chess.BLACK}.get(g.headers["Result"])
        board = g.board()
        for ply, node in enumerate(g.mainline(), 1):
            move, before = node.move, board.copy()
            board.push(move)
            if before.turn != winner:
                continue
            quiet = not before.is_capture(move) and not before.gives_check(move)
            if 5 <= ply <= 16:
                cands["opening"].append((before, move, g.headers["Event"], ply))
            elif 20 <= ply <= 60 and quiet and chess.pgn.NAG_GOOD_MOVE in node.nags:
                cands["strategy"].append((before, move, g.headers["Event"], ply))
    picked = []
    for area, pool in cands.items():
        random.shuffle(pool)
        got = []
        for before, move, event, ply in pool:
            infos = engine.analyse(before, chess.engine.Limit(depth=DEPTH), multipv=5)
            best = infos[0]["score"].relative.score(mate_score=10000)
            if best is None or abs(best) > 300:
                continue   # already decided: not a fair opening/strategy question
            answers = [i["pv"][0] for i in infos if best - i["score"].relative.score(mate_score=10000) <= MARGIN]
            if move in answers and len(answers) <= 3 and event not in {e for *_, e in got}:
                got.append((area, best, before.fen(), [move] + [a for a in answers if a != move], 120, f"{event} · lance {ply // 2 + 1}", event))
            if len(got) == 12:
                break
        picked += [g[:6] for g in got]
    return picked


with chess.engine.SimpleEngine.popen_uci("stockfish") as engine:
    positions = sample_puzzles() + chernev_positions(engine)
order = {"tactics": 0, "endgame": 1, "opening": 2, "strategy": 3, "calculation": 4}
positions.sort(key=lambda p: (p[1] if p[0] not in ("opening", "strategy") else 1000, order[p[0]]))
with open(out, "w") as f:
    for n, (area, _, fen, answers, secs, source) in enumerate(positions, 1):
        g = chess.pgn.Game()
        g.setup(chess.Board(fen))
        g.headers.update({"Event": f"Nivelamento {n:02}", "Test": "Nivelamento", "Area": area, "TimeLimit": str(secs), "Source": source})
        g.add_main_variation(answers[0])
        for a in answers[1:]:
            g.add_variation(a)
        print(g, file=f, end="\n\n")
print(len(positions), {a: sum(p[0] == a for p in positions) for a in order})
