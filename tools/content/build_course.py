"""Builds the course JSON (content/courses/xadrez/) from the generator outputs, one lesson per concept, and the personal pack.

Usage: uv run --with chess python3 -I tools/content/build_course.py GEN_DIR OUT_COURSE_DIR [PACK_DIR]
  GEN_DIR: concepts-taticos.json, concepts-finais.json (and pack-sobrecarga.json for the personal pack).
Lesson per concept: explain (definition + arrow on the key move) > move (example 1) > move (example 2) > tap (pin: the pinned piece;
fork: the fork square; both verified with python-chess) or choice (which motif/pattern is this: 2 distractors from the same area).
Endgames: explain > for each position: choice (tablebase-verified result) > drill (play it out against Stockfish).
Every generated answer is verified here (legal lines, computed facts) and the script aborts on any mismatch.
"""
import json
import random
import re
import sys
import unicodedata
from pathlib import Path

import chess

gen, out = Path(sys.argv[1]), Path(sys.argv[2])
pack_dir = Path(sys.argv[3]) if len(sys.argv) > 3 else None
AREAS = ["tactic", "mate", "endgame"]
AREA_NAME = {"tactic": "Táticas", "mate": "Padrões de mate", "endgame": "Finais"}
# Season (era of chess history) of each stage; stages 5 and 6 have no units yet.
SEASONS = {
    1: ("Era Romântica", "Meados do século XIX: Paul Morphy e Adolf Anderssen jogavam ataques abertos, gambitos e sacrifícios, como a Partida Imortal de Anderssen contra Kieseritzky, em 1851. Morphy venceu os principais mestres da Europa em 1858-59."),
    2: ("Steinitz e a escola posicional", "Wilhelm Steinitz foi o primeiro campeão mundial oficial, em 1886. Ele mostrou que pequenas vantagens de posição se acumulam e que o ataque só funciona quando a posição o justifica."),
    3: ("Hipermodernos", "Nos anos 1920, Aron Nimzowitsch e Richard Réti passaram a controlar o centro à distância, com peças, em vez de ocupá-lo com peões. Daí vêm a Defesa Nimzo-Índia e a Abertura Réti."),
    4: ("Escola soviética", "Depois da Revolução de 1917, o xadrez virou assunto de Estado na URSS, com escolas e treinadores. Mikhail Botvinnik, campeão mundial a partir de 1948, foi o símbolo da preparação rigorosa e da análise profunda."),
    5: ("Fischer e a Guerra Fria", "Em 1972, em Reykjavik, Bobby Fischer venceu Boris Spassky e encerrou o domínio soviético no título mundial, em um match visto como um duelo da Guerra Fria."),
    6: ("Era dos engines", "Em 1997, Garry Kasparov perdeu um match para o computador Deep Blue. Em 2017, o AlphaZero aprendeu xadrez jogando contra si mesmo e surpreendeu os mestres com seu estilo."),
}
STAGES = {1: "Etapa 1 — Fundamentos", 2: "Etapa 2 — Tática sólida e repertório", 3: "Etapa 3 — Estratégia e cálculo", 4: "Etapa 4 — Expert"}
RESULT = {"white": "Brancas ganham", "draw": "Empate", "black": "Pretas ganham"}


def slug(name):
    s = unicodedata.normalize("NFKD", name).encode("ascii", "ignore").decode().lower()
    return re.sub(r"[^a-z0-9]+", "-", s).strip("-")


def side(fen):
    return "Brancas" if chess.Board(fen).turn == chess.WHITE else "Pretas"


def replay(fen, line):
    b = chess.Board(fen)
    for s in line:
        b.push_san(s)
    return b


def move_step(ex, prompt=None):
    replay(ex["fen"], ex["solution"])  # legality
    return {"type": "move", "prompt": prompt or f"{side(ex['fen'])} jogam. Encontre o melhor lance.", "fen": ex["fen"], "line": ex["solution"],
            "explanation": "Linha: " + " ".join(ex["solution"]) + "."}


def first_move(ex):
    b = chess.Board(ex["fen"])
    m = b.parse_san(ex["solution"][0])
    return m, b


def fork_tap(c):
    for ex in c["examples"]:
        m, b = first_move(ex)
        enemy = not b.turn
        b.push(m)
        hit = [sq for sq in b.attacks(m.to_square) if (p := b.piece_at(sq)) and p.color == enemy]
        if len(hit) >= 2:
            names = ", ".join(chess.square_name(s) for s in hit)
            return {"type": "tap", "prompt": f"{side(ex['fen'])} jogam e dão um garfo. Toque na casa para onde a peça deve ir.", "fen": ex["fen"],
                    "answers": [chess.square_name(m.to_square)], "explanation": f"{ex['solution'][0]}: a peça em {chess.square_name(m.to_square)} ataca {names} ao mesmo tempo."}
    return None


def pin_tap(c):
    for ex in c["examples"]:
        b = chess.Board(ex["fen"])
        pinned = [sq for col in (chess.WHITE, chess.BLACK) for sq in chess.SQUARES if (p := b.piece_at(sq)) and p.color == col and b.is_pinned(col, sq)]
        if len(pinned) == 1:
            sq = chess.square_name(pinned[0])
            return {"type": "tap", "prompt": "Toque na peça que está cravada ao rei.", "fen": ex["fen"], "answers": [sq],
                    "explanation": f"A peça em {sq} não pode sair da linha: exporia o rei."}
    return None


def choice_step(c, pool):
    me = [x for x in pool if x["id"] != c["id"] and x["area"] == c["area"] and not (c["theme"] and x["theme"] == c["theme"])]
    near = [x for x in me if x["stage"] <= c["stage"]]
    rnd = random.Random(c["id"])
    d = rnd.sample(near if len(near) >= 2 else me, 2)
    names = [c["name"]] + [x["name"] for x in d]
    rnd.shuffle(names)
    ex = c["examples"][-1]
    if c["area"] == "mate":
        b = replay(ex["fen"], ex["solution"])
        assert b.is_checkmate(), (c["id"], ex["fen"])
        fen, prompt = b.fen(), "Que padrão de mate foi dado nesta posição?"
    else:
        fen, prompt = ex["fen"], f"{side(ex['fen'])} jogam e têm uma tática. Qual é o motivo?"
    return {"type": "choice", "prompt": prompt, "fen": fen, "options": names, "answer": names.index(c["name"]), "explanation": f"{c['name']}: {c['definition']}"}


def lesson(c, pool):
    base = {"id": "l-" + c["id"], "title": c["name"], "concepts": [c["id"]]}
    ex = c["examples"]
    if c["area"] == "endgame":
        steps = [{"type": "explain", "text": c["definition"] + ((" Onde estudar: " + c["study"] + ".") if not ex else ""), **({"fen": ex[0]["fen"]} if ex else {})}]
        for e in ex[:2]:
            assert e["result"] in RESULT
            replay(e["fen"], e["solution"])
            pv = "Jogo perfeito: " + " ".join(e["solution"]) + "."
            steps.append({"type": "choice", "prompt": f"{e['caption'].split(':')[0]}. Qual o resultado com jogo perfeito?", "fen": e["fen"],
                          "options": list(RESULT.values()), "answer": list(RESULT).index(e["result"]), "explanation": f"{e['caption']} ({e['verdict']}). {pv}"})
            steps.append({"type": "drill", "prompt": e["caption"], "fen": e["fen"], "side": e["side"], "goal": e["goal"], "moves": 50, "explanation": pv})
        return {**base, "steps": steps}
    steps = []
    if ex:
        m, b = first_move(ex[0])
        steps.append({"type": "explain", "text": c["definition"], "fen": ex[0]["fen"], "arrows": [{"from": chess.square_name(m.from_square), "to": chess.square_name(m.to_square)}]})
        steps += [move_step(e) for e in ex[:2]]
        tap = fork_tap(c) if c["theme"] == "fork" else pin_tap(c) if c["theme"] == "pin" else None
        steps.append(tap or choice_step(c, pool))
    else:
        steps.append({"type": "explain", "text": c["definition"]})
    return {**base, "steps": steps}


def related(concepts):
    by_name = {c["name"]: c["id"] for c in concepts}
    for c in concepts:
        text = c["definition"] + " " + " ".join(e.get("caption", "") for e in c["examples"])
        rel = [by_name[n] for n in re.findall(r"\[\[([^\]]+)\]\]", text) if n in by_name]
        rel += [x["id"] for x in concepts if x["id"] != c["id"] and c["theme"] and x["theme"] == c["theme"]]
        c["related"] = [r for i, r in enumerate(rel) if r != c["id"] and r not in rel[:i]]


concepts = json.loads((gen / "concepts-taticos.json").read_text()) + json.loads((gen / "concepts-finais.json").read_text())
concepts.sort(key=lambda c: (c["stage"], AREAS.index(c["area"]), c["name"]))
related(concepts)
lessons = [lesson(c, concepts) for c in concepts]


def overloaded(start, san):
    """True if an opponent piece is the only defender of two attacked pieces and the solution captures one of them (same check as conceitos_taticos.py)."""
    b = chess.Board(start)
    me, opp = b.turn, not b.turn
    for d, p in b.piece_map().items():
        if p.color != opp or p.piece_type == chess.KING:
            continue
        sole = [x for x, q in b.piece_map().items() if q.color == opp and x != d and q.piece_type != chess.KING
                and b.is_attacked_by(me, x) and b.attackers(opp, x) == chess.SquareSet([d])]
        if len(sole) >= 2:
            c = b.copy()
            for i, s in enumerate(san):
                m = c.parse_san(s)
                if i % 2 == 0 and m.to_square in sole:
                    return True
                c.push(m)
    return False

# ---------------------------------------------------------------------------------------------------------------------------------
# Tiers (Aprender / Praticar / Dominar), tap steps, hints, contrast lessons, unit checkpoints and unit intros.
# Everything below is built from GEN_DIR/tier-positions.json (tier_positions.py) and verified here with python-chess.
# ---------------------------------------------------------------------------------------------------------------------------------
PT = {chess.PAWN: "o peão", chess.KNIGHT: "o cavalo", chess.BISHOP: "o bispo", chess.ROOK: "a torre", chess.QUEEN: "a dama", chess.KING: "o rei"}
VAL = {chess.PAWN: 1, chess.KNIGHT: 3, chess.BISHOP: 3, chess.ROOK: 5, chess.QUEEN: 9, chess.KING: 100}
OFFSET = {1: 0, 2: 300, 3: 600, 4: 900}
BANDS = {"learn": (600, 1000), "practice": (1000, 1300), "master": (1100, 1500)}
N_LEARN, N_PRACTICE, N_MASTER, N_CHECK = 3, 9, 14, 10
NAME = {c["id"]: c["name"] for c in concepts}
sq_name = chess.square_name


def band(stage, tier):
    lo, hi = BANDS[tier]
    return lo + OFFSET[stage], hi + OFFSET[stage]


class Pool:
    """Seeded, de-duplicated draws from the puzzle samples: no puzzle id or position is used twice in the whole course."""

    def __init__(self, data, concepts_):
        self.rows, self.used_ids, self.used_fens, self.short = data["puzzles"], set(), set(), []
        for c in concepts_:
            for e in c["examples"]:
                self.used_fens.add(e["fen"].split(" ")[0])
                if e.get("link"):
                    self.used_ids.add(e["link"].rsplit("/", 1)[-1])

    def prep(self, row):
        b = chess.Board(row["FEN"])
        moves = row["Moves"].split()
        b.push_uci(moves[0])
        start, san = b.copy(), []
        for u in moves[1:]:
            m = chess.Move.from_uci(u)
            san.append(b.san(m))
            b.push(m)
        return {"id": row["PuzzleId"], "fen": start.fen(), "line": san, "rating": int(row["Rating"]), "themes": set(row["Themes"].split()), "board": start}

    def release(self, p):
        self.used_ids.discard(p["id"])
        self.used_fens.discard(p["fen"].split(" ")[0])

    def take(self, cid, lo, hi, n, tag, pred=None):
        rnd = random.Random(f"2026-{cid}-{tag}")
        got = []
        for widen in (0, 200, 400, 600):
            cands = sorted((r for r in self.rows.get(cid, []) if lo - widen <= int(r["Rating"]) <= hi + widen and r["PuzzleId"] not in self.used_ids
                            and r["FEN"].split(" ")[0] not in self.used_fens), key=lambda r: r["PuzzleId"])
            rnd.shuffle(cands)
            for r in cands:
                if len(got) >= n:
                    break
                p = self.prep(r)
                if p["fen"].split(" ")[0] in self.used_fens or (pred and not pred(p)) or (cid == "sobrecarga" and not overloaded(p["fen"], p["line"])):
                    continue
                self.used_ids.add(p["id"])
                self.used_fens.add(p["fen"].split(" ")[0])
                got.append(p)
            if len(got) >= n:
                break
        if len(got) < n:
            self.short.append(f"{cid}/{tag}: {len(got)} of {n}")
        return sorted(got, key=lambda p: p["rating"])


def hints_for(fen, san, name):
    """Theme -> piece -> square, for the first move of the line (the theme hint is left out when `name` is None)."""
    b = chess.Board(fen)
    m = b.parse_san(san)
    out = [f"Tema: {name}."] if name else []
    if b.is_castling(m):
        return out + ["O lance é um roque.", "Roque " + ("curto" if b.is_kingside_castling(m) else "longo") + "."]
    out.append(f"Mova {PT[b.piece_type_at(m.from_square)]} que está em {sq_name(m.from_square)}.")
    out.append(f"A casa de destino é {sq_name(m.to_square)}" + (f", e o peão promove a {PT[m.promotion].split(' ')[1]}" if m.promotion else "") + ".")
    return out


def mate_n(themes):
    return next((t[-1] for t in themes if t.startswith("mateIn")), None)


def tstep(p, name, tier_limit=False, hide=False, alts=(), prompt=None):
    """A `move` step from a sampled puzzle: legal line, hints, optional time limit for the master tier."""
    replay(p["fen"], p["line"])
    n = mate_n(p["themes"])
    s = move_step({"fen": p["fen"], "solution": p["line"]}, prompt or f"{side(p['fen'])} jogam. Encontre o melhor lance." + (f" Mate em {n}." if n else ""))
    s["hints"] = hints_for(p["fen"], p["line"][0], None if hide else name)
    if alts:
        s["alts"] = list(alts)
    if tier_limit:
        plies = (len(p["line"]) + 1) // 2
        s["time_limit"] = 45 if plies <= 2 else 60 if plies == 3 else 90
    return s


# --- tap steps: every answer is computed from the position -------------------------------------------------------------------------
def hanging_squares(b):
    me, out = b.turn, []
    for sq, p in b.piece_map().items():
        if p.color == me or p.piece_type == chess.KING:
            continue
        atk = b.attackers(me, sq)
        if atk and (not b.attackers(not me, sq) or min(VAL[b.piece_type_at(a)] for a in atk) < VAL[p.piece_type]):
            out.append(sq)
    return out


def tap_hanging(p, name):
    b = p["board"]
    m = b.parse_san(p["line"][0])
    ans = hanging_squares(b)
    if not (1 <= len(ans) <= 3 and m.to_square in ans and b.is_capture(m)):
        return None
    names = ", ".join(sq_name(s) for s in sorted(ans))
    return {"type": "tap", "prompt": f"{side(p['fen'])} jogam. Toque numa peça adversária pendurada (atacada e sem defesa suficiente).", "fen": p["fen"],
            "answers": [sq_name(s) for s in sorted(ans)], "explanation": f"Pendurada: {names}. Está atacada e sem defesa suficiente (ou só defendida por peça mais valiosa que o atacante).",
            "hints": [f"Tema: {name}.", f"É uma peça de tipo: {PT[b.piece_type_at(m.to_square)].split(' ')[1]}.", f"Fica na coluna {sq_name(m.to_square)[0]}."]}


def tap_pin(p, name):
    b = p["board"]
    ans = [sq for sq, pc in b.piece_map().items() if pc.piece_type != chess.KING and b.is_pinned(pc.color, sq)]
    if len(ans) != 1:
        return None
    pc = b.piece_at(ans[0])
    return {"type": "tap", "prompt": f"{side(p['fen'])} jogam. Toque na peça que está cravada ao rei.", "fen": p["fen"], "answers": [sq_name(ans[0])],
            "explanation": f"A peça em {sq_name(ans[0])} não pode sair da linha: exporia o rei.",
            "hints": [f"Tema: {name}.", f"É {PT[pc.piece_type]} {'branc' if pc.color else 'pret'}{'a' if pc.piece_type in (chess.ROOK, chess.QUEEN) else 'o'}.", f"Fica na coluna {sq_name(ans[0])[0]}."]}


def fork_moves(b):
    """Squares to which a legal move of the side to move lands a safe piece that attacks two or more worthwhile enemy pieces."""
    me, out = b.turn, {}
    for m in b.legal_moves:
        b2 = b.copy()
        b2.push(m)
        pc = b2.piece_at(m.to_square)
        att = b2.attackers(not me, m.to_square)
        if att and (not b2.attackers(me, m.to_square) or min(VAL[b2.piece_type_at(a)] for a in att) < VAL[pc.piece_type]):
            continue
        hit = [s for s in b2.attacks(m.to_square) if (q := b2.piece_at(s)) and q.color != me and (q.piece_type == chess.KING or VAL[q.piece_type] > VAL[pc.piece_type] or not b2.attackers(not me, s))]
        if len(hit) >= 2:
            out.setdefault(m.to_square, hit)
    return out


def tap_fork(p, name):
    b = p["board"]
    m = b.parse_san(p["line"][0])
    forks = fork_moves(b)
    if m.to_square not in forks or len(forks) > 2:
        return None
    hit = ", ".join(sq_name(s) for s in forks[m.to_square])
    return {"type": "tap", "prompt": f"{side(p['fen'])} jogam e dão um garfo. Toque na casa para onde a peça deve ir.", "fen": p["fen"], "answers": [sq_name(s) for s in sorted(forks)],
            "explanation": f"{p['line'][0]}: a peça em {sq_name(m.to_square)} ataca {hit} ao mesmo tempo.",
            "hints": [f"Tema: {name}.", f"A peça que vai é {PT[b.piece_type_at(m.from_square)]} de {sq_name(m.from_square)}.", f"A casa fica na coluna {sq_name(m.to_square)[0]}."]}


def discoveries(b, check):
    """Moves of the side to move that uncover a friendly slider: it newly hits a worthwhile enemy piece (check=False) or the king (check=True)."""
    me, out = b.turn, {}
    for m in b.legal_moves:
        b2 = b.copy()
        b2.push(m)
        for s in chess.scan_forward(b2.occupied_co[me] & (b2.bishops | b2.rooks | b2.queens) & ~chess.BB_SQUARES[m.to_square]):
            new = b2.attacks(s) & ~b.attacks(s)
            for t in new:
                q = b2.piece_at(t)
                if q and q.color != me and chess.BB_SQUARES[m.from_square] & chess.between(s, t) and (q.piece_type == chess.KING if check else q.piece_type != chess.KING and VAL[q.piece_type] >= 3):
                    out.setdefault(m.from_square, (m, s, t))
    return out


def tap_discoverer(p, name, check):
    b = p["board"]
    m = b.parse_san(p["line"][0])
    d = discoveries(b, check)
    if m.from_square not in d or len(d) > 2:
        return None
    _, s, t = d[m.from_square]
    return {"type": "tap", "prompt": f"{side(p['fen'])} jogam e descobrem um {'xeque' if check else 'ataque'}. Toque na peça que deve se mover para liberar a linha.",
            "fen": p["fen"], "answers": [sq_name(f) for f in sorted(d)],
            "explanation": f"Ao sair de {sq_name(m.from_square)}, libera a linha de {sq_name(s)} até {sq_name(t)}.",
            "hints": [f"Tema: {name}.", f"A peça que se move é {PT[b.piece_type_at(m.from_square)]}.", f"Fica na coluna {sq_name(m.from_square)[0]}."]}


def tap_mate_square(p, name):
    """The position before the last solver move of a mating line: tap the square (any mating square is accepted)."""
    b = p["board"].copy()
    for s in p["line"][:-1]:
        b.push_san(s)
    sq = [m.to_square for m in b.legal_moves if (b.push(m), b.is_checkmate(), b.pop())[1]]
    last = b.parse_san(p["line"][-1])
    if last.to_square not in sq or len(sq) > 2 or len(p["line"]) % 2 == 0:
        return None
    return {"type": "tap", "prompt": f"{side(b.fen())} dão mate em um lance. Toque na casa para onde a peça deve ir.", "fen": b.fen(), "answers": [sq_name(s) for s in sorted(sq)],
            "explanation": f"{p['line'][-1]} é mate: a peça vai para {sq_name(last.to_square)}.",
            "hints": [f"Tema: {name}.", f"Quem dá o mate é {PT[b.piece_type_at(last.from_square)]}.", f"A casa fica na coluna {sq_name(last.to_square)[0]}."]}


def trapped(b, sq):
    """An enemy minor/major piece that is attacked and has no safe square (every destination loses it)."""
    me = b.turn
    pc = b.piece_at(sq)
    if not pc or pc.color == me or pc.piece_type in (chess.PAWN, chess.KING) or sq not in hanging_squares(b):
        return False
    b2 = b.copy()
    b2.turn = not me
    for m in b2.legal_moves:
        if m.from_square != sq:
            continue
        b3 = b2.copy()
        b3.push(m)
        att = b3.attackers(me, m.to_square)
        if not att or (b3.attackers(not me, m.to_square) and min(VAL[b3.piece_type_at(a)] for a in att) >= VAL[pc.piece_type]):
            return False
    return True


def tap_trapped(p, name):
    b = p["board"]
    ans = [s for s in b.piece_map() if trapped(b, s)]
    if not ans or len(ans) > 2:
        return None
    pc = b.piece_at(ans[0])
    return {"type": "tap", "prompt": f"{side(p['fen'])} jogam. Toque na peça adversária que está presa (atacada e sem casa de fuga segura).", "fen": p["fen"], "answers": [sq_name(s) for s in sorted(ans)],
            "explanation": f"A peça em {sq_name(ans[0])} está atacada e todas as casas para onde poderia ir são perigosas.",
            "hints": [f"Tema: {name}.", f"É {PT[pc.piece_type]}.", f"Fica na coluna {sq_name(ans[0])[0]}."]}


TAPS = {"peca-pendurada": (tap_hanging, 3), "cravada": (tap_pin, 2), "garfo": (tap_fork, 2), "ataque-duplo": (tap_fork, 2), "peca-presa": (tap_trapped, 2),
        "ataque-descoberto": (lambda p, n: tap_discoverer(p, n, False), 2), "xeque-descoberto": (lambda p, n: tap_discoverer(p, n, True), 2)}


def extra_taps(c, pool):
    kind, n = TAPS.get(c["id"], (tap_mate_square, 1) if c["area"] == "mate" else (None, 0))
    if not kind:
        return []
    out, lo, hi = [], *band(c["stage"], "learn")
    hi += 500  # wider than the learn band: some motifs (trapped pieces) are rare among easy puzzles
    for tag in ("tap", "tap2", "tap3"):
        if len(out) >= n:
            break
        chosen = None
        for p in pool.take(c["id"], lo, hi, 60, tag):
            s = None if chosen else kind(p, c["name"])
            if s:
                chosen = s
                out.append(s)
            else:
                pool.release(p)
    return out[:n]


# --- contrast lessons --------------------------------------------------------------------------------------------------------------
def moved(p):
    b = p["board"]
    return b.piece_type_at(b.parse_san(p["line"][0]).from_square)


def first_forks(p):
    b = p["board"]
    return b.parse_san(p["line"][0]).to_square in fork_moves(b)


def disc_kind(p):
    b = p["board"]
    m = b.parse_san(p["line"][0])
    d = discoveries(b, True)
    if m.from_square in d:
        return "check"
    return "attack" if m.from_square in discoveries(b, False) else None


def mate_kind(p):
    b = p["board"].copy()
    for s in p["line"]:
        b.push_san(s)
    if not b.is_checkmate():
        return None
    k = b.king(b.turn)
    last = chess.Move.from_uci(b.peek().uci())
    adj = chess.SquareSet(chess.BB_KING_ATTACKS[k])
    if b.piece_type_at(last.to_square) == chess.KNIGHT and all((q := b.piece_at(s)) and q.color == b.turn for s in adj):
        return "smothered"
    if chess.square_rank(k) in (0, 7) and b.piece_type_at(last.to_square) in (chess.ROOK, chess.QUEEN) and chess.square_rank(last.to_square) == chess.square_rank(k):
        return "back"
    return None


# id of the pair -> (concept a, concept b, selector a, selector b, working definition shown first, how to tell them apart)
CONTRASTS = [
    ("cravada-x-espeto", "cravada", "espeto", lambda p: "skewer" not in p["themes"], lambda p: "pin" not in p["themes"],
     "Cravada e espeto usam a mesma linha, mas em ordem inversa. Na cravada, a peça da frente é a menos valiosa e não pode sair (ou perderia a de trás); no espeto, a da frente é a mais valiosa: ela sai e a de trás cai."),
    ("garfo-x-ataque-duplo", "garfo", "ataque-duplo", lambda p: moved(p) in (chess.KNIGHT, chess.PAWN, chess.BISHOP) and first_forks(p), lambda p: moved(p) in (chess.QUEEN, chess.ROOK) and first_forks(p),
     "Nesta lição, \"garfo\" é o ataque a duas peças feito por uma peça menor (cavalo, bispo ou peão) e \"ataque duplo\" é o feito por uma peça maior (dama ou torre). A ideia é a mesma; a diferença está no que a peça faz depois: peça menor costuma ficar protegida, a dama precisa de mais cuidado."),
    ("ataque-descoberto-x-xeque-descoberto", "ataque-descoberto", "xeque-descoberto", lambda p: disc_kind(p) == "attack", lambda p: disc_kind(p) == "check",
     "Nos dois, uma peça sai da frente e libera a linha de outra. No ataque descoberto a peça liberada ameaça uma peça adversária; no xeque descoberto ela ataca o rei, e a peça que saiu fica livre para fazer qualquer coisa."),
    ("desvio-x-atracao", "desvio", "atracao", lambda p: "attraction" not in p["themes"], lambda p: "deflection" not in p["themes"],
     "No desvio você afasta uma defensora do que ela protege; na atração você puxa uma peça (muitas vezes o rei) para uma casa onde ela se torna alvo. Em ambos o sacrifício costuma ser o meio."),
    ("mate-do-corredor-x-mate-sufocado", "mate-do-corredor", "mate-sufocado", lambda p: mate_kind(p) == "back", lambda p: mate_kind(p) == "smothered",
     "No mate do corredor, torre ou dama dão mate na última fila, com o rei preso pelos próprios peões. No mate sufocado, o cavalo dá o mate num rei cercado pelas próprias peças, em qualquer casa."),
]
CONTRAST_TITLE = {"cravada-x-espeto": "Cravada × Espeto", "garfo-x-ataque-duplo": "Garfo × Ataque duplo", "ataque-descoberto-x-xeque-descoberto": "Ataque descoberto × Xeque descoberto",
                  "desvio-x-atracao": "Desvio × Atração", "mate-do-corredor-x-mate-sufocado": "Mate do corredor × Mate sufocado", "lucena-x-philidor": "Lucena × Philidor"}


def contrast_lesson(cid, a, b_, sel_a, sel_b, intro, pool, byid):
    rnd = random.Random(f"2026-{cid}")
    ps = {}
    for x, sel in ((a, sel_a), (b_, sel_b)):
        c = byid[x]
        lo, hi = band(c["stage"], "practice")
        ps[x] = pool.take(x, lo, hi, 3, "contrast-" + cid, sel)
        if len(ps[x]) < 3:
            ps[x] += pool.take(x, lo - 400, hi + 400, 3 - len(ps[x]), "contrast2-" + cid, sel)
    order = [(a, p) for p in ps[a]] + [(b_, p) for p in ps[b_]]
    rnd.shuffle(order)
    steps = [{"type": "explain", "text": intro}]
    names = [byid[a]["name"], byid[b_]["name"]]
    mate = byid[a]["area"] == "mate"
    for x, p in order:
        steps.append({"type": "choice", "prompt": "Que padrão de mate vem aí?" if mate else f"{side(p['fen'])} jogam. Qual é o motivo da tática?", "fen": p["fen"], "options": names,
                      "answer": names.index(byid[x]["name"]), "explanation": f"{byid[x]['name']}: {byid[x]['definition']}"})
        steps.append(tstep(p, byid[x]["name"], hide=True))
    return {"id": "c-" + cid, "title": "Contraste: " + CONTRAST_TITLE[cid], "concepts": [a, b_], "tier": "practice", "steps": steps}, len(order)


def lucena_philidor(tb, byid):
    """Lucena x Philidor: tablebase variants (mirror image / colours swapped) of the two textbook positions, then a drill of each."""
    names = [byid["lucena"]["name"], byid["philidor"]["name"]]
    rnd = random.Random("2026-lucena-x-philidor")
    items = [("lucena", v) for v in tb["lucena"]] + [("philidor", v) for v in tb["philidor"]]
    for cid, v in items:
        assert v["category"] == ("win" if cid == "lucena" else "draw"), (cid, v["fen"], v["category"])
    rnd.shuffle(items)
    steps = [{"type": "explain", "text": "Dois finais clássicos de torre e peão com resultados opostos. Na Lucena (peão na sétima, rei à frente dele) o lado mais forte vence construindo uma \"ponte\" com a torre. Na Philidor (peão ainda na quinta fila) o lado mais fraco empata mantendo a torre na terceira fila, contada do seu lado, e, quando o peão avança, dá xeques por trás."}]
    for cid, v in items:
        side_ = "Brancas" if chess.Board(v["fen"]).turn else "Pretas"
        steps.append({"type": "choice", "prompt": f"{side_} jogam. Que posição-chave é esta?", "fen": v["fen"], "options": names, "answer": names.index(byid[cid]["name"]),
                      "explanation": f"{byid[cid]['name']}: {'vitória' if cid == 'lucena' else 'empate'} com jogo perfeito (tablebase)."})
    for cid in ("lucena", "philidor"):
        v = next(v for c_, v in items if c_ == cid)
        steps.append({"type": "drill", "prompt": byid[cid]["name"] + ": jogue até o fim.", "fen": v["fen"], "side": "white" if chess.Board(v["fen"]).turn else "black",
                      "goal": "win" if cid == "lucena" else "draw", "moves": 50, "explanation": "Jogo perfeito da tablebase."})
    return {"id": "c-lucena-x-philidor", "title": "Contraste: " + CONTRAST_TITLE["lucena-x-philidor"], "concepts": ["lucena", "philidor"], "tier": "practice", "steps": steps}, len(items)


# --- tablebase move steps ------------------------------------------------------------------------------------------------------------
def tablebase_steps(c, tb):
    out = []
    for v in tb.get(c["id"], []):
        keep = v["keep"]
        if not 1 <= len(keep) <= 8 or v["category"] not in ("win", "draw"):
            continue
        b = chess.Board(v["fen"])
        sans = []
        for k in keep:
            sans.append(b.san(chess.Move.from_uci(k["uci"])))
        stored = next((e["solution"][0] for e in c["examples"] if e["fen"] == v["fen"]), None)
        first = stored if stored in sans else sans[0]
        rest = [s for s in sans if s != first]
        goal = "vencem" if v["category"] == "win" else "empatam"
        s = move_step({"fen": v["fen"], "solution": [first]}, f"{side(v['fen'])} jogam e {goal} com jogo perfeito. Encontre um lance que mantém o resultado.")
        s["explanation"] = f"Pela tablebase, mantêm o resultado: {', '.join(sans)}."
        s["hints"] = hints_for(v["fen"], first, c["name"])
        if rest:
            s["alts"] = rest
        out.append(s)
    return out


def classify(fen):
    kinds = {p.piece_type for p in chess.Board(fen).piece_map().values()} - {chess.KING, chess.PAWN}
    return {frozenset(): "Final de peões", frozenset({chess.ROOK}): "Final de torres", frozenset({chess.QUEEN}): "Final de damas", frozenset({chess.BISHOP}): "Final de bispos",
            frozenset({chess.KNIGHT}): "Final de cavalos"}.get(frozenset(kinds), "Final com peças diversas")


ENDGAME_KINDS = ["Final de peões", "Final de torres", "Final de damas", "Final de bispos", "Final de cavalos", "Final com peças diversas"]


def checkpoint(uid, title, cs, pool, byid):
    """10 mixed positions of the unit, no theme shown: a choice about the motive (or the kind of ending), then the move."""
    rnd = random.Random(f"2026-checkpoint-{uid}")
    endgame = cs[0]["area"] == "endgame"
    elig = [c for c in cs if c["id"] not in ("ataque-duplo", "sobrecarga")] if not endgame else list(cs)
    steps, n, counts = [], 0, {}
    order = []
    while len(order) < N_CHECK:
        batch = list(elig)
        rnd.shuffle(batch)
        order += batch
    for c in order[:N_CHECK * 3]:
        if n >= N_CHECK:
            break
        lo, hi = band(c["stage"], "master")
        got = pool.take(c["id"], lo, hi, 1, f"check-{uid}-{n}")
        if not got:
            continue
        p = got[0]
        if endgame:
            right = classify(p["fen"])
            opts = [right] + rnd.sample([k for k in ENDGAME_KINDS if k != right], 3)
            prompt = f"{side(p['fen'])} jogam. Que tipo de final é este?"
            expl = f"{right}. Lance certo: {p['line'][0]}."
        else:
            others = [x for x in elig if x["id"] != c["id"] and x["theme"] and x["theme"] not in p["themes"] and x["theme"] != c["theme"]]
            if len(others) < 3:  # tiny units: complete the options with concepts of the same area
                others += [x for x in concepts if x["area"] == c["area"] and x not in others and x["id"] != c["id"] and x["theme"] and x["theme"] not in p["themes"] and x["theme"] != c["theme"]]
            opts = [c["name"]] + [x["name"] for x in rnd.sample(others, min(3, len(others)))]
            prompt = f"{side(p['fen'])} jogam. Qual é o motivo?"
            expl = f"{c['name']}: {c['definition']}"
        rnd.shuffle(opts)
        steps.append({"type": "choice", "prompt": prompt, "fen": p["fen"], "options": opts, "answer": opts.index(right if endgame else c["name"]), "explanation": expl})
        steps.append(tstep(p, c["name"], hide=True))
        counts[c["id"]] = counts.get(c["id"], 0) + 1
        n += 1
    assert n >= 8, (uid, n)
    return {"id": "cp-" + uid, "title": title, "concepts": [c["id"] for c in cs], "checkpoint": True, "steps": steps}, n


INTROS = {
    "e1-tactic": "Tática é uma sequência de lances forçantes que ganha material ou dá mate. Antes de cada lance, olhe o que está atacado, o que está sem defesa e quais xeques e capturas existem. Aqui você aprende os motivos que mais aparecem: garfos, cravadas, espetos, ataques descobertos e peças penduradas.",
    "e1-mate": "O mate é o objetivo do jogo, e muitos mates seguem esquemas que se repetem. Reconhecer o esquema permite calcular o mate em segundos. Nesta unidade: o mate do corredor e o mate do canto, os dois que mais decidem partidas de iniciantes.",
    "e1-endgame": "Final é a fase com poucas peças, em que o rei deixa de se esconder e passa a atacar. Aqui estão as técnicas básicas: dar mate com dama e com torre, contar se o rei alcança um peão e usar a oposição. Todas as posições foram verificadas na tablebase.",
    "e2-tactic": "Estes motivos são menos óbvios do que o garfo: desviar ou atrair uma peça, eliminar um defensor, jogar um lance intermediário. Em quase todos há um sacrifício ou um xeque que muda o que o adversário pode fazer. Pergunte sempre quem defende o quê.",
    "e2-mate": "Cada mate desta unidade tem um desenho de peças próprio, e todos aparecem em partidas reais. Aprenda a imagem final: quais casas o rei não tem e quais peças fecham cada uma. Depois, do lance atual, trabalhe de trás para frente até a posição de mate.",
    "e2-endgame": "O final bom é um final com plano. Aqui entram as casas-chave do rei, a posição de Lucena e a de Philidor, o rei ativo e o zugzwang, a posição em que quem joga piora. Cada uma tem um resultado conhecido que você consegue repetir.",
    "e3-tactic": "Motivos avançados costumam aparecer em posições calmas: o lance silencioso, a defesa precisa, o raio X, a interferência. Eles exigem calcular linhas mais longas, mas partem das mesmas perguntas de sempre: o que ataca, o que defende e o que está desprotegido.",
    "e3-mate": "Padrões de mate mais raros, que reúnem várias peças trabalhando juntas. Eles aparecem menos, mas quando surgem a combinação costuma ser bonita e forçada. Reconhecer o esquema final ajuda a achar o sacrifício que leva até ele.",
    "e3-endgame": "Finais mais técnicos: bispo errado, dama contra peão na sétima, peão passado afastado, triangulação e lado curto e longo da torre. O resultado muitas vezes depende de um único tempo, por isso a contagem de lances importa.",
    "e4-endgame": "Aqui o final deixa de ser fórmula e vira cálculo: casas correspondentes, fortalezas e a defesa de Vancura. São ideias para entender a posição e contar com precisão, não para decorar.",
}


def with_hints(l, name):
    for s in l["steps"]:
        if s["type"] == "move":
            s["hints"] = hints_for(s["fen"], s["line"][0], name)
    return l


tpath = gen / "tier-positions.json"
byid = {c["id"]: c for c in concepts}
lessons_by_id = {l["id"]: l for l in lessons}
for c in concepts:
    with_hints(lessons_by_id["l-" + c["id"]], c["name"])
    lessons_by_id["l-" + c["id"]]["tier"] = "learn"
unit_of = {}
for c in concepts:
    unit_of.setdefault((c["stage"], c["area"]), []).append(c)
UNIT = lambda k: f"e{k[0]}-{k[1]}"
UNIT_TITLE = {k: f"Etapa {k[0]} · {AREA_NAME[k[1]]}" for k in unit_of}
order_of_lessons = {}
stats = {}
if tpath.exists():
    tp = json.loads(tpath.read_text())
    pool = Pool(tp, concepts)
    row = lambda cid: stats.setdefault(cid, {"learn": 0, "practice": 0, "master": 0, "tap": 0, "hint": 0})
    # 1. Aprender: taps and 3 more easy positions
    for c in concepts:
        l = lessons_by_id["l-" + c["id"]]
        taps = extra_taps(c, pool) if c["area"] != "endgame" else []
        lo, hi = band(c["stage"], "learn")
        more = [tstep(p, c["name"]) for p in pool.take(c["id"], lo, hi, N_LEARN, "learn")]
        l["steps"] += taps + more
        row(c["id"])["learn"], row(c["id"])["tap"] = len(more), len(taps)
    # 2. contrast lessons (after both concepts of the pair)
    contrasts = {}
    for cid, a_, b_, sa, sb, intro in CONTRASTS:
        contrasts[cid] = contrast_lesson(cid, a_, b_, sa, sb, intro, pool, byid)
    contrasts["lucena-x-philidor"] = lucena_philidor(tp["tablebase"], byid)
    # 3. unit checkpoints
    checkpoints = {k: checkpoint(UNIT(k), f"Checkpoint — {UNIT_TITLE[k]}", cs, pool, byid) for k, cs in sorted(unit_of.items())}
    # 4. Praticar / 5. Dominar
    for c in concepts:
        st = c["stage"]
        tb = tablebase_steps(c, tp["tablebase"]) if c["area"] == "endgame" else []
        lo, hi = band(st, "practice")
        steps = tb + [tstep(p, c["name"]) for p in pool.take(c["id"], lo, hi, max(N_PRACTICE - len(tb), 0), "practice")]
        lessons_by_id["l-%s-praticar" % c["id"]] = {"id": "l-%s-praticar" % c["id"], "title": c["name"] + " — Praticar", "concepts": [c["id"]], "tier": "practice", "steps": steps}
        lo, hi = band(st, "master")
        steps = [tstep(p, c["name"], tier_limit=True) for p in pool.take(c["id"], lo, hi, N_MASTER, "master")]
        lessons_by_id["l-%s-dominar" % c["id"]] = {"id": "l-%s-dominar" % c["id"], "title": c["name"] + " — Dominar", "concepts": [c["id"]], "tier": "master", "steps": steps}
        r = row(c["id"])
        r["practice"], r["master"] = len(lessons_by_id["l-%s-praticar" % c["id"]]["steps"]), len(steps)
        r["tb"] = len(tb)
    # 6. order: per unit, concept by concept Aprender > Praticar > Dominar; contrasts after the later concept of the pair; checkpoint last
    placed, pending = set(), {k: v for k, v in contrasts.items()}
    pair = {k: (a_, b_) for k, a_, b_, *_ in CONTRASTS}
    pair["lucena-x-philidor"] = ("lucena", "philidor")
    for k, cs in sorted(unit_of.items()):
        ids = []
        for c in cs:
            ids += ["l-" + c["id"], "l-%s-praticar" % c["id"], "l-%s-dominar" % c["id"]]
            placed.add(c["id"])
            for ck in [x for x in pending if set(pair[x]) <= placed]:
                ids.append("c-" + ck)
                lessons_by_id["c-" + ck] = pending.pop(ck)[0]
        ids.append(checkpoints[k][0]["id"])
        lessons_by_id[checkpoints[k][0]["id"]] = checkpoints[k][0]
        order_of_lessons[k] = ids
        first = lessons_by_id[ids[0]]
        first["steps"].insert(0, {"type": "explain", "text": INTROS[UNIT(k)]})
    assert not pending, pending
else:
    for k, cs in sorted(unit_of.items()):
        order_of_lessons[k] = ["l-" + c["id"] for c in cs]
lessons = [lessons_by_id[i] for ids in order_of_lessons.values() for i in ids]
units, stages = {}, {}
for k, ids in sorted(order_of_lessons.items()):
    units[k] = {"id": UNIT(k), "title": UNIT_TITLE[k], "lessons": ids}
for (st, _), u in units.items():
    stages.setdefault(st, {"id": str(st), "title": STAGES[st], "season": SEASONS[st][0], "intro": SEASONS[st][1], "units": []})["units"].append(u)
for st in SEASONS: stages.setdefault(st, {"id": str(st), "title": f"Etapa {st}", "season": SEASONS[st][0], "intro": SEASONS[st][1], "units": []})
course = {"id": "xadrez", "title": "Xadrez — do zero ao GM", "description": "Táticas, padrões de mate e finais em três níveis (Aprender, Praticar, Dominar), com lições de contraste, checkpoints por unidade, dicas e exemplos reais do Lichess e posições verificadas na tablebase.",
          "stages": [stages[k] for k in sorted(stages)]}
out.mkdir(parents=True, exist_ok=True)
dump = lambda p, v: p.write_text(json.dumps(v, ensure_ascii=False, indent=1) + "\n")
dump(out / "course.json", course)
dump(out / "concepts.json", concepts)
dump(out / "lessons.json", lessons)
print(len(concepts), "concepts,", len(lessons), "lessons,", sum(len(s["units"]) for s in course["stages"]), "units;",
      {t: sum(1 for l in lessons for s in l["steps"] if s["type"] == t) for t in ("explain", "move", "tap", "choice", "drill")})


if tpath.exists():
    n_tap = sum(1 for l in lessons for s in l["steps"] if s["type"] == "tap")
    n_move = sum(1 for l in lessons for s in l["steps"] if s["type"] == "move")
    n_hint = sum(len(s.get("hints", [])) for l in lessons for s in l["steps"])
    print(f"{'concept':28} {'Apr+':>5} {'Prat':>5} {'Dom':>4} {'tap':>4}")
    for cid, r in stats.items():
        print(f"{cid:28} {r['learn']:5} {r['practice']:5} {r['master']:4} {r['tap']:4}" + (f"  (tablebase move steps: {r['tb']})" if r.get("tb") else ""))
    print("contrast lessons:", {k: v[1] for k, v in contrasts.items()}, "| checkpoints:", {UNIT(k): v[1] for k, v in checkpoints.items()})
    print(f"totals: {len(lessons)} lessons, {n_move} move steps, {n_tap} tap steps, {n_hint} hints; time-limited steps:",
          sum(1 for l in lessons for s in l["steps"] if s.get("time_limit")), "; alts steps:", sum(1 for l in lessons for s in l["steps"] if s.get("alts")))
    print("shortfalls:", pool.short or "none")

# Personal pack: book-derived Sobrecarga examples + a lesson built from them (merged over the open concept at load).
if pack_dir and (gen / "pack-sobrecarga.json").exists():
    pack = json.loads((gen / "pack-sobrecarga.json").read_text())
    base = next(c for c in concepts if c["id"] == pack[0]["id"])
    full = {**base, "examples": pack[0]["examples"]}
    d = pack_dir / "courses" / "xadrez"
    d.mkdir(parents=True, exist_ok=True)
    dump(d / "concepts.json", pack)
    dump(d / "lessons.json", [lesson(full, concepts)])
    print("personal pack:", sum(len(p["examples"]) for p in pack), "examples ->", d)
