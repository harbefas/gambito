"""Logical Chess: Move by Move (Chernev, EPUB via pandoc gfm) -> one Markdown file per game, PGN + Lichess links.

Uso (writes Texto/ and, next to it, logical-chess.pgn for Gambito's study library):
     pandoc -t gfm --wrap=none --extract-media=chernev/media chernev.epub -o chernev/chernev.md
     uv run --with chess python3 Ferramentas/converter-chernev.py chernev/chernev.md "Livros/Logical Chess/Texto"

Every bold move ("**12 ... Nxe4+!**") is replayed with python-chess: the game gets a PGN block for Lichess
and every diagram gets the FEN of the position it shows. A move that doesn't parse stops the script.
In the PGN, Chernev's text after a move becomes that move's comment and his "!" become NAGs (review cards).
"""
import re
import shutil
import sys
from pathlib import Path

import chess
import chess.pgn

src, out = Path(sys.argv[1]), Path(sys.argv[2])
media = src.parent / "media"
text = src.read_text()
text = text[text.index("# [Introduction]"):]

# Figurines are tiny inline images: Image00003 = N, 04 = K, 05 = Q, 06 = R, 07 = B.
FIG = {"3": "N", "4": "K", "5": "Q", "6": "R", "7": "B"}
text = re.sub(r'<img src="[^"]*Image0000([3-7])\.jpg"[^>]*/>\s?', lambda m: FIG[m.group(1)], text)
# Bold split around the figurine or the dots: "**2 ...** N**c6!**", "**10** ... **0-0**", "**14** B **e3**".
text = re.sub(r"\*\*\s*(\.\.\.\s*)?([KQRBN])?\s*\*\*", lambda m: f" {m.group(1) or ''}{m.group(2) or ''}", text)
# Diagrams: a div with one big image -> Obsidian embed, image copied with a book prefix (names are global).
img = out / "img"
img.mkdir(parents=True, exist_ok=True)


def diagram(m):
    n = int(m.group(1))
    shutil.copy(media / f"Image{m.group(1)}.jpg", img / f"chernev-{n:03}.jpg")
    return f"\n![[chernev-{n:03}.jpg]]\n"


text = re.sub(r'<div[^>]*class="image">\s*<img src="[^"]*Image(\d+)\.jpg"[^>]*/>\s*</div>', diagram, text)
text = re.sub(r'<img src="[^"]*Image(\d+)\.jpg"[^>]*/>', lambda m: diagram(m).strip(), text)
text = re.sub(r"</?(span|div|a)[^>]*>", "", text)
text = re.sub(r"^# \[(.+?)\]\(#[^)]*\)$", r"# \1", text, flags=re.M)
# Game title: "[Game 1\ **A – B**\ *Berlin 1907*\ Giuoco Piano](#…)" + setext underline.
text = re.sub(r"^\[Game (\d+)\\\n\*\*(.+?)\*\*\\\n\*(.+?)\*\\\n(.+?)\]\(#[^)]*\)\n-+$",
              lambda m: f"# Game {m.group(1)} — {m.group(2)}\n\n*{m.group(3)} · {m.group(4)}*", text, flags=re.M)
text = re.sub(r"^\\$", "", text, flags=re.M)
text = re.sub(r" ?\*\(D\)\*", "", text)
text = re.sub(r"\n{3,}", "\n\n", text).strip() + "\n"

SECTIONS = ["The Kingside Attack", "The Queen’s Pawn Opening", "The Chess Master Explains his Ideas"]
heads = [m.start() for m in re.finditer(r"^# ", text, flags=re.M)] + [len(text)]
out.mkdir(parents=True, exist_ok=True)
NAGS = {"!": chess.pgn.NAG_GOOD_MOVE, "?": chess.pgn.NAG_MISTAKE, "!!": chess.pgn.NAG_BRILLIANT_MOVE,
        "??": chess.pgn.NAG_BLUNDER, "!?": chess.pgn.NAG_SPECULATIVE_MOVE, "?!": chess.pgn.NAG_DUBIOUS_MOVE}
MOVE = re.compile(r"^\*\*([0-9l]+)\s*(\.\.\.)?\s*(.+?)\*\*", re.M)
BARE = re.compile(r"^([0-9l]+)\s*(\.\.\.)?\s*(\S+)$")   # a few moves lost their bold: "11 Nc6"


# Wrong figurines where more than one piece fits, decided by the book's own text.
FIXES = {"Game 7, move 16 Kxf6+": "Bxf6+"}   # "limits Black's king to two moves": Nf6 would not be check


def parse(board, san, where):
    """SAN, or the only legal move with another piece letter: the EPUB has wrong figurines (K for N, …)."""
    try:
        return board.parse_san(FIXES.get(where, san))
    except ValueError as e:
        fixes = []
        for piece in "KQRBN ":
            try:
                fixes.append(board.parse_san(re.sub(r"^[KQRBN]?", piece.strip(), san)))
            except ValueError:
                pass
        if len(fixes) != 1:
            sys.exit(f"{where}: {e}\n{board}")
        print(f"  corrigido: {where} -> {board.san(fixes[0])}")
        return fixes[0]


def lichess(board):
    return f"https://lichess.org/analysis/standard/{board.fen().replace(' ', '_')}"


def game_file(chunk, n):
    """Replay the bold moves; add the PGN after the title and a Lichess link under each diagram."""
    board, game = chess.Board(), chess.pgn.Game()
    node, lines, prose = game, [], []
    for line in chunk.split("\n"):
        m = MOVE.match(line) or BARE.match(line)
        if m:
            node.comments = ["\n\n".join(prose)] if prose else []
            prose = []
            num, black, moves = int(m.group(1).replace("l", "1")), bool(m.group(2)), re.sub(r"(?<=[a-h])l", "1", m.group(3)).replace("X", "x")
            for san, mark in re.findall(r"((?:O-O-O|O-O|0-0-0|0-0|[KQRBN]?[a-h]?[1-8]?x?[a-h][1-8](?:=[QRBN])?)[+#]?)([!?]*)", moves):
                move = parse(board, san.replace("0", "O"), f"Game {n}, move {num}{'...' if black else ''} {san}")
                node = node.add_variation(move, nags={NAGS[mark]} if mark in NAGS else ())
                board.push(move)
        elif line and not line.startswith(("#", "![[", "*", "```")):
            prose.append(re.sub(r"\*(.+?)\*", r"\1", line).replace("{", "(").replace("}", ")"))
        if line.startswith("![[chernev-"):
            line += f"\n\n[Lichess: posição do diagrama]({lichess(board)})"
        lines.append(line)
    title = lines[0][2:]
    game.headers.update({"Event": f"Logical Chess {n:02}", "White": title.split(" — ", 1)[1].split(" – ")[0],
                         "Black": title.split(" – ")[-1]})
    # Result on its own bold line, after the last move ("**24 Bh6+ 1-0**"), or a mate the book doesn't spell out.
    res = re.search(r"^\*\*(?:.*? )?(1-0|0-1|½-½|1/2-1/2)\*\*", chunk, flags=re.M)
    game.headers["Result"] = res.group(1).replace("½-½", "1/2-1/2") if res else board.result(claim_draw=True)
    node.comments = ["\n\n".join(prose)] if prose else []
    pgn = game.accept(chess.pgn.StringExporter(headers=False, comments=False))
    header = f"\n```pgn\n{pgn}\n```\n\n[Lichess: importar a partida](https://lichess.org/paste) · posição final: [abrir]({lichess(board)})\n"
    body = "\n".join(lines)
    i = body.index("\n", body.index("\n*") + 1)   # after the "*place · opening*" line
    return body[:i] + "\n" + header + body[i:], board.ply(), str(game)


section, pgns = 0, []
for a, b in zip(heads, heads[1:]):
    chunk = text[a:b]
    title = chunk.split("\n", 1)[0][2:]
    if m := re.match(r"Game (\d+) — (.+)", title):
        n = int(m.group(1))
        body, plies, pgn = game_file(chunk, n)
        pgns.append(pgn)
        name = f"{n:02} — {m.group(2).replace('/', '-')}"
        print(f"{name}: {plies} lances")
    else:
        body = chunk
        if title in SECTIONS:
            section = SECTIONS.index(title)
            name = f"{'ABC'[section]} — {title}"
        else:
            name = f"00 — {title}"
    (out / f"{name}.md").write_text(re.sub(r"\n{3,}", "\n\n", body).strip() + "\n")
(out.parent / "logical-chess.pgn").write_text("\n\n".join(pgns) + "\n")
print(len(list(out.glob("*.md"))), "arquivos,", len(list(img.iterdir())), "diagramas,", len(pgns), "partidas no PGN")
